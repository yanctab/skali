//! Settings of a running deployment that the program needs beyond the database.

use std::net::{IpAddr, SocketAddr};

use axum::http::{HeaderMap, HeaderName};

/// Whether this is a developer's machine or a deployment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Environment {
    Development,
    Production,
}

#[derive(Debug, Clone)]
pub struct Config {
    /// The deployment's address, used to build links.
    pub public_url: String,
    pub environment: Environment,
    /// The header that carries the client's address when behind a proxy;
    /// when unset the socket peer is the client and headers are ignored.
    pub client_ip_header: Option<HeaderName>,
}

impl Config {
    /// The address of the client: the first address in the configured
    /// header, else the socket peer.
    pub fn client_ip(&self, headers: &HeaderMap, peer: SocketAddr) -> IpAddr {
        self.client_ip_header
            .as_ref()
            .and_then(|name| headers.get(name))
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(',').next())
            .and_then(|first| first.trim().parse().ok())
            .unwrap_or_else(|| peer.ip())
    }

    /// Whether the session cookie gets the `Secure` attribute: always,
    /// except when the public URL is localhost or 127.0.0.1.
    pub fn cookie_secure(&self) -> bool {
        let host = self
            .public_url
            .split_once("://")
            .map_or(self.public_url.as_str(), |(_, rest)| rest)
            .split('/')
            .next()
            .unwrap_or("");
        let host = host.rsplit_once(':').map_or(host, |(host, _)| host);
        host != "localhost" && host != "127.0.0.1"
    }
}

/// The SMTP server a deployment sends its mail through (ADR 0031).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Smtp {
    pub host: String,
    pub port: u16,
    pub security: Security,
    /// The address every mail is from, and answered to.
    pub from: String,
    pub from_name: Option<String>,
    /// The server keeps the mail for someone to read, and delivers none.
    pub test_inbox: bool,
}

impl Smtp {
    /// The settings in the `SKALI_SMTP_*` variables, as `variable` reads
    /// them; `None` when not one is set. An empty variable is not set. Settings
    /// that are only partly filled in are refused, with what is missing.
    /// `SKALI_SMTP_TEST_INBOX` only says something of the others: alone it
    /// sets nothing up.
    pub fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Option<Smtp>, String> {
        let set =
            |name: &str| variable(&format!("SKALI_SMTP_{name}")).filter(|value| !value.is_empty());
        let names = [
            "HOST",
            "PORT",
            "TLS",
            "USER",
            "PASSWORD",
            "FROM",
            "FROM_NAME",
        ];
        if names.iter().all(|name| set(name).is_none()) {
            return Ok(None);
        }
        let port = set("PORT").map(|port| port.parse());
        let test_inbox = match set("TEST_INBOX").as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => return Err("SKALI_SMTP_TEST_INBOX is not true or false".to_string()),
        };
        let parts = Parts {
            test_inbox,
            host: set("HOST"),
            port: port
                .transpose()
                .map_err(|_| "SKALI_SMTP_PORT is not a port number")?,
            tls: set("TLS"),
            user: set("USER"),
            password: set("PASSWORD"),
            from: set("FROM"),
            from_name: set("FROM_NAME"),
        };
        Smtp::from_parts(parts).map(Some).map_err(|why| {
            let partly = |why: &str| format!("mail is only partly configured: {why}");
            match why {
                Unusable::NoHost => partly("SKALI_SMTP_HOST is missing"),
                Unusable::NoSender => partly("SKALI_SMTP_FROM is missing"),
                Unusable::NoHostNorSender => {
                    partly("SKALI_SMTP_HOST and SKALI_SMTP_FROM are missing")
                }
                Unusable::NoPassword => partly("SKALI_SMTP_PASSWORD is missing"),
                Unusable::NoUser => partly("SKALI_SMTP_USER is missing"),
                Unusable::BadSender => {
                    "SKALI_SMTP_FROM is not one bare address, as name@domain".to_string()
                }
                Unusable::UnencryptedLogin => {
                    "SKALI_SMTP_TLS is none, and a user or password is never sent unencrypted: \
                     leave out SKALI_SMTP_USER and SKALI_SMTP_PASSWORD, or use starttls or tls"
                        .to_string()
                }
                Unusable::UnknownTls => "SKALI_SMTP_TLS is not none, starttls or tls".to_string(),
            }
        })
    }

    /// The settings these parts make, by the rules that hold wherever they
    /// come from.
    pub(crate) fn from_parts(parts: Parts) -> Result<Smtp, Unusable> {
        let (host, from) = match (parts.host, parts.from) {
            (Some(host), Some(from)) => (host, from),
            (None, Some(_)) => return Err(Unusable::NoHost),
            (Some(_), None) => return Err(Unusable::NoSender),
            (None, None) => return Err(Unusable::NoHostNorSender),
        };
        if !skali_module_api::well_formed_address(&from) {
            return Err(Unusable::BadSender);
        }
        let has_login = parts.user.is_some() || parts.password.is_some();
        let login = || match (parts.user, parts.password) {
            (Some(user), Some(password)) => Ok(Some(Login { user, password })),
            (None, None) => Ok(None),
            (Some(_), None) => Err(Unusable::NoPassword),
            (None, Some(_)) => Err(Unusable::NoUser),
        };
        let security = match parts.tls.as_deref() {
            None | Some("starttls") => Security::StartTls(login()?),
            Some("tls") => Security::Tls(login()?),
            Some("none") if has_login => return Err(Unusable::UnencryptedLogin),
            Some("none") => Security::None,
            Some(_) => return Err(Unusable::UnknownTls),
        };
        Ok(Smtp {
            host,
            port: parts.port.unwrap_or(587),
            security,
            from,
            from_name: parts.from_name,
            test_inbox: parts.test_inbox,
        })
    }
}

/// What mail settings are made of, as given: by the variables or by an admin.
pub(crate) struct Parts {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub tls: Option<String>,
    pub user: Option<String>,
    pub password: Option<String>,
    pub from: Option<String>,
    pub from_name: Option<String>,
    pub test_inbox: bool,
}

/// Why [`Parts`] make no settings; each caller says it in its own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unusable {
    NoHost,
    NoSender,
    NoHostNorSender,
    BadSender,
    NoPassword,
    NoUser,
    UnencryptedLogin,
    UnknownTls,
}

/// How the connection is protected. Only an encrypted one carries a login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Security {
    None,
    StartTls(Option<Login>),
    Tls(Option<Login>),
}

impl Security {
    pub(crate) fn login(&self) -> Option<&Login> {
        match self {
            Security::None => None,
            Security::StartTls(login) | Security::Tls(login) => login.as_ref(),
        }
    }

    /// The name it is set by.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Security::None => "none",
            Security::StartTls(_) => "starttls",
            Security::Tls(_) => "tls",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Login {
    pub user: String,
    pub password: String,
}

/// The password is left out, so that settings can be printed.
impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Login")
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(header: Option<&str>) -> Config {
        Config {
            public_url: "https://club.example".to_string(),
            environment: Environment::Production,
            client_ip_header: header.map(|h| h.parse().unwrap()),
        }
    }

    #[test]
    fn the_configured_header_gives_the_first_address_in_it() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "198.51.100.9, 10.0.0.1".parse().unwrap());
        let peer: SocketAddr = "10.0.0.1:4000".parse().unwrap();
        assert_eq!(
            config(Some("X-Forwarded-For")).client_ip(&headers, peer),
            "198.51.100.9".parse::<IpAddr>().unwrap()
        );
    }

    /// What [`Smtp::read`] makes of these variables, each `SKALI_SMTP_<name>`.
    fn read(set: &[(&str, &str)]) -> Result<Option<Smtp>, String> {
        Smtp::read(|variable| {
            set.iter()
                .find(|(name, _)| variable == format!("SKALI_SMTP_{name}"))
                .map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn with_no_tls_mode_or_port_skali_uses_starttls_on_587() {
        let smtp = read(&[
            ("HOST", "mail.club.example"),
            ("FROM", "panel@club.example"),
        ]);
        assert_eq!(
            smtp,
            Ok(Some(Smtp {
                host: "mail.club.example".to_string(),
                port: 587,
                security: Security::StartTls(None),
                from: "panel@club.example".to_string(),
                from_name: None,
                test_inbox: false,
            }))
        );
    }

    #[test]
    fn every_setting_is_read_from_its_variable() {
        let smtp = read(&[
            ("HOST", "mail.club.example"),
            ("PORT", "465"),
            ("TLS", "tls"),
            ("USER", "panel"),
            ("PASSWORD", "a-password"),
            ("FROM", "panel@club.example"),
            ("FROM_NAME", "Example Club"),
        ]);
        assert_eq!(
            smtp,
            Ok(Some(Smtp {
                host: "mail.club.example".to_string(),
                port: 465,
                security: Security::Tls(Some(Login {
                    user: "panel".to_string(),
                    password: "a-password".to_string(),
                })),
                from: "panel@club.example".to_string(),
                from_name: Some("Example Club".to_string()),
                test_inbox: false,
            }))
        );
    }

    const HOST: (&str, &str) = ("HOST", "mail.club.example");
    const FROM: (&str, &str) = ("FROM", "panel@club.example");

    fn refused(why: &str) -> Result<Option<Smtp>, String> {
        Err(format!("mail is only partly configured: {why}"))
    }

    #[test]
    fn with_nothing_set_mail_is_not_configured() {
        assert_eq!(read(&[("HOST", ""), ("FROM", "")]), Ok(None));
    }

    #[test]
    fn a_host_with_no_sender_address_is_refused() {
        assert_eq!(read(&[HOST]), refused("SKALI_SMTP_FROM is missing"));
    }

    #[test]
    fn a_sender_address_with_no_host_is_refused() {
        assert_eq!(read(&[FROM]), refused("SKALI_SMTP_HOST is missing"));
    }

    #[test]
    fn a_port_alone_is_refused_with_both_missing_names() {
        assert_eq!(
            read(&[("PORT", "25")]),
            refused("SKALI_SMTP_HOST and SKALI_SMTP_FROM are missing")
        );
    }

    #[test]
    fn a_sender_address_that_is_not_well_formed_is_refused_by_name() {
        assert_eq!(
            read(&[HOST, ("FROM", "Example Club <panel@club.example>")]),
            Err("SKALI_SMTP_FROM is not one bare address, as name@domain".to_string())
        );
    }

    #[test]
    fn a_user_with_no_password_is_refused() {
        assert_eq!(
            read(&[HOST, FROM, ("USER", "panel")]),
            refused("SKALI_SMTP_PASSWORD is missing")
        );
    }

    #[test]
    fn a_password_with_no_user_is_refused() {
        assert_eq!(
            read(&[HOST, FROM, ("PASSWORD", "a-password")]),
            refused("SKALI_SMTP_USER is missing")
        );
    }

    #[test]
    fn a_user_or_password_without_encryption_is_refused() {
        let why = "SKALI_SMTP_TLS is none, and a user or password is never sent \
                   unencrypted: leave out SKALI_SMTP_USER and SKALI_SMTP_PASSWORD, \
                   or use starttls or tls";
        let none = ("TLS", "none");
        assert_eq!(
            [
                read(&[HOST, FROM, none, ("USER", "panel")]),
                read(&[HOST, FROM, none, ("PASSWORD", "a-password")]),
            ],
            [Err(why.to_string()), Err(why.to_string()),]
        );
    }
}
