//! Story 23-14 — the one HTTP client that fetches covers.
//!
//! Any cover address comes from outside, so this client only reaches public
//! addresses:
//!
//! - `http` / `https`, no credentials in the address;
//! - an IP written in the address must be public ([`is_public`]);
//! - a name is resolved by [`PublicResolver`], which hands the connector the
//!   public addresses only: what is checked is what is connected to;
//! - each redirect passes the same checks, at most [`MAX_REDIRECTS`];
//! - no proxy, which would resolve and connect in our place.
//!
//! [`CoverClient`] is a type of its own so that a cover function cannot be
//! given the sources' client by mistake.
//!
//! **Opt-in for tests.** The E2E stack serves its covers from a container
//! of its own network. [`ALLOW_PRIVATE_ENV`] (`1` / `true` / `TRUE`, read
//! once at startup, off by default) lifts the address check only; it is set
//! in `tests/e2e/docker-compose.test.yml` and never in production.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::{Method, Url};

/// Environment variable letting covers come from private addresses.
pub const ALLOW_PRIVATE_ENV: &str = "MYBIBLI_ALLOW_PRIVATE_COVER_HOSTS";

/// Redirects followed for one cover (`covers.openlibrary.org` and
/// `coverartarchive.org` use two or three).
const MAX_REDIRECTS: usize = 5;

/// Why an address is not fetched. The texts are for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    NotAUrl,
    Scheme,
    Credentials,
    NotPublic,
    TooManyRedirects,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Refused::NotAUrl => "refused: not a web address",
            Refused::Scheme => "refused: neither http nor https",
            Refused::Credentials => "refused: the address carries credentials",
            Refused::NotPublic => "refused: the host is not on a public network",
            Refused::TooManyRedirects => "refused: too many redirects",
        })
    }
}

impl std::error::Error for Refused {}

/// Why a request gave no response.
#[derive(Debug)]
pub enum SendError {
    Refused(Refused),
    /// The text holds no address ([`crate::metadata::http::error_text`]).
    Failed(String),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SendError::Refused(reason) => write!(f, "{reason}"),
            SendError::Failed(msg) => write!(f, "{msg}"),
        }
    }
}

/// See the module documentation.
#[derive(Debug, Clone)]
pub struct CoverClient {
    client: reqwest::Client,
    allow_private: bool,
}

impl CoverClient {
    pub fn new(allow_private: bool) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent("mybibli/1.0")
            .no_proxy()
            .referer(false)
            .dns_resolver(std::sync::Arc::new(PublicResolver { allow_private }))
            .redirect(reqwest::redirect::Policy::custom(move |attempt| {
                match check_redirect(attempt.previous().len(), attempt.url(), allow_private) {
                    Ok(()) => attempt.follow(),
                    Err(reason) => attempt.error(reason),
                }
            }))
            .build()?;
        Ok(Self { client, allow_private })
    }

    /// The client of the running application: [`ALLOW_PRIVATE_ENV`] read
    /// once, a warning when it is set.
    pub fn from_env() -> Result<Self, reqwest::Error> {
        let allow_private = parse_allow_private(std::env::var(ALLOW_PRIVATE_ENV).ok().as_deref());
        if allow_private {
            tracing::warn!("{ALLOW_PRIVATE_ENV} is set: covers may be fetched from private addresses (tests only)");
        }
        Self::new(allow_private)
    }

    pub async fn get(&self, url: &str) -> Result<reqwest::Response, SendError> {
        self.send(Method::GET, url).await
    }

    pub async fn head(&self, url: &str) -> Result<reqwest::Response, SendError> {
        self.send(Method::HEAD, url).await
    }

    async fn send(&self, method: Method, url: &str) -> Result<reqwest::Response, SendError> {
        let checked = Url::parse(url)
            .map_err(|_| Refused::NotAUrl)
            .and_then(|parsed| check_url(&parsed, self.allow_private).map(|()| parsed));
        let result = match checked {
            Ok(parsed) => self.client.request(method, parsed).send().await.map_err(|e| {
                match refusal_in(&e) {
                    Some(reason) => SendError::Refused(reason),
                    None => SendError::Failed(crate::metadata::http::error_text(e)),
                }
            }),
            Err(reason) => Err(SendError::Refused(reason)),
        };
        if let Err(SendError::Refused(reason)) = &result {
            tracing::warn!(url = %loggable_url(url), reason = %reason, "Cover address refused");
        }
        result
    }
}

/// The accept-set of the other `MYBIBLI_*` switches (`seed_gate`).
fn parse_allow_private(raw: Option<&str>) -> bool {
    matches!(raw, Some("1" | "true" | "TRUE"))
}

/// `url` as a log line may show it: scheme, host and path. Credentials,
/// query and fragment, which may hold a key, are left out.
pub fn loggable_url(url: &str) -> String {
    match Url::parse(url) {
        Ok(u) => format!("{}://{}{}", u.scheme(), u.host_str().unwrap_or_default(), u.path()),
        Err(_) => "(not a web address)".to_string(),
    }
}

/// The checks that need no name resolution. The connector never asks the
/// resolver about an IP written in the address, so it is checked here; the
/// URL parser has already turned every spelling of an IPv4 into the usual one.
fn check_url(url: &Url, allow_private: bool) -> Result<(), Refused> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(Refused::Scheme);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Refused::Credentials);
    }
    let host = url.host_str().ok_or(Refused::NotAUrl)?;
    let literal = host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>();
    match literal {
        Ok(ip) if !allow_private && !is_public(ip) => Err(Refused::NotPublic),
        _ => Ok(()),
    }
}

/// A redirect to `url` after `requests` requests of the same cover.
fn check_redirect(requests: usize, url: &Url, allow_private: bool) -> Result<(), Refused> {
    if requests > MAX_REDIRECTS {
        return Err(Refused::TooManyRedirects);
    }
    check_url(url, allow_private)
}

/// The [`Refused`] behind a `reqwest` error: the resolver's or the redirect
/// policy's, some levels down its sources.
fn refusal_in(e: &reqwest::Error) -> Option<Refused> {
    let mut source = std::error::Error::source(e);
    while let Some(inner) = source {
        if let Some(reason) = inner.downcast_ref::<Refused>() {
            return Some(*reason);
        }
        source = inner.source();
    }
    None
}

/// System resolution, keeping the public addresses only.
#[derive(Debug)]
struct PublicResolver {
    allow_private: bool,
}

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let allow_private = self.allow_private;
        Box::pin(async move {
            // Port 0: the connector puts the address's own port.
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            Ok(Box::new(usable(found, allow_private)?.into_iter()) as Addrs)
        })
    }
}

/// The addresses of a name that may be connected to; refused when none is.
fn usable(found: Vec<SocketAddr>, allow_private: bool) -> Result<Vec<SocketAddr>, Refused> {
    let kept: Vec<SocketAddr> = found
        .into_iter()
        .filter(|a| allow_private || is_public(a.ip()))
        .collect();
    if kept.is_empty() { Err(Refused::NotPublic) } else { Ok(kept) }
}

/// Whether `ip` is a public unicast address.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

/// Everything but the IANA special-purpose blocks.
fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !matches!(
        (a, b, c),
        (0 | 10 | 127, _, _)            // this network, private, loopback
            | (100, 64..=127, _)        // carrier-grade NAT
            | (169, 254, _)             // link-local
            | (172, 16..=31, _)         // private
            | (192, 168, _)             // private
            | (192, 0, 0 | 2)           // protocol assignments, documentation
            | (192, 88, 99)             // former 6to4 relays
            | (198, 18 | 19, _)         // benchmarking
            | (198, 51, 100)            // documentation
            | (203, 0, 113)             // documentation
            | (224..=255, _, _)         // multicast, reserved, broadcast
    )
}

/// Global unicast (`2000::/3`) less its special-purpose blocks. An IPv4
/// carried by a mapped (`::ffff:0:0/96`) or NAT64 (`64:ff9b::/96`) address
/// is judged as itself.
fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    if matches!(s, [0, 0, 0, 0, 0, 0xffff, _, _] | [0x64, 0xff9b, 0, 0, 0, 0, _, _]) {
        let [.., a, b, c, d] = ip.octets();
        return is_public_v4(Ipv4Addr::new(a, b, c, d));
    }
    match (s[0], s[1]) {
        (0x2001, 0..=0x1ff) => false,   // protocol assignments, Teredo
        (0x2001, 0xdb8) => false,       // documentation
        (0x2002, _) => false,           // 6to4: an IPv4 in disguise
        (0x3fff, 0..=0xfff) => false,   // documentation
        (first, _) => first & 0xe000 == 0x2000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::http::test_server::serve;

    fn check(url: &str) -> Result<(), Refused> {
        check_url(&Url::parse(url).unwrap(), false)
    }

    #[test]
    fn public_addresses_are_accepted() {
        for ip in [
            "1.1.1.1", "9.255.255.255", "11.0.0.0", "100.63.255.255", "100.128.0.0", "169.253.0.1",
            "172.15.255.255", "172.32.0.0", "192.0.1.1", "192.167.1.1", "198.17.0.1", "198.20.0.1",
            "223.255.255.255", "2606:4700::1111", "2a00:1450::1", "2001:200::1", "2001:db7::1",
            "::ffff:1.1.1.1", "64:ff9b::101:101",
        ] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn every_other_kind_of_address_is_refused() {
        for ip in [
            "0.0.0.0", "10.0.0.1", "100.64.0.1", "100.127.255.255", "127.0.0.1", "127.255.0.1",
            "169.254.1.1", "172.16.0.1", "172.31.255.255", "192.0.0.1", "192.0.2.1", "192.88.99.1",
            "192.168.1.1", "198.18.0.1", "198.19.255.255", "198.51.100.1", "203.0.113.1",
            "224.0.0.1", "239.1.1.1", "240.0.0.1", "255.255.255.255",
            "::", "::1", "::10.0.0.1", "fe80::1", "fec0::1", "fc00::1", "fd12::1", "ff02::1", "2001::1",
            "2001:db8::1", "2002:a00:1::", "3fff::1", "100::1", "64:ff9b:1::1",
            "::ffff:127.0.0.1", "::ffff:192.168.1.1", "64:ff9b::a00:1", "64:ff9b::7f00:1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn an_address_is_checked_before_any_request() {
        assert_eq!(check("https://covers.openlibrary.org/b/id/1-L.jpg"), Ok(()));
        assert_eq!(check("http://1.1.1.1:8080/a.jpg"), Ok(()));
        assert_eq!(check("ftp://example.org/a.jpg"), Err(Refused::Scheme));
        assert_eq!(check("file:///a.jpg"), Err(Refused::Scheme));
        assert_eq!(check("https://user@example.org/"), Err(Refused::Credentials));
        assert_eq!(check("https://user:pw@example.org/"), Err(Refused::Credentials));
        // Every spelling of an IPv4 reads as the same address.
        for host in ["127.0.0.1", "127.1", "2130706433", "0x7f.0.0.1", "0177.0.0.1", "127.0.0.1.", "[::1]", "[::ffff:10.0.0.1]"] {
            assert_eq!(check(&format!("http://{host}/a.jpg")), Err(Refused::NotPublic), "{host}");
        }
    }

    #[test]
    fn a_name_keeps_its_public_addresses_only() {
        let at = |ip: &str| SocketAddr::new(ip.parse().unwrap(), 0);
        assert_eq!(usable(vec![at("10.0.0.1"), at("1.1.1.1")], false), Ok(vec![at("1.1.1.1")]));
        assert_eq!(usable(vec![at("10.0.0.1"), at("::1")], false), Err(Refused::NotPublic));
        assert_eq!(usable(vec![], false), Err(Refused::NotPublic));
        assert_eq!(usable(vec![at("10.0.0.1")], true), Ok(vec![at("10.0.0.1")]));
    }

    #[test]
    fn the_opt_in_is_off_unless_set_exactly() {
        for on in ["1", "true", "TRUE"] {
            assert!(parse_allow_private(Some(on)));
        }
        for off in [None, Some(""), Some("0"), Some("false"), Some("yes"), Some(" 1")] {
            assert!(!parse_allow_private(off), "{off:?}");
        }
    }

    #[test]
    fn a_logged_address_holds_neither_credentials_nor_query() {
        assert_eq!(loggable_url("https://u:pw@example.org/a/b.jpg?key=K#f"), "https://example.org/a/b.jpg");
        assert_eq!(loggable_url("no url"), "(not a web address)");
    }

    /// A name is refused by the resolver, inside the connection itself.
    #[tokio::test]
    async fn a_name_of_this_machine_is_refused_unless_opted_in() {
        let base = serve("HTTP/1.1 200 OK", b"ok", 1).await;
        let by_name = base.replace("127.0.0.1", "localhost");
        let guarded = CoverClient::new(false).unwrap();
        for url in [&base, &by_name] {
            assert!(matches!(guarded.get(url).await, Err(SendError::Refused(Refused::NotPublic))), "{url}");
            assert!(matches!(guarded.head(url).await, Err(SendError::Refused(Refused::NotPublic))), "{url}");
        }
        let opted_in = CoverClient::new(true).unwrap();
        for url in [&base, &by_name] {
            assert!(opted_in.get(url).await.unwrap().status().is_success(), "{url}");
        }
    }

    /// Redirects pass the scheme and credential checks even when opted in,
    /// which is how a local server can show that the policy runs.
    #[tokio::test]
    async fn each_redirect_is_checked_and_their_number_is_bounded() {
        let private = Url::parse("http://192.168.1.1/").unwrap();
        assert_eq!(check_redirect(1, &private, false), Err(Refused::NotPublic));
        let public = Url::parse("https://1.1.1.1/").unwrap();
        assert_eq!(check_redirect(MAX_REDIRECTS, &public, false), Ok(()));
        assert_eq!(check_redirect(MAX_REDIRECTS + 1, &public, false), Err(Refused::TooManyRedirects));
        let client = CoverClient::new(true).unwrap();
        let away = serve("HTTP/1.1 302 Found\r\nLocation: ftp://example.org/a.jpg", b"", 0).await;
        assert!(client.get(&away).await.is_err());
        let with_credentials = serve("HTTP/1.1 302 Found\r\nLocation: http://u:p@127.0.0.1:1/", b"", 0).await;
        assert!(matches!(client.get(&with_credentials).await, Err(SendError::Refused(Refused::Credentials))));
        let endless = serve("HTTP/1.1 302 Found\r\nLocation: /again", b"", 0).await;
        assert!(matches!(client.get(&endless).await, Err(SendError::Refused(Refused::TooManyRedirects))));
    }

    #[tokio::test]
    async fn a_failed_request_names_no_address() {
        let e = CoverClient::new(true).unwrap().get("http://127.0.0.1:1/a?key=SECRETKEY").await.unwrap_err();
        assert!(matches!(&e, SendError::Failed(m) if !m.contains("SECRETKEY")), "{e}");
    }
}
