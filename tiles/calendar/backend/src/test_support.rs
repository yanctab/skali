//! What the unit tests of the calendar share.

use skali_testing::TestApp;
use tile_teams_api::{Roster, Team};

/// The calendar in a build where `teams` has a team, so that it can sync.
pub async fn app() -> TestApp {
    let team = Team {
        id: 1,
        name: "F11".to_string(),
        group: String::new(),
        coaches: Vec::new(),
    };
    TestApp::with_offer(crate::module(), Roster, vec![team]).await
}
