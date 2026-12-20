//! Logging is set up once, here. Tiles just use `tracing::info!` etc.
//!
//! Logs always go to stderr, so stdout stays clean for command output.
//! `SKALI_LOG_FORMAT` is `pretty` (default) or `json`; `SKALI_LOG` is the
//! level filter, for example `info` or `info,hello=debug`.

use tracing_subscriber::EnvFilter;

pub fn init() {
    let filter = std::env::var("SKALI_LOG")
        .ok()
        .and_then(|value| EnvFilter::try_new(value).ok())
        .unwrap_or_else(|| EnvFilter::new("info"));

    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr);

    let json = std::env::var("SKALI_LOG_FORMAT").is_ok_and(|format| format == "json");
    // A second init (for example in tests) keeps the first subscriber.
    let _ = if json {
        builder.json().try_init()
    } else {
        builder.try_init()
    };
}
