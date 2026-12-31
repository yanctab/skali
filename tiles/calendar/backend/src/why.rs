//! Why a sync changed nothing.

use std::{fmt, io};

use chrono::NaiveDate;
use skali_module_api::serde::{Deserialize, Serialize};

/// A reason, as the log keeps it: a page says it in the reader's language, and
/// [`fmt::Display`] is the English of the command line and the log. None holds
/// the calendar address, which can carry a private key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    crate = "skali_module_api::serde",
    tag = "code",
    rename_all = "snake_case"
)]
pub enum Why {
    /// No connection within 30 seconds.
    ConnectTimedOut,
    /// No answer within 60 seconds.
    TimedOut,
    /// Redirected to an address that is not https, or too many times.
    Redirected,
    AddressNotHttps,
    Unreachable,
    NotFetched,
    /// The file the command was given instead of the address.
    FileNotRead {
        /// Told on the command line and in the log, not kept in the code.
        #[serde(skip)]
        kind: Option<io::ErrorKind>,
    },
    ServerAnswered {
        status: u16,
    },
    TooLarge {
        megabytes: usize,
    },
    NotACalendar,
    NotUtf8,
    /// The database refused the events.
    NotWritten,
    /// More than half of the stored events from `from` on would be deleted.
    WouldDelete {
        deleted: usize,
        stored: usize,
        from: NaiveDate,
    },
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fixed = match *self {
            Why::ConnectTimedOut => "could not connect to the calendar server within 30 seconds",
            Why::TimedOut => "the calendar server did not answer within 60 seconds",
            Why::Redirected => {
                "the calendar address redirects to one that is not https, or more than 5 times"
            }
            Why::AddressNotHttps => "the calendar address is not an https address",
            Why::Unreachable => "could not connect to the calendar server",
            Why::NotFetched => "could not fetch the calendar",
            Why::FileNotRead { kind } => {
                f.write_str("could not read the file")?;
                return match kind {
                    Some(kind) => write!(f, ": {kind}"),
                    None => Ok(()),
                };
            }
            Why::ServerAnswered { status } => {
                return write!(f, "the calendar server answered {status}")
            }
            Why::TooLarge { megabytes } => {
                return write!(f, "the calendar is larger than {megabytes} MB")
            }
            Why::NotACalendar => "the feed is not a calendar, or it is cut off",
            Why::NotUtf8 => "the feed is not UTF-8 text",
            Why::NotWritten => "the events could not be written",
            Why::WouldDelete {
                deleted,
                stored,
                from,
            } => {
                return write!(
                    f,
                    "it would delete {deleted} of the {stored} stored events from {from} on, \
                     which is more than half"
                )
            }
        };
        f.write_str(fixed)
    }
}
