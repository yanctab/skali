//! The filter a logged-in user's calendar is left with, through the real router.

mod common;

use common::app;
use skali_module_api::serde_json::{json, Value};
use skali_module_api::sqlx;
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
            [
                json!("P12"),
                json!("F11"),
                json!("P9"),
                json!("F9"),
                Value::Null
            ]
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

#[test]
fn the_filter_routes_answer_only_a_logged_in_caller_who_may_read_the_tile() {
    run(async {
        let (app, _) = app().await;
        for tile in ["calendar", "team-calendar", "games"] {
            app.grant_to_public(tile).await;
        }
        let visitor = app.anonymous();
        // Each user is granted one tile only, in the order of the paths
        let paths = ["/filter", "/team/filter", "/games/filter"];
        let mut statuses = Vec::new();
        for path in paths {
            statuses.push((
                app.get(&visitor, path).await.status,
                app.send(&visitor, "PUT", path, filter("P12")).await.status,
            ));
        }
        assert_eq!(statuses, [(401, 401); 3], "a visitor, on public tiles");

        let (app, _) = common::app().await;
        let mut opened = Vec::new();
        for (email, tile) in [
            ("cal@club.example", "calendar"),
            ("tea@club.example", "team-calendar"),
            ("gus@club.example", "games"),
        ] {
            let user = app.user(email).await;
            app.grant_to_user(tile, email).await;
            for path in paths {
                opened.push((
                    app.get(&user, path).await.status,
                    app.send(&user, "PUT", path, filter("P12")).await.status,
                ));
            }
        }
        let (yes, no) = ((200, 204), (403, 403));
        assert_eq!(opened, [yes, no, no, no, yes, no, no, no, yes]);
    });
}

#[test]
fn a_saved_filter_holds_nothing_of_the_user_but_the_id() {
    run(async {
        let (app, admin) = app().await;
        app.send(&admin, "PUT", "/filter", filter("P12")).await;
        // The table itself: what a deleted account leaves behind (ADR 0016)
        let row: Value = sqlx::query_scalar(
            "SELECT to_jsonb(s) - 'updated_at' - 'user_id' FROM calendar.saved_filter s
             JOIN skali.users u ON u.id = s.user_id",
        )
        .fetch_one(app.db())
        .await
        .unwrap();
        assert_eq!(
            row,
            json!({ "tile_id": "calendar", "filter": filter("P12") })
        );
    });
}

#[test]
fn a_deleted_users_saved_filters_are_removed_and_no_one_elses() {
    run(async {
        let (app, admin) = app().await;
        let other = app.user("member@club.example").await;
        app.grant_to_user("calendar", "member@club.example").await;
        app.send(&admin, "PUT", "/filter", filter("P12")).await;
        app.send(&other, "PUT", "/filter", filter("F9")).await;
        let member = app.user_id("member@club.example").await;
        let deleted = app.delete_user(member).await;
        let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM calendar.saved_filter")
            .fetch_one(app.db())
            .await
            .unwrap();
        assert_eq!(
            (deleted, kept, saved(&app, &admin, "/filter").await),
            (Ok(()), 1, filter("P12"))
        );
    });
}

#[test]
fn the_coach_picks_and_ticked_boxes_are_kept_in_the_saved_filter() {
    run(async {
        let (app, admin) = app().await;
        let mut picked = filter("P12");
        picked["coaches"] = json!(["Kim Berg"]);
        picked["clashes"] = json!(true);
        picked["other_halls"] = json!(true);
        let put = app
            .send(&admin, "PUT", "/games/filter", picked.clone())
            .await;
        assert_eq!(
            (put.status, saved(&app, &admin, "/games/filter").await),
            (204, picked)
        );
    });
}
