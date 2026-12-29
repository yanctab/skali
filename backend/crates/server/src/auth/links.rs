//! One-time links: a secret that is shown once and stored only as a hash.

use chrono::{DateTime, Duration, Utc};
use rand::rngs::SysRng;
use rand::TryRng;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};

use super::store::UserId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Setup,
    Invitation,
    Password,
}

impl Purpose {
    pub fn name(self) -> &'static str {
        match self {
            Purpose::Setup => "setup",
            Purpose::Invitation => "invitation",
            Purpose::Password => "password",
        }
    }

    pub fn lifetime(self) -> Duration {
        match self {
            Purpose::Setup => Duration::hours(24),
            Purpose::Invitation => Duration::days(7),
            Purpose::Password => Duration::minutes(30),
        }
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A random secret of 32 bytes from the operating system, in hex.
pub fn new_secret() -> String {
    let mut bytes = [0u8; 32];
    SysRng
        .try_fill_bytes(&mut bytes)
        .expect("the operating system gives random bytes");
    hex(&bytes)
}

pub fn hash_secret(secret: &str) -> String {
    hex(&Sha256::digest(secret.as_bytes()))
}

/// Issues a link for `user` and returns its secret. Earlier unused links
/// of the same purpose for the user stop working.
pub async fn issue(
    pool: &PgPool,
    purpose: Purpose,
    user: UserId,
    created_by: Option<UserId>,
    now: DateTime<Utc>,
) -> Result<String, sqlx::Error> {
    sqlx::query(
        "UPDATE skali.one_time_links SET cancelled_at = $3
         WHERE user_id = $1 AND purpose = $2 AND used_at IS NULL AND cancelled_at IS NULL",
    )
    .bind(user)
    .bind(purpose.name())
    .bind(now)
    .execute(pool)
    .await?;
    let secret = new_secret();
    sqlx::query(
        "INSERT INTO skali.one_time_links (secret_hash, purpose, user_id, expires_at, created_at, created_by)
         SELECT $1, $2, id, $4, $5, $6 FROM skali.users
         WHERE id = $3 AND status NOT IN ('registered', 'deleted') FOR SHARE",
    )
    .bind(hash_secret(&secret))
    .bind(purpose.name())
    .bind(user)
    .bind(now + purpose.lifetime())
    .bind(now)
    .bind(created_by)
    .execute(pool)
    .await?;
    Ok(secret)
}

#[derive(Debug, PartialEq, Eq)]
pub enum RedeemError {
    Expired,
    AlreadyUsed,
    Unknown,
    Database,
}

/// What the link with this secret is for, whether or not it still works.
pub async fn purpose_of(pool: &PgPool, secret: &str) -> Option<Purpose> {
    let name: String =
        sqlx::query_scalar("SELECT purpose FROM skali.one_time_links WHERE secret_hash = $1")
            .bind(hash_secret(secret))
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()?;
    [Purpose::Setup, Purpose::Invitation, Purpose::Password]
        .into_iter()
        .find(|purpose| purpose.name() == name)
}

/// The email of whoever the link belongs to, while the link is unused,
/// not cancelled and not expired. Nothing is changed.
pub async fn pending_owner_email(pool: &PgPool, secret: &str, purpose: Purpose) -> Option<String> {
    sqlx::query_scalar(
        "SELECT u.email FROM skali.one_time_links l JOIN skali.users u ON u.id = l.user_id
         WHERE l.secret_hash = $1 AND l.purpose = $2
           AND l.used_at IS NULL AND l.cancelled_at IS NULL AND l.expires_at > now()",
    )
    .bind(hash_secret(secret))
    .bind(purpose.name())
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
}

/// Uses up the link with this secret and returns whose it is.
pub async fn redeem(
    pool: &PgPool,
    secret: &str,
    purpose: Purpose,
    now: DateTime<Utc>,
) -> Result<UserId, RedeemError> {
    let row = sqlx::query(
        "SELECT user_id, expires_at, used_at, cancelled_at FROM skali.one_time_links
         WHERE secret_hash = $1 AND purpose = $2",
    )
    .bind(hash_secret(secret))
    .bind(purpose.name())
    .fetch_optional(pool)
    .await
    .map_err(|_| RedeemError::Database)?
    .ok_or(RedeemError::Unknown)?;
    if row.get::<Option<DateTime<Utc>>, _>("used_at").is_some()
        || row
            .get::<Option<DateTime<Utc>>, _>("cancelled_at")
            .is_some()
    {
        return Err(RedeemError::AlreadyUsed);
    }
    if row.get::<DateTime<Utc>, _>("expires_at") <= now {
        return Err(RedeemError::Expired);
    }
    let used = sqlx::query(
        "UPDATE skali.one_time_links SET used_at = $2
         WHERE secret_hash = $1 AND used_at IS NULL AND cancelled_at IS NULL",
    )
    .bind(hash_secret(secret))
    .bind(now)
    .execute(pool)
    .await
    .map_err(|_| RedeemError::Database)?;
    if used.rows_affected() == 0 {
        return Err(RedeemError::AlreadyUsed);
    }
    Ok(row.get("user_id"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdb::TestDb;

    async fn setup() -> (TestDb, PgPool, UserId) {
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = db.pool().await;
        let user = super::super::store::create_or_get_user(&pool, "ann@club.example", None)
            .await
            .unwrap();
        (db, pool, user)
    }

    #[test]
    fn a_secret_is_32_random_bytes_in_hex() {
        let secrets: std::collections::HashSet<String> = (0..100).map(|_| new_secret()).collect();
        assert_eq!(secrets.len(), 100, "a secret came twice");
        for secret in &secrets {
            assert_eq!(secret.len(), 64);
            assert!(secret.bytes().all(|b| b.is_ascii_hexdigit()));
        }
        // No byte is left at zero: by chance, all 100 have one at the same
        // place once in 10^239 runs
        for at in 0..32 {
            assert!(secrets.iter().any(|s| s[2 * at..2 * at + 2] != *"00"));
        }
    }

    #[tokio::test]
    async fn a_link_works_once() {
        let (_db, pool, user) = setup().await;
        let now = Utc::now();
        let secret = issue(&pool, Purpose::Setup, user, None, now).await.unwrap();
        assert_eq!(redeem(&pool, &secret, Purpose::Setup, now).await, Ok(user));
        assert_eq!(
            redeem(&pool, &secret, Purpose::Setup, now).await,
            Err(RedeemError::AlreadyUsed)
        );
    }

    #[tokio::test]
    async fn a_setup_link_is_refused_after_24_hours() {
        let (_db, pool, user) = setup().await;
        let now = Utc::now();
        let secret = issue(&pool, Purpose::Setup, user, None, now).await.unwrap();
        let later = now + Duration::hours(24) + Duration::seconds(1);
        assert_eq!(
            redeem(&pool, &secret, Purpose::Setup, later).await,
            Err(RedeemError::Expired)
        );
    }

    #[tokio::test]
    async fn a_new_link_cancels_the_earlier_unused_one() {
        let (_db, pool, user) = setup().await;
        let now = Utc::now();
        let first = issue(&pool, Purpose::Setup, user, None, now).await.unwrap();
        let second = issue(&pool, Purpose::Setup, user, None, now).await.unwrap();
        assert!(redeem(&pool, &first, Purpose::Setup, now).await.is_err());
        assert_eq!(redeem(&pool, &second, Purpose::Setup, now).await, Ok(user));
    }

    #[tokio::test]
    async fn only_the_hash_of_a_secret_is_stored() {
        let (_db, pool, user) = setup().await;
        let secret = issue(&pool, Purpose::Setup, user, None, Utc::now())
            .await
            .unwrap();
        let stored: String = sqlx::query_scalar("SELECT secret_hash FROM skali.one_time_links")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_ne!(stored, secret);
        assert_eq!(stored, hash_secret(&secret));
    }

    #[tokio::test]
    async fn an_invitation_is_refused_after_7_days_but_not_before() {
        let (_db, pool, user) = setup().await;
        let now = Utc::now();
        let secret = issue(&pool, Purpose::Invitation, user, None, now)
            .await
            .unwrap();
        let late = now + Duration::days(7) + Duration::seconds(1);
        assert_eq!(
            redeem(&pool, &secret, Purpose::Invitation, late).await,
            Err(RedeemError::Expired)
        );
        let in_time = now + Duration::days(6) + Duration::hours(23);
        assert_eq!(
            redeem(&pool, &secret, Purpose::Invitation, in_time).await,
            Ok(user)
        );
    }

    #[tokio::test]
    async fn a_newer_invitation_cancels_the_earlier_one() {
        let (_db, pool, user) = setup().await;
        let now = Utc::now();
        let first = issue(&pool, Purpose::Invitation, user, None, now)
            .await
            .unwrap();
        let second = issue(&pool, Purpose::Invitation, user, None, now)
            .await
            .unwrap();
        assert_eq!(
            redeem(&pool, &first, Purpose::Invitation, now).await,
            Err(RedeemError::AlreadyUsed)
        );
        assert_eq!(
            redeem(&pool, &second, Purpose::Invitation, now).await,
            Ok(user)
        );
    }

    #[tokio::test]
    async fn a_password_link_is_refused_after_30_minutes_but_not_before() {
        let (_db, pool, user) = setup().await;
        let now = Utc::now();
        let secret = issue(&pool, Purpose::Password, user, None, now)
            .await
            .unwrap();
        let late = now + Duration::minutes(30) + Duration::seconds(1);
        assert_eq!(
            redeem(&pool, &secret, Purpose::Password, late).await,
            Err(RedeemError::Expired)
        );
        let in_time = now + Duration::minutes(29);
        assert_eq!(
            redeem(&pool, &secret, Purpose::Password, in_time).await,
            Ok(user)
        );
    }

    #[tokio::test]
    async fn a_newer_password_link_cancels_the_earlier_one() {
        let (_db, pool, user) = setup().await;
        let now = Utc::now();
        let first = issue(&pool, Purpose::Password, user, None, now)
            .await
            .unwrap();
        let second = issue(&pool, Purpose::Password, user, None, now)
            .await
            .unwrap();
        assert_eq!(
            redeem(&pool, &first, Purpose::Password, now).await,
            Err(RedeemError::AlreadyUsed)
        );
        assert_eq!(
            redeem(&pool, &second, Purpose::Password, now).await,
            Ok(user)
        );
    }
}
