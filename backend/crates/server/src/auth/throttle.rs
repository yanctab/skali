//! Growing delays after repeated failed logins, per account and per
//! network address. Never a lockout: the wait is always finite.

use chrono::{DateTime, Duration, Utc};

/// How many failures one key has had, and when the last one was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counter {
    pub failures: i32,
    pub last_failure_at: DateTime<Utc>,
}

/// How a kind of key is delayed.
#[derive(Debug, Clone, Copy)]
pub struct Policy {
    /// Failures that carry no delay.
    pub free: i32,
    /// The longest a wait can grow to.
    pub cap: Duration,
    /// A counter this long without a failure starts over.
    pub reset_after: Duration,
}

impl Policy {
    pub const ACCOUNT: Policy = Policy {
        free: 3,
        cap: Duration::minutes(5),
        reset_after: Duration::hours(24),
    };
    pub const ADDRESS: Policy = Policy {
        free: 10,
        cap: Duration::minutes(5),
        reset_after: Duration::hours(24),
    };
}

/// How long the key must still wait before another attempt, if at all.
pub fn wait(counter: Option<&Counter>, now: DateTime<Utc>, policy: &Policy) -> Option<Duration> {
    let counter = counter?;
    if now - counter.last_failure_at >= policy.reset_after {
        return None;
    }
    let over = counter.failures - policy.free;
    if over <= 0 {
        return None;
    }
    let seconds = 1i64 << (over - 1).min(20);
    let delay = Duration::seconds(seconds).min(policy.cap);
    let remaining = delay - (now - counter.last_failure_at);
    (remaining > Duration::zero()).then_some(remaining)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_700_000_000 + secs, 0).unwrap()
    }

    fn after_failures(failures: i32) -> Counter {
        Counter {
            failures,
            last_failure_at: at(0),
        }
    }

    fn wait_secs(failures: i32) -> Option<i64> {
        wait(Some(&after_failures(failures)), at(0), &Policy::ACCOUNT).map(|d| d.num_seconds())
    }

    #[test]
    fn the_account_wait_is_none_for_three_failures_then_doubles_up_to_five_minutes() {
        assert_eq!(wait(None, at(0), &Policy::ACCOUNT), None);
        assert_eq!(wait_secs(3), None);
        assert_eq!(wait_secs(4), Some(1));
        assert_eq!(wait_secs(5), Some(2));
        assert_eq!(wait_secs(6), Some(4));
        assert_eq!(wait_secs(12), Some(256));
        assert_eq!(wait_secs(13), Some(300));
        assert_eq!(wait_secs(500), Some(300));
    }

    #[test]
    fn the_wait_runs_out_with_time_and_a_counter_resets_after_a_day() {
        let counter = after_failures(6);
        assert_eq!(
            wait(Some(&counter), at(3), &Policy::ACCOUNT).map(|d| d.num_seconds()),
            Some(1)
        );
        assert_eq!(wait(Some(&counter), at(4), &Policy::ACCOUNT), None);
        let heavy = after_failures(50);
        assert_eq!(wait(Some(&heavy), at(24 * 3600), &Policy::ACCOUNT), None);
    }
}
