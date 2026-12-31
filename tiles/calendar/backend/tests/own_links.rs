//! The links a person adds of their own, "I also play in this team", through
//! the real router.

mod common;

use common::{accounts, team, with_teams};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

/// A games filter as a page saves it, with these links.
fn filter(links: Value) -> Value {
    json!({
        "teams": [], "season": "", "kinds": [], "origins": [],
        "club_events": true, "view": "list", "links": links
    })
}

#[test]
fn a_logged_in_users_links_are_kept_with_the_saved_filter() {
    run(async {
        let app = with_teams(vec![team(1, "F11", &[])]).await;
        let admin = app.admin().await;
        let kept = filter(json!([{ "coach": "Kim Berg", "team": "P12" }]));
        let put = app.send(&admin, "PUT", "/games/filter", kept.clone()).await;
        let read = app.get(&admin, "/games/filter").await;
        assert_eq!((put.status, &read.body["filter"]), (204, &kept));
    });
}

/// The calendar where Kim, one user, coaches P12 only, and P12 and F11 play at
/// the same time in two halls. Its admin, and a visitor who is given the game
/// schedule.
async fn schedule() -> (TestApp, Caller, Caller) {
    let mut p12 = team(1, "P12", &["Kim Berg"]);
    p12.coaches[0].user = Some(5);
    let app = with_teams(vec![p12, team(2, "F11", &[])]).await;
    let admin = app.admin().await;
    accounts(&app, &[(5, "Kim Berg")]).await;
    for (team, hall) in [("P12", "North Hall"), ("F11", "South Hall")] {
        let event = json!({
            "kind": "match", "team": team, "title": "A game", "venue": hall,
            "starts_at": "2098-08-10T10:00", "ends_at": "2098-08-10T11:00"
        });
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
    app.grant_to_public("games").await;
    let visitor = app.anonymous();
    (app, admin, visitor)
}

/// Each game that `/games/clashes` marks: its team and who each clash is for.
/// With links they are sent in a `POST`, else it is a `GET`.
async fn marked(app: &TestApp, caller: &Caller, links: Value) -> Vec<Value> {
    let answer = match links {
        Value::Null => app.get(caller, "/games/clashes").await,
        links => {
            let body = json!({ "links": links });
            app.send(caller, "POST", "/games/clashes", body).await
        }
    };
    assert_eq!(answer.status, 200, "{}", answer.body);
    let games = answer.body["games"].as_array().expect("games");
    games
        .iter()
        .map(|game| {
            let clashes = game["clashes"].as_array().expect("clashes");
            let coaches: Vec<_> = clashes.iter().map(|clash| &clash["coaches"]).collect();
            json!([game["team"], coaches])
        })
        .collect()
}

/// Both games, each clashing for the coach.
fn both(coach: &str) -> Vec<Value> {
    let coaches: &[&str] = if coach.is_empty() { &[] } else { &[coach] };
    vec![json!(["F11", [coaches]]), json!(["P12", [coaches]])]
}

#[test]
fn a_linked_teams_games_are_busy_time_for_the_coach() {
    run(async {
        let (app, admin, _) = schedule().await;
        let before = marked(&app, &admin, Value::Null).await;
        let saved = filter(json!([{ "coach": "Kim Berg", "team": "F11" }]));
        app.send(&admin, "PUT", "/games/filter", saved).await;
        assert_eq!(
            (before, marked(&app, &admin, Value::Null).await),
            (vec![], both("Kim Berg"))
        );
    });
}

#[test]
fn a_new_name_with_two_links_is_busy_with_both_teams() {
    run(async {
        let (app, _, visitor) = schedule().await;
        let links = json!([
            { "coach": "Alex", "team": "P12" }, { "coach": "alex ", "team": "F11" }
        ]);
        // A visitor is told no coach name, not even their own
        assert_eq!(marked(&app, &visitor, links).await, both(""));
    });
}

#[test]
fn a_visitors_link_is_never_matched_with_a_coach_of_the_club() {
    run(async {
        let (app, _, visitor) = schedule().await;
        let links = json!([{ "coach": "Kim Berg", "team": "F11" }]);
        assert_eq!(marked(&app, &visitor, links).await, Vec::<Value>::new());
    });
}

/// A visitor's two links, which make the two games clash.
fn alex() -> Value {
    json!({ "links": [{ "coach": "Alex", "team": "P12" }, { "coach": "Alex", "team": "F11" }] })
}

#[test]
fn a_visitors_links_are_not_taken_from_the_address() {
    run(async {
        let (app, _, visitor) = schedule().await;
        let link = json!({ "coach": "Alex", "team": "P12" }).to_string();
        let other = json!({ "coach": "Alex", "team": "F11" }).to_string();
        let encode =
            |link: String| -> String { link.bytes().map(|byte| format!("%{byte:02X}")).collect() };
        let path = format!(
            "/games/clashes?link={}&link={}",
            encode(link),
            encode(other)
        );
        let answer = app.get(&visitor, &path).await;
        assert_eq!((answer.status, &answer.body["games"]), (200, &json!([])));
    });
}

#[test]
fn a_visitors_links_count_in_a_ticked_box() {
    run(async {
        let (app, _, visitor) = schedule().await;
        let answer = app
            .send(&visitor, "POST", "/games?clashes=true", alex())
            .await;
        let listed = answer.body["games"].as_array().map(Vec::len);
        assert_eq!((answer.status, listed), (200, Some(2)), "{}", answer.body);
    });
}

#[test]
fn a_logged_in_users_links_in_a_body_are_passed_over() {
    run(async {
        let (app, admin, _) = schedule().await;
        let answer = app.send(&admin, "POST", "/games/clashes", alex()).await;
        assert_eq!((answer.status, &answer.body["games"]), (200, &json!([])));
    });
}

#[test]
fn links_that_cannot_be_read_are_refused() {
    run(async {
        let (app, _, visitor) = schedule().await;
        let mut refused = Vec::new();
        for path in ["/games", "/games/clashes"] {
            let body = json!({ "links": ["Kim"] });
            let answer = app.send(&visitor, "POST", path, body).await;
            refused.push((answer.status, answer.body["reason"].clone()));
        }
        assert_eq!(
            refused,
            [(400, json!("link_invalid")), (400, json!("link_invalid"))]
        );
    });
}

#[test]
fn sending_links_takes_the_game_schedule() {
    run(async {
        let app = with_teams(Vec::new()).await;
        let mut statuses = Vec::new();
        for path in ["/games", "/games/clashes"] {
            let visitor = app.anonymous();
            statuses.push(app.send(&visitor, "POST", path, alex()).await.status);
        }
        assert_eq!(statuses, [401, 401]);
    });
}

#[test]
fn links_count_in_the_ticked_boxes_and_the_coach_picks() {
    run(async {
        let (app, admin, _) = schedule().await;
        let saved = filter(json!([{ "coach": "Kim Berg", "team": "F11" }]));
        app.send(&admin, "PUT", "/games/filter", saved).await;
        let mut listed = Vec::new();
        for query in ["clashes=true", "other_halls=true", "coach=Kim%20Berg"] {
            let answer = app.get(&admin, &format!("/games?{query}")).await;
            let games = answer.body["games"].as_array().expect("games");
            listed.push(games.len());
        }
        let coaches = app.get(&admin, "/games/coaches").await;
        // The team's own coaches are those of the club still
        let teams = app.get(&admin, "/games/clashes").await;
        assert_eq!(
            (listed, &coaches.body["coaches"], &teams.body["coaches"]),
            (
                vec![2, 2, 2],
                &json!([{ "name": "Kim Berg", "teams": ["F11", "P12"] }]),
                &json!({ "F11": [], "P12": ["Kim Berg"] })
            )
        );
    });
}

#[test]
fn someones_links_change_no_one_elses_answers() {
    run(async {
        let (app, admin, visitor) = schedule().await;
        let member = app.user("member@club.example").await;
        app.grant_to_user("games", "member@club.example").await;
        app.mcp_settings(true, true).await;
        let others = || async {
            let call = json!({ "name": "list_games", "arguments": {} });
            (
                app.get(&member, "/games/clashes").await.body,
                app.get(&visitor, "/games/clashes").await.body,
                app.get(&member, "/games/coaches").await.body,
                app.mcp("tools/call", call).await.body["result"].clone(),
            )
        };
        let before = others().await;
        let saved = filter(json!([{ "coach": "Kim Berg", "team": "F11" }]));
        app.send(&admin, "PUT", "/games/filter", saved).await;
        assert_eq!(others().await, before);
    });
}

#[test]
fn deleting_an_account_deletes_its_saved_links() {
    run(async {
        let (app, _, _) = schedule().await;
        let member = app.user("member@club.example").await;
        app.grant_to_user("games", "member@club.example").await;
        let saved = filter(json!([{ "coach": "Kim Berg", "team": "F11" }]));
        app.send(&member, "PUT", "/games/filter", saved).await;
        let id = app.user_id("member@club.example").await;
        let deleted = app.delete_user(id).await;
        // The table itself: there is no one left to ask for them
        let kept: i64 =
            sqlx::query_scalar("SELECT count(*) FROM calendar.saved_filter WHERE filter ? 'links'")
                .fetch_one(app.db())
                .await
                .unwrap();
        assert_eq!((deleted, kept), (Ok(()), 0));
    });
}
