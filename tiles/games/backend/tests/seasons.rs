//! The season routes, called through skali's real router.

use skali_testing::{json, run, Answer, TestApp};

const SEASONS: &str = "/admin/seasons";

fn refused(answer: Answer) -> (u16, skali_module_api::serde_json::Value) {
    (answer.status, answer.body["reason"].clone())
}

#[test]
fn an_admin_creates_a_season_and_it_is_listed_with_its_dates() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let season = json!({ "half": "autumn", "year": 2027, "name": "HT-27" });
        let created = app.send(&admin, "POST", SEASONS, season).await;
        let listed = app.get(&admin, SEASONS).await;
        assert_eq!(
            (created.status, listed.body),
            (
                201,
                json!({ "seasons": [{
                    "id": created.body["id"],
                    "name": "HT-27",
                    "half": "autumn",
                    "year": 2027,
                    "starts_on": "2027-07-01",
                    "ends_on": "2027-12-31",
                }] })
            )
        );
    });
}

#[test]
fn a_name_in_use_a_blank_name_and_an_impossible_year_are_refused_with_a_reason() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let season = |name: &str, year: i32| json!({ "half": "autumn", "year": year, "name": name });
        app.send(&admin, "POST", SEASONS, season("HT-27", 2027))
            .await;
        let taken = app
            .send(&admin, "POST", SEASONS, season(" HT-27 ", 2027))
            .await;
        let blank = app
            .send(&admin, "POST", SEASONS, season("   ", 2027))
            .await;
        let year = app
            .send(&admin, "POST", SEASONS, season("Later", 20270))
            .await;
        assert_eq!(
            (refused(taken), refused(blank), refused(year)),
            (
                (409, json!("name_taken")),
                (400, json!("name_empty")),
                (400, json!("year_invalid"))
            )
        );
    });
}

#[test]
fn a_user_without_games_admin_may_neither_read_nor_create_seasons() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let bob = app.user("bob@club.example").await;
        let season = json!({ "half": "autumn", "year": 2027, "name": "HT-27" });
        let read = app.get(&bob, SEASONS).await;
        let created = app.send(&bob, "POST", SEASONS, season).await;
        assert_eq!(
            (refused(read), refused(created)),
            ((403, json!("forbidden")), (403, json!("forbidden")))
        );
    });
}
