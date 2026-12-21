//! Settings of a running deployment that the program needs beyond the database.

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
}

impl Config {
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
