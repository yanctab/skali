//! A coach's link to a user, through skali's real router.

use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

/// Two teams, each with a coach from its page.
const STORED: &str = "
    INSERT INTO teams.team (name, origin, source_ref, group_heading, position)
    VALUES ('Youth Red', 'svenskalag', '/youth-red', 'Youth', 0),
           ('Youth Blue', 'svenskalag', '/youth-blue', 'Youth', 1);

    INSERT INTO teams.coach (team_id, name, role, origin, position)
    SELECT id, 'Bo Berg', 'Tränare', 'svenskalag', 0 FROM teams.team";

async fn stored() -> (TestApp, Caller) {
    let app = TestApp::new(tile_teams::module()).await;
    sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
    let admin = app.admin().await;
    (app, admin)
}

/// The route of the link of this team's first coach.
async fn link_of(app: &TestApp, team: &str) -> String {
    let (team, coach): (i64, i64) = sqlx::query_as(
        "SELECT t.id, c.id FROM teams.team t JOIN teams.coach c ON c.team_id = t.id
         WHERE t.name = $1 ORDER BY c.id LIMIT 1",
    )
    .bind(team)
    .fetch_one(app.db())
    .await
    .unwrap();
    format!("/admin/teams/{team}/coaches/{coach}/user")
}

/// The user of this team's first coach, as the Teams tab gets it.
async fn user_of(app: &TestApp, admin: &Caller, name: &str) -> Value {
    let answer = app.get(admin, "/admin/teams").await;
    let teams = answer.body["teams"].as_array().expect("teams");
    let team = teams.iter().find(|team| team["name"] == name);
    team.expect("the team")["coaches"][0]["user"].clone()
}

#[test]
fn a_coach_is_linked_to_an_existing_user_picked_from_those_that_match_first() {
    run(async {
        let (app, admin) = stored().await;
        app.register_user("Anna Example").await;
        let bo = app.register_user("Bo Berg").await;
        let listed = app.get(&admin, "/admin/users?like=Bo%20Berg").await;
        assert_eq!(listed.body["users"][0]["id"], bo, "{}", listed.body);
        let link = link_of(&app, "Youth Red").await;
        let linked = app.send(&admin, "PUT", &link, json!({ "user": bo })).await;
        assert_eq!(linked.status, 204, "{}", linked.body);
        assert_eq!(
            user_of(&app, &admin, "Youth Red").await,
            json!({ "id": bo, "name": "Bo Berg", "status": "registered" })
        );
    });
}

#[test]
fn register_creates_a_registered_user_with_the_coach_s_name_and_links_it() {
    run(async {
        let (app, admin) = stored().await;
        let link = link_of(&app, "Youth Red").await;
        let registered = app.send(&admin, "POST", &link, json!({})).await;
        assert_eq!(registered.status, 201, "{}", registered.body);
        assert_eq!(
            user_of(&app, &admin, "Youth Red").await,
            json!({ "id": registered.body["id"], "name": "Bo Berg", "status": "registered" })
        );
    });
}

#[test]
fn one_user_can_be_linked_to_several_coaches() {
    run(async {
        let (app, admin) = stored().await;
        let bo = app.register_user("Bo Berg").await;
        for team in ["Youth Red", "Youth Blue"] {
            let link = link_of(&app, team).await;
            app.send(&admin, "PUT", &link, json!({ "user": bo })).await;
        }
        let red = user_of(&app, &admin, "Youth Red").await;
        let blue = user_of(&app, &admin, "Youth Blue").await;
        assert_eq!((&red["id"], &blue["id"]), (&json!(bo), &json!(bo)));
    });
}

#[test]
fn deleting_a_user_removes_the_links_and_the_coach_has_no_user_again() {
    run(async {
        let (app, admin) = stored().await;
        let bo = app.register_user("Bo Berg").await;
        for team in ["Youth Red", "Youth Blue"] {
            let link = link_of(&app, team).await;
            app.send(&admin, "PUT", &link, json!({ "user": bo })).await;
        }
        assert_eq!(app.delete_user(bo).await, Ok(()));
        let linked: i64 =
            sqlx::query_scalar("SELECT count(*) FROM teams.coach WHERE user_id IS NOT NULL")
                .fetch_one(app.db())
                .await
                .unwrap();
        assert_eq!(linked, 0);
        assert_eq!(user_of(&app, &admin, "Youth Red").await, Value::Null);
    });
}

#[test]
fn a_wrong_link_is_taken_away() {
    run(async {
        let (app, admin) = stored().await;
        let bo = app.register_user("Bo Berg").await;
        let link = link_of(&app, "Youth Red").await;
        app.send(&admin, "PUT", &link, json!({ "user": bo })).await;
        let unlinked = app.send(&admin, "DELETE", &link, json!({})).await;
        assert_eq!(unlinked.status, 204, "{}", unlinked.body);
        assert_eq!(user_of(&app, &admin, "Youth Red").await, Value::Null);
    });
}

#[test]
fn only_an_admin_is_offered_register_and_may_do_it() {
    run(async {
        let (app, admin) = stored().await;
        app.grant_to_user("teams-admin", "office@club.example")
            .await;
        let office = app.user("office@club.example").await;
        let offered = [
            app.get(&admin, "/admin/users").await.body["can_register"].clone(),
            app.get(&office, "/admin/users").await.body["can_register"].clone(),
        ];
        let link = link_of(&app, "Youth Red").await;
        let refused = app.send(&office, "POST", &link, json!({})).await;
        assert_eq!(
            (offered, refused.status),
            ([json!(true), json!(false)], 403)
        );
    });
}
