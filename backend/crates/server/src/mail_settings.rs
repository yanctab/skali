//! The mail server an admin has stored for skali (ADR 0033).

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool, Row};

use crate::auth::audit::{self, Actor};
use crate::auth::store::UserId;
use crate::config::{Parts, Smtp, Unusable};
use crate::secret_key::{self, SecretKey, Unreadable};

/// What an admin is told of a password that cannot be read (ADR 0033 §2).
const TYPE_AGAIN: &str = "The password was stored with another key. Type it again.";

/// What the deployment's variables say about mail.
#[derive(Debug, Clone, Default)]
pub(crate) struct Deployment {
    /// Its mail settings, used as a whole in place of the stored ones.
    pub smtp: Option<Smtp>,
    /// Its key for the stored password.
    pub key: Option<SecretKey>,
}

impl Deployment {
    /// The `SKALI_SMTP_*` and `SKALI_SECRET_KEY` variables, or why they do
    /// not let skali start.
    pub fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Deployment, String> {
        Ok(Deployment {
            smtp: Smtp::read(&variable)?,
            key: secret_key::read(&variable)?,
        })
    }
}

/// What an admin asks to have stored: all the settings at once.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailChange {
    pub host: String,
    pub port: Option<u16>,
    pub tls: Option<String>,
    pub user: Option<String>,
    pub password: Option<String>,
    pub from: String,
    pub from_name: Option<String>,
    #[serde(default)]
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
    /// Encrypted, and never shown.
    #[serde(skip)]
    password: Option<Vec<u8>>,
}

const COLUMNS: &str = "host, port, tls, login_user, from_address, from_name, test_inbox, password";

async fn stored(pool: &PgPool) -> Result<Option<Stored>, sqlx::Error> {
    select(pool, "").await
}

/// The stored settings, read with `lock` at the end of the statement.
async fn select(executor: impl PgExecutor<'_>, lock: &str) -> Result<Option<Stored>, sqlx::Error> {
    // The row is there always, and locked with nothing stored too
    let row = sqlx::query(&format!("SELECT {COLUMNS} FROM skali.mail_settings {lock}"))
        .fetch_one(executor)
        .await?;
    let Some(host) = row.try_get("host")? else {
        return Ok(None);
    };
    Ok(Some(Stored {
        host,
        port: row.try_get("port")?,
        tls: row.try_get("tls")?,
        user: row.try_get("login_user")?,
        from: row.try_get("from_address")?,
        from_name: row.try_get("from_name")?,
        test_inbox: row.try_get("test_inbox")?,
        password: row.try_get("password")?,
    }))
}

/// What a send made now has to go by.
pub(crate) enum InForce {
    Settings(Smtp),
    Nothing,
    /// The stored password cannot be read, so mail is not set up.
    PasswordUnreadable(Unreadable),
    /// A user is stored and its password was cleared: not set up either.
    NoPassword,
}

/// The settings a send made now goes by: the deployment's when it has any,
/// else the stored ones. Why they cannot be read is an error, never no mail.
pub(crate) async fn in_force(pool: &PgPool, deployment: &Deployment) -> Result<InForce, String> {
    if let Some(deployment) = &deployment.smtp {
        return Ok(InForce::Settings(deployment.clone()));
    }
    let stored = stored(pool)
        .await
        .map_err(|error| format!("the mail settings could not be read: {error}"))?;
    stored.map_or(Ok(InForce::Nothing), |stored| {
        stored.usable(deployment.key.as_ref())
    })
}

impl Stored {
    /// What the password is encrypted for: it opens for no other server.
    fn bound(&self) -> Vec<u8> {
        serde_json::to_vec(&(&self.host, self.port, &self.tls, &self.user))
            .expect("texts and a number serialize")
    }

    fn lacks_password(&self) -> bool {
        self.user.is_some() && self.password.is_none()
    }

    /// The stored password, if there is one, or why it cannot be read.
    fn open_password(&self, key: Option<&SecretKey>) -> Result<Option<String>, Unreadable> {
        let Some(sealed) = &self.password else {
            return Ok(None);
        };
        key.ok_or(Unreadable::NoKey)?
            .open(sealed, &self.bound())
            .map(Some)
    }

    /// The stored settings by the same rules as when they were stored.
    fn usable(self, key: Option<&SecretKey>) -> Result<InForce, String> {
        let password = match self.open_password(key) {
            Ok(password) => password,
            Err(why) => return Ok(InForce::PasswordUnreadable(why)),
        };
        if self.lacks_password() {
            return Ok(InForce::NoPassword);
        }
        Smtp::from_parts(Parts {
            host: Some(self.host),
            port: u16::try_from(self.port).ok(),
            tls: Some(self.tls),
            user: self.user,
            password,
            from: Some(self.from),
            from_name: self.from_name,
            test_inbox: self.test_inbox,
        })
        .map(InForce::Settings)
        .map_err(|why| format!("the stored mail settings are not usable: {why:?}"))
    }
}

/// Why stored settings leave mail not set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Problem {
    NoPassword,
    PasswordUnreadable,
}

/// The settings in force, where they come from and whether a mail can be sent
/// by them. Of a password only that there is one is said.
#[derive(Debug, Serialize)]
pub(crate) struct View {
    /// `deployment`, `stored` or `none`.
    source: &'static str,
    /// What `ctx.mail()` says of the same settings (ADR 0033 §4).
    state: &'static str,
    settings: Option<Stored>,
    password_set: bool,
    problem: Option<Problem>,
    /// Whether the deployment has a key, without which no password is stored.
    key: bool,
}

pub(crate) async fn view(pool: &PgPool, deployment: &Deployment) -> Result<View, sqlx::Error> {
    let key = deployment.key.as_ref();
    let (source, settings, password_set, problem) = match &deployment.smtp {
        // Of the deployment's settings there is nothing stored to say
        Some(smtp) => (
            "deployment",
            Some(Stored::from(smtp)),
            smtp.security.login().is_some(),
            None,
        ),
        None => match stored(pool).await? {
            None => ("none", None, false, None),
            Some(settings) => {
                let problem = if settings.lacks_password() {
                    Some(Problem::NoPassword)
                } else {
                    let unreadable = settings.open_password(key).is_err();
                    unreadable.then_some(Problem::PasswordUnreadable)
                };
                let password_set = settings.password.is_some();
                ("stored", Some(settings), password_set, problem)
            }
        },
    };
    let state = match (&settings, problem) {
        (_, Some(Problem::PasswordUnreadable)) => "password_unreadable",
        (None, _) | (_, Some(Problem::NoPassword)) => "not_configured",
        (Some(settings), None) if settings.test_inbox => "test_inbox",
        _ => "configured",
    };
    Ok(View {
        source,
        state,
        settings,
        password_set,
        problem,
        key: key.is_some(),
    })
}

/// [`view`] as the command prints it.
pub(crate) async fn show(pool: &PgPool, deployment: &Deployment) -> Result<String, sqlx::Error> {
    let view = view(pool, deployment).await?;
    let Some(settings) = view.settings else {
        return Ok(serde_json::json!({ "source": view.source }).to_string());
    };
    let mut shown = serde_json::json!(settings);
    if let Some(problem) = view.problem {
        shown["problem"] = match problem {
            Problem::NoPassword => "No password is stored. Type it again.",
            Problem::PasswordUnreadable => TYPE_AGAIN,
        }
        .into();
    }
    shown["source"] = view.source.into();
    shown["password"] = serde_json::json!(view.password_set.then_some("a password is set"));
    Ok(shown.to_string())
}

impl From<&Smtp> for Stored {
    fn from(smtp: &Smtp) -> Self {
        Stored {
            host: smtp.host.clone(),
            port: i32::from(smtp.port),
            tls: smtp.security.name().to_string(),
            user: smtp.security.login().map(|login| login.user.clone()),
            from: smtp.from.clone(),
            from_name: smtp.from_name.clone(),
            test_inbox: smtp.test_inbox,
            password: None,
        }
    }
}

#[derive(Debug)]
pub enum SetError {
    /// The deployment has settings, so the stored ones are not used.
    DeploymentInForce,
    /// The settings break a rule.
    Invalid(Unusable),
    /// A password is given and the deployment has no key to encrypt it with.
    NoKey,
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
            SetError::DeploymentInForce => f.write_str(
                "the mail settings are the deployment's (SKALI_SMTP_*), which is where they \
                 are changed",
            ),
            // In the command's words
            SetError::Invalid(why) => f.write_str(match why {
                Unusable::NoHost => "--host is missing",
                Unusable::NoSender => "--from is missing",
                Unusable::NoHostNorSender => "--host and --from are missing",
                Unusable::BadSender => "--from is not one bare address, as name@domain",
                Unusable::NoPassword => "--user goes with a password: give --password-stdin",
                Unusable::NoUser => "a password goes with --user",
                Unusable::UnencryptedLogin => {
                    "--tls is none, and a user or password is never sent unencrypted: \
                     leave out --user, or use starttls or tls"
                }
                Unusable::UnknownTls => "--tls is not none, starttls or tls",
            }),
            SetError::NoKey => f.write_str(
                "the deployment has no key (SKALI_SECRET_KEY), so a password cannot be stored; \
                 make one with `skali secret-key new`",
            ),
            SetError::Database(error) => error.fmt(f),
        }
    }
}

/// The settings `change` makes, or why it is refused. A password that comes
/// with no user is the sender address's.
/// With `replaces_password` a user may come without one: there is a stored
/// password that the change keeps or clears.
fn checked(change: &MailChange, replaces_password: bool) -> Result<Smtp, SetError> {
    let given = |text: &str| Some(text.to_string()).filter(|text| !text.is_empty());
    let optional = |text: &Option<String>| text.as_deref().and_then(given);
    let user = optional(&change.user)
        .or_else(|| optional(&change.password).and_then(|_| given(&change.from)));
    // What stands in for the stored one is only checked, never stored
    let stand_in = (replaces_password && user.is_some()).then(String::new);
    Smtp::from_parts(Parts {
        host: given(&change.host),
        port: change.port,
        tls: change.tls.clone(),
        user,
        password: change.password.clone().or(stand_in),
        from: given(&change.from),
        from_name: optional(&change.from_name),
        test_inbox: change.test_inbox,
    })
    .map_err(SetError::Invalid)
}

fn refuse_over(deployment: &Deployment) -> Result<(), SetError> {
    match deployment.smtp {
        Some(_) => Err(SetError::DeploymentInForce),
        None => Ok(()),
    }
}

/// Removes the stored settings. The change and its audit entry are written
/// together.
pub(crate) async fn clear(
    pool: &PgPool,
    deployment: &Deployment,
    actor: UserId,
    ip: Option<IpAddr>,
) -> Result<(), SetError> {
    refuse_over(deployment)?;
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE skali.mail_settings SET host = NULL, port = NULL, tls = NULL, login_user = NULL,
             from_address = NULL, from_name = NULL, test_inbox = false, password = NULL,
             updated_at = now()",
    )
    .execute(&mut *tx)
    .await?;
    let details = serde_json::json!({});
    let action = "settings.mail_cleared";
    audit::record(&mut *tx, Actor::User(actor), action, None, details, ip).await?;
    tx.commit().await?;
    Ok(())
}

/// A change that is refused stores nothing. The change and its audit entry are
/// written together.
pub(crate) async fn set(
    pool: &PgPool,
    deployment: &Deployment,
    actor: UserId,
    change: &MailChange,
    ip: Option<IpAddr>,
) -> Result<(), SetError> {
    refuse_over(deployment)?;
    let mut tx = pool.begin().await?;
    // Locked, so that a change made at the same time cannot make `from` wrong
    let from = select(&mut *tx, "FOR UPDATE").await?;
    let stored_password = from.as_ref().and_then(|from| from.password.as_ref());
    let smtp = checked(change, stored_password.is_some())?;
    let mut to = Stored::from(&smtp);
    let new_login = smtp.security.login().filter(|_| change.password.is_some());
    if let Some(login) = new_login {
        let key = deployment.key.as_ref().ok_or(SetError::NoKey)?;
        to.password = Some(key.seal(&login.password, &to.bound()));
    } else if from.as_ref().is_some_and(|from| from.bound() == to.bound()) {
        // The same server, port, encryption and user: it still opens
        to.password = stored_password.cloned();
    }
    let password = match (&to.password, stored_password) {
        _ if change.password.is_some() => "set",
        (None, Some(_)) => "cleared",
        _ => "kept",
    };
    sqlx::query(
        "UPDATE skali.mail_settings SET host = $1, port = $2, tls = $3, login_user = $4,
             from_address = $5, from_name = $6, test_inbox = $7, password = $8,
             updated_at = now()",
    )
    .bind(&to.host)
    .bind(to.port)
    .bind(&to.tls)
    .bind(&to.user)
    .bind(&to.from)
    .bind(&to.from_name)
    .bind(to.test_inbox)
    .bind(&to.password)
    .execute(&mut *tx)
    .await?;
    let details = serde_json::json!({ "from": from, "to": to, "password": password });
    let action = "settings.mail_set";
    audit::record(&mut *tx, Actor::User(actor), action, None, details, ip).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;
    use std::sync::{Arc, Mutex};

    use clap::Parser;
    use skali_module_api::{Mail, MailError, MailState, Module, Permission, Rule, Tile};

    use crate::auth::store;
    use crate::fake_smtp::FakeSmtp;
    use crate::testdb::TestDb;
    use crate::{run_from, Build, Cli, Command};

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
        run(db, acting, &prefixed(set), "", args).await
    }

    /// These variables, each `SKALI_SMTP_<name>`.
    fn prefixed<'a>(set: &[(&str, &'a str)]) -> Vec<(String, &'a str)> {
        set.iter()
            .map(|(name, value)| (format!("SKALI_SMTP_{name}"), *value))
            .collect()
    }

    /// `skali settings mail <args> --as <acting>`, with these variables and
    /// this on standard input.
    async fn run(
        db: &TestDb,
        acting: &str,
        set: &[(String, &str)],
        stdin: &str,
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
        let deployment = keyed(set)?;
        crate::settings_mail(
            Some(&db.url()),
            acting,
            command,
            &mut stdin.as_bytes(),
            deployment,
            &[],
        )
        .await
    }

    /// The deployment with these variables.
    fn keyed(set: &[(String, &str)]) -> Result<super::Deployment, String> {
        super::Deployment::read(|variable| {
            set.iter()
                .find(|(name, _)| variable == name)
                .map(|(_, value)| value.to_string())
        })
    }

    const KEY: &str = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";
    const PASSWORD: &str = "s3cret-password";

    fn with_key(key: &str) -> Vec<(String, &str)> {
        vec![("SKALI_SECRET_KEY".to_string(), key)]
    }

    /// `set` with the user panel and [`PASSWORD`] on standard input, with
    /// [`KEY`], and these further arguments.
    async fn set_password(db: &TestDb, more: &[&str]) -> Result<String, String> {
        let login = ["--user", "panel", "--password-stdin"];
        let args = [&SET[..], &login, more].concat();
        run(db, ANN, &with_key(KEY), &format!("{PASSWORD}\n"), &args).await
    }

    /// The stored password, as its bytes are in the database.
    async fn stored_bytes(db: &TestDb) -> Option<Vec<u8>> {
        sqlx::query_scalar("SELECT password FROM skali.mail_settings")
            .fetch_one(&db.pool().await)
            .await
            .unwrap()
    }

    /// The login a send made with this key would use.
    async fn login(db: &TestDb, key: &str) -> Option<(String, String)> {
        let deployment = keyed(&with_key(key)).unwrap();
        let in_force = super::in_force(&db.pool().await, &deployment).await;
        let Ok(super::InForce::Settings(smtp)) = in_force else {
            return None;
        };
        let login = smtp.security.login()?;
        Some((login.user.clone(), login.password.clone()))
    }

    #[tokio::test]
    async fn a_password_from_standard_input_is_stored_encrypted_for_the_sends() {
        let db = deployment().await;
        set_password(&db, &[]).await.unwrap();
        let bytes = stored_bytes(&db).await.expect("a stored password");
        let in_clear = bytes
            .windows(PASSWORD.len())
            .any(|window| window == PASSWORD.as_bytes());
        assert_eq!(
            (in_clear, login(&db, KEY).await),
            (false, Some(("panel".to_string(), PASSWORD.to_string())))
        );
    }

    #[tokio::test]
    async fn a_password_without_a_user_signs_in_as_the_sender_address() {
        let db = deployment().await;
        let args = [&SET[..], &["--password-stdin"]].concat();
        run(&db, ANN, &with_key(KEY), &format!("{PASSWORD}\n"), &args)
            .await
            .unwrap();
        let sender = SET[SET.iter().position(|arg| *arg == "--from").unwrap() + 1];
        assert_eq!(
            login(&db, KEY).await,
            Some((sender.to_string(), PASSWORD.to_string()))
        );
    }

    #[tokio::test]
    async fn the_password_is_in_no_answer_error_log_line_or_audit_entry() {
        let logs = crate::recording::record_logs();
        let db = deployment().await;
        let server = FakeSmtp::closing().await;
        let port = server.port.to_string();
        let mut said = vec![
            set_password(&db, &["--port", &port]).await,
            set_password(&db, &["--tls", "none"]).await,
            run(&db, ANN, &with_key(KEY), "", &[]).await,
        ];
        let deployment = keyed(&with_key(KEY)).unwrap();
        let mailer = crate::mail::in_force(db.pool().await, deployment);
        let sent = mailer
            .send(Mail {
                to: vec!["bo@club.example".to_string()],
                subject: "News".to_string(),
                text: "Hello".to_string(),
                attachments: Vec::new(),
            })
            .await;
        said.push(Ok(format!("{sent:?}")));
        said.push(Ok(format!("{:?}", audited(&db, "settings.mail_set").await)));
        said.push(Ok(logs.text()));
        let shown = run(&db, ANN, &with_key(KEY), "", &[]).await;
        assert_eq!(
            (
                said.iter()
                    .filter(|text| format!("{text:?}").contains(PASSWORD))
                    .count(),
                json(shown)["password"].clone()
            ),
            (0, serde_json::json!("a password is set"))
        );
    }

    #[tokio::test]
    async fn with_no_key_a_password_is_refused_and_settings_without_a_login_are_stored() {
        let db = deployment().await;
        let args = [&SET[..], &["--user", "panel", "--password-stdin"]].concat();
        let refused = run(&db, ANN, &[], PASSWORD, &args).await;
        let stored_then = json(mail(&db, &[]).await);
        mail(&db, &SET).await.unwrap();
        assert_eq!(
            (
                refused,
                stored_then,
                json(mail(&db, &[]).await)["source"].clone()
            ),
            (
                Err(
                    "the deployment has no key (SKALI_SECRET_KEY), so a password cannot be \
                     stored; make one with `skali secret-key new`"
                        .to_string()
                ),
                serde_json::json!({ "source": "none" }),
                serde_json::json!("stored")
            )
        );
    }

    const OTHER_KEY: &str = "AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=";
    const TYPE_AGAIN: &str = "The password was stored with another key. Type it again.";

    /// The state, what a send answers and what the command says is wrong, in
    /// a deployment with these variables.
    async fn read_with(
        db: &TestDb,
        set: &[(String, &str)],
    ) -> (
        Result<MailState, MailError>,
        Option<MailError>,
        serde_json::Value,
    ) {
        let mailer = crate::mail::in_force(db.pool().await, keyed(set).unwrap());
        let sent = mailer
            .send(Mail {
                to: vec!["bo@club.example".to_string()],
                subject: "News".to_string(),
                text: "Hello".to_string(),
                attachments: Vec::new(),
            })
            .await;
        let shown = json(run(db, ANN, set, "", &[]).await);
        (mailer.state().await, sent.err(), shown["problem"].clone())
    }

    fn unreadable() -> (
        Result<MailState, MailError>,
        Option<MailError>,
        serde_json::Value,
    ) {
        (
            Ok(MailState::PasswordUnreadable),
            Some(MailError::NotConfigured),
            serde_json::json!(TYPE_AGAIN),
        )
    }

    #[tokio::test]
    async fn with_another_key_or_none_the_password_is_unreadable() {
        let db = deployment().await;
        set_password(&db, &[]).await.unwrap();
        assert_eq!(
            [
                read_with(&db, &with_key(OTHER_KEY)).await,
                read_with(&db, &[]).await
            ],
            [unreadable(), unreadable()]
        );
    }

    #[tokio::test]
    async fn a_password_does_not_decrypt_for_a_server_it_was_not_stored_for() {
        let db = deployment().await;
        set_password(&db, &[]).await.unwrap();
        // A change to the row that went around the command
        sqlx::query("UPDATE skali.mail_settings SET host = 'smtp.elsewhere.example'")
            .execute(&db.pool().await)
            .await
            .unwrap();
        assert_eq!(read_with(&db, &with_key(KEY)).await, unreadable());
    }

    /// What the newest `settings.mail_set` says became of the password.
    async fn password_audited(db: &TestDb) -> serde_json::Value {
        audited(db, "settings.mail_set").await[0].1["password"].clone()
    }

    #[tokio::test]
    async fn another_server_port_encryption_or_user_without_a_password_clears_it() {
        let db = deployment().await;
        let from = ["--from", "panel@club.example"];
        let host = ["--host", "smtp.club.example"];
        let user = ["--user", "panel"];
        let changes = [
            [
                &["set", "--host", "smtp.elsewhere.example"][..],
                &from,
                &user,
            ]
            .concat(),
            [&["set"][..], &host, &from, &user, &["--port", "2525"]].concat(),
            [&["set"][..], &host, &from, &user, &["--tls", "tls"]].concat(),
            [&["set"][..], &host, &from, &["--user", "other"]].concat(),
            SET.to_vec(),
        ];
        let mut cleared = Vec::new();
        for args in changes {
            set_password(&db, &[]).await.unwrap();
            run(&db, ANN, &with_key(KEY), "", &args).await.unwrap();
            cleared.push((stored_bytes(&db).await, password_audited(&db).await));
        }
        assert_eq!(cleared, vec![(None, serde_json::json!("cleared")); 5]);
    }

    #[tokio::test]
    async fn another_sender_keeps_the_password() {
        let db = deployment().await;
        set_password(&db, &[]).await.unwrap();
        let set = password_audited(&db).await;
        let args = [
            "set",
            "--host",
            "smtp.club.example",
            "--user",
            "panel",
            "--from",
            "board@club.example",
            "--from-name",
            "Example Club",
        ];
        run(&db, ANN, &with_key(KEY), "", &args).await.unwrap();
        assert_eq!(
            (set, password_audited(&db).await, login(&db, KEY).await),
            (
                serde_json::json!("set"),
                serde_json::json!("kept"),
                Some(("panel".to_string(), PASSWORD.to_string()))
            )
        );
    }

    #[tokio::test]
    async fn with_the_password_cleared_from_under_a_user_mail_is_not_set_up() {
        let db = deployment().await;
        set_password(&db, &[]).await.unwrap();
        let args = [&SET[..], &["--user", "panel", "--port", "2525"]].concat();
        run(&db, ANN, &with_key(KEY), "", &args).await.unwrap();
        assert_eq!(
            read_with(&db, &with_key(KEY)).await,
            (
                Ok(MailState::NotConfigured),
                Some(MailError::NotConfigured),
                serde_json::json!("No password is stored. Type it again.")
            )
        );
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
                    "--user goes with a password: give --password-stdin",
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

    /// A module whose tick does this, and keeps what its sends answered.
    fn mailing(url: String, seen: &Arc<Mutex<Vec<String>>>, port: Option<u16>) -> Module {
        let seen = seen.clone();
        Module::new("notes")
            .tile(Tile::new("notes").available_with("notes.read"))
            .permissions([Permission::new("read", Rule::LoggedIn)])
            .tick(move |ctx| {
                let (seen, url) = (seen.clone(), url.clone());
                async move {
                    let news = Mail {
                        to: vec!["bo@club.example".to_string()],
                        subject: "News".to_string(),
                        text: "Hello".to_string(),
                        attachments: Vec::new(),
                    };
                    let answer = |sent: skali_module_api::Sent| match sent {
                        Ok(results) => format!("{:?}", results[0].1),
                        Err(error) => error.to_string(),
                    };
                    let sent = answer(ctx.mail().send(news.clone()).await);
                    seen.lock().unwrap().push(sent);
                    // An admin stores the settings while the tick runs
                    if let Some(port) = port {
                        let pool = sqlx::PgPool::connect(&url).await.unwrap();
                        store(&pool, port).await;
                        let sent = answer(ctx.mail().send(news).await);
                        seen.lock().unwrap().push(sent);
                    }
                    Ok(())
                }
            })
    }

    /// The change that stores an unencrypted server on this machine.
    fn local(port: u16) -> super::MailChange {
        super::MailChange {
            host: "127.0.0.1".to_string(),
            port: Some(port),
            tls: Some("none".to_string()),
            user: None,
            password: None,
            from: "panel@club.example".to_string(),
            from_name: None,
            test_inbox: false,
        }
    }

    /// Stores [`local`] as Ann.
    async fn store(pool: &sqlx::PgPool, port: u16) {
        let ann = store::find_user_id(pool, ANN).await.unwrap().unwrap();
        super::set(pool, &Default::default(), ann, &local(port), None)
            .await
            .unwrap();
    }

    async fn store_as_ann(db: &TestDb, port: u16) {
        store(&db.pool().await, port).await;
    }

    /// What the sends of one `skali tick` answered, with these variables.
    fn tick(db: &TestDb, set: &[(&str, String)], later: Option<u16>) -> (String, Vec<String>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let module = || mailing(db.url(), &seen, later);
        let build = Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let url = db.url();
        let line = ["skali", "tick", "--database-url", url.as_str()];
        let variable = |wanted: &str| {
            set.iter()
                .find(|(name, _)| wanted == format!("SKALI_SMTP_{name}"))
                .map(|(_, value)| value.clone())
        };
        let code = run_from(line, variable, build, vec![module()]);
        let seen = seen.lock().unwrap().clone();
        (format!("{code:?}"), seen)
    }

    /// A migrated database for [`mailing`], with the admin Ann.
    async fn ticking() -> TestDb {
        let db = deployment().await;
        let notes = mailing(db.url(), &Arc::default(), None);
        crate::database::migrate_command(Some(&db.url()), &[notes])
            .await
            .unwrap();
        db
    }

    fn delivered() -> String {
        "Ok(())".to_string()
    }

    #[test]
    fn with_no_deployment_settings_a_send_uses_the_stored_ones() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (db, server) = runtime.block_on(async {
            let (db, server) = (ticking().await, FakeSmtp::accepting().await);
            store_as_ann(&db, server.port).await;
            (db, server)
        });
        let (code, sent) = tick(&db, &[], None);
        assert_eq!(
            (code, sent, server.mails().len()),
            (format!("{:?}", ExitCode::SUCCESS), vec![delivered()], 1)
        );
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
    }

    #[test]
    fn settings_stored_during_a_tick_hold_for_its_next_send() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (db, server) =
            runtime.block_on(async { (ticking().await, FakeSmtp::accepting().await) });
        let (_, sent) = tick(&db, &[], Some(server.port));
        assert_eq!(
            (sent, server.mails().len()),
            (vec!["mail is not configured".to_string(), delivered()], 1)
        );
        runtime.block_on(async { drop(db) });
    }

    /// The deployment's variables for the server on this port.
    fn smtp_variables(port: u16) -> [(&'static str, String); 4] {
        [
            ("HOST", "127.0.0.1".to_string()),
            ("PORT", port.to_string()),
            ("TLS", "none".to_string()),
            ("FROM", "deployment@club.example".to_string()),
        ]
    }

    #[test]
    fn with_deployment_settings_the_stored_ones_are_not_used() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (db, deployment, stored) = runtime.block_on(async {
            let db = ticking().await;
            let deployment = FakeSmtp::accepting().await;
            let stored = FakeSmtp::accepting().await;
            store_as_ann(&db, stored.port).await;
            (db, deployment, stored)
        });
        tick(&db, &smtp_variables(deployment.port), None);
        assert_eq!((deployment.mails().len(), stored.mails().len()), (1, 0));
        runtime.block_on(async { drop(db) });
    }

    #[tokio::test]
    async fn with_deployment_settings_set_and_clear_are_refused() {
        let db = deployment().await;
        let set = [
            ("HOST", "smtp.club.example"),
            ("FROM", "panel@club.example"),
        ];
        let refused = [
            mail_as(&db, ANN, &set, &SET).await,
            mail_as(&db, ANN, &set, &["clear"]).await,
        ];
        let why = "the mail settings are the deployment's (SKALI_SMTP_*), which is where they \
                   are changed";
        assert_eq!(refused, [Err(why.to_string()), Err(why.to_string())]);
    }

    #[tokio::test]
    async fn the_deployment_s_settings_are_shown_as_such_without_the_password() {
        let db = deployment().await;
        let set = [
            ("HOST", "smtp.club.example"),
            ("USER", "panel"),
            ("PASSWORD", "a-password"),
            ("FROM", "panel@club.example"),
        ];
        assert_eq!(
            json(mail_as(&db, ANN, &set, &[]).await),
            serde_json::json!({
                "source": "deployment",
                "host": "smtp.club.example",
                "port": 587,
                "tls": "starttls",
                "user": "panel",
                "password": "a password is set",
                "from": "panel@club.example",
                "from_name": null,
                "test_inbox": false,
            })
        );
    }

    #[tokio::test]
    async fn clear_removes_the_stored_settings() {
        let db = deployment().await;
        mail(&db, &SET).await.unwrap();
        mail(&db, &["clear"]).await.unwrap();
        assert_eq!(
            json(mail(&db, &[]).await),
            serde_json::json!({ "source": "none" })
        );
    }

    /// The entries of this action: who did it and the details.
    async fn audited(db: &TestDb, action: &str) -> Vec<(Option<store::UserId>, serde_json::Value)> {
        let filter = crate::auth::audit::Filter {
            action: Some(action.to_string()),
            limit: 50,
            ..Default::default()
        };
        crate::auth::audit::list(&db.pool().await, &filter)
            .await
            .unwrap()
            .into_iter()
            .map(|entry| (entry.actor_user_id, entry.details))
            .collect()
    }

    async fn ann(db: &TestDb) -> Option<store::UserId> {
        store::find_user_id(&db.pool().await, ANN).await.unwrap()
    }

    #[tokio::test]
    async fn setting_is_audited_with_every_setting_before_and_after() {
        let db = deployment().await;
        mail(&db, &SET).await.unwrap();
        let again = [&SET[..], &["--port", "2525", "--from-name", "Example Club"]].concat();
        mail(&db, &again).await.unwrap();
        let before = serde_json::json!({
            "host": "smtp.club.example",
            "port": 587,
            "tls": "starttls",
            "user": null,
            "from": "panel@club.example",
            "from_name": null,
            "test_inbox": false,
        });
        let mut after = before.clone();
        after["port"] = 2525.into();
        after["from_name"] = "Example Club".into();
        let ann = ann(&db).await;
        let kept = "kept";
        // Newest first
        assert_eq!(
            audited(&db, "settings.mail_set").await,
            vec![
                (
                    ann,
                    serde_json::json!({ "from": before, "to": after, "password": kept })
                ),
                (
                    ann,
                    serde_json::json!({ "from": null, "to": before, "password": kept })
                ),
            ]
        );
    }

    #[tokio::test]
    async fn clearing_is_audited() {
        let db = deployment().await;
        mail(&db, &SET).await.unwrap();
        mail(&db, &["clear"]).await.unwrap();
        assert_eq!(
            audited(&db, "settings.mail_cleared").await,
            vec![(ann(&db).await, serde_json::json!({}))]
        );
    }

    #[tokio::test]
    async fn an_account_that_is_not_an_active_admin_changes_nothing() {
        let db = deployment().await;
        let pool = db.pool().await;
        store::create_or_get_user(&pool, "cy@club.example", None)
            .await
            .unwrap();
        let dee = store::create_or_get_user(&pool, "dee@club.example", None)
            .await
            .unwrap();
        store::set_admin(&pool, dee).await.unwrap();
        store::set_status(&pool, dee, store::Status::Disabled)
            .await
            .unwrap();
        let mut refused = Vec::new();
        for acting in ["cy@club.example", "dee@club.example"] {
            refused.push(mail_as(&db, acting, &[], &SET).await);
        }
        assert_eq!(
            (refused, json(mail(&db, &[]).await)),
            (
                ["cy", "dee"]
                    .map(|who| Err(format!("{who}@club.example is not an admin")))
                    .to_vec(),
                serde_json::json!({ "source": "none" })
            )
        );
    }

    /// What `ctx.mail().state()` reads with these `SKALI_SMTP_*` variables.
    async fn state(db: &TestDb, set: &[(&str, &str)]) -> Result<MailState, MailError> {
        let smtp = crate::config::Smtp::read(|variable| {
            set.iter()
                .find(|(name, _)| variable == format!("SKALI_SMTP_{name}"))
                .map(|(_, value)| value.to_string())
        })
        .unwrap();
        let deployment = super::Deployment { smtp, key: None };
        let mailer = crate::mail::in_force(db.pool().await, deployment);
        mailer.state().await
    }

    const DEPLOYMENT: [(&str, &str); 2] = [
        ("HOST", "smtp.club.example"),
        ("FROM", "panel@club.example"),
    ];

    #[tokio::test]
    async fn the_deployment_marks_its_server_as_a_test_inbox() {
        let db = deployment().await;
        let marked = [&DEPLOYMENT[..], &[("TEST_INBOX", "true")]].concat();
        let unmarked = [&DEPLOYMENT[..], &[("TEST_INBOX", "false")]].concat();
        assert_eq!(
            [
                state(&db, &marked).await,
                state(&db, &unmarked).await,
                state(&db, &DEPLOYMENT).await,
            ],
            [
                Ok(MailState::TestInbox),
                Ok(MailState::Configured),
                Ok(MailState::Configured),
            ]
        );
    }

    #[tokio::test]
    async fn a_stored_setting_marks_the_server_as_a_test_inbox() {
        let db = deployment().await;
        let none = state(&db, &[]).await;
        mail(&db, &SET).await.unwrap();
        let unmarked = state(&db, &[]).await;
        mail(&db, &[&SET[..], &["--test-inbox"]].concat())
            .await
            .unwrap();
        assert_eq!(
            [none, unmarked, state(&db, &[]).await],
            [
                Ok(MailState::NotConfigured),
                Ok(MailState::Configured),
                Ok(MailState::TestInbox),
            ]
        );
    }

    #[tokio::test]
    async fn the_test_inbox_variable_alone_leaves_the_stored_settings_in_force() {
        let db = deployment().await;
        mail(&db, &SET).await.unwrap();
        let alone = [("TEST_INBOX", "true")];
        assert_eq!(state(&db, &alone).await, Ok(MailState::Configured));
    }

    #[test]
    fn a_test_inbox_variable_that_is_not_true_or_false_is_refused() {
        let read = crate::config::Smtp::read(|variable| {
            [&DEPLOYMENT[..], &[("TEST_INBOX", "yes")]]
                .concat()
                .iter()
                .find(|(name, _)| variable == format!("SKALI_SMTP_{name}"))
                .map(|(_, value)| value.to_string())
        });
        assert_eq!(
            read,
            Err("SKALI_SMTP_TEST_INBOX is not true or false".to_string())
        );
    }
}
