//! What the team calendar's readers get, through the real router.

mod common;

use common::{app, Feed, ADMIN, URL};
use skali_testing::{run, Caller, TestApp};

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
