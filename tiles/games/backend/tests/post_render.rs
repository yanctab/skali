//! `skali games post render`, run like the program runs it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use skali_testing::{run, TestApp};

const ADMIN: &str = "admin@club.example";

/// A background of 320 by 240.
const PNG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/background.png");

/// Saturday 8 and Sunday 9 February 2098, far enough ahead to be synced
/// whenever the test runs.
const FEED: &str = "BEGIN:VCALENDAR
BEGIN:VEVENT
UID:one
SUMMARY:Match: Example Club - North IF // P12 Example Club
DTSTART;TZID=Europe/Stockholm:20980208T100000
LOCATION:Sport Hall
END:VEVENT
BEGIN:VEVENT
UID:two
SUMMARY:Match: Example Club - South BK // F11 Example Club
DTSTART;TZID=Europe/Stockholm:20980209T133000
LOCATION:Sport Hall
END:VEVENT
END:VCALENDAR
";

const POST: &str = "🏀 Helgens hemmamatcher! 🏀\n\n\
    Lördag 8 feb\n10:00 P12 – North IF\n\n\
    Söndag 9 feb\n13:30 F11 – South BK\n\n\
    Kom och heja! 📣";

/// A new directory of its own, removed when dropped.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("post-render-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Dir(path)
    }

    fn file(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An app with an admin and the games of the feed stored.
async fn with_games(dir: &Dir) -> TestApp {
    let app = TestApp::new(tile_games::module()).await;
    app.admin().await;
    let feed = dir.file("feed.ics");
    std::fs::write(&feed, FEED).unwrap();
    for command in [
        &["seasons", "add", "--half", "spring", "--year", "2098"][..],
        &[
            "seasons",
            "set-source",
            "VT-98",
            "--url",
            "https://calendar.example/feed.ics",
            "--team-suffix",
            "Example Club",
        ],
        &["sync", "VT-98", "--file", &feed],
    ] {
        app.command(ADMIN, command).await.unwrap();
    }
    app
}

/// `post render` of that weekend onto `background`, to `out`.
fn render<'a>(background: &'a str, out: &'a str) -> Vec<&'a str> {
    vec![
        "post",
        "render",
        "--background",
        background,
        "--out",
        out,
        "--venues",
        "sport hall",
        "--weekend",
        "2098-02-08",
    ]
}

/// Width and height of a PNG, from its header.
fn size_of_png(path: &Path) -> (u32, u32) {
    let bytes = std::fs::read(path).unwrap();
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "not a PNG");
    let number = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    (number(16), number(20))
}

#[test]
fn the_stored_games_are_drawn_on_the_background_and_the_post_is_printed() {
    run(async {
        let dir = Dir::new();
        let app = with_games(&dir).await;
        let out = dir.file("post.png");

        let text = app.command(ADMIN, &render(PNG, &out)).await.unwrap();

        assert_eq!(
            (text.as_str(), size_of_png(Path::new(&out))),
            (POST, (320, 240))
        );
    });
}
