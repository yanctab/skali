//! What a tick that finds nothing due logs.
//!
//! This test has a test binary of its own, so keep it the only test here.
//! tracing decides once for the whole process whether a log line is wanted,
//! the first time the line is reached. With this test's subscriber, set for
//! one thread, as the only one, the thread that gets there first answers for
//! its own: a test beside this one, with no subscriber, would turn the line
//! off here too.

#[path = "support/crawled.rs"]
mod crawled;
#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use std::io;
use std::sync::{Arc, Mutex};

use crawled::daily_and_weekly_library;

/// The lines logged on this thread.
#[derive(Clone, Default)]
struct Logged(Arc<Mutex<Vec<u8>>>);

impl io::Write for Logged {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(line);
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_tick_with_nothing_due_logs_one_line_saying_so() {
    let logged = Logged::default();
    let writer = logged.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .finish();
    // On one thread, so that the lines are caught
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (_site, app) = daily_and_weekly_library().await;
        let _default = tracing::subscriber::set_default(subscriber);
        app.tick().await.unwrap();
    });
    let logged = String::from_utf8(logged.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<&str> = logged.lines().collect();
    let said = lines.iter().filter(|line| line.contains("nothing was due"));
    assert_eq!(said.count(), 1, "{logged}");
}
