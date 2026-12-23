//! The `skali games ...` commands, run like the program runs them.

use skali_module_api::{serde_json, sqlx};
use skali_testing::{json, run, TestApp};

const ADMIN: &str = "admin@club.example";

const ADD_AUTUMN: [&str; 6] = ["seasons", "add", "--half", "autumn", "--year", "2027"];

#[test]
fn an_added_season_gets_its_default_name_and_is_listed_as_text_and_json() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        let spring = [
            "seasons",
            "add",
            "--half",
            "spring",
            "--year",
            "2028",
            "--name",
            "Cup spring",
        ];
        app.command(ADMIN, &spring).await.unwrap();
        let text = app.command(ADMIN, &["seasons", "list"]).await.unwrap();
        let printed = app
            .command(ADMIN, &["seasons", "list", "--json"])
            .await
            .unwrap();
        let listed: serde_json::Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(
            (text.as_str(), &listed["seasons"][1]),
            (
                "Cup spring  2028-01-01 to 2028-06-30\nHT-27  2027-07-01 to 2027-12-31",
                &json!({
                    "id": listed["seasons"][1]["id"],
                    "name": "HT-27",
                    "half": "autumn",
                    "year": 2027,
                    "starts_on": "2027-07-01",
                    "ends_on": "2027-12-31",
                    "source": null,
                    // What is planned depends on the day the test runs
                    "sync_dates": listed["seasons"][1]["sync_dates"],
                    "games": 0,
                })
            )
        );
    });
}

#[test]
fn an_unknown_email_and_a_user_without_the_permission_are_refused_and_add_nothing() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        app.user("bob@club.example").await;
        let unknown = app.command("nobody@club.example", &ADD_AUTUMN).await;
        let bob = app.command("bob@club.example", &ADD_AUTUMN).await;
        let seasons = app.command(ADMIN, &["seasons", "list"]).await;
        assert_eq!(
            (unknown, bob, seasons),
            (
                Err("nobody@club.example is not an active account".to_string()),
                Err("bob@club.example may not run `games seasons`: \
                     it takes games.configure"
                    .to_string()),
                Ok(String::new())
            )
        );
    });
}

#[test]
fn a_season_added_by_command_has_the_audit_entry_of_one_made_by_the_route() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let season = json!({ "half": "spring", "year": 2028, "name": "VT-28" });
        app.send(&admin, "POST", "/admin/seasons", season).await;
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        // Everything but the target's id, which is each season's own
        let entries: Vec<String> = sqlx::query_scalar(
            "SELECT json_build_array(a.action, a.actor_kind, a.actor_user_id, a.target_kind,
                                     s.name IS NOT NULL, a.details, a.ip)::text
             FROM skali.audit_log a
             LEFT JOIN games.season s ON s.id::text = a.target_id
             ORDER BY a.id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!((entries.len(), &entries[0]), (2, &entries[1]));
    });
}

const URL: &str = "webcal://calendar.example/feed.ics?key=private-key";

/// `seasons set-source HT-27` with more arguments.
fn set_source<'a>(more: &[&'a str]) -> Vec<&'a str> {
    [&["seasons", "set-source", "HT-27"], more].concat()
}

#[test]
fn set_source_stores_what_the_route_stores_and_refuses_what_it_refuses() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        let all = [
            "--url",
            URL,
            "--team-suffix",
            "- Example Club",
            "--cup-word",
            "Cup",
            "--cup-word",
            "Summer games",
        ];
        app.command(ADMIN, &set_source(&all)).await.unwrap();
        let http = ["--url", "http://calendar.example/?key=private-key"];
        let http = app.command(ADMIN, &set_source(&http)).await;
        let zone = ["--url", URL, "--timezone", "Europe/Nowhere"];
        let zone = app.command(ADMIN, &set_source(&zone)).await;
        let stored = app.get(&admin, "/admin/seasons").await;
        assert_eq!(
            (&stored.body["seasons"][0]["source"], http, zone),
            (
                &json!({
                    "kind": "svenskalag",
                    "url": "https://calendar.example/feed.ics?key=private-key",
                    "team_suffix": "- Example Club",
                    "cup_words": ["Cup", "Summer games"],
                    "timezone": "Europe/Stockholm",
                }),
                Err("the calendar address has to start with https:// or webcal://".to_string()),
                Err("that timezone is not known: write it like Europe/Stockholm".to_string()),
            )
        );
    });
}

#[test]
fn what_is_typed_wrong_or_printed_does_not_show_the_address() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        let typed: [&[&str]; 8] = [
            // Stored, and then printed
            &["seasons", "set-source", "HT-27", "--url", URL],
            &["seasons", "set-source", "HT-27", "--url", URL, "--json"],
            &["seasons", "list", "--json"],
            // Wrong ways to give it
            &["seasons", "set-source", "HT-27", URL],
            &["seasons", "set-source", URL, "--url", URL],
            &["seasons", "set-source", "HT-27", "--urll", URL],
            &["seasons", "set-source", "HT-27", "--url", URL, URL],
            &[
                "seasons",
                "set-source",
                "HT-27",
                "--timezone",
                URL,
                "--url",
                URL,
            ],
        ];
        for args in typed {
            let said = app.command(ADMIN, args).await;
            let said = said.unwrap_or_else(|error| error);
            assert!(!said.contains("private-key"), "{args:?} says {said}");
        }
    });
}

#[test]
fn set_dates_stores_what_the_route_stores_and_refuses_what_it_refuses() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        app.user("bob@club.example").await;
        // Far ahead, so that the dates it starts with do not depend on today
        let add = ["seasons", "add", "--half", "autumn", "--year", "2098"];
        app.command(ADMIN, &add).await.unwrap();
        let set = |dates: &[&'static str]| [&["seasons", "set-dates", "HT-98"], dates].concat();
        let said = app
            .command(ADMIN, &set(&["2098-09-01", "2098-06-15"]))
            .await;
        let twice = app
            .command(ADMIN, &set(&["2098-08-01", "2098-08-01"]))
            .await;
        let bob = app.command("bob@club.example", &set(&["--none"])).await;
        let neither = app.command(ADMIN, &set(&[])).await;
        let both = app.command(ADMIN, &set(&["2098-08-01", "--none"])).await;
        let stored = app.get(&admin, "/admin/seasons").await;
        let none = app.command(ADMIN, &set(&["--none"])).await;
        assert_eq!(
            (
                said,
                twice,
                bob,
                neither,
                both,
                &stored.body["seasons"][0]["sync_dates"],
                none
            ),
            (
                Ok("HT-98  2098-07-01 to 2098-12-31  sync dates: 2098-06-15, 2098-09-01".into()),
                Err("the same date is given twice".to_string()),
                Err("bob@club.example may not run `games seasons`: \
                     it takes games.configure"
                    .to_string()),
                Err("give the dates, or --none to remove every planned date".to_string()),
                Err("--none cannot be combined with dates".to_string()),
                &json!([
                    { "date": "2098-06-15", "status": "planned" },
                    { "date": "2098-09-01", "status": "planned" },
                ]),
                Ok("HT-98  2098-07-01 to 2098-12-31  sync dates: none".into())
            )
        );
    });
}

const FEED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/example-club.ics"
);

/// A season far ahead, as the fixture's events are, with its source set.
async fn season_of_the_fixture(app: &TestApp) {
    let add = ["seasons", "add", "--half", "autumn", "--year", "2098"];
    app.command(ADMIN, &add).await.unwrap();
    let source = [
        "seasons",
        "set-source",
        "HT-98",
        "--url",
        URL,
        "--team-suffix",
        "Example Club",
        "--cup-word",
        "cup",
        "--cup-word",
        "träffen",
    ];
    app.command(ADMIN, &source).await.unwrap();
}

/// Every row the module or the audit log holds.
async fn stored(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT to_json(s)::text FROM games.season s
         UNION ALL SELECT to_json(p)::text FROM games.planned_sync p
         UNION ALL SELECT to_json(a)::text FROM skali.audit_log a
         UNION ALL SELECT to_json(g)::text FROM games.game g
         UNION ALL SELECT to_json(r)::text FROM games.run r",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

#[test]
fn a_dry_run_prints_the_games_as_text_and_json_and_writes_nothing() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        let before = stored(&app).await;
        let sync = ["sync", "HT-98", "--file", FEED, "--dry-run"];
        let text = app.command(ADMIN, &sync).await.unwrap();
        let printed = app
            .command(ADMIN, &[&sync[..], &["--json"]].concat())
            .await
            .unwrap();
        let printed: serde_json::Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(
            (
                text.as_str(),
                &printed["season"],
                &printed["added"][0],
                stored(&app).await
            ),
            (
                "HT-98: a sync would add 5, update 0, cancel 0 and delete 0, on the days \
                 2098-07-01 to 2098-12-31. A dry run: nothing is written.\n\
                 To add:\n\
                 2098-08-16 10:00-11:30  match  P12  Example Club - Visiting Club (Autumn series), \
                 gathers 09:15, at Example Field, pitch 2\n\
                 2098-08-17 14:00-15:00  match  F11  Neighbour Club - Example Club (Autumn series)  \
                 CANCELLED\n\
                 2098-08-23 to 2098-08-24, all day  cup  P12  Example Summer Cup\n\
                 2098-09-06, all day  cup  F11  HÖSTTRÄFFEN\n\
                 2098-11-02 18:30-19:30  match  F11  Example Club - Northern Club, gathers 17:45\n\
                 Skipped, though the title says a game:\n\
                 \x20 2098-09-13  Match: Example Club - Southern Club (Autumn series): \
                 no team after //\n\
                 Not taken as games, by title:\n\
                 \x20 1 x Träning // P12 Example Club\n\
                 Left out: 1 event that is not a game, 1 game on other days.",
                &json!("HT-98"),
                &json!({
                    "source_ref": "match-1@calendar.example",
                    "kind": "match",
                    "status": "scheduled",
                    "team": "P12",
                    "home": "Example Club",
                    "away": "Visiting Club",
                    "series": "Autumn series",
                    "title": "Match: Example Club - Visiting Club (Autumn series)",
                    "starts_at": "2098-08-16T10:00:00+02:00",
                    "ends_at": "2098-08-16T11:30:00+02:00",
                    "all_day": false,
                    "gathers_at": "2098-08-16T09:15:00+02:00",
                    "venue": "Example Field, pitch 2",
                }),
                before
            )
        );
    });
}

#[test]
fn a_feed_that_cannot_be_read_and_a_season_without_a_source_are_refused_clearly() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        let add = ["seasons", "add", "--half", "spring", "--year", "2098"];
        app.command(ADMIN, &add).await.unwrap();
        let sync = |season: &'static str, file: &'static str| {
            let app = &app;
            async move {
                let args = ["sync", season, "--file", file, "--dry-run"];
                app.command(ADMIN, &args).await.unwrap_err()
            }
        };
        assert_eq!(
            (
                sync("HT-98", concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).await,
                sync("HT-98", "no-such-file.ics").await,
                // An address in place of the file is not repeated
                sync("HT-98", URL).await,
                sync("VT-98", FEED).await,
                sync("HT-99", FEED).await,
            ),
            (
                "the feed is not a calendar, or it is cut off".into(),
                "could not read the file: entity not found".into(),
                "could not read the file: entity not found".into(),
                "that season has no source: set it with `games seasons set-source`".into(),
                "no season has that name".into(),
            )
        );
    });
}

#[test]
fn what_sync_is_typed_wrong_does_not_show_the_address() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        let typed: [&[&str]; 9] = [
            &["games", "HT-98", URL],
            &["games", URL],
            &["runs", "HT-98", URL],
            &["runs", URL],
            &["sync", "HT-98", URL],
            &["sync", URL, "--file", FEED, "--dry-run"],
            &["sync", "HT-98", "--url", URL],
            &["sync", "HT-98", "--file", FEED, URL, "--dry-run"],
            &["sync", "HT-98", "--file", FEED, "--dry-run", "--json"],
        ];
        for args in typed {
            let said = app.command(ADMIN, args).await;
            let said = said.unwrap_or_else(|error| error);
            assert!(!said.contains("private-key"), "{args:?} says {said}");
        }
    });
}

#[test]
fn a_sync_stores_the_games_says_what_it_did_and_is_audited_with_the_user_id() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        let said = app.command(ADMIN, &["sync", "HT-98", "--file", FEED]).await;
        let audited: (i64, String) = sqlx::query_as(
            "SELECT count(*) OVER (), a.details::text
             FROM skali.audit_log a
             JOIN games.run r ON a.details->>'run' = r.id::text
             WHERE a.action = 'games.season.synced' AND a.actor_user_id = r.actor_user_id",
        )
        .fetch_one(app.db())
        .await
        .unwrap();
        let audited_details: serde_json::Value = serde_json::from_str(&audited.1).unwrap();
        assert_eq!(
            (said, audited.0, &audited_details["result"]),
            (
                Ok("HT-98: synced: 5 added, 0 updated, 0 cancelled, 0 deleted.".to_string()),
                1,
                &json!("ok")
            )
        );
    });
}

#[test]
fn without_a_file_sync_fetches_the_calendar_for_a_user_with_games_sync() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        // Nothing listens there
        let unreachable = [
            "seasons",
            "set-source",
            "HT-98",
            "--url",
            "https://127.0.0.1:1/",
        ];
        app.command(ADMIN, &unreachable).await.unwrap();
        app.user("sam@club.example").await;
        app.grant_to_user("games-sync", "sam@club.example").await;
        let dry = app
            .command("sam@club.example", &["sync", "HT-98", "--dry-run"])
            .await;
        let sync = app.command("sam@club.example", &["sync", "HT-98"]).await;
        let runs = app.command("sam@club.example", &["runs", "HT-98"]).await;
        assert_eq!(
            (dry, sync, runs),
            (
                Err("could not connect to the calendar server".to_string()),
                Err("HT-98: failed, nothing is changed: \
                     could not connect to the calendar server"
                    .to_string()),
                Err("sam@club.example may not run `games runs`: \
                     it takes games.configure"
                    .to_string())
            )
        );
    });
}

/// The fixture changed: the first match moved, the first cup cancelled, the
/// second one gone and a match added. It is saved in the temporary folder.
fn changed_feed(name: &str) -> String {
    let feed = std::fs::read_to_string(FEED).unwrap();
    let cup = "UID:cup-2@calendar.example";
    let feed = feed
        .replace("Stockholm:20980816T1", "Stockholm:20980830T1")
        .replace(
            "UID:cup-1@calendar.example",
            "UID:cup-1@calendar.example\nSTATUS:CANCELLED",
        )
        .replace(cup, "UID:gone")
        .replace("SUMMARY:HÖSTTRÄFFEN", "SUMMARY:Träning")
        .replace(
            "END:VCALENDAR",
            "BEGIN:VEVENT\nUID:new\nSUMMARY:Match // F11 Example Club\n\
             DTSTART:20981201T100000\nEND:VEVENT\nEND:VCALENDAR",
        );
    let file = format!("skali-games-{name}-{}.ics", std::process::id());
    let path = std::env::temp_dir().join(file);
    std::fs::write(&path, feed).unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn a_dry_run_prints_what_a_sync_would_change_of_the_stored_games_and_writes_nothing() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        app.command(ADMIN, &["sync", "HT-98", "--file", FEED])
            .await
            .unwrap();
        let before = stored(&app).await;
        let feed = changed_feed("dry-run");
        let empty = format!("{feed}.empty");
        std::fs::write(&empty, "BEGIN:VCALENDAR\nEND:VCALENDAR\n").unwrap();
        let sync = ["sync", "HT-98", "--file", &feed, "--dry-run"];
        let text = app.command(ADMIN, &sync).await.unwrap();
        let stops = ["sync", "HT-98", "--file", &empty, "--dry-run"];
        let stops_said = app.command(ADMIN, &stops).await.unwrap();
        let confirmed = app
            .command(ADMIN, &[&stops[..], &["--confirm", "--json"]].concat())
            .await
            .unwrap();
        let confirmed: serde_json::Value = serde_json::from_str(&confirmed).unwrap();
        std::fs::remove_file(&feed).unwrap();
        std::fs::remove_file(&empty).unwrap();
        let line = |start: &str| text.lines().skip_while(|line| *line != start).nth(1);
        assert_eq!(
            (
                text.lines().next().unwrap(),
                [line("To add:"), line("To update:"), line("To cancel:"), line("To delete:")],
                text.contains("would stop"),
                stops_said.contains(
                    "A sync would stop and change nothing: it would delete 5 of the 5 stored games"
                ),
                (&confirmed["would_stop"], confirmed["deleted"].as_array().unwrap().len()),
                stored(&app).await
            ),
            (
                "HT-98: a sync would add 1, update 1, cancel 1 and delete 1, on the days \
                 2098-07-01 to 2098-12-31. A dry run: nothing is written.",
                [
                    Some("2098-12-01 10:00-11:00  match  F11  Match"),
                    Some(
                        "2098-08-30 10:00-11:30  match  P12  Example Club - Visiting Club \
                         (Autumn series), gathers 09:15, at Example Field, pitch 2"
                    ),
                    Some("2098-08-23 to 2098-08-24, all day  cup  P12  Example Summer Cup  CANCELLED"),
                    Some("2098-09-06, all day  cup  F11  HÖSTTRÄFFEN"),
                ],
                false,
                true,
                (&serde_json::Value::Null, 5),
                before
            )
        );
    });
}

#[test]
fn the_stored_games_are_printed_as_text_and_json_and_by_team() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        app.command(ADMIN, &["sync", "HT-98", "--file", FEED])
            .await
            .unwrap();
        let team = ["games", "HT-98", "--team", "P12"];
        let text = app.command(ADMIN, &team).await.unwrap();
        let printed = app
            .command(ADMIN, &["games", "HT-98", "--json"])
            .await
            .unwrap();
        let printed: serde_json::Value = serde_json::from_str(&printed).unwrap();
        let first = &printed["games"][0];
        assert_eq!(
            (
                text.as_str(),
                printed["games"].as_array().unwrap().len(),
                first["id"].is_i64(),
                &first["source_ref"],
                &first["starts_at"]
            ),
            (
                "2098-08-16 10:00-11:30  match  P12  Example Club - Visiting Club (Autumn series), \
                 gathers 09:15, at Example Field, pitch 2\n\
                 2098-08-23 to 2098-08-24, all day  cup  P12  Example Summer Cup",
                5,
                true,
                &json!("match-1@calendar.example"),
                &json!("2098-08-16T10:00:00+02:00")
            )
        );
    });
}

#[test]
fn every_run_is_logged_with_who_when_how_it_ended_and_its_counts() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        let admin: i64 = sqlx::query_scalar("SELECT id FROM skali.users WHERE email = $1")
            .bind(ADMIN)
            .fetch_one(app.db())
            .await
            .unwrap();
        app.command(ADMIN, &["sync", "HT-98", "--file", FEED])
            .await
            .unwrap();
        let failed = app
            .command(ADMIN, &["sync", "HT-98", "--file", "no-such-file.ics"])
            .await
            .unwrap_err();
        let text = app.command(ADMIN, &["runs", "HT-98"]).await.unwrap();
        let printed = app
            .command(ADMIN, &["runs", "HT-98", "--json"])
            .await
            .unwrap();
        let printed: serde_json::Value = serde_json::from_str(&printed).unwrap();
        let (latest, first) = (&printed["runs"][0], &printed["runs"][1]);
        let time = |run: &serde_json::Value, key: &str| {
            run[key].as_str().expect("a time is given").to_string()
        };
        // Each line starts with the date and time
        let said: Vec<&str> = text.lines().map(|line| &line[18..]).collect();
        assert_eq!(
            (
                failed.as_str(),
                said,
                time(first, "started_at") <= time(first, "finished_at"),
                first,
                (&latest["result"], &latest["error"])
            ),
            (
                "HT-98: failed, nothing is changed: could not read the file: entity not found",
                vec![
                    format!(
                        "cli by user {admin}  failed: could not read the file: entity not found"
                    )
                    .as_str(),
                    format!("cli by user {admin}  ok: 5 added, 0 updated, 0 cancelled, 0 deleted")
                        .as_str(),
                ],
                true,
                &json!({
                    "id": first["id"],
                    "trigger": "cli",
                    "actor_user_id": admin,
                    "started_at": first["started_at"],
                    "finished_at": first["finished_at"],
                    "result": "ok",
                    "added": 5,
                    "updated": 0,
                    "cancelled": 0,
                    "deleted": 0,
                    "error": null,
                }),
                (
                    &json!("failed"),
                    &json!("could not read the file: entity not found")
                )
            )
        );
    });
}

#[test]
fn a_dry_run_lists_the_titles_it_did_not_recognise_and_stores_none_of_them() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        let event = |title: &str| {
            format!("BEGIN:VEVENT\nSUMMARY:{title}\nDTSTART:20980901T180000\nEND:VEVENT\n")
        };
        let feed = [
            "BEGIN:VCALENDAR\n".to_string(),
            event("Training"),
            event("Example Club P12 - Visitors"),
            event("Training"),
            event("Meeting webcal://calendar.example/?key=private-key"),
            "END:VCALENDAR\n".to_string(),
        ]
        .concat();
        let file = format!("skali-games-titles-{}.ics", std::process::id());
        let path = std::env::temp_dir().join(file);
        std::fs::write(&path, feed).unwrap();
        let path = path.to_str().unwrap();
        let sync = ["sync", "HT-98", "--file", path];
        let text = app
            .command(ADMIN, &[&sync[..], &["--dry-run"]].concat())
            .await
            .unwrap();
        let printed = app
            .command(ADMIN, &[&sync[..], &["--dry-run", "--json"]].concat())
            .await
            .unwrap();
        let printed: serde_json::Value = serde_json::from_str(&printed).unwrap();
        app.command(ADMIN, &sync).await.unwrap();
        std::fs::remove_file(path).unwrap();
        let games = app.command(ADMIN, &["games", "HT-98"]).await;
        assert_eq!(
            (
                text.split_once("Not taken as games, by title:\n")
                    .map(|(_, titles)| titles),
                &printed["unrecognised"],
                games
            ),
            (
                Some(
                    "  1 x Example Club P12 - Visitors\n\
                     \x20 1 x Meeting\n\
                     \x20 2 x Training\n\
                     Left out: 4 events that are not games, 0 games on other days."
                ),
                &json!([
                    { "title": "Example Club P12 - Visitors", "count": 1 },
                    { "title": "Meeting", "count": 1 },
                    { "title": "Training", "count": 2 },
                ]),
                Ok(String::new())
            )
        );
    });
}

/// The seasons as the settings page gets them.
async fn admin_seasons(app: &TestApp) -> Vec<serde_json::Value> {
    let admin = app.admin().await;
    let answer = app.get(&admin, "/admin/seasons").await;
    answer.body["seasons"].as_array().expect("seasons").clone()
}

#[test]
fn each_season_is_listed_with_how_many_games_it_stores_however_old() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        app.command(ADMIN, &["sync", "HT-98", "--file", FEED])
            .await
            .unwrap();
        // One from long before the window, which no sync can make by itself
        sqlx::query(
            "UPDATE games.game SET starts_at = '2000-01-01', ends_at = '2000-01-01',
                 gathers_at = '2000-01-01' WHERE source_ref = 'match-1@calendar.example'",
        )
        .execute(app.db())
        .await
        .unwrap();
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        let listed: Vec<serde_json::Value> = admin_seasons(&app)
            .await
            .iter()
            .map(|season| json!([season["name"], season["games"]]))
            .collect();
        assert_eq!(listed, [json!(["HT-98", 5]), json!(["HT-27", 0])]);
    });
}

/// Deletes the season of that name as an admin on the settings page does.
async fn delete_season(app: &TestApp, name: &str) -> (u16, serde_json::Value) {
    let seasons = admin_seasons(app).await;
    let season = seasons.iter().find(|season| season["name"] == name);
    let id = season.expect("the season")["id"].clone();
    let admin = app.admin().await;
    let path = format!("/admin/seasons/{id}");
    let answer = app.send(&admin, "DELETE", &path, json!(null)).await;
    (answer.status, answer.body)
}

/// Whose each season, planned date, game and run is, by the season's name.
async fn rows(app: &TestApp) -> Vec<(String, String, i64)> {
    sqlx::query_as(
        "SELECT s.name, t.kind, count(*) FROM (
             SELECT id AS season_id, 'season' AS kind FROM games.season
             UNION ALL SELECT season_id, 'date' FROM games.planned_sync
             UNION ALL SELECT season_id, 'game' FROM games.game
             UNION ALL SELECT season_id, 'run' FROM games.run
         ) t LEFT JOIN games.season s ON s.id = t.season_id
         GROUP BY s.name, t.kind ORDER BY s.name, t.kind",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

#[test]
fn deleting_a_season_removes_its_games_runs_and_dates_and_no_other_seasons() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        let other = [
            "seasons",
            "set-source",
            "HT-27",
            "--url",
            URL,
            "--team-suffix",
            "Example Club",
        ];
        app.command(ADMIN, &other).await.unwrap();
        for season in ["HT-98", "HT-27"] {
            // HT-27 takes none of the fixture's games, and logs its run
            app.command(ADMIN, &["sync", season, "--file", FEED])
                .await
                .unwrap();
        }
        let others = |rows: Vec<(String, String, i64)>| {
            rows.into_iter()
                .filter(|row| row.0 == "HT-27")
                .collect::<Vec<_>>()
        };
        let before = others(rows(&app).await);
        let (status, _) = delete_season(&app, "HT-98").await;
        // A row left without a season would have no name, and not decode
        assert_eq!((status, rows(&app).await), (204, before));
    });
}

#[test]
fn deleting_takes_configure_and_an_unknown_season_is_not_found() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        let id = admin_seasons(&app).await[0]["id"].clone();
        let path = format!("/admin/seasons/{id}");
        let mut refused = Vec::new();
        for (email, tile) in [
            ("sam@club.example", "games-sync"),
            ("bob@club.example", "games"),
        ] {
            let user = app.user(email).await;
            app.grant_to_user(tile, email).await;
            let route = app.send(&user, "DELETE", &path, json!(null)).await;
            let command = ["seasons", "remove", "HT-27", "--yes"];
            let command = app.command(email, &command).await;
            refused.push((route.status, command.unwrap_err()));
        }
        let admin = app.admin().await;
        let unknown = app
            .send(&admin, "DELETE", "/admin/seasons/999", json!(null))
            .await;
        let said =
            |email: &str| format!("{email} may not run `games seasons`: it takes games.configure");
        assert_eq!(
            (
                refused,
                unknown.status,
                unknown.body,
                admin_seasons(&app).await.len()
            ),
            (
                vec![
                    (403, said("sam@club.example")),
                    (403, said("bob@club.example"))
                ],
                404,
                json!({ "reason": "season_unknown" }),
                1
            )
        );
    });
}

#[test]
fn seasons_remove_says_how_many_games_would_go_and_deletes_only_with_yes() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        app.command(ADMIN, &["sync", "HT-98", "--file", FEED])
            .await
            .unwrap();
        let before = stored(&app).await;
        let asked = app.command(ADMIN, &["seasons", "remove", "HT-98"]).await;
        let kept = stored(&app).await == before;
        let done = app
            .command(ADMIN, &["seasons", "remove", "HT-98", "--yes"])
            .await;
        let left = app.command(ADMIN, &["seasons", "list"]).await;
        assert_eq!(
            (asked, kept, done, left),
            (
                Err(
                    "HT-98: nothing is deleted. Removing it deletes the season with its \
                     5 stored games, its sync dates and its run log, for good. Run it \
                     again with --yes if that is right."
                        .to_string()
                ),
                true,
                Ok("HT-98: removed, with 5 stored games.".to_string()),
                Ok(String::new())
            )
        );
    });
}

#[test]
fn a_deletion_is_audited_with_the_season_its_name_and_its_number_of_games() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        season_of_the_fixture(&app).await;
        app.command(ADMIN, &["sync", "HT-98", "--file", FEED])
            .await
            .unwrap();
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        let ids: Vec<serde_json::Value> = admin_seasons(&app)
            .await
            .iter()
            .map(|season| season["id"].clone())
            .collect();
        // Neither of these deletes anything
        let _ = app.command(ADMIN, &["seasons", "remove", "HT-98"]).await;
        let admin = app.admin().await;
        app.send(&admin, "DELETE", "/admin/seasons/999", json!(null))
            .await;
        delete_season(&app, "HT-98").await;
        app.command(ADMIN, &["seasons", "remove", "HT-27", "--yes"])
            .await
            .unwrap();
        let entries: Vec<(Option<String>, Option<String>, String)> = sqlx::query_as(
            "SELECT target_kind, target_id, details::text FROM skali.audit_log
             WHERE action = 'games.season.deleted' ORDER BY id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        let entries: Vec<serde_json::Value> = entries
            .into_iter()
            .map(|(kind, id, details)| {
                let details: serde_json::Value = serde_json::from_str(&details).unwrap();
                json!([kind, id, details])
            })
            .collect();
        assert_eq!(
            entries,
            [
                json!(["season", ids[0].to_string(), { "name": "HT-98", "games": 5 }]),
                json!(["season", ids[1].to_string(), { "name": "HT-27", "games": 0 }]),
            ]
        );
    });
}
