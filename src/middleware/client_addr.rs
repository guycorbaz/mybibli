//! #696 — the address of the client behind a request, for log lines.
//!
//! The peer address comes from `ConnectInfo<SocketAddr>` (`main.rs` serves
//! the router with `into_make_service_with_connect_info`). Forwarding
//! headers are honoured **only** when the peer is one of the proxies listed
//! in `MYBIBLI_TRUSTED_PROXIES` (comma-separated IPs or CIDRs, read once):
//! `X-Forwarded-For` is walked right to left and the first address that is
//! not a trusted proxy is the client; without it, `X-Real-IP`. Anything a
//! client could forge is ignored when the variable is unset. The result is
//! for logs, and for how long a failed login is held back (#830) — never for
//! an access decision.

use std::net::{IpAddr, SocketAddr};
use std::sync::OnceLock;

use axum::extract::ConnectInfo;
use axum::http::{Extensions, HeaderMap};
use ipnet::IpNet;

/// The proxies whose forwarding headers are believed.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct TrustedProxies(Vec<IpNet>);

impl TrustedProxies {
    /// Parse `MYBIBLI_TRUSTED_PROXIES`. Positive shapes only: an IP address
    /// (a host network) or a CIDR. Every other entry is returned in the
    /// second slot, to be logged and ignored — ignoring an entry can only
    /// trust fewer proxies, never more.
    pub fn parse(raw: &str) -> (Self, Vec<String>) {
        let mut nets = Vec::new();
        let mut invalid = Vec::new();
        for entry in raw.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            if let Ok(net) = entry.parse::<IpNet>() {
                nets.push(canonical_net(net.trunc()));
            } else if let Ok(ip) = entry.parse::<IpAddr>() {
                nets.push(IpNet::from(ip.to_canonical()));
            } else {
                invalid.push(entry.to_string());
            }
        }
        (TrustedProxies(nets), invalid)
    }

    /// Whether `ip` — as read (a peer or a hop, before canonicalization)
    /// — is a trusted proxy. An IPv4-mapped address (`::ffff:a.b.c.d`)
    /// matches the IPv4 networks as its IPv4 form **and** every IPv6
    /// network as itself (#704, D11): `::/0` or `::ffff:0:0/96` written for
    /// a dual-stack listener cover the proxies it reports as mapped. A
    /// plain IPv4 address matches IPv4 networks only.
    fn contains(&self, ip: IpAddr) -> bool {
        let canonical = ip.to_canonical();
        self.0
            .iter()
            .any(|n| n.contains(&canonical) || n.contains(&ip))
    }

    /// The networks as understood, for the startup log line (#704, D11):
    /// an IPv4-mapped entry shows as the IPv4 network it was turned into.
    /// Addresses only — the variable holds no secret.
    pub fn describe(&self) -> String {
        if self.0.is_empty() {
            return "none".to_string();
        }
        self.0
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// An IPv4-mapped IPv6 network (`::ffff:172.18.0.0/112`) as the IPv4 network
/// it names: peers are compared in canonical (IPv4) form.
fn canonical_net(net: IpNet) -> IpNet {
    match net {
        IpNet::V6(v6) if v6.prefix_len() >= 96 => match v6.addr().to_ipv4_mapped() {
            Some(v4) => ipnet::Ipv4Net::new(v4, v6.prefix_len() - 96)
                .map(IpNet::V4)
                .unwrap_or(net),
            None => net,
        },
        other => other,
    }
}

/// `MYBIBLI_TRUSTED_PROXIES`, read and logged once.
pub fn trusted_proxies() -> &'static TrustedProxies {
    static CACHE: OnceLock<TrustedProxies> = OnceLock::new();
    CACHE.get_or_init(|| {
        let raw = std::env::var("MYBIBLI_TRUSTED_PROXIES").unwrap_or_default();
        let (proxies, invalid) = TrustedProxies::parse(&raw);
        if !invalid.is_empty() {
            tracing::warn!(
                ?invalid,
                "MYBIBLI_TRUSTED_PROXIES: entries that are neither an IP address nor a CIDR are ignored"
            );
        }
        tracing::info!(
            trusted_proxies = proxies.0.len(),
            networks = %proxies.describe(),
            "client address resolution configured (an IPv4-mapped peer also matches the IPv6 networks)"
        );
        proxies
    })
}

/// The client address, or `None` when the peer is unknown (a request built
/// in a test, without `ConnectInfo`).
pub fn resolve(peer: Option<IpAddr>, headers: &HeaderMap, trusted: &TrustedProxies) -> Option<IpAddr> {
    // #704: trust is decided on the address as read (an IPv4-mapped peer
    // also matches the IPv6 networks), the answer is the canonical form.
    let peer = peer?;
    if !trusted.contains(peer) {
        return Some(peer.to_canonical());
    }
    let forwarded: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(str::trim)
        // An empty element (trailing or doubled comma) names no hop.
        .filter(|e| !e.is_empty())
        .collect();
    let real_ip = || {
        headers
            .get("x-real-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| parse_hop(v.trim()))
    };
    if forwarded.is_empty() {
        return Some(real_ip().unwrap_or(peer).to_canonical());
    }
    let mut hop = peer;
    for entry in forwarded.iter().rev() {
        let Some(ip) = parse_hop(entry) else {
            // Malformed: stop at the last address we could read — unless
            // that is still a trusted proxy, where `X-Real-IP` says more.
            let last = if trusted.contains(hop) { real_ip().unwrap_or(hop) } else { hop };
            return Some(last.to_canonical());
        };
        hop = ip;
        if !trusted.contains(hop) {
            return Some(hop.to_canonical());
        }
    }
    Some(hop.to_canonical())
}

/// One forwarding hop, positive shapes only: an IP address, `a.b.c.d:port`,
/// `[v6]` or `[v6]:port` (what proxies write). Anything else — `unknown`,
/// a host name, an RFC 7239 obfuscated identifier — is `None`. The address
/// is returned as written (an IPv4-mapped one stays mapped, #704); callers
/// canonicalize what they report.
fn parse_hop(entry: &str) -> Option<IpAddr> {
    let ip = entry
        .parse::<IpAddr>()
        .ok()
        .or_else(|| entry.parse::<SocketAddr>().ok().map(|s| s.ip()))
        .or_else(|| {
            entry
                .strip_prefix('[')
                .and_then(|e| e.strip_suffix(']'))
                .and_then(|e| e.parse::<std::net::Ipv6Addr>().ok())
                .map(IpAddr::V6)
        })?;
    Some(ip)
}

/// The client address of a request, `None` without a peer.
pub fn client_ip(extensions: &Extensions, headers: &HeaderMap) -> Option<IpAddr> {
    let peer = extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip());
    resolve(peer, headers, trusted_proxies())
}

/// The client address of a request, as a log field (`unknown` without a peer).
pub fn client_addr(extensions: &Extensions, headers: &HeaderMap) -> String {
    client_ip(extensions, headers)
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.append(*k, HeaderValue::from_str(v).unwrap());
        }
        h
    }

    fn proxies(raw: &str) -> TrustedProxies {
        TrustedProxies::parse(raw).0
    }

    #[test]
    fn parse_accepts_ips_and_cidrs_and_reports_the_rest() {
        let (p, invalid) = TrustedProxies::parse(" 172.18.0.0/16, 10.0.0.1 ,, ::1, traefik, 10.0.0.300, 1.2.3.4/33");
        assert_eq!(p.0.len(), 3);
        assert!(p.contains(ip("172.18.4.2")));
        assert!(p.contains(ip("10.0.0.1")));
        assert!(!p.contains(ip("10.0.0.2")));
        assert!(p.contains(ip("::1")));
        assert_eq!(invalid, vec!["traefik", "10.0.0.300", "1.2.3.4/33"]);
        assert_eq!(TrustedProxies::parse("").0, TrustedProxies::default());
    }

    #[test]
    fn an_untrusted_peer_ignores_forwarding_headers() {
        let h = headers(&[("x-forwarded-for", "1.1.1.1"), ("x-real-ip", "2.2.2.2")]);
        assert_eq!(resolve(Some(ip("9.9.9.9")), &h, &proxies("")), Some(ip("9.9.9.9")));
        assert_eq!(resolve(Some(ip("9.9.9.9")), &h, &proxies("10.0.0.0/8")), Some(ip("9.9.9.9")));
    }

    #[test]
    fn a_trusted_peer_yields_the_first_untrusted_hop_from_the_right() {
        let t = proxies("172.18.0.0/16, 10.0.0.5");
        // client, forged entry before it, then a trusted inner proxy
        let h = headers(&[("x-forwarded-for", "6.6.6.6, 192.168.1.20"), ("x-forwarded-for", "10.0.0.5")]);
        assert_eq!(resolve(Some(ip("172.18.0.3")), &h, &t), Some(ip("192.168.1.20")));
    }

    #[test]
    fn a_chain_of_trusted_hops_only_yields_the_leftmost() {
        let t = proxies("10.0.0.0/8");
        let h = headers(&[("x-forwarded-for", "10.0.0.7, 10.0.0.8")]);
        assert_eq!(resolve(Some(ip("10.0.0.9")), &h, &t), Some(ip("10.0.0.7")));
    }

    #[test]
    fn x_real_ip_is_used_without_x_forwarded_for() {
        let t = proxies("10.0.0.1");
        let h = headers(&[("x-real-ip", " 192.168.1.30 ")]);
        assert_eq!(resolve(Some(ip("10.0.0.1")), &h, &t), Some(ip("192.168.1.30")));
        let bad = headers(&[("x-real-ip", "nope")]);
        assert_eq!(resolve(Some(ip("10.0.0.1")), &bad, &t), Some(ip("10.0.0.1")));
        assert_eq!(resolve(Some(ip("10.0.0.1")), &HeaderMap::new(), &t), Some(ip("10.0.0.1")));
    }

    #[test]
    fn a_malformed_entry_stops_at_the_last_readable_hop() {
        let t = proxies("10.0.0.0/8");
        let h = headers(&[("x-forwarded-for", "1.1.1.1, garbage, 10.0.0.4")]);
        assert_eq!(resolve(Some(ip("10.0.0.1")), &h, &t), Some(ip("10.0.0.4")));
    }

    #[test]
    fn hops_with_ports_brackets_or_empty_elements_are_read() {
        let t = proxies("10.0.0.1");
        for (xff, client) in [
            ("203.0.113.9, ", "203.0.113.9"),
            ("203.0.113.9:51234", "203.0.113.9"),
            ("[2001:db8::7]:443", "2001:db8::7"),
            ("[2001:db8::7]", "2001:db8::7"),
            ("203.0.113.9,,10.0.0.1", "203.0.113.9"),
        ] {
            let h = headers(&[("x-forwarded-for", xff)]);
            assert_eq!(resolve(Some(ip("10.0.0.1")), &h, &t), Some(ip(client)), "{xff}");
        }
        for bad in ["unknown", "_hidden", "proxy.lan", "1.2.3", "[1.2.3.4]"] {
            assert_eq!(parse_hop(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_unreadable_rightmost_hop_falls_back_to_x_real_ip() {
        let t = proxies("172.18.0.0/16");
        let h = headers(&[("x-forwarded-for", "203.0.113.9, unknown"), ("x-real-ip", "203.0.113.9")]);
        assert_eq!(resolve(Some(ip("172.18.0.3")), &h, &t), Some(ip("203.0.113.9")));
        let no_real = headers(&[("x-forwarded-for", "203.0.113.9, unknown")]);
        assert_eq!(resolve(Some(ip("172.18.0.3")), &no_real, &t), Some(ip("172.18.0.3")));
    }

    #[test]
    fn a_v4_mapped_trusted_network_matches_ipv4_peers() {
        let t = proxies("::ffff:172.18.0.0/112");
        let h = headers(&[("x-forwarded-for", "192.168.1.5")]);
        assert_eq!(resolve(Some(ip("172.18.0.3")), &h, &t), Some(ip("192.168.1.5")));
        assert_eq!(resolve(Some(ip("::ffff:172.18.0.3")), &h, &t), Some(ip("192.168.1.5")));
    }

    #[test]
    fn ipv4_mapped_addresses_read_as_ipv4() {
        let t = proxies("10.0.0.1");
        assert_eq!(resolve(Some(ip("::ffff:10.0.0.1")), &headers(&[("x-forwarded-for", "::ffff:192.168.1.2")]), &t), Some(ip("192.168.1.2")));
        assert_eq!(resolve(Some(ip("::ffff:9.9.9.9")), &HeaderMap::new(), &t), Some(ip("9.9.9.9")));
    }

    /// #704 (D11) — a broad IPv6 network covers the IPv4-mapped peers a
    /// dual-stack listener reports, and the client is still logged in its
    /// IPv4 form.
    #[test]
    fn a_broad_ipv6_network_matches_ipv4_mapped_peers() {
        let h = headers(&[("x-forwarded-for", "192.168.1.5")]);
        for raw in ["::/0", "::ffff:0:0/80", "::ffff:0:0/96"] {
            let t = proxies(raw);
            assert_eq!(
                resolve(Some(ip("::ffff:172.18.0.3")), &h, &t),
                Some(ip("192.168.1.5")),
                "{raw}"
            );
        }
        // The IPv4 networks still match the mapped peer as IPv4.
        let t = proxies("172.18.0.0/16");
        assert_eq!(resolve(Some(ip("::ffff:172.18.0.3")), &h, &t), Some(ip("192.168.1.5")));
        // A plain IPv4 peer is not an IPv6 address: `::/0` leaves it untrusted.
        assert_eq!(resolve(Some(ip("172.18.0.3")), &h, &proxies("::/0")), Some(ip("172.18.0.3")));
        // An untrusted mapped peer is logged in its IPv4 form.
        assert_eq!(resolve(Some(ip("::ffff:9.9.9.9")), &h, &proxies("2001:db8::/32")), Some(ip("9.9.9.9")));
    }

    /// #704 — a mapped hop written in `X-Forwarded-For` behind a broad IPv6
    /// network is a trusted hop too; the client found is IPv4.
    #[test]
    fn mapped_hops_behind_a_broad_ipv6_network_are_walked() {
        let t = proxies("::/0");
        let h = headers(&[("x-forwarded-for", "203.0.113.9, ::ffff:10.0.0.4")]);
        assert_eq!(resolve(Some(ip("::ffff:172.18.0.3")), &h, &t), Some(ip("203.0.113.9")));
    }

    #[test]
    fn describe_lists_the_networks_as_understood() {
        assert_eq!(proxies("").describe(), "none");
        assert_eq!(
            proxies("172.18.0.0/16, ::ffff:10.0.0.0/104, ::/0, 10.0.0.1").describe(),
            "172.18.0.0/16, 10.0.0.0/8, ::/0, 10.0.0.1/32"
        );
    }

    #[test]
    fn no_peer_reads_unknown() {
        assert_eq!(resolve(None, &HeaderMap::new(), &proxies("")), None);
        assert_eq!(client_addr(&Extensions::new(), &HeaderMap::new()), "unknown");
    }
}
