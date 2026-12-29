//! The weekend post's tile and its grant, and what counts as a game of it,
//! through skali's real router.

mod common;

use chrono::NaiveDate;
use common::app;
use skali_module_api::serde_json::Value;
use skali_module_api::{sqlx, Rule, Visibility};
use skali_testing::{json, run, Answer, TestApp};

fn refused(answer: Answer) -> (u16, Value) {
    (answer.status, answer.body["reason"].clone())
}

#[test]
fn the_weekend_post_has_a_grant_of_its_own_that_opens_nothing_else() {
    run(async {
        const WEEKEND: &str = "/weekend-post/weekend";
        let (app, _) = app().await;
        let bob = app.user("bob@club.example").await;
        let visitor = app.anonymous();
        let ungranted = [
            refused(app.get(&visitor, WEEKEND).await),
            refused(app.get(&bob, WEEKEND).await),
        ];
        app.grant_to_user("calendar", "bob@club.example").await;
        let with_calendar = app.get(&bob, WEEKEND).await.status;
        app.grant_to_public("weekend-post").await;
        let public = app.get(&visitor, WEEKEND).await.status;
        let mut elsewhere = Vec::new();
        for path in [
            "/events",
            "/seasons",
            "/teams",
            "/sync/sources",
            "/admin/sources",
            "/admin/weekend-post/settings",
        ] {
            elsewhere.push(app.get(&visitor, path).await.status);
        }
        assert_eq!(
            (ungranted, with_calendar, public, elsewhere),
            (
                [(401, json!("login_required")), (403, json!("forbidden"))],
                403,
                200,
                vec![401; 6]
            )
        );
    });
}

#[test]
fn the_weekend_post_takes_calendar_post_and_is_in_the_panel_configs() {
    let module = tile_calendar::module();
    let tile = module.tiles.iter().find(|tile| tile.id == "weekend-post");
    let placed = [
        include_str!("../../../../panel-demo.json"),
        include_str!("../../../../panel-club.json"),
        include_str!("../../../../panel-skali.json"),
    ]
    .map(|config| config.contains(r#"{ "id": "weekend-post" }"#));
    assert_eq!(
        (tile.and_then(|tile| tile.available_with.as_deref()), placed),
        (Some("calendar.post"), [true; 3])
    );
}

/// An event at the home venue at `hour` UTC of `date`, written straight to the
/// database: nothing adds an event by hand yet.
async fn by_hand(app: &TestApp, kind: &str, team: &str, away: &str, date: NaiveDate, hour: u32) {
    let start = date.and_hms_opt(hour, 0, 0).unwrap().and_utc();
    sqlx::query(
        "INSERT INTO calendar.event (origin, kind, status, team, title, home, away, starts_at,
             ends_at, all_day, gathers_at, venue, description)
         VALUES ('manual', $1, 'scheduled', $2, 'By hand', 'Example Club', $3, $4, $4, false,
             $4, 'Sport Hall', '')",
    )
    .bind(kind)
    .bind(team)
    .bind(away)
    .bind(start)
    .execute(app.db())
    .await
    .unwrap();
}

/// The team chips and opponent of each row of next weekend, once `events` are
/// added by hand. Each is a kind, a team and an opponent.
async fn rows_of(events: &[(&str, &str, &str)]) -> Vec<(Value, Value)> {
    let (app, admin) = app().await;
    let weekend = app.get(&admin, "/weekend-post/weekend").await.body;
    let saturday: NaiveDate = weekend["saturday"].as_str().unwrap().parse().unwrap();
    // An hour apart: two games at once would be one internal game
    for (hour, (kind, team, away)) in (8..).zip(events) {
        by_hand(&app, kind, team, away, saturday, hour).await;
    }
    let venues = json!({ "home_venues": ["sport hall"] });
    app.send(&admin, "PUT", "/admin/weekend-post/settings", venues)
        .await;
    let post = app.get(&admin, "/weekend-post").await.body;
    let rows = post["days"][0]["rows"].as_array().cloned();
    let rows = rows.unwrap_or_default().into_iter();
    rows.map(|row| (row["chips"].clone(), row["opponent"].clone()))
        .collect()
}

#[test]
fn a_home_match_and_cup_added_by_hand_are_in_the_post_and_other_events_are_not() {
    run(async {
        let rows = rows_of(&[
            ("match", "P12", "North IF"),
            ("cup", "F11", "South BK"),
            ("practice", "P14", "East IK"),
            ("event", "P10", "West IK"),
        ])
        .await;
        let mut chips: Vec<String> = rows.iter().map(|(chips, _)| chips.to_string()).collect();
        chips.sort();
        assert_eq!(chips, [r#"["F11"]"#, r#"["P12"]"#]);
    });
}

/// A feed's match without a team in its title is a club event.
#[test]
fn a_home_match_without_a_team_has_no_team_and_keeps_its_own_row() {
    run(async {
        let rows = rows_of(&[("match", "", "North IF"), ("match", "P12", "South BK")]).await;
        let mut rows: Vec<String> = rows
            .iter()
            .map(|(chips, opponent)| format!("{chips} {opponent}"))
            .collect();
        rows.sort();
        assert_eq!(rows, [r#"["P12"] "South BK""#, r#"[] "North IF""#]);
    });
}

#[test]
fn the_weekend_posts_settings_are_a_hidden_tile_of_their_own_in_the_panel_configs() {
    let module = tile_calendar::module();
    let tile = module
        .tiles
        .iter()
        .find(|tile| tile.id == "weekend-post-admin")
        .expect("the calendar has the tile");
    let action = module
        .permissions
        .iter()
        .find(|permission| permission.action == "post.configure")
        .expect("the calendar has the action");
    let placed = [
        include_str!("../../../../panel-demo.json"),
        include_str!("../../../../panel-club.json"),
        include_str!("../../../../panel-skali.json"),
    ]
    .map(|config| config.contains(r#"{ "id": "weekend-post-admin", "visibility": "hidden" }"#));
    assert_eq!(
        (
            tile.title.as_str(),
            tile.available_with.as_deref(),
            matches!(tile.visibility, Visibility::Hidden),
            matches!(action.rule, Rule::LoggedIn)
                && action.tile.as_deref() == Some("weekend-post-admin"),
            placed,
        ),
        (
            "Weekend post settings",
            Some("calendar.post.configure"),
            true,
            true,
            [true; 3]
        )
    );
}

/// Every route of the weekend post's settings.
const SETTINGS_ROUTES: [(&str, &str); 12] = [
    ("GET", "/admin/weekend-post/settings"),
    ("PUT", "/admin/weekend-post/settings"),
    ("GET", "/admin/weekend-post/mail"),
    ("PUT", "/admin/weekend-post/mail"),
    ("POST", "/admin/weekend-post/mail/recipients"),
    ("DELETE", "/admin/weekend-post/mail/recipients/1"),
    ("GET", "/admin/weekend-post/look"),
    ("PUT", "/admin/weekend-post/look"),
    ("POST", "/admin/weekend-post/preview"),
    ("GET", "/admin/weekend-post/venues"),
    ("GET", "/admin/weekend-post/background"),
    ("POST", "/admin/weekend-post/background"),
];

/// Whether each settings route lets in a user with a grant of `tile` only,
/// and what the sources answer that user.
async fn let_in_with(tile: &str) -> (Vec<bool>, u16) {
    let (app, _) = app().await;
    let bob = app.user("bob@club.example").await;
    app.grant_to_user(tile, "bob@club.example").await;
    let mut let_in = Vec::new();
    for (method, path) in SETTINGS_ROUTES {
        let status = app.send(&bob, method, path, json!({})).await.status;
        let_in.push(status != 403);
    }
    (let_in, app.get(&bob, "/admin/sources").await.status)
}

#[test]
fn a_grant_of_weekend_post_admin_opens_every_setting_and_not_the_sources() {
    run(async {
        assert_eq!(
            let_in_with("weekend-post-admin").await,
            (vec![true; 12], 403)
        );
    });
}

#[test]
fn a_grant_of_calendar_admin_opens_no_setting_of_the_weekend_post() {
    run(async {
        assert_eq!(let_in_with("calendar-admin").await, (vec![false; 12], 200));
    });
}

#[test]
fn a_grant_of_weekend_post_opens_no_setting() {
    run(async {
        assert_eq!(let_in_with("weekend-post").await, (vec![false; 12], 403));
    });
}

#[test]
fn the_settings_routes_that_sent_the_post_are_gone() {
    run(async {
        let (app, admin) = app().await;
        let mut statuses = Vec::new();
        for (method, path) in [
            ("GET", "/admin/weekend-post/mail/sendings"),
            ("POST", "/admin/weekend-post/mail/send-to-me"),
            ("GET", "/admin/weekend-post/mail/send-to-all"),
            ("POST", "/admin/weekend-post/mail/send-to-all"),
        ] {
            statuses.push(app.send(&admin, method, path, json!({})).await.status);
        }
        assert_eq!(statuses, [404; 4]);
    });
}

#[test]
fn the_weekend_tells_the_page_who_may_send() {
    run(async {
        let (app, admin) = app().await;
        app.grant_to_public("weekend-post").await;
        let mut told = Vec::new();
        for caller in [&app.anonymous(), &admin] {
            let weekend = app.get(caller, "/weekend-post/weekend").await.body;
            told.push(weekend["may_send"].clone());
        }
        assert_eq!(told, [json!(false), json!(true)]);
    });
}
