//! The mail server an admin has stored for skali (ADR 0033).

use std::fmt;

use serde::Serialize;
use sqlx::{PgPool, Row};

use crate::config::{Parts, Smtp, Unusable};

/// What an admin asks to have stored: all the settings at once.
#[derive(Debug)]
pub struct MailChange {
    pub host: String,
    pub port: Option<u16>,
    pub tls: Option<String>,
    pub user: Option<String>,
    pub from: String,
    pub from_name: Option<String>,
    pub test_inbox: bool,
}

/// The stored settings, as they are kept and shown.
#[derive(Debug, Serialize)]
struct Stored {
    host: String,
    port: i32,
    tls: String,
    user: Option<String>,
    from: String,
    from_name: Option<String>,
    test_inbox: bool,
}

async fn stored(pool: &PgPool) -> Result<Option<Stored>, sqlx::Error> {
    sqlx::query(
        "SELECT host, port, tls, login_user, from_address, from_name, test_inbox
             FROM skali.mail_settings WHERE host IS NOT NULL",
    )
    .fetch_optional(pool)
    .await?
    .map(|row| {
        Ok(Stored {
            host: row.try_get("host")?,
            port: row.try_get("port")?,
            tls: row.try_get("tls")?,
            user: row.try_get("login_user")?,
            from: row.try_get("from_address")?,
            from_name: row.try_get("from_name")?,
            test_inbox: row.try_get("test_inbox")?,
        })
    })
    .transpose()
}

/// The settings and where they come from, as JSON.
pub async fn show(pool: &PgPool) -> Result<String, sqlx::Error> {
    let Some(stored) = stored(pool).await? else {
        return Ok(serde_json::json!({ "source": "none" }).to_string());
    };
    let mut shown = serde_json::json!(stored);
    shown["source"] = "stored".into();
    shown["password"] = serde_json::Value::Null;
    Ok(shown.to_string())
}

#[derive(Debug)]
pub enum SetError {
    /// The settings break a rule; the text says which.
    Invalid(String),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for SetError {
    fn from(error: sqlx::Error) -> Self {
        SetError::Database(error)
    }
}

impl fmt::Display for SetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetError::Invalid(why) => f.write_str(why),
            SetError::Database(error) => error.fmt(f),
        }
    }
}

/// The settings `change` makes, or why it is refused, in the command's words.
fn checked(change: &MailChange) -> Result<Smtp, SetError> {
    let given = |text: &str| Some(text.to_string()).filter(|text| !text.is_empty());
    let optional = |text: &Option<String>| text.as_deref().and_then(given);
    Smtp::from_parts(Parts {
        host: given(&change.host),
        port: change.port,
        tls: change.tls.clone(),
        user: optional(&change.user),
        // Not stored yet, so a user is refused
        password: None,
        from: given(&change.from),
        from_name: optional(&change.from_name),
    })
    .map_err(|why| {
        SetError::Invalid(
            match why {
                Unusable::NoHost => "--host is missing",
                Unusable::NoSender => "--from is missing",
                Unusable::NoHostNorSender => "--host and --from are missing",
                Unusable::BadSender => "--from is not one bare address, as name@domain",
                Unusable::NoPassword => {
                    "--user goes with a password, and storing one is not supported yet"
                }
                Unusable::NoUser => "a password goes with --user",
                Unusable::UnencryptedLogin => {
                    "--tls is none, and a user or password is never sent unencrypted: \
                     leave out --user, or use starttls or tls"
                }
                Unusable::UnknownTls => "--tls is not none, starttls or tls",
            }
            .to_string(),
        )
    })
}

/// A change that is refused stores nothing.
pub async fn set(pool: &PgPool, change: &MailChange) -> Result<(), SetError> {
    let smtp = checked(change)?;
    sqlx::query(
        "UPDATE skali.mail_settings SET host = $1, port = $2, tls = $3, login_user = NULL,
             from_address = $4, from_name = $5, test_inbox = $6, updated_at = now()",
    )
    .bind(&smtp.host)
    .bind(i32::from(smtp.port))
    .bind(smtp.security.name())
    .bind(&smtp.from)
    .bind(&smtp.from_name)
    .bind(change.test_inbox)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::auth::store;
    use crate::testdb::TestDb;
    use crate::{Cli, Command};

    const ANN: &str = "ann@club.example";

    /// A migrated database with the admin Ann.
    async fn deployment() -> TestDb {
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = db.pool().await;
        let ann = store::create_or_get_user(&pool, ANN, None).await.unwrap();
        store::set_admin(&pool, ann).await.unwrap();
        db
    }

    /// `skali settings mail <args> --as <acting>`, with these `SKALI_SMTP_*`
    /// variables.
    async fn mail_as(
        db: &TestDb,
        acting: &str,
        set: &[(&str, &str)],
        args: &[&str],
    ) -> Result<String, String> {
        let line = [&["skali", "settings", "mail"], args].concat();
        let cli = Cli::try_parse_from(line).map_err(|error| error.to_string())?;
        let Command::Settings {
            command: crate::SettingsCommand::Mail { command, .. },
            ..
        } = cli.command
        else {
            panic!("not a mail settings command");
        };
        let smtp = crate::config::Smtp::read(|variable| {
            set.iter()
                .find(|(name, _)| variable == format!("SKALI_SMTP_{name}"))
                .map(|(_, value)| value.to_string())
        })?;
        crate::settings_mail(Some(&db.url()), acting, command, smtp, &[]).await
    }

    async fn mail(db: &TestDb, args: &[&str]) -> Result<String, String> {
        mail_as(db, ANN, &[], args).await
    }

    fn json(text: Result<String, String>) -> serde_json::Value {
        serde_json::from_str(&text.unwrap()).unwrap()
    }

    const SET: [&str; 5] = [
        "set",
        "--host",
        "smtp.club.example",
        "--from",
        "panel@club.example",
    ];

    #[tokio::test]
    async fn set_stores_the_settings_with_starttls_on_587_when_left_out() {
        let db = deployment().await;
        mail(&db, &SET).await.unwrap();
        assert_eq!(
            json(mail(&db, &[]).await),
            serde_json::json!({
                "source": "stored",
                "host": "smtp.club.example",
                "port": 587,
                "tls": "starttls",
                "user": null,
                "password": null,
                "from": "panel@club.example",
                "from_name": null,
                "test_inbox": false,
            })
        );
    }

    #[tokio::test]
    async fn set_refuses_what_the_deployment_s_settings_would_be_refused_for() {
        let db = deployment().await;
        let host = ["--host", "smtp.club.example"];
        let from = ["--from", "panel@club.example"];
        let user = ["--user", "panel"];
        let none = ["--tls", "none"];
        let mut refused = Vec::new();
        for args in [
            [&["set"][..], &host, &["--from", ""]].concat(),
            [&["set"][..], &["--host", ""], &from].concat(),
            [&["set"][..], &host, &from, &user].concat(),
            [&["set"][..], &host, &from, &user, &none].concat(),
            [&["set"][..], &host, &from, &["--tls", "ssl"]].concat(),
            [
                &["set"][..],
                &host,
                &["--from", "Club <panel@club.example>"],
            ]
            .concat(),
        ] {
            refused.push(mail(&db, &args).await.unwrap_err());
        }
        assert_eq!(
            (refused, json(mail(&db, &[]).await)),
            (
                [
                    "--from is missing",
                    "--host is missing",
                    "--user goes with a password, and storing one is not supported yet",
                    "--tls is none, and a user or password is never sent unencrypted: \
                     leave out --user, or use starttls or tls",
                    "--tls is not none, starttls or tls",
                    "--from is not one bare address, as name@domain",
                ]
                .map(String::from)
                .to_vec(),
                serde_json::json!({ "source": "none" })
            )
        );
    }
}
