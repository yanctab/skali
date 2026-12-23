//! The season routes, called through skali's real router.

use skali_testing::{json, run, TestApp};

const SEASONS: &str = "/admin/seasons";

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
