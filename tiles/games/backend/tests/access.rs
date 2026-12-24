//! The read API: who may call it and what it answers, through skali's real
//! router. The games are those of the made-up feed, stored by a sync.

use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Answer, Caller, TestApp};

const ADMIN: &str = "admin@club.example";
const FEED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/example-club.ics"
);

/// A game that starts late at night UTC, which in Sweden is the day after.
const NIGHT: &str = "BEGIN:VEVENT
UID:night@calendar.example
SUMMARY:Match: Example Club - Night Club // P12 Example Club
DTSTART:20980830T223000Z
END:VEVENT
END:VCALENDAR";

/// Makes the season and syncs it from the feed at `file`.
async fn synced(app: &TestApp, half: &str, year: &str, name: &str, file: &str) {
    let commands: [&[&str]; 3] = [
        &["seasons", "add", "--half", half, "--year", year],
        &[
            "seasons",
            "set-source",
            name,
            "--url",
            "https://calendar.example/feed.ics?key=private-key",
            "--team-suffix",
            "Example Club",
            "--cup-word",
            "cup",
            "--cup-word",
            "träffen",
        ],
        &["sync", name, "--file", file],
    ];
    for command in commands {
        app.command(ADMIN, command).await.unwrap();
    }
}

/// The app with the autumn of 2098 and the spring of 2099 synced.
async fn with_games() -> TestApp {
    let app = TestApp::new(tile_games::module()).await;
    app.admin().await;
    let feed = std::fs::read_to_string(FEED).unwrap();
    let file = std::env::temp_dir().join(format!(
        "skali-games-{}-{:?}.ics",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&file, feed.replace("END:VCALENDAR", NIGHT)).unwrap();
    let file = file.to_str().unwrap();
    synced(&app, "autumn", "2098", "HT-98", file).await;
    synced(&app, "spring", "2099", "VT-99", file).await;
    std::fs::remove_file(file).unwrap();
    app
}

/// The days of the games that `query` lists, in the order they are answered.
async fn days(app: &TestApp, caller: &Caller, query: &str) -> Vec<String> {
    let answer = app.get(caller, &format!("/games{query}")).await;
    assert_eq!(answer.status, 200, "{query}: {}", answer.body);
    answer.body["games"]
        .as_array()
        .unwrap()
        .iter()
        .map(|game| game["starts_at"].as_str().unwrap()[..10].to_string())
        .collect()
}

#[test]
fn games_are_listed_in_time_order_and_the_filters_combine() {
    run(async {
        let app = with_games().await;
        let admin = app.admin().await;
        let all = days(&app, &admin, "").await;
        let combined = "?season=HT-98&team=F11&from=2098-08-17&to=2098-09-06&status=scheduled";
        let combined = days(&app, &admin, combined).await;
        let cancelled = days(&app, &admin, "?status=cancelled").await;
        let spring = days(&app, &admin, "?season=VT-99&team=&from=").await;
        let nobody = days(&app, &admin, "?team=Q99").await;
        assert_eq!(
            (all, combined, cancelled, spring, nobody),
            (
                [
                    "2098-08-16",
                    "2098-08-17",
                    "2098-08-23",
                    "2098-08-31",
                    "2098-09-06",
                    "2098-11-02",
                    "2099-04-18"
                ]
                .map(String::from)
                .to_vec(),
                vec!["2098-09-06".into()],
                vec!["2098-08-17".into()],
                vec!["2099-04-18".into()],
                Vec::<String>::new()
            )
        );
    });
}

#[test]
fn the_team_filter_ignores_case() {
    run(async {
        let app = with_games().await;
        let admin = app.admin().await;
        let lower = days(&app, &admin, "?team=p12").await;
        let upper = days(&app, &admin, "?team=P12").await;
        assert!(!upper.is_empty());
        assert_eq!(lower, upper);
    });
}

/// `from` and `to` are whole days in the season's timezone, both included,
/// and a game is on every day from its start to its end.
#[test]
fn from_and_to_take_every_game_that_is_on_one_of_their_days() {
    run(async {
        let app = with_games().await;
        let admin = app.admin().await;
        // The cup is all day on 23 and 24 August
        let second_day = days(&app, &admin, "?from=2098-08-24&to=2098-08-24").await;
        let after = days(&app, &admin, "?from=2098-08-25&to=2098-08-30").await;
        // 22:30 UTC on 30 August is 31 August in Sweden
        let night = days(&app, &admin, "?from=2098-08-31&to=2098-08-31").await;
        assert_eq!(
            (second_day, after, night),
            (
                vec!["2098-08-23".to_string()],
                Vec::new(),
                vec!["2098-08-31".to_string()]
            )
        );
    });
}

#[test]
fn a_filter_that_cannot_be_read_and_an_unknown_season_are_refused_with_a_reason() {
    run(async {
        let app = with_games().await;
        let admin = app.admin().await;
        let mut refusals = Vec::new();
        for query in [
            "from=tomorrow",
            "to=2098-02-30",
            "from=-5000-01-01",
            "status=moved",
            "season=HT-97",
            "team=F11&team=P12",
        ] {
            let answer = app.get(&admin, &format!("/games?{query}")).await;
            refusals.push(refused(answer));
        }
        assert_eq!(
            refusals,
            [
                (400, json!("date_invalid")),
                (400, json!("date_invalid")),
                (400, json!("date_invalid")),
                (400, json!("status_invalid")),
                (404, json!("season_unknown")),
                (400, json!("query_invalid")),
            ]
        );
    });
}

/// Other tiles rely on these fields: nothing of the source or the sync.
#[test]
fn a_game_is_answered_with_what_a_reader_needs() {
    run(async {
        let app = with_games().await;
        let admin = app.admin().await;
        let answer = app.get(&admin, "/games?season=HT-98").await;
        let game = &answer.body["games"][0];
        assert_eq!(
            *game,
            json!({
                "id": game["id"],
                "season_id": game["season_id"],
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
            })
        );
    });
}

fn refused(answer: Answer) -> (u16, Value) {
    (answer.status, answer.body["reason"].clone())
}

#[test]
fn seasons_are_answered_with_id_name_and_dates_and_nothing_of_source_or_sync() {
    run(async {
        let app = with_games().await;
        let admin = app.admin().await;
        let answer = app.get(&admin, "/seasons").await;
        let id = |index: usize| answer.body["seasons"][index]["id"].clone();
        assert_eq!(
            (answer.status, &answer.body),
            (
                200,
                &json!({ "seasons": [
                    { "id": id(0), "name": "VT-99",
                      "starts_on": "2099-01-01", "ends_on": "2099-06-30" },
                    { "id": id(1), "name": "HT-98",
                      "starts_on": "2098-07-01", "ends_on": "2098-12-31" },
                ] })
            )
        );
    });
}

/// The status of every route of the module for `caller`.
async fn statuses(app: &TestApp, caller: &Caller) -> Vec<u16> {
    let season = json!({ "half": "autumn", "year": 2097, "name": "HT-97" });
    let source = json!({ "kind": "svenskalag", "url": "https://calendar.example/feed.ics" });
    let dates = json!({ "dates": [] });
    let sync = json!({ "confirm": false });
    let mut statuses = Vec::new();
    for (method, path, body) in [
        ("GET", "/games", None),
        ("GET", "/seasons", None),
        ("GET", "/admin/seasons", None),
        ("GET", "/admin/seasons/defaults?half=spring&year=2098", None),
        ("POST", "/admin/seasons", Some(season)),
        ("PUT", "/admin/seasons/1/source", Some(source)),
        ("PUT", "/admin/seasons/1/dates", Some(dates)),
        ("GET", "/sync/seasons", None),
        ("POST", "/sync/seasons/1", Some(sync)),
        ("GET", "/sync/seasons/1", None),
        ("DELETE", "/admin/seasons/1", None),
    ] {
        let answer = match body {
            Some(body) => app.send(caller, method, path, body).await,
            None if method == "GET" => app.get(caller, path).await,
            None => app.send(caller, method, path, json!(null)).await,
        };
        statuses.push(answer.status);
    }
    statuses
}

#[test]
fn a_user_with_the_tile_games_reads_and_is_refused_everything_else() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let bob = app.user("bob@club.example").await;
        app.grant_to_user("games", "bob@club.example").await;
        assert_eq!(
            statuses(&app, &bob).await,
            [200, 200, 403, 403, 403, 403, 403, 403, 403, 403, 403]
        );
    });
}

#[test]
fn a_user_with_the_tile_games_sync_is_refused_every_configure_route() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let sam = app.user("sam@club.example").await;
        app.grant_to_user("games-sync", "sam@club.example").await;
        // No season 1 yet: the sync and its status are let in, and find none
        assert_eq!(
            statuses(&app, &sam).await,
            [403, 403, 403, 403, 403, 403, 403, 200, 404, 404, 403]
        );
    });
}

#[test]
fn without_a_grant_a_user_gets_403_and_a_visitor_401() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let bob = app.user("bob@club.example").await;
        let visitor = app.anonymous();
        let read = |statuses: Vec<u16>| statuses[..2].to_vec();
        assert_eq!(
            (
                read(statuses(&app, &bob).await),
                read(statuses(&app, &visitor).await)
            ),
            (vec![403, 403], vec![401, 401])
        );
    });
}

#[test]
fn a_visitor_reads_the_games_and_seasons_once_the_tile_is_public() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.grant_to_public("games").await;
        let visitor = app.anonymous();
        assert_eq!(statuses(&app, &visitor).await[..2], [200, 200]);
    });
}

#[test]
fn a_public_grant_of_the_other_tiles_opens_nothing() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.grant_to_public("games-admin").await;
        app.grant_to_public("games-sync").await;
        let visitor = app.anonymous();
        assert_eq!(statuses(&app, &visitor).await, [401; 11]);
    });
}

#[test]
fn the_games_command_takes_read_and_the_other_commands_do_not() {
    run(async {
        let app = with_games().await;
        app.user("bob@club.example").await;
        app.grant_to_user("games", "bob@club.example").await;
        let listed = app
            .command("bob@club.example", &["games", "HT-98", "--team", "F11"])
            .await;
        let runs = app.command("bob@club.example", &["runs", "HT-98"]).await;
        assert_eq!(
            (listed.map(|text| text.lines().count()), runs),
            (
                Ok(3),
                Err("bob@club.example may not run `games runs`: \
                     it takes games.runs.read"
                    .to_string())
            )
        );
    });
}

/// Both panel configs of this repo place the tile without a visibility, so
/// it has its own: shown, and locked for those who may not use it.
#[test]
fn the_game_schedule_is_in_both_panel_configs_and_locked_without_a_grant() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let bob = app.user("bob@club.example").await;
        let panel = app.panel(&bob).await;
        let tile = &panel.body["sections"][0]["tiles"][0];
        let placed = [
            include_str!("../../../../panel-demo.json"),
            include_str!("../../../../panel-skali.json"),
        ]
        .map(|config| config.contains(r#"{ "id": "games" }"#));
        assert_eq!(
            (&tile["id"], &tile["state"], placed),
            (&json!("games"), &json!("not_permitted"), [true, true])
        );
    });
}

#[test]
fn the_weekend_post_has_a_grant_of_its_own() {
    run(async {
        const WEEKEND: &str = "/weekend-post/weekend";
        let app = TestApp::new(tile_games::module()).await;
        let bob = app.user("bob@club.example").await;
        let visitor = app.anonymous();
        let ungranted = [
            refused(app.get(&visitor, WEEKEND).await),
            refused(app.get(&bob, WEEKEND).await),
        ];
        app.grant_to_user("games", "bob@club.example").await;
        let with_games = app.get(&bob, WEEKEND).await.status;
        app.grant_to_public("weekend-post").await;
        let public = app.get(&visitor, WEEKEND).await.status;
        let games = app.get(&visitor, "/games").await.status;
        assert_eq!(
            (ungranted, with_games, public, games),
            (
                [(401, json!("login_required")), (403, json!("forbidden"))],
                403,
                200,
                401
            )
        );
    });
}

#[test]
fn the_weekend_post_takes_games_post_and_is_in_both_panel_configs() {
    let module = tile_games::module();
    let tile = module.tiles.iter().find(|tile| tile.id == "weekend-post");
    let placed = [
        include_str!("../../../../panel-demo.json"),
        include_str!("../../../../panel-skali.json"),
    ]
    .map(|config| config.contains(r#"{ "id": "weekend-post" }"#));
    assert_eq!(
        (
            tile.and_then(|tile| tile.available_with.as_deref()),
            placed
        ),
        (Some("games.post"), [true, true])
    );
}
