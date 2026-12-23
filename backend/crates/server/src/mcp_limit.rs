//! How many requests one network address may make to `/mcp`: a count per
//! window, kept in memory.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The requests one address may make in a window.
const REQUESTS: u32 = 60;
pub(crate) const WINDOW: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(crate) struct Limiter {
    windows: Mutex<Windows>,
}

#[derive(Default)]
struct Windows {
    /// When the windows that are over were last thrown away.
    swept: Option<Instant>,
    /// Per address: when its window began, and its requests since then.
    per_address: HashMap<Option<IpAddr>, (Instant, u32)>,
}

impl Limiter {
    /// Counts a request from `address` and says whether it may be answered.
    pub(crate) fn admit(&self, address: Option<IpAddr>, now: Instant) -> bool {
        // A count is right also after a panic elsewhere
        let mut windows = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let over = |since: Instant| now.duration_since(since) >= WINDOW;
        if windows.swept.is_none_or(over) {
            windows.per_address.retain(|_, (began, _)| !over(*began));
            windows.swept = Some(now);
        }
        let (began, requests) = windows.per_address.entry(address).or_insert((now, 0));
        if over(*began) {
            (*began, *requests) = (now, 0);
        }
        *requests = requests.saturating_add(1);
        *requests <= REQUESTS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_refused_until_its_window_has_passed() {
        let limiter = Limiter::default();
        let address = Some("203.0.113.7".parse().unwrap());
        let start = Instant::now();
        for _ in 0..REQUESTS {
            assert!(limiter.admit(address, start));
        }
        let just_before = start + WINDOW - Duration::from_secs(1);
        assert_eq!(
            (
                limiter.admit(address, just_before),
                limiter.admit(address, start + WINDOW),
            ),
            (false, true)
        );
    }
}
