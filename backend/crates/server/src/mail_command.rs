//! `skali mail test`: whether the mail settings work (ADR 0031 §4).

use crate::http::AppState;

/// `skali mail test --to <to> --as <acting>`: sends the test mail and says
/// what happened.
pub(crate) async fn test(state: &AppState, acting: &str, _to: &str) -> Result<String, String> {
    require_active_admin(state, acting).await?;
    Ok(String::new())
}

/// [`crate::require_admin`], with a refusal that holds no address: what it
/// says goes to the log.
async fn require_active_admin(state: &AppState, acting: &str) -> Result<(), String> {
    let not_an_admin = format!("{acting} is not an admin");
    match crate::require_admin(&state.pool, acting).await {
        Ok(_) => Ok(()),
        Err(error) if error == not_an_admin => {
            Err("the account given with --as is not an active admin".to_string())
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::pin::Pin;
    use std::process::ExitCode;
    use std::sync::{Arc, Mutex};

    use skali_module_api::{Mail, Mailer, Sent};

    use super::*;
    use crate::auth::store;
    use crate::config::{Config, Environment};
    use crate::testdb::TestDb;
    use crate::{run_from, Build, PanelLayout};

    /// The mail boundary of a test: keeps each mail and answers that every
    /// address got it.
    #[derive(Default)]
    struct Recording(Mutex<Vec<Mail>>);

    impl Mailer for Recording {
        fn send<'a>(&'a self, mail: Mail) -> Pin<Box<dyn Future<Output = Sent> + Send + 'a>> {
            Box::pin(async move {
                let results = mail.to.iter().map(|to| (to.clone(), Ok(()))).collect();
                self.0.lock().unwrap().push(mail);
                Ok(results)
            })
        }
    }

    /// A deployment with the admin ann, the user bo, who is none, and the
    /// disabled admin cy.
    async fn deployment(mailer: Arc<dyn Mailer>) -> (TestDb, AppState) {
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = db.pool().await;
        for name in ["ann", "bo", "cy"] {
            let email = format!("{name}@club.example");
            let user = store::create_or_get_user(&pool, &email, None)
                .await
                .unwrap();
            if name != "bo" {
                store::set_admin(&pool, user).await.unwrap();
            }
            if name == "cy" {
                store::set_status(&pool, user, store::Status::Disabled)
                    .await
                    .unwrap();
            }
        }
        let state = AppState {
            modules: Arc::new(Vec::new()),
            layout: Arc::new(PanelLayout::of_all(&[])),
            pool,
            config: Config {
                public_url: String::new(),
                environment: Environment::Production,
                client_ip_header: None,
            },
            mailer,
        };
        (db, state)
    }

    #[tokio::test]
    async fn an_acting_account_that_is_no_active_admin_is_refused_and_nothing_is_sent() {
        let outbox = Arc::new(Recording::default());
        let (_db, state) = deployment(outbox.clone()).await;
        let mut refused = Vec::new();
        for acting in ["nobody@club.example", "bo@club.example", "cy@club.example"] {
            refused.push(test(&state, acting, "dee@club.example").await);
        }
        let not_an_admin = Err("the account given with --as is not an active admin".to_string());
        assert_eq!(
            (refused, outbox.0.lock().unwrap().len()),
            (vec![not_an_admin; 3], 0)
        );
    }

    #[test]
    fn the_test_mail_without_an_acting_admin_fails() {
        let build = Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let line = ["skali", "mail", "test", "--to", "dee@club.example"];
        let code = run_from(line, build, Vec::new());
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));
    }
}
