//! What the calendar's readers get, through the real router.

mod common;

use common::{app, Feed, ADMIN, URL};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

const MEMBER: &str = "member@club.example";

fn vevent(uid: &str, summary: &str, start: &str, end: &str) -> String {
    format!(
        "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:{summary}\nDTSTART:{start}\nDTEND:{end}\nEND:VEVENT\n"
    )
}

/// The calendar with events of 2098 and 2099: a spring practice, an autumn
/// match, a club event, a cup over New Year and, added by hand, an event of P9.
async fn with_events() -> (TestApp, Caller) {
    let (app, admin) = app().await;
    let events = [
        vevent("a", "Träning // P12", "20980301T180000", "20980301T190000"),
        vevent(
            "b",
            "Match: A - B // F11",
            "20980816T100000",
            "20980816T110000",
        ),
        vevent("c", "Open court // ", "20980901T100000", "20980901T110000"),
        vevent(
            "d",
            "Winter cup // P12",
            "20981230T100000",
            "20990102T150000",
        ),
    ]
    .concat();
    let feed = Feed::of(&events);
    let add = ["source", "add", "club", "--url", URL, "--cup-word", "cup"];
    app.command(ADMIN, &add).await.unwrap();
    app.command(ADMIN, &["sync", "club", "--file", feed.path()])
        .await
        .unwrap();
    // Nothing adds an event by hand yet
    sqlx::query(
        "INSERT INTO calendar.event (origin, kind, status, team, title, starts_at, ends_at,
             all_day, gathers_at, venue, description)
         VALUES ('manual', 'event', 'scheduled', 'P9', 'Photo day', '2098-09-02T08:00Z',
             '2098-09-02T09:00Z', false, '2098-09-02T08:00Z', '', '')",
    )
    .execute(app.db())
    .await
    .unwrap();
    (app, admin)
}

/// The titles `GET /events` gives for the query, in its order.
async fn titles(app: &TestApp, caller: &Caller, query: &str) -> Vec<String> {
    let answer = app.get(caller, &format!("/events?{query}")).await;
    assert_eq!(answer.status, 200, "{query}: {}", answer.body);
    let events = answer.body["events"].as_array().unwrap().iter();
    events
        .map(|event| event["title"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_club_calendar_is_locked_until_it_is_granted() {
    run(async {
        let (app, _) = app().await;
        let (member, visitor) = (app.user(MEMBER).await, app.anonymous());
        let locked = (
            app.get(&member, "/events").await.status,
            app.get(&visitor, "/events").await.status,
        );
        app.grant_to_public("calendar").await;
        let granted = (
            app.get(&member, "/events").await.status,
            app.get(&visitor, "/events").await.status,
        );
        assert_eq!((locked, granted), ((403, 401), (200, 200)));
    });
}

#[test]
fn events_are_filtered_by_what_is_asked() {
    run(async {
        let (app, admin) = with_events().await;
        let asked = [
            "team=p12&team=f11",
            "team=P9&club=false",
            "kind=match&kind=cup",
            "origin=manual",
            "origin=svenskalag&club=false",
            "from=2098-08-16&to=2098-09-01",
            "from=2099-01-01",
            "season=VT-98",
            "season=HT-98&kind=practice",
            "season=VT-99",
        ];
        let mut given = Vec::new();
        for query in asked {
            given.push(titles(&app, &admin, query).await.join(", "));
        }
        assert_eq!(
            given,
            [
                // Club events come along with the teams unless left out
                "Träning, Match: A - B, Open court, Winter cup",
                "Photo day",
                "Match: A - B, Winter cup",
                "Photo day",
                "Träning, Match: A - B, Winter cup",
                "Match: A - B, Open court",
                "Winter cup",
                "Träning",
                "",
                "Winter cup",
            ]
        );
    });
}

#[test]
fn every_event_carries_its_id_and_origin() {
    run(async {
        let (app, admin) = with_events().await;
        let answer = app
            .get(&admin, "/events?from=2098-09-01&to=2098-09-02")
            .await;
        let events = answer.body["events"].as_array().unwrap();
        let carried: Vec<(bool, &Value)> = events
            .iter()
            .map(|event| (event["id"].is_i64(), &event["origin"]))
            .collect();
        assert_eq!(
            format!("{carried:?}"),
            r#"[(true, String("svenskalag")), (true, String("manual"))]"#
        );
    });
}

#[test]
fn a_filter_that_cannot_be_read_is_refused() {
    run(async {
        let (app, admin) = with_events().await;
        let mut refused = Vec::new();
        for query in [
            "from=soon",
            "season=HT26",
            "kind=party",
            "origin=paper",
            "club=maybe",
        ] {
            let answer = app.get(&admin, &format!("/events?{query}")).await;
            let reason = answer.body["reason"].as_str().map(str::to_string);
            refused.push((answer.status, reason));
        }
        let expected = [
            "date_invalid",
            "season_invalid",
            "kind_invalid",
            "origin_invalid",
            "club_invalid",
        ]
        .map(|reason| (400, Some(reason.to_string())));
        assert_eq!(refused, expected);
    });
}

#[test]
fn seasons_are_the_half_years_with_events_newest_first_with_their_teams() {
    run(async {
        let (app, admin) = with_events().await;
        let season = |name: &str, first: &str, last: &str, teams: &[&str]| json!({ "name": name, "starts_on": first, "ends_on": last, "teams": teams });
        assert_eq!(
            app.get(&admin, "/seasons").await.body,
            json!({ "seasons": [
                // The cup runs on from 2098 into it
                season("VT-99", "2099-01-01", "2099-06-30", &["P12"]),
                season("HT-98", "2098-07-01", "2098-12-31", &["F11", "P12", "P9"]),
                season("VT-98", "2098-01-01", "2098-06-30", &["P12"]),
            ] })
        );
    });
}

#[test]
fn teams_are_the_distinct_names_sorted() {
    run(async {
        let (app, admin) = with_events().await;
        assert_eq!(
            app.get(&admin, "/teams").await.body,
            json!({ "teams": ["F11", "P12", "P9"] })
        );
    });
}

#[test]
fn the_list_is_read_in_pages_forward_from_a_day_and_back_from_it() {
    run(async {
        let (app, admin) = with_events().await;
        let day = "2098-09-01";
        let asked = [
            format!("from={day}&limit=2"),
            format!("from={day}&limit=2&offset=2"),
            format!("before={day}&limit=1"),
            format!("before={day}&limit=1&offset=1"),
        ];
        let mut pages = Vec::new();
        for query in asked {
            let answer = app.get(&admin, &format!("/events?{query}")).await;
            let more = answer.body["more"].as_bool();
            pages.push((titles(&app, &admin, &query).await.join(", "), more));
        }
        let page = |titles: &str, more| (titles.to_string(), Some(more));
        assert_eq!(
            pages,
            [
                page("Open court, Photo day", true),
                page("Winter cup", false),
                page("Match: A - B", true),
                page("Träning", false),
            ]
        );
    });
}

#[test]
fn games_are_only_matches_and_cups_whatever_kind_asks_for() {
    run(async {
        let (app, admin) = with_events().await;
        let mut given = Vec::new();
        for query in [
            "",
            "kind=practice",
            "kind=event",
            "kind=cup&kind=practice",
        ] {
            let answer = app.get(&admin, &format!("/games?{query}")).await;
            let games = answer.body["games"].as_array();
            let titles: Vec<&str> = games
                .unwrap_or_else(|| panic!("{query}: {} {}", answer.status, answer.body))
                .iter()
                .map(|game| game["title"].as_str().unwrap())
                .collect();
            given.push(titles.join(", "));
        }
        assert_eq!(given, ["Match: A - B, Winter cup", "", "", "Winter cup"]);
    });
}

#[test]
fn every_game_carries_its_id_and_origin() {
    run(async {
        let (app, admin) = with_events().await;
        let answer = app.get(&admin, "/games").await;
        let games = answer.body["games"].as_array().expect("games");
        let carried: Vec<(bool, &Value)> = games
            .iter()
            .map(|game| (game["id"].is_i64(), &game["origin"]))
            .collect();
        assert_eq!(
            format!("{carried:?}"),
            r#"[(true, String("svenskalag")), (true, String("svenskalag"))]"#
        );
    });
}

#[test]
fn the_game_schedule_has_the_seasons_and_teams_of_its_games() {
    run(async {
        let (app, _) = with_events().await;
        let member = app.user(MEMBER).await;
        app.grant_to_user("games", MEMBER).await;
        let season = |name: &str, first: &str, last: &str, teams: &[&str]| json!({ "name": name, "starts_on": first, "ends_on": last, "teams": teams });
        assert_eq!(
            (
                app.get(&member, "/games/seasons").await.body,
                app.get(&member, "/games/teams").await.body,
            ),
            (
                json!({ "seasons": [
                    season("VT-99", "2099-01-01", "2099-06-30", &["P12"]),
                    season("HT-98", "2098-07-01", "2098-12-31", &["F11", "P12"]),
                ] }),
                json!({ "teams": ["F11", "P12"] })
            )
        );
    });
}

#[test]
fn a_grant_of_the_game_schedule_or_the_club_calendar_opens_only_its_own_routes() {
    run(async {
        let (app, _) = app().await;
        let mut opened = Vec::new();
        for (email, tile) in [
            ("gus@club.example", "games"),
            (MEMBER, "calendar"),
        ] {
            let user = app.user(email).await;
            app.grant_to_user(tile, email).await;
            let mut statuses = Vec::new();
            for path in [
                "/games",
                "/games/seasons",
                "/games/teams",
                "/events",
                "/seasons",
                "/teams",
            ] {
                statuses.push(app.get(&user, path).await.status);
            }
            opened.push(statuses);
        }
        assert_eq!(
            opened,
            [
                [200, 200, 200, 403, 403, 403],
                [403, 403, 403, 200, 200, 200]
            ]
        );
    });
}
