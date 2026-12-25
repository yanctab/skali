//! `GET /teams`, called through skali's real router, on stored teams.

use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

/// Teams in every state, as syncs and admins leave them. No route stores a
/// delisted, removed or manual entry yet.
const STORED: &str = "
    INSERT INTO teams.team (name, origin, source_ref, group_heading, status, position)
    VALUES ('Seniors', 'svenskalag', '/seniors', 'Seniors', 'active', 1),
           ('Youth Red', 'svenskalag', '/youth-red', 'Youth', 'active', 0),
           ('Walking group', 'manual', NULL, '', 'active', 2),
           ('Gone', 'svenskalag', '/gone', 'Youth', 'delisted', 3),
           ('Camp', 'svenskalag', '/camp', 'Youth', 'removed', 4);

    INSERT INTO teams.coach (team_id, name, role, origin, position)
    SELECT id, c.name, c.role, c.origin, c.position FROM teams.team,
        (VALUES ('Kim Sample', 'Ledare', 'manual', 1),
                ('Anna Example', 'Tränare', 'svenskalag', 0))
        AS c (name, role, origin, position)
    WHERE team.name = 'Youth Red';

    INSERT INTO teams.practice
        (team_id, weekday, starts_at, ends_at, venue, note, origin, position)
    SELECT id, p.weekday, p.starts_at::time, p.ends_at::time, p.venue, p.note, p.origin,
           p.position
    FROM teams.team,
        (VALUES (7, '10:00', '11:00', '', '', 'svenskalag', 0),
                (1, '18:00', '19:30', 'North hall', 'every other week', 'manual', 1),
                (1, '08:00', '09:00', 'South hall', '', 'svenskalag', 2))
        AS p (weekday, starts_at, ends_at, venue, note, origin, position)
    WHERE team.name = 'Youth Red'";

/// The entries of the audit log about teams, the oldest first.
async fn audited(app: &TestApp) -> Vec<(String, String, String, Value)> {
    sqlx::query_as(
        "SELECT action, target_kind, target_id, details FROM skali.audit_log
         WHERE action LIKE 'teams.team.%' ORDER BY id",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

#[test]
fn the_active_teams_are_given_in_list_order_with_coaches_and_practices() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
        let admin = app.admin().await;
        let answer = app.get(&admin, "/teams").await;
        let practice = |weekday: &str, starts: &str, ends: &str, venue: &str, note: &str| {
            json!({
                "weekday": weekday, "starts_at": starts, "ends_at": ends,
                "venue": venue, "note": note
            })
        };
        assert_eq!(
            answer.body,
            json!({ "teams": [
                {
                    "name": "Youth Red",
                    "group": "Youth",
                    "coaches": [
                        { "name": "Anna Example", "role": "Tränare" },
                        { "name": "Kim Sample", "role": "Ledare" }
                    ],
                    "practices": [
                        practice("monday", "08:00", "09:00", "South hall", ""),
                        practice("monday", "18:00", "19:30", "North hall", "every other week"),
                        practice("sunday", "10:00", "11:00", "", "")
                    ]
                },
                { "name": "Seniors", "group": "Seniors", "coaches": [], "practices": [] },
                { "name": "Walking group", "group": "", "coaches": [], "practices": [] }
            ] })
        );
    });
}

#[test]
fn an_admin_gets_every_team_with_its_id_status_coaches_and_practices() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
        let admin = app.admin().await;
        let answer = app.get(&admin, "/admin/teams").await;
        let teams = answer.body["teams"].as_array().expect("teams");
        let listed: Vec<_> = teams
            .iter()
            .map(|team| {
                json!([
                    team["id"].is_i64(),
                    team["name"],
                    team["group"],
                    team["status"],
                    team["coaches"].as_array().map(Vec::len),
                    team["practices"].as_array().map(Vec::len)
                ])
            })
            .collect();
        assert_eq!(
            json!(listed),
            json!([
                [true, "Youth Red", "Youth", "active", 2, 3],
                [true, "Seniors", "Seniors", "active", 0, 0],
                [true, "Gone", "Youth", "delisted", 0, 0],
                [true, "Camp", "Youth", "removed", 0, 0],
                [true, "Walking group", "", "active", 0, 0]
            ])
        );
    });
}

#[test]
fn a_restore_of_what_is_not_removed_and_a_change_of_no_team_are_refused() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
        let admin = app.admin().await;
        let id: i64 = sqlx::query_scalar("SELECT id FROM teams.team WHERE name = 'Seniors'")
            .fetch_one(app.db())
            .await
            .unwrap();
        let mut answers = Vec::new();
        for (method, path) in [
            ("POST", format!("/admin/teams/{id}/restore")),
            ("POST", "/admin/teams/999999/restore".to_string()),
            ("DELETE", "/admin/teams/999999".to_string()),
        ] {
            let answer = app.send(&admin, method, &path, json!({})).await;
            answers.push((answer.status, answer.body));
        }
        let unknown = (404, json!({ "reason": "team_unknown" }));
        assert_eq!(
            answers,
            [
                (409, json!({ "reason": "team_not_removed" })),
                unknown.clone(),
                unknown
            ]
        );
    });
}

#[test]
fn a_removal_and_a_restore_are_audited_with_the_teams_id_and_no_names() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
        let admin = app.admin().await;
        let id: i64 = sqlx::query_scalar("SELECT id FROM teams.team WHERE name = 'Youth Red'")
            .fetch_one(app.db())
            .await
            .unwrap();
        let path = format!("/admin/teams/{id}");
        app.send(&admin, "DELETE", &path, json!({})).await;
        app.send(&admin, "POST", &format!("{path}/restore"), json!({}))
            .await;
        let entry = |action: &str| {
            (
                action.to_string(),
                "team".to_string(),
                id.to_string(),
                json!({}),
            )
        };
        assert_eq!(
            audited(&app).await,
            [entry("teams.team.removed"), entry("teams.team.restored")]
        );
    });
}

#[test]
fn an_added_team_is_in_the_teams_under_its_group_and_one_without_a_group_comes_last() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
        let admin = app.admin().await;
        let mut statuses = Vec::new();
        for team in [
            json!({ "name": "Choir" }),
            json!({ "name": "Masters", "group": "Veterans" }),
            json!({ "name": " Youth Blue ", "group": " Youth " }),
        ] {
            statuses.push(app.send(&admin, "POST", "/admin/teams", team).await.status);
        }
        let answer = app.get(&admin, "/teams").await;
        let teams: Vec<_> = answer.body["teams"]
            .as_array()
            .expect("teams")
            .iter()
            .map(|team| json!([team["name"], team["group"]]))
            .collect();
        assert_eq!(
            json!([statuses, teams]),
            json!([
                [201, 201, 201],
                [
                    ["Youth Red", "Youth"],
                    ["Youth Blue", "Youth"],
                    ["Seniors", "Seniors"],
                    ["Masters", "Veterans"],
                    ["Choir", ""],
                    ["Walking group", ""]
                ]
            ])
        );
    });
}

/// The names of `GET /teams`, each with its group.
async fn shown(app: &TestApp, caller: &Caller) -> Vec<Value> {
    app.get(caller, "/teams").await.body["teams"]
        .as_array()
        .expect("teams")
        .iter()
        .map(|team| json!([team["name"], team["group"]]))
        .collect()
}

/// The `id` of the stored team with this name.
async fn id_of(app: &TestApp, name: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM teams.team WHERE name = $1")
        .bind(name)
        .fetch_one(app.db())
        .await
        .unwrap()
}

#[test]
fn the_name_and_group_of_a_manual_team_are_changed_and_those_of_a_crawled_one_are_not() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
        let admin = app.admin().await;
        let mut answers = Vec::new();
        for id in [
            id_of(&app, "Walking group").await,
            id_of(&app, "Seniors").await,
            999999,
        ] {
            let change = json!({ "name": "Walkers", "group": "Youth" });
            let path = format!("/admin/teams/{id}");
            let answer = app.send(&admin, "PUT", &path, change).await;
            answers.push(json!([answer.status, answer.body["reason"]]));
        }
        assert_eq!(
            json!([answers, shown(&app, &admin).await]),
            json!([
                [[204, null], [409, "team_crawled"], [404, "team_unknown"]],
                [
                    ["Youth Red", "Youth"],
                    ["Walkers", "Youth"],
                    ["Seniors", "Seniors"]
                ]
            ])
        );
    });
}

#[test]
fn a_deleted_manual_team_is_gone_and_not_among_the_removed_ones() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
        let admin = app.admin().await;
        let path = format!("/admin/teams/{}", id_of(&app, "Walking group").await);
        let status = app.send(&admin, "DELETE", &path, json!({})).await.status;
        let answer = app.get(&admin, "/admin/teams").await;
        let there = answer.body["teams"]
            .as_array()
            .expect("teams")
            .iter()
            .any(|team| team["name"] == "Walking group");
        assert_eq!((status, there), (204, false));
    });
}

#[test]
fn a_blank_name_is_refused_and_nothing_is_added_or_changed() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
        let admin = app.admin().await;
        let before = shown(&app, &admin).await;
        let change = format!("/admin/teams/{}", id_of(&app, "Walking group").await);
        let mut answers = Vec::new();
        for (method, path) in [("POST", "/admin/teams"), ("PUT", change.as_str())] {
            let answer = app
                .send(&admin, method, path, json!({ "name": " \t " }))
                .await;
            answers.push(json!([answer.status, answer.body["reason"]]));
        }
        let no_name = app.send(&admin, "POST", "/admin/teams", json!({})).await;
        answers.push(json!([no_name.status, no_name.body["reason"]]));
        assert_eq!(
            (json!(answers), shown(&app, &admin).await),
            (
                json!([
                    [400, "name_empty"],
                    [400, "name_empty"],
                    [400, "team_invalid"]
                ]),
                before
            )
        );
    });
}

#[test]
fn an_add_a_change_and_a_delete_are_audited_with_the_teams_id_and_no_names() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        let team = json!({ "name": "Choir", "group": "Youth" });
        let added = app.send(&admin, "POST", "/admin/teams", team).await;
        let id = added.body["id"].as_i64().expect("an id");
        let path = format!("/admin/teams/{id}");
        app.send(&admin, "PUT", &path, json!({ "name": "Singers" }))
            .await;
        app.send(&admin, "DELETE", &path, json!({})).await;
        let entry = |action: &str| {
            (
                action.to_string(),
                "team".to_string(),
                id.to_string(),
                json!({}),
            )
        };
        assert_eq!(
            audited(&app).await,
            [
                entry("teams.team.added"),
                entry("teams.team.changed"),
                entry("teams.team.deleted")
            ]
        );
    });
}

#[test]
fn an_admin_is_told_which_teams_are_manual() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        sqlx::raw_sql(STORED).execute(app.db()).await.unwrap();
        let admin = app.admin().await;
        let answer = app.get(&admin, "/admin/teams").await;
        let manual: Vec<_> = answer.body["teams"]
            .as_array()
            .expect("teams")
            .iter()
            .filter(|team| team["manual"] == true)
            .map(|team| team["name"].clone())
            .collect();
        assert_eq!(manual, ["Walking group"]);
    });
}
