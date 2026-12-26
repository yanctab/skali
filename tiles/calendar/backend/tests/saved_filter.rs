//! The filter a logged-in user's calendar is left with, through the real router.

mod common;

use common::app;
use skali_module_api::serde_json::{json, Value};
use skali_testing::{run, Caller, TestApp};

/// A filter as a page saves it, of this team.
fn filter(team: &str) -> Value {
    json!({
        "teams": [team],
        "season": "HT-98",
        "kinds": ["match", "cup"],
        "origins": ["manual"],
        "club_events": false,
        "view": "month"
    })
}

async fn saved(app: &TestApp, caller: &Caller, path: &str) -> Value {
    app.get(caller, path).await.body["filter"].clone()
}

#[test]
fn a_saved_filter_is_read_back_and_the_last_one_saved_is_kept() {
    run(async {
        let (app, admin) = app().await;
        let before = saved(&app, &admin, "/filter").await;
        app.send(&admin, "PUT", "/filter", filter("P12")).await;
        let second = app.send(&admin, "PUT", "/filter", filter("F11")).await;
        assert_eq!(
            (before, second.status, saved(&app, &admin, "/filter").await),
            (Value::Null, 204, filter("F11"))
        );
    });
}

#[test]
fn a_filter_is_saved_per_user_and_per_tile() {
    run(async {
        let (app, admin) = app().await;
        let other = app.user("member@club.example").await;
        for tile in ["calendar", "team-calendar", "games"] {
            app.grant_to_user(tile, "member@club.example").await;
        }
        app.send(&admin, "PUT", "/filter", filter("P12")).await;
        app.send(&admin, "PUT", "/team/filter", filter("F11")).await;
        app.send(&admin, "PUT", "/games/filter", filter("P9")).await;
        app.send(&other, "PUT", "/filter", filter("F9")).await;
        let mut kept = Vec::new();
        for (caller, path) in [
            (&admin, "/filter"),
            (&admin, "/team/filter"),
            (&admin, "/games/filter"),
            (&other, "/filter"),
            (&other, "/team/filter"),
        ] {
            kept.push(saved(&app, caller, path).await["teams"][0].clone());
        }
        assert_eq!(
            kept,
            [json!("P12"), json!("F11"), json!("P9"), json!("F9"), Value::Null]
        );
    });
}

#[test]
fn saving_no_filter_clears_the_saved_one() {
    run(async {
        let (app, admin) = app().await;
        app.send(&admin, "PUT", "/filter", filter("P12")).await;
        app.send(&admin, "PUT", "/team/filter", filter("F11")).await;
        let reset = app.send(&admin, "PUT", "/filter", Value::Null).await;
        assert_eq!(
            (
                reset.status,
                saved(&app, &admin, "/filter").await,
                saved(&app, &admin, "/team/filter").await
            ),
            (204, Value::Null, filter("F11"))
        );
    });
}
