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

/// The status and reason of an answer.
async fn answered(app: &TestApp, caller: &Caller, method: &str, path: &str, body: Value) -> Value {
    let answer = app.send(caller, method, path, body).await;
    json!([answer.status, answer.body["reason"]])
}

/// The path of the team's only crawled coach, or practice of Monday.
async fn crawled_path(app: &TestApp, team: i64, what: &str, table: &str) -> String {
    let id: i64 = sqlx::query_scalar(&format!(
        "SELECT min(id) FROM teams.{table} WHERE team_id = $1 AND origin = 'svenskalag'"
    ))
    .bind(team)
    .fetch_one(app.db())
    .await
    .unwrap();
    format!("/admin/teams/{team}/{what}/{id}")
}

#[test]
fn a_crawled_entry_is_neither_changed_nor_deleted() {
    run(async {
        let (app, admin) = stored().await;
        let team = id_of(&app, "Youth Red").await;
        let before = shown(&app, &admin, "Youth Red").await;
        let coach_path = crawled_path(&app, team, "coaches", "coach").await;
        let practice_path = crawled_path(&app, team, "practices", "practice").await;
        let monday = practice("monday", "08:00", "09:00", "", "");
        let mut answers = Vec::new();
        for (method, path, body) in [
            ("PUT", &coach_path, coach("Kim Sample", "")),
            ("DELETE", &coach_path, json!({})),
            ("PUT", &practice_path, monday),
            ("DELETE", &practice_path, json!({})),
        ] {
            answers.push(answered(&app, &admin, method, path, body).await);
        }
        let refused = json!([409, "entry_crawled"]);
        assert_eq!(
            (answers, shown(&app, &admin, "Youth Red").await),
            (vec![refused; 4], before)
        );
    });
}

#[test]
fn a_blank_name_no_weekday_and_an_end_not_after_the_start_are_refused_with_a_reason() {
    run(async {
        let (app, admin) = stored().await;
        let team = id_of(&app, "Walking group").await;
        let coaches = format!("/admin/teams/{team}/coaches");
        let practices = format!("/admin/teams/{team}/practices");
        let on = |weekday: &str, starts: &str, ends: &str| practice(weekday, starts, ends, "", "");
        let mut answers = Vec::new();
        for (path, body) in [
            (&coaches, coach(" \t ", "Ledare")),
            (&coaches, json!({})),
            (&practices, on("", "17:00", "18:00")),
            (&practices, on("someday", "17:00", "18:00")),
            (&practices, on("monday", "", "18:00")),
            (&practices, on("monday", "17:00", "25:00")),
            (&practices, on("monday", "17:00", "17:00")),
            (&practices, on("monday", "17:00", "9:00")),
        ] {
            answers.push(answered(&app, &admin, "POST", path, body).await);
        }
        let changed = added(&app, &admin, team, "coaches", coach("Kim Sample", "")).await;
        answers.push(answered(&app, &admin, "PUT", &changed, coach("", "")).await);
        let reasons: Vec<_> = [
            "name_empty",
            "name_empty",
            "weekday_unknown",
            "weekday_unknown",
            "start_invalid",
            "end_invalid",
            "end_not_after_start",
            "end_not_after_start",
            "name_empty",
        ]
        .map(|reason| json!([400, reason]))
        .into();
        assert_eq!(answers, reasons);
        let walking = shown(&app, &admin, "Walking group").await;
        assert_eq!(
            json!([walking["coaches"], walking["practices"]]),
            json!([[coach("Kim Sample", "")], []])
        );
    });
}

#[test]
fn what_is_no_longer_there_and_an_add_to_a_removed_team_are_refused() {
    run(async {
        let (app, admin) = stored().await;
        let team = id_of(&app, "Youth Red").await;
        let other = id_of(&app, "Walking group").await;
        let kim = coach("Kim Sample", "");
        let path = added(&app, &admin, team, "coaches", kim.clone()).await;
        // The entry is another team's
        let entry = path.rsplit('/').next().unwrap();
        let mut answers = Vec::new();
        for (method, path) in [
            ("PUT", format!("/admin/teams/{other}/coaches/{entry}")),
            ("DELETE", format!("/admin/teams/{team}/practices/999999")),
            ("POST", "/admin/teams/999999/coaches".to_string()),
        ] {
            answers.push(answered(&app, &admin, method, &path, kim.clone()).await);
        }
        let removed = format!("/admin/teams/{team}");
        app.send(&admin, "DELETE", &removed, json!({})).await;
        let coaches = format!("{removed}/coaches");
        answers.push(answered(&app, &admin, "POST", &coaches, kim).await);
        assert_eq!(
            json!(answers),
            json!([
                [404, "coach_unknown"],
                [404, "practice_unknown"],
                [404, "team_unknown"],
                [409, "team_removed"]
            ])
        );
    });
}

#[test]
fn manual_entries_stay_with_a_removed_team_and_go_with_a_deleted_one() {
    run(async {
        let (app, admin) = stored().await;
        let crawled = id_of(&app, "Youth Red").await;
        let manual = id_of(&app, "Walking group").await;
        for team in [crawled, manual] {
            added(&app, &admin, team, "coaches", coach("Kim Sample", "")).await;
        }
        let path = format!("/admin/teams/{crawled}");
        app.send(&admin, "DELETE", &path, json!({})).await;
        app.send(&admin, "POST", &format!("{path}/restore"), json!({}))
            .await;
        let path = format!("/admin/teams/{manual}");
        app.send(&admin, "DELETE", &path, json!({})).await;
        let left: Vec<i64> =
            sqlx::query_scalar("SELECT team_id FROM teams.coach WHERE origin = 'manual'")
                .fetch_all(app.db())
                .await
                .unwrap();
        assert_eq!(left, [crawled]);
    });
}

#[test]
fn every_change_is_audited_with_ids_and_no_names() {
    run(async {
        let (app, admin) = stored().await;
        let team = id_of(&app, "Youth Red").await;
        let mut expected = Vec::new();
        for (kind, what, entry) in [
            ("coach", "coaches", coach("Kim Sample", "Ledare")),
            (
                "practice",
                "practices",
                practice("monday", "17:00", "18:00", "North hall", "Kim has the key"),
            ),
        ] {
            let path = added(&app, &admin, team, what, entry.clone()).await;
            app.send(&admin, "PUT", &path, entry).await;
            app.send(&admin, "DELETE", &path, json!({})).await;
            let id = path.rsplit('/').next().unwrap().to_string();
            for done in ["added", "changed", "deleted"] {
                expected.push((
                    format!("teams.{kind}.{done}"),
                    kind.to_string(),
                    id.clone(),
                    json!({ "team": team }),
                ));
            }
        }
        let audited: Vec<(String, String, String, Value)> = sqlx::query_as(
            "SELECT action, target_kind, target_id, details FROM skali.audit_log ORDER BY id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(audited, expected);
    });
}

#[test]
fn a_user_without_the_permission_is_refused_each_route() {
    run(async {
        let (app, _admin) = stored().await;
        let member = app.user("player@club.example").await;
        app.grant_to_user("teams", "player@club.example").await;
        let mut answers = Vec::new();
        for what in ["coaches", "practices"] {
            for (method, path) in [
                ("POST", format!("/admin/teams/1/{what}")),
                ("PUT", format!("/admin/teams/1/{what}/1")),
                ("DELETE", format!("/admin/teams/1/{what}/1")),
            ] {
                answers.push(app.send(&member, method, &path, json!({})).await.status);
            }
        }
        assert_eq!(answers, [403; 6]);
    });
}
