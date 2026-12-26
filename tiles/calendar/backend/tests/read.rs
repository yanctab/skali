//! What the calendar's readers get, through the real router.

mod common;

use common::app;
use skali_testing::run;

const MEMBER: &str = "member@club.example";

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
