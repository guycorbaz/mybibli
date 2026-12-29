//! #830 — repeated login failures are answered more and more slowly.
//!
//! No account is ever locked and no attempt is refused: the password is
//! checked first, and only the answer to a **failure** is held back. The
//! right password signs in at once, whatever anyone else is trying.
//!
//! Failures are counted per client address and per account name; the higher
//! count decides. Behind a proxy that is not in `MYBIBLI_TRUSTED_PROXIES`
//! every client has the proxy's address, which only makes failures slower for
//! all of them. A success forgets its address and its account. The counts live
//! in memory: a restart forgets them.
//!
//! Attempts sent side by side are each held, but not one after the other;
//! what bounds them is [`check_password`]: two checks at a time.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tokio::sync::Semaphore;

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
    // The column compares names without case; a name is at most 255 characters.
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

    fn succeeded(&mut self, client: Option<IpAddr>, account: &str) {
        for key in counted(client, account) {
            self.0.remove(&key);
        }
    }
}

static FAILURES: LazyLock<Mutex<Failures>> = LazyLock::new(Default::default);
static CHECKS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(CHECKS_AT_ONCE)));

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

/// Check a password away from the async workers, two at a time.
pub async fn check_password(password: String, hash: String) -> Result<bool, AppError> {
    let permit = CHECKS
        .clone()
        .acquire_owned()
        .await
        .map_err(|e| AppError::Internal(format!("password checks closed: {e}")))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        crate::services::password::verify_password(&password, &hash)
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
        assert!(check_password("right".into(), hash.clone()).await.unwrap());
        assert!(!check_password("wrong".into(), hash).await.unwrap());
    }
}
