//! Reading the HTML of the club's website without a word of it to the logs.

use tracing::subscriber::{with_default, NoSubscriber};

/// Runs `read`, which parses a page or looks through it, with no log: below
/// `info` the parser and the selectors write what they see there, phone
/// numbers, email addresses and names of players with it.
pub fn quietly<T>(read: impl FnOnce() -> T) -> T {
    with_default(NoSubscriber::default(), read)
}
