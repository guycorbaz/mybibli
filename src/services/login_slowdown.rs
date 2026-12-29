//! #830 — repeated login failures are answered more and more slowly.
//!
//! No account is ever locked and no attempt is refused: the password is
//! checked first, and only the answer to a **failure** is held back. The
//! right password is never held back; it only takes its turn in the queue of
//! checks ([`check_password`]).
//!
//! Failures are counted per client address and per account name; the higher
//! count decides. Behind a proxy that is not in `MYBIBLI_TRUSTED_PROXIES`
//! every client has the proxy's address: failures are slower for all of them,
//! and all share one queue. A success forgets its address and its account. The counts live
//! in memory: a restart forgets them.
//!
//! The wait slows people and simple tools. A client that hangs up instead of
//! waiting, or sends attempts side by side, is bounded by [`check_password`]:
//! two checks at a time, one for all the addresses past the free failures.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::error::AppError;

/// Failures answered without any wait: a mistyped password.
pub const FREE_FAILURES: u32 = 3;
/// The waits after them; the last one stays.
pub const WAITS_SECS: [u64; 4] = [1, 2, 4, 8];
/// A count is forgotten after this long without a failure.
pub const FORGET_AFTER: Duration = Duration::from_secs(15 * 60);
/// Counts kept at most; the oldest ones leave first.
const MAX_COUNTS: usize = 2048;
/// Passwords checked at the same time (each takes about 20 MiB and a core).
/// Addresses with too many failures take at most one of these places, so that
/// a flood from one of them leaves the other place to everyone else.
const CHECKS_AT_ONCE: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Counted {
    Address(IpAddr),
    Account(String),
}

#[derive(Default)]
pub struct Failures(HashMap<Counted, (u32, Instant)>);

/// One household or one attacker holds a whole IPv6 /64.
fn network_of(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6((u128::from(v6) & !u128::from(u64::MAX)).into()),
        v4 => v4,
    }
}

fn counted(client: Option<IpAddr>, account: &str) -> impl Iterator<Item = Counted> {
    // A known account comes as stored, whatever the spelling typed; a name is
    // at most 255 characters.
    let account: String = account.trim().to_lowercase().chars().take(255).collect();
    client
        .map(|ip| Counted::Address(network_of(ip)))
        .into_iter()
        .chain(std::iter::once(Counted::Account(account)))
}

fn wait_after(failures: u32) -> Duration {
    let Some(rank) = failures.checked_sub(FREE_FAILURES + 1) else {
        return Duration::ZERO;
    };
    Duration::from_secs(WAITS_SECS[(rank as usize).min(WAITS_SECS.len() - 1)])
}

impl Failures {
    /// Count a failure; how long to hold its answer back.
    fn failed(&mut self, client: Option<IpAddr>, account: &str, now: Instant) -> Duration {
        let mut highest = 0;
        for key in counted(client, account) {
            let entry = self.0.entry(key).or_insert((0, now));
            if now.saturating_duration_since(entry.1) >= FORGET_AFTER {
                entry.0 = 0;
            }
            *entry = (entry.0.saturating_add(1), now);
            highest = highest.max(entry.0);
        }
        if self.0.len() > MAX_COUNTS {
            self.0.retain(|_, (_, at)| now.saturating_duration_since(*at) < FORGET_AFTER);
        }
        while self.0.len() > MAX_COUNTS {
            let Some(oldest) = self.0.iter().min_by_key(|(_, (_, at))| *at).map(|(k, _)| k.clone()) else {
                break;
            };
            self.0.remove(&oldest);
        }
        wait_after(highest)
    }

    /// Whether `client` has used its free failures.
    fn suspect(&self, client: Option<IpAddr>, now: Instant) -> bool {
        client.and_then(|ip| self.0.get(&Counted::Address(network_of(ip)))).is_some_and(|(count, at)| {
            *count >= FREE_FAILURES && now.saturating_duration_since(*at) < FORGET_AFTER
        })
    }

    fn succeeded(&mut self, client: Option<IpAddr>, account: &str) {
        for key in counted(client, account) {
            self.0.remove(&key);
        }
    }
}

static FAILURES: LazyLock<Mutex<Failures>> = LazyLock::new(Default::default);
static CHECKS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(CHECKS_AT_ONCE)));
static SUSPECTS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(1)));
/// Checked when no account has the name typed, so that the answer takes as
/// long as for a known one.
static NO_ACCOUNT_HASH: LazyLock<String> = LazyLock::new(|| {
    crate::services::password::hash_password(&crate::utils::generate_session_token()).unwrap_or_default()
});

fn failures() -> MutexGuard<'static, Failures> {
    FAILURES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Count a failed login; the caller holds its answer back that long.
pub fn failed(client: Option<IpAddr>, account: &str) -> Duration {
    failures().failed(client, account, Instant::now())
}

/// A login that worked: its address and its account start again from zero.
pub fn succeeded(client: Option<IpAddr>, account: &str) {
    failures().succeeded(client, account);
}

type Place = (Option<OwnedSemaphorePermit>, OwnedSemaphorePermit);

async fn place(client: Option<IpAddr>) -> Result<Place, AppError> {
    let closed = |e| AppError::Internal(format!("password checks closed: {e}"));
    let suspect = || failures().suspect(client, Instant::now());
    loop {
        let turn = match suspect() {
            true => Some(SUSPECTS.clone().acquire_owned().await.map_err(closed)?),
            false => None,
        };
        let permit = CHECKS.clone().acquire_owned().await.map_err(closed)?;
        // Attempts queued before their address failed too often change queue.
        if turn.is_some() || !suspect() {
            return Ok((turn, permit));
        }
    }
}

/// Check a password away from the async workers; `hash` is `None` when no
/// account has the name typed.
pub async fn check_password(
    client: Option<IpAddr>,
    password: String,
    hash: Option<String>,
) -> Result<bool, AppError> {
    let place = place(client).await?;
    tokio::task::spawn_blocking(move || {
        let _place = place;
        let known = hash.is_some();
        crate::services::password::verify_password(&password, hash.as_ref().unwrap_or(&NO_ACCOUNT_HASH)) && known
    })
    .await
    .map_err(|e| AppError::Internal(format!("password check ended abnormally: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> Option<IpAddr> {
        Some(s.parse().unwrap())
    }

    fn secs(d: Duration) -> u64 {
        d.as_secs()
    }

    #[test]
    fn waits_grow_after_three_failures_and_stop_at_eight_seconds() {
        let mut f = Failures::default();
        let now = Instant::now();
        let waits: Vec<u64> = (0..9).map(|_| secs(f.failed(ip("10.0.0.1"), "anna", now))).collect();
        assert_eq!(waits, [0, 0, 0, 1, 2, 4, 8, 8, 8]);
    }

    #[test]
    fn an_address_or_an_account_is_enough() {
        let now = Instant::now();
        let mut f = Failures::default();
        for i in 0..3 {
            f.failed(ip("10.0.0.1"), &format!("name{i}"), now);
        }
        assert_eq!(secs(f.failed(ip("10.0.0.1"), "other", now)), 1, "one address, many names");
        let mut f = Failures::default();
        for i in 1..4 {
            f.failed(ip(&format!("10.0.0.{i}")), "Anna", now);
        }
        assert_eq!(secs(f.failed(ip("10.0.0.9"), " anna ", now)), 1, "one name, many addresses");
        assert_eq!(secs(f.failed(None, "bob", now)), 0);
    }

    #[test]
    fn a_success_or_fifteen_quiet_minutes_forget() {
        let now = Instant::now();
        let mut f = Failures::default();
        for _ in 0..6 {
            f.failed(ip("10.0.0.1"), "anna", now);
        }
        // The boundary itself is forgotten; one second before, not.
        let mut g = Failures(f.0.clone());
        assert_eq!(secs(g.failed(ip("10.0.0.1"), "anna", now + FORGET_AFTER - Duration::from_secs(1))), 8);
        assert_eq!(secs(f.failed(ip("10.0.0.1"), "anna", now + FORGET_AFTER)), 0);
        for _ in 0..6 {
            f.failed(ip("10.0.0.1"), "anna", now);
        }
        f.succeeded(ip("10.0.0.1"), "Anna");
        assert!(f.0.is_empty());
    }

    #[test]
    fn an_ipv6_network_counts_as_one_and_a_mapped_address_as_ipv4() {
        assert_eq!(network_of("2001:db8::1".parse().unwrap()), network_of("2001:db8::ffff:1".parse().unwrap()));
        assert_ne!(network_of("2001:db8::1".parse().unwrap()), network_of("2001:db8:0:1::1".parse().unwrap()));
        assert_eq!(network_of("::ffff:10.0.0.1".parse().unwrap()), ip("10.0.0.1").unwrap());
    }

    #[test]
    fn the_counts_are_bounded_and_the_recent_ones_stay() {
        let mut f = Failures::default();
        let start = Instant::now();
        for i in 0..(MAX_COUNTS as u64 + 50) {
            f.failed(ip("10.0.0.1"), &format!("name{i}"), start + Duration::from_millis(i));
        }
        assert_eq!(f.0.len(), MAX_COUNTS);
        assert!(f.0.contains_key(&Counted::Address(ip("10.0.0.1").unwrap())));
        assert!(!f.0.contains_key(&Counted::Account("name0".into())));
    }

    #[tokio::test]
    async fn passwords_are_checked() {
        let hash = crate::services::password::hash_password("right").unwrap();
        assert!(check_password(None, "right".into(), Some(hash.clone())).await.unwrap());
        assert!(!check_password(None, "wrong".into(), Some(hash)).await.unwrap());
        assert!(!check_password(None, "right".into(), None).await.unwrap());
        assert!(!NO_ACCOUNT_HASH.is_empty());
    }

    #[test]
    fn an_address_is_suspect_from_the_third_failure_until_forgotten() {
        let now = Instant::now();
        let mut f = Failures::default();
        for i in 0..3 {
            assert!(!f.suspect(ip("10.0.0.1"), now), "after {i} failures");
            f.failed(ip("10.0.0.1"), "anna", now);
        }
        assert!(f.suspect(ip("10.0.0.1"), now));
        assert!(!f.suspect(ip("10.0.0.2"), now), "another address trying the same account");
        assert!(!f.suspect(None, now));
        assert!(!f.suspect(ip("10.0.0.1"), now + FORGET_AFTER));
    }

    /// Held by the tests that take the places themselves.
    static PLACES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[tokio::test]
    async fn a_flooding_address_leaves_a_place_to_the_others() {
        let _alone = PLACES.lock().await;
        let flood = ip("192.0.2.77");
        for _ in 0..3 {
            failed(flood, "flooded");
        }
        let first = place(flood).await.unwrap();
        let second = tokio::time::timeout(Duration::from_millis(100), place(flood)).await;
        assert!(second.is_err(), "one place for all such addresses");
        let other = tokio::time::timeout(Duration::from_secs(20), place(ip("192.0.2.78"))).await;
        assert!(other.is_ok(), "the other place is free for the rest");
        drop(first);
        succeeded(flood, "flooded");
    }

    /// Attempts queued while their address was still trusted do not keep the
    /// place once it has failed three times.
    #[tokio::test]
    async fn an_address_that_fails_while_queued_changes_queue() {
        let _alone = PLACES.lock().await;
        let burst = ip("192.0.2.79");
        let checks = CHECKS.clone().acquire_many_owned(CHECKS_AT_ONCE as u32).await.unwrap();
        let queued = tokio::spawn(place(burst));
        // Let it read its count and join the queue (one thread: it runs here).
        for _ in 0..5 {
            tokio::task::yield_now().await;
        }
        for _ in 0..3 {
            failed(burst, "burst");
        }
        let turn = SUSPECTS.clone().acquire_owned().await.unwrap();
        drop(checks);
        // Behind it in the first-in, first-out queue: both places come back
        // only if it gave its own up.
        let both = CHECKS.clone().acquire_many_owned(CHECKS_AT_ONCE as u32);
        let both = tokio::time::timeout(Duration::from_secs(20), both).await;
        assert!(both.is_ok(), "it now waits for the shared place");
        drop(both);
        drop(turn);
        assert!(queued.await.unwrap().unwrap().0.is_some());
        succeeded(burst, "burst");
    }
}
