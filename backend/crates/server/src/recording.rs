//! Records what a test logs; tiles use it through `skali-testing`.
//!
//! tracing decides once for the whole process whether a log line is wanted,
//! the first time the line is reached. With a subscriber set for one test's
//! thread only, a test without one could get there first and turn the line
//! off for everyone. So one subscriber is set for the whole process, wanting
//! every line, and it keeps the lines of the threads that are recording.

use std::cell::RefCell;
use std::io;
use std::marker::PhantomData;
use std::sync::Once;

thread_local! {
    /// The lines of this thread, while it records.
    static LINES: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// What this thread has logged since [`record_logs`], until dropped.
pub struct Logs(
    // Not `Send`: the lines are the thread's own
    PhantomData<*const ()>,
);

impl Logs {
    /// The lines so far, each a JSON object.
    pub fn text(&self) -> String {
        LINES.with_borrow(|lines| {
            String::from_utf8_lossy(lines.as_deref().unwrap_or_default()).into_owned()
        })
    }
}

impl Drop for Logs {
    fn drop(&mut self) {
        LINES.set(None);
    }
}

struct Line;

impl io::Write for Line {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        LINES.with_borrow_mut(|lines| {
            if let Some(lines) = lines {
                lines.extend_from_slice(bytes);
            }
        });
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Starts recording every line this thread logs, at every level, also from
/// libraries that log through `log`. A test that reads log lines calls this
/// and never `tracing::subscriber::set_default`. Lines logged on other
/// threads are not kept, so run what is recorded on a current-thread
/// runtime.
pub fn record_logs() -> Logs {
    static SET_UP: Once = Once::new();
    SET_UP.call_once(|| {
        tracing_subscriber::fmt()
            .json()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(|| Line)
            .try_init()
            .expect("a test sets up no logging of its own");
        // For a line reached while the subscriber was being set
        tracing::callsite::rebuild_interest_cache();
    });
    LINES.set(Some(Vec::new()));
    Logs(PhantomData)
}
