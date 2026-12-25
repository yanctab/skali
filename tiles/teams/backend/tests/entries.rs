//! The coaches and practices that an admin adds by hand, through skali's real
//! router.

use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

/// A crawled and a manual team, the crawled one with a coach and practices
/// from its page.
const STORED: &str = "
    INSERT INTO teams.team (name, origin, source_ref, group_heading, position)
    VALUES ('Youth Red', 'svenskalag', '/youth-red', 'Youth', 0),
           ('Walking group', 'manual', NULL, '', 0);

    INSERT INTO teams.coach (team_id, name, role, origin, position)
    SELECT id, 'Anna Example', 'Tränare', 'svenskalag', 3 FROM teams.team
    WHERE name = 'Youth Red';

    INSERT INTO teams.practice
        (team_id, weekday, starts_at, ends_at, venue, note, origin, position)
    SELECT id, p.weekday, p.starts_at::time, p.ends_at::time, '', '', 'svenskalag', 0
    FROM teams.team, (VALUES (1, '17:00', '18:00'), (3, '17:00', '18:00'))
        AS p (weekday, starts_at, ends_at)
    WHERE team.name = 'Youth Red'";

async fn stored() -> (TestApp, Caller) {
    let app = TestApp::new(tile_teams::module()).await;
    sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
    let admin = app.admin().await;
    (app, admin)
}

/// The `id` of the stored team with this name.
async fn id_of(app: &TestApp, name: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM teams.team WHERE name = $1")
        .bind(name)
        .fetch_one(app.db())
        .await
        .unwrap()
}

/// Adds an entry under `what` (`coaches` or `practices`) and gives its path.
async fn added(app: &TestApp, admin: &Caller, team: i64, what: &str, entry: Value) -> String {
    let path = format!("/admin/teams/{team}/{what}");
    let answer = app.send(admin, "POST", &path, entry).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    format!("{path}/{}", answer.body["id"])
}

/// The team with this name, as `GET /teams` has it.
async fn shown(app: &TestApp, caller: &Caller, name: &str) -> Value {
    let answer = app.get(caller, "/teams").await;
    let teams = answer.body["teams"].as_array().expect("teams");
    let team = teams.iter().find(|team| team["name"] == name);
    team.expect("the team").clone()
}

fn coach(name: &str, role: &str) -> Value {
    json!({ "name": name, "role": role })
}

fn practice(weekday: &str, starts: &str, ends: &str, venue: &str, note: &str) -> Value {
    json!({
        "weekday": weekday, "starts_at": starts, "ends_at": ends,
        "venue": venue, "note": note
    })
}

#[test]
fn a_manual_coach_is_added_changed_and_deleted_on_a_crawled_and_a_manual_team() {
    run(async {
        let (app, admin) = stored().await;
        let mut seen = Vec::new();
        for name in ["Youth Red", "Walking group"] {
            let team = id_of(&app, name).await;
            let kim = coach(" Kim  Sample ", " Ledare ");
            let path = added(&app, &admin, team, "coaches", kim).await;
            seen.push(shown(&app, &admin, name).await["coaches"].clone());
            let robin = coach("Robin Sample", "");
            let status = app.send(&admin, "PUT", &path, robin).await.status;
            assert_eq!(status, 204);
            seen.push(shown(&app, &admin, name).await["coaches"].clone());
            let status = app.send(&admin, "DELETE", &path, json!({})).await.status;
            assert_eq!(status, 204);
            seen.push(shown(&app, &admin, name).await["coaches"].clone());
        }
        let anna = coach("Anna Example", "Tränare");
        assert_eq!(
            json!(seen),
            json!([
                [anna, coach("Kim Sample", "Ledare")],
                [anna, coach("Robin Sample", "")],
                [anna],
                [coach("Kim Sample", "Ledare")],
                [coach("Robin Sample", "")],
                []
            ])
        );
    });
}

#[test]
fn a_manual_practice_is_added_changed_and_deleted_and_stands_in_weekday_and_time_order() {
    run(async {
        let (app, admin) = stored().await;
        let crawled = |day: &str| practice(day, "17:00", "18:00", "", "");
        let team = id_of(&app, "Youth Red").await;
        let first = practice("tuesday", "18:00", "19:30", " North  hall ", " indoors ");
        let path = added(&app, &admin, team, "practices", first).await;
        let mut seen = vec![shown(&app, &admin, "Youth Red").await["practices"].clone()];
        let moved = practice("monday", "09:00", "10:00", "", "");
        let status = app.send(&admin, "PUT", &path, moved.clone()).await.status;
        assert_eq!(status, 204);
        seen.push(shown(&app, &admin, "Youth Red").await["practices"].clone());
        let status = app.send(&admin, "DELETE", &path, json!({})).await.status;
        assert_eq!(status, 204);
        seen.push(shown(&app, &admin, "Youth Red").await["practices"].clone());

        let manual = id_of(&app, "Walking group").await;
        added(&app, &admin, manual, "practices", moved.clone()).await;
        seen.push(shown(&app, &admin, "Walking group").await["practices"].clone());

        let tidied = practice("tuesday", "18:00", "19:30", "North hall", "indoors");
        assert_eq!(
            json!(seen),
            json!([
                [crawled("monday"), tidied, crawled("wednesday")],
                [moved, crawled("monday"), crawled("wednesday")],
                [crawled("monday"), crawled("wednesday")],
                [moved]
            ])
        );
    });
}

#[test]
fn an_admin_is_told_which_entries_are_manual_and_their_ids() {
    run(async {
        let (app, admin) = stored().await;
        let team = id_of(&app, "Youth Red").await;
        let path = added(&app, &admin, team, "coaches", coach("Kim Sample", "")).await;
        let answer = app.get(&admin, "/admin/teams").await;
        let entries: Vec<_> = answer.body["teams"][0]["coaches"]
            .as_array()
            .expect("coaches")
            .iter()
            .map(|coach| {
                let id = format!("/admin/teams/{team}/coaches/{}", coach["id"]);
                json!([coach["name"], coach["manual"], id == path])
            })
            .collect();
        assert_eq!(
            json!(entries),
            json!([
                ["Anna Example", false, false],
                ["Kim Sample", true, true]
            ])
        );
    });
}
