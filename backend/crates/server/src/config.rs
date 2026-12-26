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
}

impl Smtp {
    /// The settings in the `SKALI_SMTP_*` variables, as `variable` reads
    /// them; `None` when not one is set.
    pub fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Option<Smtp>, String> {
        let set = |name: &str| variable(name).filter(|value| !value.is_empty());
        let (Some(host), Some(from)) = (set("SKALI_SMTP_HOST"), set("SKALI_SMTP_FROM")) else {
            return Ok(None);
        };
        let port = match set("SKALI_SMTP_PORT") {
            Some(port) => port
                .parse()
                .map_err(|_| "SKALI_SMTP_PORT is not a port number")?,
            None => 587,
        };
        let login = set("SKALI_SMTP_USER")
            .zip(set("SKALI_SMTP_PASSWORD"))
            .map(|(user, password)| Login { user, password });
        let security = match set("SKALI_SMTP_TLS").as_deref() {
            None | Some("starttls") => Security::StartTls(login),
            Some("tls") => Security::Tls(login),
            Some("none") => Security::None,
            Some(_) => return Err("SKALI_SMTP_TLS is not none, starttls or tls".to_string()),
        };
        Ok(Some(Smtp {
            host,
            port,
            security,
            from,
            from_name: set("SKALI_SMTP_FROM_NAME"),
        }))
    }
}

/// How the connection is protected. Only an encrypted one carries a login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Security {
    None,
    StartTls(Option<Login>),
    Tls(Option<Login>),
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
        let smtp = read(&[("HOST", "mail.club.example"), ("FROM", "panel@club.example")]);
        assert_eq!(
            smtp,
            Ok(Some(Smtp {
                host: "mail.club.example".to_string(),
                port: 587,
                security: Security::StartTls(None),
                from: "panel@club.example".to_string(),
                from_name: None,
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
            }))
        );
    }
}
