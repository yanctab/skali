//! Example users with known passwords for a development database.

use skali_module_api::Module;
use sqlx::PgPool;

use super::{hashing, store};

/// What seeding left in the database.
pub struct Seeded {
    /// Each seeded account's email and its known password.
    pub accounts: Vec<(String, String)>,
    /// Whether the coach got a scoped role; false when no module in the
    /// build declares the `team` scope type.
    pub coach_scoped: bool,
}

/// One example account: email, display name, known password, and the
/// group it is in.
const ACCOUNTS: [(&str, &str, &str, Option<&str>); 4] = [
    (
        "admin@example.org",
        "Example Admin",
        "admin-seed-password",
        None,
    ),
    (
        "coach@example.org",
        "Example Coach",
        "coach-seed-password",
        Some("office"),
    ),
    (
        "board@example.org",
        "Example Board Member",
        "board-seed-password",
        Some("board"),
    ),
    (
        "member@example.org",
        "Example Member",
        "member-seed-password",
        None,
    ),
];

const GROUPS: [(&str, &str); 2] = [("board", "Board"), ("office", "Office")];

/// Creates the example users and groups; running it again changes nothing.
pub async fn seed(pool: &PgPool, modules: &[Module]) -> Result<Seeded, sqlx::Error> {
    for (name, title) in GROUPS {
        store::create_group(pool, name, title).await?;
    }
    let mut accounts = Vec::new();
    for (email, name, password, group) in ACCOUNTS {
        let user = store::create_or_get_user(pool, email, Some(name)).await?;
        let seeded = store::find_by_email(pool, email)
            .await?
            .is_some_and(|account| account.password_hash.is_some());
        if !seeded {
            if email.starts_with("admin@") {
                store::set_admin(pool, user).await?;
            }
            store::set_password_hash(pool, user, &hashing::hash(password)).await?;
            store::activate(pool, user).await?;
        }
        if let Some(group) = group {
            store::add_member(pool, group, user).await?;
        }
        accounts.push((email.to_string(), password.to_string()));
    }
    let coach_scoped = modules
        .iter()
        .any(|module| module.scope_types.iter().any(|scope| scope.id == "team"));
    if coach_scoped {
        let coach = store::find_user_id(pool, "coach@example.org")
            .await?
            .expect("the coach was just created");
        let role = super::ScopedRole {
            role: "coach".to_string(),
            scope_type: "team".to_string(),
            scope_id: "u12-white".to_string(),
        };
        store::assign_scoped_role(pool, coach, &role).await?;
    }
    Ok(Seeded {
        accounts,
        coach_scoped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{hashing, password_rules, store};
    use crate::{database, testdb::TestDb};

    async fn migrated_pool() -> (TestDb, PgPool) {
        let db = TestDb::new().await;
        database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = database::pool(Some(&db.url())).await.unwrap();
        (db, pool)
    }

    fn team_module() -> Module {
        Module::new("teams").scope_types([skali_module_api::ScopeType::new("team", "Team")])
    }

    #[tokio::test]
    async fn seeded_users_can_log_in_with_passwords_that_pass_the_rules() {
        let (_db, pool) = migrated_pool().await;
        let seeded = seed(&pool, &[]).await.unwrap();
        let emails: Vec<&str> = seeded.accounts.iter().map(|(e, _)| e.as_str()).collect();
        assert_eq!(
            emails,
            [
                "admin@example.org",
                "coach@example.org",
                "board@example.org",
                "member@example.org"
            ]
        );
        for (email, password) in &seeded.accounts {
            assert_eq!(password_rules::check(password, email), Ok(()));
            let account = store::find_by_email(&pool, email).await.unwrap().unwrap();
            assert!(hashing::verify(password, account.password_hash.as_deref()));
        }
    }

    #[tokio::test]
    async fn seeding_makes_the_admin_an_admin_and_fills_the_groups() {
        let (_db, pool) = migrated_pool().await;
        seed(&pool, &[]).await.unwrap();
        let load = |email: &'static str| {
            let pool = pool.clone();
            async move {
                let id = store::find_user_id(&pool, email).await.unwrap().unwrap();
                store::load_principal(&pool, id).await.unwrap().unwrap()
            }
        };
        assert!(load("admin@example.org").await.is_admin);
        assert_eq!(load("board@example.org").await.groups, ["board"]);
        assert_eq!(load("coach@example.org").await.groups, ["office"]);
        assert!(load("member@example.org").await.groups.is_empty());
    }

    async fn coach(pool: &PgPool) -> crate::auth::UserPrincipal {
        let id = store::find_user_id(pool, "coach@example.org")
            .await
            .unwrap()
            .unwrap();
        store::load_principal(pool, id).await.unwrap().unwrap()
    }

    #[tokio::test]
    async fn the_coach_coaches_u12_white_when_a_module_declares_teams() {
        let (_db, pool) = migrated_pool().await;
        let seeded = seed(&pool, &[team_module()]).await.unwrap();
        assert!(seeded.coach_scoped);
        assert_eq!(
            coach(&pool).await.scoped_roles,
            [crate::auth::ScopedRole {
                role: "coach".into(),
                scope_type: "team".into(),
                scope_id: "u12-white".into()
            }]
        );
    }

    #[tokio::test]
    async fn the_coach_has_no_scoped_role_when_no_module_declares_teams() {
        let (_db, pool) = migrated_pool().await;
        let seeded = seed(&pool, &[]).await.unwrap();
        assert!(!seeded.coach_scoped);
        assert!(coach(&pool).await.scoped_roles.is_empty());
    }

    #[tokio::test]
    async fn seeding_twice_changes_nothing() {
        let (_db, pool) = migrated_pool().await;
        let snapshot = || async {
            sqlx::query_scalar::<_, String>(
                "SELECT row_to_json(t)::text FROM (
                   SELECT u.email, u.status, u.is_admin, u.updated_at, c.hash, c.set_at
                   FROM skali.users u LEFT JOIN skali.password_credentials c ON c.user_id = u.id
                   ORDER BY u.email) t",
            )
            .fetch_all(&pool)
            .await
            .unwrap()
        };
        seed(&pool, &[team_module()]).await.unwrap();
        let first = snapshot().await;
        seed(&pool, &[team_module()]).await.unwrap();
        assert_eq!(snapshot().await, first);
    }
}
