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
}
