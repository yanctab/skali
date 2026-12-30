//! `skali calendar post render`, run like the program runs it.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::{Datelike, TimeDelta, Utc};
use chrono_tz::Europe::Stockholm;

use skali_module_api::serde_json::json;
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
    let app = common::calendar().await;
    app.admin().await;
    app.set_language("sv").await;
    let feed = dir.file("feed.ics");
    std::fs::write(&feed, FEED).unwrap();
    for command in [
        &[
            "source",
            "add",
            "club",
            "--url",
            "https://calendar.example/feed.ics",
            "--team-suffix",
            "Example Club",
        ][..],
        &["sync", "club", "--file", &feed],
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

/// As a games file has them.
const GAMES: &str = r#"{"games": [
    {"id": 7, "season_id": 1, "source_ref": "a", "kind": "match", "status": "scheduled",
     "team": "P12", "home": "Example Club", "away": "North IF", "series": null,
     "title": "Match: Example Club - North IF", "starts_at": "2098-02-08T10:00:00+01:00",
     "ends_at": "2098-02-08T11:00:00+01:00", "all_day": false,
     "gathers_at": "2098-02-08T09:00:00+01:00", "venue": "Sport Hall"},
    {"id": 8, "status": "scheduled", "team": "F11", "home": "Example Club",
     "away": "South BK", "series": null, "starts_at": "2098-02-09T13:30:00+01:00",
     "all_day": false, "venue": "Sport Hall"},
    {"id": 9, "status": "scheduled", "team": "F11", "home": "Example Club",
     "away": "Next Week IK", "series": null, "starts_at": "2098-02-15T13:30:00+01:00",
     "all_day": false, "venue": "Sport Hall"}
]}"#;

#[test]
fn with_games_the_games_of_the_file_are_drawn_instead_of_the_stored_ones() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        app.admin().await;
        app.set_language("sv").await;
        let games = dir.file("games.json");
        std::fs::write(&games, GAMES).unwrap();
        let out = dir.file("post.png");
        let mut command = render(PNG, &out);
        command.extend(["--games", &games]);

        let text = app.command(ADMIN, &command).await;

        assert_eq!(text.as_deref(), Ok(POST));
    });
}

/// `post render` of the file's games, for the weekend of `date` or, without
/// one, the next weekend.
async fn render_file(games: &str, date: Option<&str>) -> Result<String, String> {
    let dir = Dir::new();
    let app = common::calendar().await;
    app.admin().await;
    app.set_language("sv").await;
    let file = dir.file("games.json");
    std::fs::write(&file, games).unwrap();
    let out = dir.file("post.png");
    let mut command = vec!["post", "render", "--background", PNG, "--out", &out];
    command.extend(["--venues", "sport hall", "--games", &file]);
    if let Some(date) = date {
        command.extend(["--weekend", date]);
    }
    app.command(ADMIN, &command).await
}

#[test]
fn a_wednesday_gives_the_weekend_after_it_and_a_sunday_its_own() {
    run(async {
        let wednesday = render_file(GAMES, Some("2098-02-05")).await;
        let sunday = render_file(GAMES, Some("2098-02-09")).await;

        assert_eq!(
            (wednesday.as_deref(), sunday.as_deref()),
            (Ok(POST), Ok(POST))
        );
    });
}

#[test]
fn without_a_weekend_the_next_one_is_drawn() {
    run(async {
        // No season covers today here, so the weekend is told in Stockholm
        let today = Utc::now().with_timezone(&Stockholm).date_naive();
        let until_saturday = 5 - i64::from(today.weekday().num_days_from_monday());
        let saturday = today + TimeDelta::days(until_saturday);
        let games = format!(
            r#"{{"games": [{{"id": 1, "status": "scheduled", "team": "P12",
                "home": "Example Club", "away": "North IF", "series": null,
                "starts_at": "{saturday}T12:00:00+01:00", "all_day": false,
                "venue": "Sport Hall"}}]}}"#
        );

        let text = render_file(&games, None).await.unwrap();

        assert!(text.contains("12:00 P12 – North IF"), "{text}");
    });
}

#[test]
fn a_jpeg_or_webp_background_is_drawn_on_and_another_file_is_refused() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        app.admin().await;
        let games = dir.file("games.json");
        std::fs::write(&games, GAMES).unwrap();
        let svg = dir.file("background.svg");
        std::fs::write(&svg, r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#).unwrap();
        let out = dir.file("post.png");
        let jpeg = fixture("background.jpg");
        let webp = fixture("background.webp");

        let mut drawn = Vec::new();
        for background in [&jpeg, &webp, &svg] {
            let mut command = render(background, &out);
            command.extend(["--games", &games]);
            let printed = app.command(ADMIN, &command).await;
            drawn.push(printed.map(|_| size_of_png(Path::new(&out))));
        }

        let refused = "the background has to be a PNG, JPEG or WebP picture";
        assert_eq!(
            drawn,
            [Ok((320, 240)), Ok((320, 240)), Err(refused.to_string())]
        );
    });
}

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn a_user_without_the_weekend_posts_actions_may_not_render() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        app.admin().await;
        app.user("bob@club.example").await;
        let out = dir.file("post.png");

        let refused = app.command("bob@club.example", &render(PNG, &out)).await;

        assert_eq!(
            refused,
            Err(
                "bob@club.example may not run `calendar post`: it takes calendar.post.send"
                    .to_string()
            )
        );
    });
}

#[test]
fn without_venues_the_saved_ones_are_used() {
    run(async {
        let dir = Dir::new();
        let app = with_games(&dir).await;
        let admin = app.admin().await;
        let venues = json!({ "home_venues": ["sport hall"] });
        app.send(&admin, "PUT", "/admin/weekend-post/settings", venues)
            .await;
        let out = dir.file("post.png");
        let mut command = vec!["post", "render", "--background", PNG, "--out", &out];
        command.extend(["--weekend", "2098-02-08"]);

        let text = app.command(ADMIN, &command).await;

        assert_eq!(text.as_deref(), Ok(POST));
    });
}

#[test]
fn a_bad_panel_colour_opacity_or_opponent_weight_is_refused() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        app.admin().await;
        let games = dir.file("games.json");
        std::fs::write(&games, GAMES).unwrap();
        let out = dir.file("post.png");

        let mut refused = Vec::new();
        for [option, value] in [
            ["--panel-colour", "black"],
            ["--panel-opacity", "101"],
            ["--panel-opacity", "-1"],
            ["--panel-opacity", "half"],
            ["--opponent-weight", "light"],
        ] {
            let mut command = render(PNG, &out);
            command.extend(["--games", &games, option, value]);
            refused.push(app.command(ADMIN, &command).await.err());
        }

        let opacity = Some("the panel opacity is a number from 0 to 100".to_string());
        assert_eq!(
            refused,
            [
                Some("the panel colour is not a colour: write it like #f4a582".to_string()),
                opacity.clone(),
                opacity.clone(),
                opacity,
                Some("the opponent weight is regular, semibold or bold".to_string()),
            ]
        );
    });
}

#[test]
fn a_row_spacing_outside_90_to_300_or_not_a_whole_number_is_refused() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        app.admin().await;
        let games = dir.file("games.json");
        std::fs::write(&games, GAMES).unwrap();
        let out = dir.file("post.png");

        let mut refused = Vec::new();
        for value in ["89", "50", "301", "-100", "150.5", "wide", "90", "300"] {
            let mut command = render(PNG, &out);
            command.extend(["--games", &games, "--row-spacing", value]);
            refused.push(app.command(ADMIN, &command).await.err());
        }

        let reason = Some("the row spacing is a whole number from 90 to 300".to_string());
        let mut expected = vec![reason; 6];
        expected.extend([None, None]);
        assert_eq!(refused, expected);
    });
}

#[test]
fn a_heading_size_outside_80_to_200_or_not_a_whole_number_is_refused() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        app.admin().await;
        let games = dir.file("games.json");
        std::fs::write(&games, GAMES).unwrap();
        let out = dir.file("post.png");

        let mut refused = Vec::new();
        for value in ["79", "201", "-100", "120.5", "large", "80", "200"] {
            let mut command = render(PNG, &out);
            command.extend(["--games", &games, "--heading-size", value]);
            refused.push(app.command(ADMIN, &command).await.err());
        }

        let reason = Some("the heading size is a whole number from 80 to 200".to_string());
        let mut expected = vec![reason; 5];
        expected.extend([None, None]);
        assert_eq!(refused, expected);
    });
}

#[test]
fn without_template_flags_the_stored_templates_are_used() {
    run(async {
        let dir = Dir::new();
        let app = with_games(&dir).await;
        let admin = app.admin().await;
        let templates = json!({
            "post_template": "Games:\n{days}",
            "line_template": "{team} v {opponent}",
            "day_template": "{weekday}",
        });
        app.send(&admin, "PUT", "/admin/weekend-post/settings", templates)
            .await;
        let out = dir.file("post.png");

        let text = app.command(ADMIN, &render(PNG, &out)).await;

        let expected = "Games:\nlördag\nP12 v North IF\n\nsöndag\nF11 v South BK";
        assert_eq!(text.as_deref(), Ok(expected));
    });
}

#[test]
fn a_bad_area_for_many_games_is_refused_like_a_bad_area() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        app.admin().await;
        let games = dir.file("games.json");
        std::fs::write(&games, GAMES).unwrap();
        let out = dir.file("post.png");

        let mut refused = Vec::new();
        for value in ["60,0,50,100", "0,0,50", "wide", "44,10,52,80"] {
            let mut command = render(PNG, &out);
            command.extend(["--games", &games, "--area-many", value]);
            refused.push(app.command(ADMIN, &command).await.err());
        }

        let reason = Some(
            "the area for many games is left,top,width,height in percent, inside the picture: \
             like 44,10,52,80"
                .to_string(),
        );
        assert_eq!(refused, [reason.clone(), reason.clone(), reason, None]);
    });
}

#[test]
fn auto_adjust_changes_the_picture_and_takes_a_heading_size_of_its_own() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        let admin = app.admin().await;
        // A new look has auto-adjust on
        let off = json!({ "auto_adjust": false });
        app.send(&admin, "PUT", "/admin/weekend-post/look", off)
            .await;
        let games = dir.file("games.json");
        std::fs::write(&games, GAMES).unwrap();
        let out = dir.file("post.png");

        let mut pictures = Vec::new();
        for options in [
            &[][..],
            &["--auto-adjust"],
            &["--auto-adjust", "--heading-size", "120"],
        ] {
            let mut command = render(PNG, &out);
            command.extend(["--games", &games]);
            command.extend(options);
            app.command(ADMIN, &command).await.unwrap();
            pictures.push(std::fs::read(&out).unwrap());
        }

        assert!(pictures[0] != pictures[1] && pictures[1] != pictures[2]);
    });
}

/// Three rows of a team with a long name: as wide as ordinary names get.
fn long_names() -> String {
    let games: Vec<String> = [(1, "10"), (2, "12"), (3, "14")]
        .iter()
        .map(|(id, hour)| {
            format!(
                r#"{{"id": {id}, "status": "scheduled", "team": "Boys 2011 white - Example",
                "home": "Example Club Boys 2011 white - Example",
                "away": "Northern Harbour Basketball Club Yellow", "series": null,
                "starts_at": "2098-02-08T{hour}:00:00+01:00", "all_day": false,
                "venue": "Sport Hall"}}"#
            )
        })
        .collect();
    format!(r#"{{"games": [{}]}}"#, games.join(","))
}

#[test]
fn a_row_too_wide_for_the_area_is_refused_with_its_game_and_drawn_in_a_wider_one() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        app.admin().await;
        let games = dir.file("games.json");
        std::fs::write(&games, long_names()).unwrap();
        let out = dir.file("post.png");
        let drawn_in = |area| {
            let mut args = render(PNG, &out);
            args.extend(["--games", &games, "--area", area]);
            args
        };

        let narrow = app.command(ADMIN, &drawn_in("56,0,44,100")).await;
        let wide = app.command(ADMIN, &drawn_in("50,0,50,100")).await;

        assert_eq!(
            (narrow, wide.is_ok()),
            (
                Err(
                    "the text of Saturday 10:00 Boys 2011 white - Example – Northern Harbour \
                     Basketball Club Yellow is too wide for the area: give a shorter name with \
                     --name 1:away=<name>, untick the game, make the area wider, choose a \
                     narrower font, or leave the club's name off the team with the source's \
                     Team suffix"
                        .to_string()
                ),
                true
            )
        );
    });
}

#[test]
fn with_name_the_row_is_drawn_and_written_with_the_shorter_name() {
    run(async {
        let dir = Dir::new();
        let app = common::calendar().await;
        app.admin().await;
        let games = dir.file("games.json");
        std::fs::write(&games, long_names()).unwrap();
        let out = dir.file("post.png");
        let mut command = render(PNG, &out);
        command.extend(["--games", &games, "--area", "56,0,44,100"]);
        for name in ["1:away=North", "2:away=North", "3:away=North"] {
            command.extend(["--name", name]);
        }

        let text = app.command(ADMIN, &command).await.unwrap();

        assert!(
            text.contains("– North") && !text.contains("Northern Harbour"),
            "{text}"
        );
    });
}

#[test]
fn a_malformed_name_or_one_for_no_row_is_refused() {
    run(async {
        let dir = Dir::new();
        let app = with_games(&dir).await;
        let out = dir.file("post.png");
        let written = "--name is written <row>:home=<name> or <row>:away=<name>";

        for (name, why) in [
            ("North", written),
            ("1=North", written),
            ("1:side=North", written),
            (":home=North", written),
            ("1:home= ", "a name in --name is 1 to 60 characters"),
            ("999:home=North", "--name: there is no row 999 in the post"),
        ] {
            let mut command = render(PNG, &out);
            command.extend(["--name", name]);

            let refused = app.command(ADMIN, &command).await;

            assert_eq!(refused, Err(why.to_string()), "{name}");
        }
    });
}

#[test]
fn a_teams_calendar_colour_does_not_colour_the_post() {
    run(async {
        let dir = Dir::new();
        let app = with_games(&dir).await;
        let admin = app.admin().await;
        let drawn = |name: &str| {
            let out = dir.file(name);
            let app = &app;
            async move {
                app.command(ADMIN, &render(PNG, &out)).await.unwrap();
                std::fs::read(out).unwrap()
            }
        };
        let before = drawn("before.png").await;

        let recoloured = json!({ "team": "P12", "colour": 7 });
        let answer = app
            .send(&admin, "PUT", "/admin/teams/colour", recoloured)
            .await;

        assert_eq!(answer.status, 204, "{}", answer.body);
        assert!(drawn("after.png").await == before, "the post changed");
    });
}
