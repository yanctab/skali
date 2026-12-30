//! What the team calendar's readers get, through the real router.

mod common;

use common::{app, Feed, ADMIN, URL};
use skali_testing::{json, run, Caller, TestApp};

/// The calendar with a practice each of P12, F11 and P9 in 2098, and a club
/// event.
async fn with_events() -> (TestApp, Caller) {
    let (app, admin) = app().await;
    let events: String = [
        ("a", "Träning // P12", "20980301"),
        ("b", "Match: A - B // F11", "20980816"),
        ("c", "Open court // ", "20980901"),
        ("d", "Camp // P9", "20980902"),
    ]
    .iter()
    .map(|(uid, summary, day)| {
        format!("BEGIN:VEVENT\nUID:{uid}\nSUMMARY:{summary}\nDTSTART:{day}T100000\nEND:VEVENT\n")
    })
    .collect();
    let feed = Feed::of(&events);
    app.command(ADMIN, &["source", "add", "club", "--url", URL])
        .await
        .unwrap();
    app.command(ADMIN, &["sync", "club", "--file", feed.path()])
        .await
        .unwrap();
    (app, admin)
}

#[test]
fn the_team_calendar_takes_a_team_and_always_has_the_club_events() {
    run(async {
        let (app, admin) = with_events().await;
        let mut given = Vec::new();
        for query in [
            "",
            "team=",
            "team=p12",
            "team=P12&team=F11",
            "team=F11&club=false",
        ] {
            let answer = app.get(&admin, &format!("/team/events?{query}")).await;
            let events = answer.body["events"].as_array();
            let titles = events.map(|events| {
                events
                    .iter()
                    .map(|event| event["title"].as_str().unwrap())
                    .collect::<Vec<_>>()
                    .join(", ")
            });
            let reason = answer.body["reason"].as_str().map(str::to_string);
            given.push((answer.status, titles.or(reason).unwrap_or_default()));
        }
        let expected = [
            (400, "team_missing"),
            (400, "team_missing"),
            (200, "Träning, Open court"),
            (200, "Träning, Match: A - B, Open court"),
            (200, "Match: A - B, Open court"),
        ]
        .map(|(status, text)| (status, text.to_string()));
        assert_eq!(given, expected);
    });
}

#[test]
fn the_team_calendar_has_seasons_and_team_names_under_its_own_permission() {
    run(async {
        let (app, _) = with_events().await;
        let member = app.user("member@club.example").await;
        app.grant_to_user("team-calendar", "member@club.example")
            .await;
        let season = |name: &str, first: &str, last: &str, teams: &[&str]| json!({ "name": name, "starts_on": first, "ends_on": last, "teams": teams });
        assert_eq!(
            (
                app.get(&member, "/team/seasons").await.body,
                app.get(&member, "/team/teams").await.body["teams"].clone(),
            ),
            (
                json!({ "seasons": [
                    season("HT-98", "2098-07-01", "2098-12-31", &["F11", "P9"]),
                    season("VT-98", "2098-01-01", "2098-06-30", &["P12"]),
                ] }),
                json!(["F11", "P12", "P9"])
            )
        );
    });
}

#[test]
fn a_grant_of_the_team_calendar_and_of_the_other_tiles_opens_only_its_own_routes() {
    run(async {
        let (app, _) = app().await;
        let mut opened = Vec::new();
        for (email, tile) in [
            ("tea@club.example", "team-calendar"),
            ("cal@club.example", "calendar"),
            ("gus@club.example", "games"),
        ] {
            let user = app.user(email).await;
            app.grant_to_user(tile, email).await;
            let mut statuses = Vec::new();
            for path in [
                "/team/events?team=P12",
                "/team/seasons",
                "/team/teams",
                "/events",
                "/seasons",
                "/teams",
                "/games",
                "/games/seasons",
                "/games/teams",
            ] {
                statuses.push(app.get(&user, path).await.status);
            }
            opened.push(statuses);
        }
        assert_eq!(
            opened,
            [
                [200, 200, 200, 403, 403, 403, 403, 403, 403],
                [403, 403, 403, 200, 200, 200, 403, 403, 403],
                [403, 403, 403, 403, 403, 403, 200, 200, 200],
            ]
        );
    });
}
