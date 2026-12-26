//! What the integration tests of the calendar share.

use skali_module_api::serde_json::{json, Value};
use skali_testing::{Caller, TestApp};

pub const ADMIN: &str = "admin@club.example";
/// Nothing listens there, and it holds a key that must not be shown.
pub const URL: &str = "https://127.0.0.1:1/feed.ics?key=private-key";

/// The calendar with the module's tiles, and its admin.
pub async fn app() -> (TestApp, Caller) {
    let app = TestApp::new(tile_calendar::module()).await;
    let admin = app.admin().await;
    (app, admin)
}

/// A source as the form sends it.
#[allow(dead_code)] // Not every test binary sends one
pub fn source(name: &str) -> Value {
    json!({ "name": name, "kind": "svenskalag", "url": URL })
}

/// A calendar file; `with` gives one with a match in August 2098 for each uid.
pub struct Feed(pub std::path::PathBuf);

impl Feed {
    #[allow(dead_code)] // Not every test binary uses it
    pub fn with(uids: &[&str]) -> Feed {
        let events: String = uids
            .iter()
            .map(|uid| {
                format!(
                    "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:Match // F11\n\
                     DTSTART:20980810T100000\nDESCRIPTION:Words of Kim Example\nEND:VEVENT\n"
                )
            })
            .collect();
        Feed::of(&events)
    }

    /// A calendar file with these `VEVENT`s.
    pub fn of(events: &str) -> Feed {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let file =
            std::env::temp_dir().join(format!("skali-calendar-{}-{count}.ics", std::process::id()));
        std::fs::write(&file, format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n")).unwrap();
        Feed(file)
    }

    pub fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
