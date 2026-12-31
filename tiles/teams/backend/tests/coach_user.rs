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
    let mut user = team.expect("the team")["coaches"][0]["user"].clone();
    // The date added differs from run to run
    user.as_object_mut().map(|user| user.remove("added"));
    user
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

/// How many users there are, as the Teams tab lists them.
async fn user_count(app: &TestApp, admin: &Caller) -> usize {
    let answer = app.get(admin, "/admin/users").await;
    answer.body["users"].as_array().expect("users").len()
}

#[test]
fn register_makes_no_user_when_one_has_the_coach_s_name() {
    run(async {
        let (app, admin) = stored().await;
        app.register_user("bo  BERG").await;
        let before = user_count(&app, &admin).await;
        let link = link_of(&app, "Youth Red").await;
        let refused = app.send(&admin, "POST", &link, json!({})).await;
        assert_eq!(
            (
                refused.status,
                &refused.body["reason"],
                user_count(&app, &admin).await
            ),
            (409, &json!("name_exists"), before)
        );
    });
}

#[test]
fn the_list_says_which_users_have_the_coach_s_name() {
    run(async {
        let (app, admin) = stored().await;
        app.register_user("bo  BERG").await;
        app.register_user("Bo Bergman").await;
        let listed = app.get(&admin, "/admin/users?like=Bo%20Berg").await;
        let same: Vec<&Value> = listed.body["users"]
            .as_array()
            .expect("users")
            .iter()
            .filter(|user| user["same_name"] == true)
            .map(|user| &user["name"])
            .collect();
        assert_eq!(same, [&json!("bo  BERG")], "{}", listed.body);
    });
}

#[test]
fn a_new_person_is_registered_though_a_user_has_the_name() {
    run(async {
        let (app, admin) = stored().await;
        let first = app.register_user("Bo Berg").await;
        let link = link_of(&app, "Youth Red").await;
        let new_person = json!({ "new_person": true });
        let registered = app.send(&admin, "POST", &link, new_person).await;
        assert_eq!(registered.status, 201, "{}", registered.body);
        assert_ne!(registered.body["id"], json!(first));
    });
}

#[test]
fn a_listed_user_says_when_they_were_added() {
    run(async {
        let (app, admin) = stored().await;
        let bo = app.register_user("Bo Berg").await;
        sqlx::query("UPDATE skali.users SET created_at = '2026-03-04 12:00:00Z' WHERE id = $1")
            .bind(bo)
            .execute(app.db())
            .await
            .unwrap();
        let listed = app.get(&admin, "/admin/users?like=Bo%20Berg").await;
        assert_eq!(listed.body["users"][0]["added"], "2026-03-04T12:00:00Z");
    });
}

/// The `id` of this team.
async fn team_id(app: &TestApp, team: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM teams.team WHERE name = $1")
        .bind(team)
        .fetch_one(app.db())
        .await
        .unwrap()
}

/// The names of this team's coaches and their users' ids, as the Teams tab
/// gets them.
async fn coaches_of(app: &TestApp, admin: &Caller, name: &str) -> Vec<(Value, Value)> {
    let answer = app.get(admin, "/admin/teams").await;
    let teams = answer.body["teams"].as_array().expect("teams");
    let team = teams.iter().find(|team| team["name"] == name);
    let coaches = team.expect("the team")["coaches"]
        .as_array()
        .expect("coaches");
    coaches
        .iter()
        .map(|coach| (coach["name"].clone(), coach["user"]["id"].clone()))
        .collect()
}

#[test]
fn a_coach_added_with_a_picked_user_is_linked_and_another_name_is_a_name_only() {
    run(async {
        let (app, admin) = stored().await;
        let kim = app.register_user("Kim Sample").await;
        let team = team_id(&app, "Youth Red").await;
        let path = format!("/admin/teams/{team}/coaches");
        let picked = json!({ "name": "Kim Sample", "role": "", "user": kim });
        let typed = json!({ "name": "Kim Sam", "role": "" });
        app.send(&admin, "POST", &path, picked).await;
        app.send(&admin, "POST", &path, typed).await;
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await[1..],
            [
                (json!("Kim Sample"), json!(kim)),
                (json!("Kim Sam"), Value::Null)
            ]
        );
    });
}

/// Gives the user these teams to lead.
async fn lead(app: &TestApp, admin: &Caller, user: i64, teams: &[&str]) -> u16 {
    let mut ids = Vec::new();
    for team in teams {
        ids.push(team_id(app, team).await);
    }
    let path = format!("/admin/users/{user}/teams");
    app.send(admin, "PUT", &path, json!({ "teams": ids }))
        .await
        .status
}

#[test]
fn a_new_user_given_teams_to_lead_stands_on_them() {
    run(async {
        let (app, admin) = stored().await;
        let kim = app.register_user("Kim Sample").await;
        let status = lead(&app, &admin, kim, &["Youth Red", "Youth Blue"]).await;
        assert_eq!(status, 204);
        for team in ["Youth Red", "Youth Blue"] {
            assert_eq!(
                coaches_of(&app, &admin, team).await[1..],
                [(json!("Kim Sample"), json!(kim))]
            );
        }
    });
}

#[test]
fn a_coach_of_the_user_s_name_is_linked_instead_of_standing_twice() {
    run(async {
        let (app, admin) = stored().await;
        let bo = app.register_user("bo  BERG").await;
        lead(&app, &admin, bo, &["Youth Red"]).await;
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await,
            [(json!("Bo Berg"), json!(bo))]
        );
    });
}

#[test]
fn unticking_takes_a_hand_added_coach_away_and_only_the_link_of_one_from_the_page() {
    run(async {
        let (app, admin) = stored().await;
        let bo = app.register_user("Bo Berg").await;
        let kim = app.register_user("Kim Sample").await;
        lead(&app, &admin, bo, &["Youth Red"]).await;
        lead(&app, &admin, kim, &["Youth Red"]).await;
        lead(&app, &admin, bo, &[]).await;
        lead(&app, &admin, kim, &[]).await;
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await,
            [(json!("Bo Berg"), Value::Null)]
        );
    });
}

/// Gives the user another display name.
async fn rename(app: &TestApp, user: i64, name: &str) {
    sqlx::query("UPDATE skali.users SET display_name = $2 WHERE id = $1")
        .bind(user)
        .bind(name)
        .execute(app.db())
        .await
        .unwrap();
}

/// The names of this team's coaches as `GET /teams` and the MCP tool give them.
async fn shown_names(app: &TestApp, admin: &Caller, name: &str) -> [Vec<Value>; 2] {
    app.grant_to_public("teams").await;
    app.mcp_settings(true, true).await;
    let page = app.get(admin, "/teams").await.body;
    let params = json!({ "name": "list_teams", "arguments": {} });
    let said = app.mcp("tools/call", params).await.body;
    let said = said["result"]["content"][0]["text"].as_str().expect("text");
    let said: Value = skali_module_api::serde_json::from_str(said).unwrap();
    [&page["teams"], &said].map(|teams| {
        let team = teams.as_array().expect("teams");
        let team = team.iter().find(|team| team["name"] == name);
        let coaches = team.expect("the team")["coaches"]
            .as_array()
            .expect("coaches");
        coaches.iter().map(|coach| coach["name"].clone()).collect()
    })
}

#[test]
fn a_coach_made_of_a_user_has_the_user_s_name_as_it_is_now_and_stores_none() {
    run(async {
        let (app, admin) = stored().await;
        let kim = app.register_user("Kim Sample").await;
        let lee = app.register_user("Lee Sample").await;
        lead(&app, &admin, kim, &["Youth Red"]).await;
        let team = team_id(&app, "Youth Red").await;
        let path = format!("/admin/teams/{team}/coaches");
        let picked = json!({ "name": "Lee Sample", "role": "", "user": lee });
        app.send(&admin, "POST", &path, picked).await;
        rename(&app, kim, "Kim Other").await;
        rename(&app, lee, "Lee Other").await;
        let now = vec![json!("Bo Berg"), json!("Kim Other"), json!("Lee Other")];
        assert_eq!(
            shown_names(&app, &admin, "Youth Red").await,
            [now.clone(), now]
        );
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await[1..],
            [
                (json!("Kim Other"), json!(kim)),
                (json!("Lee Other"), json!(lee))
            ]
        );
        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM teams.coach WHERE name IS NULL")
            .fetch_one(app.db())
            .await
            .unwrap();
        assert_eq!(stored, 2);
    });
}

#[test]
fn deleting_a_user_takes_away_the_coaches_that_were_made_of_them() {
    run(async {
        let (app, admin) = stored().await;
        let kim = app.register_user("Kim Sample").await;
        lead(&app, &admin, kim, &["Youth Red"]).await;
        assert_eq!(app.delete_user(kim).await, Ok(()));
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await,
            [(json!("Bo Berg"), Value::Null)]
        );
    });
}

/// Changes the second coach of Youth Red.
async fn change_second(app: &TestApp, admin: &Caller, body: Value) {
    let (team, coach): (i64, i64) = sqlx::query_as(
        "SELECT t.id, c.id FROM teams.team t JOIN teams.coach c ON c.team_id = t.id
         WHERE t.name = 'Youth Red' ORDER BY c.id DESC LIMIT 1",
    )
    .fetch_one(app.db())
    .await
    .unwrap();
    let path = format!("/admin/teams/{team}/coaches/{coach}");
    let changed = app.send(admin, "PUT", &path, body).await;
    assert_eq!(changed.status, 204, "{}", changed.body);
}

#[test]
fn a_changed_coach_with_a_picked_user_gets_no_name_stored_from_the_user() {
    run(async {
        let (app, admin) = stored().await;
        let kim = app.register_user("Kim Sample").await;
        lead(&app, &admin, kim, &["Youth Red"]).await;
        let body = json!({ "name": "Kim Sample", "role": "Assistant", "user": kim });
        change_second(&app, &admin, body).await;
        rename(&app, kim, "Kim Other").await;
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await[1..],
            [(json!("Kim Other"), json!(kim))]
        );
    });
}

#[test]
fn a_coach_who_was_a_name_first_keeps_it_when_a_user_is_picked() {
    run(async {
        let (app, admin) = stored().await;
        let kim = app.register_user("Kim Sample").await;
        let team = team_id(&app, "Youth Red").await;
        let path = format!("/admin/teams/{team}/coaches");
        app.send(&admin, "POST", &path, json!({ "name": "Kim S" }))
            .await;
        let body = json!({ "name": "Kim Sample", "role": "", "user": kim });
        change_second(&app, &admin, body).await;
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await[1..],
            [(json!("Kim S"), json!(kim))]
        );
    });
}

#[test]
fn another_name_typed_over_a_user_s_is_kept_as_a_name_only() {
    run(async {
        let (app, admin) = stored().await;
        let kim = app.register_user("Kim Sample").await;
        lead(&app, &admin, kim, &["Youth Red"]).await;
        change_second(&app, &admin, json!({ "name": "Alex Sample", "role": "" })).await;
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await[1..],
            [(json!("Alex Sample"), Value::Null)]
        );
    });
}

#[test]
fn unticking_only_unlinks_a_hand_added_coach_who_was_a_name_first() {
    run(async {
        let (app, admin) = stored().await;
        let kim = app.register_user("Kim Sample").await;
        let team = team_id(&app, "Youth Red").await;
        let path = format!("/admin/teams/{team}/coaches");
        app.send(&admin, "POST", &path, json!({ "name": "Kim Sample" }))
            .await;
        lead(&app, &admin, kim, &["Youth Red"]).await;
        lead(&app, &admin, kim, &[]).await;
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await[1..],
            [(json!("Kim Sample"), Value::Null)]
        );
    });
}

#[test]
fn unlinking_a_coach_made_of_a_user_takes_the_coach_away() {
    run(async {
        let (app, admin) = stored().await;
        let kim = app.register_user("Kim Sample").await;
        lead(&app, &admin, kim, &["Youth Red"]).await;
        let (team, coach): (i64, i64) =
            sqlx::query_as("SELECT team_id, id FROM teams.coach WHERE user_id = $1")
                .bind(kim)
                .fetch_one(app.db())
                .await
                .unwrap();
        let path = format!("/admin/teams/{team}/coaches/{coach}/user");
        let unlinked = app.send(&admin, "DELETE", &path, json!({})).await;
        assert_eq!(unlinked.status, 204, "{}", unlinked.body);
        assert_eq!(
            coaches_of(&app, &admin, "Youth Red").await,
            [(json!("Bo Berg"), Value::Null)]
        );
    });
}
