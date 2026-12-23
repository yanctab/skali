//! Growing delays after repeated failed logins, per account and per
//! network address. Never a lockout: the wait is always finite.

use std::net::IpAddr;

use chrono::{DateTime, Duration, Utc};
use sqlx::{PgPool, Row};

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

const ACCOUNT: &str = "account";
const ADDRESS: &str = "address";

async fn counter(pool: &PgPool, kind: &str, key: &str) -> Result<Option<Counter>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT failures, last_failure_at FROM skali.login_throttle WHERE kind = $1 AND key = $2",
    )
    .bind(kind)
    .bind(key)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| Counter {
        failures: row.get("failures"),
        last_failure_at: row.get("last_failure_at"),
    }))
}

/// Whether a login may be tried now; if not, how long to wait.
pub async fn check(
    pool: &PgPool,
    account_key: &str,
    ip: IpAddr,
    now: DateTime<Utc>,
) -> Result<(), Duration> {
    let account = counter(pool, ACCOUNT, account_key).await.ok().flatten();
    let address = counter(pool, ADDRESS, &ip.to_string()).await.ok().flatten();
    let longest = [
        wait(account.as_ref(), now, &Policy::ACCOUNT),
        wait(address.as_ref(), now, &Policy::ADDRESS),
    ]
    .into_iter()
    .flatten()
    .max();
    longest.map_or(Ok(()), Err)
}

async fn count_failure(
    pool: &PgPool,
    kind: &str,
    key: &str,
    policy: &Policy,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO skali.login_throttle (kind, key, failures, last_failure_at)
         VALUES ($1, $2, 1, $3)
         ON CONFLICT (kind, key) DO UPDATE SET
            failures = CASE WHEN $3 - skali.login_throttle.last_failure_at >= make_interval(secs => $4)
                            THEN 1 ELSE skali.login_throttle.failures + 1 END,
            last_failure_at = $3",
    )
    .bind(kind)
    .bind(key)
    .bind(now)
    .bind(policy.reset_after.num_seconds() as f64)
    .execute(pool)
    .await?;
    Ok(())
}

/// Removes the counter of an account.
pub(super) async fn forget_account<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    account_key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM skali.login_throttle WHERE kind = $1 AND key = $2")
        .bind(ACCOUNT)
        .bind(account_key)
        .execute(executor)
        .await?;
    Ok(())
}

/// Counts a login against the account and the address; a success
/// clears the account counter.
pub async fn record(
    pool: &PgPool,
    account_key: &str,
    ip: IpAddr,
    success: bool,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    if success {
        return forget_account(pool, account_key).await;
    }
    count_failure(pool, ACCOUNT, account_key, &Policy::ACCOUNT, now).await?;
    count_failure(pool, ADDRESS, &ip.to_string(), &Policy::ADDRESS, now).await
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

    async fn migrated_pool(db: &crate::testdb::TestDb) -> PgPool {
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        crate::database::pool(Some(&db.url())).await.unwrap()
    }

    #[tokio::test]
    async fn the_address_counter_applies_across_accounts_after_ten_failures() {
        let db = crate::testdb::TestDb::new().await;
        let pool = migrated_pool(&db).await;
        let ip: IpAddr = "203.0.113.7".parse().unwrap();
        let now = at(0);
        for n in 0..10 {
            record(&pool, &format!("user{n}@club.example"), ip, false, now)
                .await
                .unwrap();
        }
        assert_eq!(check(&pool, "fresh@club.example", ip, now).await, Ok(()));
        record(&pool, "another@club.example", ip, false, now)
            .await
            .unwrap();
        assert_eq!(
            check(&pool, "fresh@club.example", ip, now).await,
            Err(Duration::seconds(1))
        );
        let elsewhere: IpAddr = "203.0.113.8".parse().unwrap();
        assert_eq!(
            check(&pool, "fresh@club.example", elsewhere, now).await,
            Ok(())
        );
    }
}
