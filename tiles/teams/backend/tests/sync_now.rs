//! Sync now and the runs, through skali's real router, against a local site.

#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use std::time::Duration;

use site::{Site, SILENT};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

/// The pause between requests, long enough for a sync to still be going
/// when the answer that started it is read.
const PAUSE: u64 = 100;

/// A list of these teams, by name and path.
fn list_of(teams: &[(&str, &str)]) -> String {
    let items: String = teams
        .iter()
        .map(|(name, path)| {
            format!(
                "<div class=\"list-group-item\">\
                 <a href=\"{path}\" class=\"ListLinkGrey\"><b>{name}</b></a></div>"
            )
        })
        .collect();
    format!(
        "<div class=\"panel panel-default\"><div class=\"panel-collapse\">\
         <div class=\"list-group\">{items}</div></div></div>"
    )
}

/// A team page with these lines in its introduction.
fn team_page(lines: &[&str]) -> String {
    let lines: String = lines.iter().map(|line| format!("<p>{line}</p>")).collect();
    format!(
        "<div class=\"colMid\"><div class=\"section-content published\">\
         <div class=\"template template-type-1\"><div class=\"template-text\">{lines}\
         </div></div></div></div>"
    )
}

/// A site with the teams A and B on its list at `/our-teams`.
async fn club() -> Site {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    site.serve("/our-teams", 200, &list_of(&[("A", "/a"), ("B", "/b")]));
    site.serve("/a", 200, &team_page(&["Coaches", "Anna Example"]));
    site.serve("/b", 200, &team_page(&["Coaches", "Bo Example"]));
    site
}

/// Saves a source with its list at `/our-teams` of `site`.
async fn set_source(app: &TestApp, admin: &Caller, site: &Site, pause: u64) {
    let source = json!({
        "address": format!("{}/our-teams", site.address),
        "coach_headings": ["Coaches"],
        "other_headings": ["Contact"],
        "pause_ms": pause
    });
    let saved = app.send(admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
}

/// The module with a source at `site`, and an admin.
async fn app_reading(site: &Site, pause: u64) -> (TestApp, Caller) {
    let app = TestApp::new(tile_teams::module()).await;
    let admin = app.admin().await;
    set_source(&app, &admin, site, pause).await;
    (app, admin)
}

/// Presses Sync now.
async fn sync_now(app: &TestApp, caller: &Caller) -> (u16, Value) {
    let answer = app.send(caller, "POST", "/admin/sync", json!({})).await;
    (answer.status, answer.body)
}

/// The latest run, as the tab reads it.
async fn latest(app: &TestApp, caller: &Caller) -> Value {
    app.get(caller, "/admin/runs").await.body["runs"][0].clone()
}

/// The latest run once it is no longer going.
async fn ended(app: &TestApp, caller: &Caller) -> Value {
    for _ in 0..500 {
        let run = latest(app, caller).await;
        if run["status"] != "running" {
            return run;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the sync does not end");
}

/// Waits for the site to be asked for `path`.
async fn asked_for(site: &Site, path: &str) {
    for _ in 0..500 {
        if site.requested().iter().any(|asked| asked == path) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{path} is not asked for");
}

/// A sync that has got as far as the page of B, which is never answered.
async fn stuck_at_b() -> (Site, TestApp, Caller) {
    let site = club().await;
    site.serve("/b", SILENT, "");
    let (app, admin) = app_reading(&site, 0).await;
    sync_now(&app, &admin).await;
    asked_for(&site, "/b").await;
    (site, app, admin)
}

#[test]
fn a_run_that_is_going_says_how_far_it_has_come_to_any_admin() {
    run(async {
        let (_site, app, _admin) = stuck_at_b().await;
        let other = app.user("other@club.example").await;
        app.grant_to_user("teams-admin", "other@club.example").await;
        let going = latest(&app, &other).await;
        assert_eq!(
            going["progress"],
            json!({ "read": 1, "left": 0, "current_page": "/b" })
        );
    });
}

#[test]
fn sync_now_answers_while_the_sync_is_still_going_and_it_goes_on_to_its_end() {
    run(async {
        let site = club().await;
        let (app, admin) = app_reading(&site, PAUSE).await;
        let (status, answer) = sync_now(&app, &admin).await;
        let going = latest(&app, &admin).await;
        let done = ended(&app, &admin).await;
        assert_eq!(
            (
                status,
                &answer["run"],
                &going["status"],
                &done["status"],
                &done["added"]
            ),
            (
                202,
                &done["id"],
                &json!("running"),
                &json!("done"),
                &json!(2)
            )
        );
    });
}

#[test]
fn sync_now_is_refused_while_a_sync_is_running() {
    run(async {
        let (_site, app, admin) = stuck_at_b().await;
        assert_eq!(
            sync_now(&app, &admin).await,
            (409, json!({ "reason": "sync_running" }))
        );
    });
}

#[test]
fn sync_now_is_refused_when_no_source_is_saved() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        assert_eq!(
            sync_now(&app, &admin).await,
            (400, json!({ "reason": "no_source" }))
        );
    });
}

/// Presses Sync now and waits for the sync to end.
async fn synced(app: &TestApp, caller: &Caller) -> Value {
    assert_eq!(sync_now(app, caller).await.0, 202);
    ended(app, caller).await
}

#[test]
fn a_run_says_what_it_changed_and_what_it_could_not_read() {
    run(async {
        let site = club().await;
        let practice = "Måndagar 17.00-18.00 North Hall";
        site.serve(
            "/a",
            200,
            &team_page(&["Coaches", "Anna Example", "", practice]),
        );
        let (app, admin) = app_reading(&site, 0).await;
        synced(&app, &admin).await;
        let list = list_of(&[("A2", "/a"), ("B", "/b"), ("C", "/c")]);
        site.serve("/our-teams", 200, &list);
        site.serve("/a", 200, &team_page(&["Onsdag 17-18.30"]));
        site.serve("/b", 404, "");
        site.serve(
            "/c",
            200,
            &team_page(&["Coaches", "Cia Example", "we meet outside"]),
        );
        let ran = synced(&app, &admin).await;
        let a = admin_team(&app, &admin, "A2").await["id"].clone();
        let c = admin_team(&app, &admin, "C").await["id"].clone();
        assert_eq!(
            json!([ran["status"], ran["teams"], ran["errors"], ran["unread"]]),
            json!([
                "done_with_errors",
                {
                    "added": ["C"],
                    "updated": ["A2"],
                    "delisted": [],
                    "returned": [],
                    "without_coaches": ["A2"],
                    "lost_coaches": ["A2"],
                    "lost_practices": ["A2"]
                },
                ["B (/b): the site has no page at the address"],
                [
                    {
                        "team_id": a,
                        "team": "A2",
                        "lines": [{ "line": "Onsdag 17-18.30", "practice": true }]
                    },
                    {
                        "team_id": c,
                        "team": "C",
                        "lines": [{ "line": "we meet outside", "practice": false }]
                    }
                ]
            ])
        );
    });
}

#[test]
fn a_run_names_who_started_it_also_when_that_account_is_deleted() {
    run(async {
        let site = club().await;
        let (app, admin) = app_reading(&site, 0).await;
        let other = app.user("other@club.example").await;
        app.grant_to_user("teams-admin", "other@club.example").await;
        synced(&app, &other).await;
        // What deleting an account leaves of it (ADR 0016)
        sqlx::query(
            "UPDATE skali.users SET status = 'deleted', deleted_at = now(), email = NULL,
                 display_name = NULL WHERE email = 'other@club.example'",
        )
        .execute(app.db())
        .await
        .unwrap();
        synced(&app, &admin).await;
        let name: String =
            sqlx::query_scalar("SELECT display_name FROM skali.users WHERE is_admin")
                .fetch_one(app.db())
                .await
                .unwrap();
        let runs = app.get(&admin, "/admin/runs").await.body["runs"].clone();
        assert_eq!(
            json!([runs[0]["started_by_name"], runs[1]["started_by_name"]]),
            json!([name, "a deleted account"])
        );
    });
}

#[test]
fn starting_a_sync_is_audited_before_it_sets_out_without_names() {
    run(async {
        let (_site, app, admin) = stuck_at_b().await;
        let id = latest(&app, &admin).await["id"].clone();
        let audited: Vec<(String, Value)> = sqlx::query_as(
            "SELECT action, details FROM skali.audit_log WHERE action LIKE 'teams.sync.%'",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(
            audited,
            [("teams.sync.started".to_string(), json!({ "run": id }))]
        );
    });
}

#[test]
fn a_user_without_the_permission_is_refused_the_sync_and_the_runs() {
    run(async {
        let site = club().await;
        let (app, _admin) = app_reading(&site, 0).await;
        let member = app.user("member@club.example").await;
        app.grant_to_user("teams", "member@club.example").await;
        assert_eq!(
            (
                sync_now(&app, &member).await.0,
                app.get(&member, "/admin/runs").await.status,
                site.requested().len(),
            ),
            (403, 403, 0)
        );
    });
}

#[test]
fn a_teams_unread_lines_stay_together_when_earlier_runs_have_them_too() {
    run(async {
        let site = club().await;
        let lines = ["Coaches", "we meet outside", "bring your own ball"];
        site.serve("/a", 200, &team_page(&lines));
        let (app, admin) = app_reading(&site, 0).await;
        synced(&app, &admin).await;
        let latest = synced(&app, &admin).await;
        let id = admin_team(&app, &admin, "A").await["id"].clone();
        let unread = |line: &str| json!({ "line": line, "practice": false });
        assert_eq!(
            latest["unread"],
            json!([{
                "team_id": id,
                "team": "A",
                "lines": [unread("we meet outside"), unread("bring your own ball")]
            }])
        );
    });
}

/// Each team as the Teams tab has it.
async fn admin_teams(app: &TestApp, caller: &Caller) -> Vec<Value> {
    let answer = app.get(caller, "/admin/teams").await;
    answer.body["teams"].as_array().expect("teams").clone()
}

/// The team of that name, as the Teams tab has it.
async fn admin_team(app: &TestApp, caller: &Caller, name: &str) -> Value {
    let teams = admin_teams(app, caller).await;
    let team = teams.into_iter().find(|team| team["name"] == name);
    team.unwrap_or_else(|| panic!("no team {name}"))
}

/// Removes the team of that name.
async fn remove(app: &TestApp, caller: &Caller, name: &str) -> Value {
    let team = admin_team(app, caller, name).await;
    let path = format!("/admin/teams/{}", team["id"]);
    let answer = app.send(caller, "DELETE", &path, json!({})).await;
    assert_eq!(answer.status, 204);
    team
}

/// How often the site was asked for `path`.
fn times_asked(site: &Site, path: &str) -> usize {
    site.requested()
        .iter()
        .filter(|asked| *asked == path)
        .count()
}

#[test]
fn a_sync_leaves_a_removed_team_removed_and_does_not_fetch_its_page() {
    run(async {
        let site = club().await;
        let (app, admin) = app_reading(&site, 0).await;
        synced(&app, &admin).await;
        remove(&app, &admin, "B").await;
        let ran = synced(&app, &admin).await;
        assert_eq!(
            json!([
                admin_team(&app, &admin, "B").await["status"],
                times_asked(&site, "/b"),
                ran["added"],
                ran["teams"]["added"],
                admin_teams(&app, &admin).await.len()
            ]),
            json!(["removed", 1, 0, [], 2])
        );
    });
}

/// The names of a team's coaches.
fn coaches(team: &Value) -> Vec<Value> {
    let coaches = team["coaches"].as_array().expect("coaches");
    coaches.iter().map(|coach| coach["name"].clone()).collect()
}

#[test]
fn a_team_removed_while_a_sync_is_going_is_still_removed_with_what_it_had() {
    run(async {
        let site = club().await;
        let (app, admin) = app_reading(&site, 0).await;
        synced(&app, &admin).await;
        site.serve("/b", 200, &team_page(&["Coaches", "Cia Example"]));
        set_source(&app, &admin, &site, PAUSE).await;
        sync_now(&app, &admin).await;
        // Not before the sync has read which teams are removed: it is at the
        // pages then
        while times_asked(&site, "/a") < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        remove(&app, &admin, "B").await;
        let going = latest(&app, &admin).await["status"].clone();
        ended(&app, &admin).await;
        let team = admin_team(&app, &admin, "B").await;
        assert_eq!(
            json!([going, team["status"], coaches(&team)]),
            json!(["running", "removed", ["Bo Example"]])
        );
    });
}

#[test]
fn a_restored_team_is_active_with_what_it_had_and_the_next_sync_updates_it() {
    run(async {
        let site = club().await;
        let (app, admin) = app_reading(&site, 0).await;
        synced(&app, &admin).await;
        let before = remove(&app, &admin, "B").await;
        site.serve("/b", 200, &team_page(&["Coaches", "Cia Example"]));
        synced(&app, &admin).await;
        let path = format!("/admin/teams/{}/restore", before["id"]);
        let restored = app.send(&admin, "POST", &path, json!({})).await.status;
        let then = admin_team(&app, &admin, "B").await;
        synced(&app, &admin).await;
        let after = admin_team(&app, &admin, "B").await;
        assert_eq!(
            json!([
                restored,
                [then["id"], then["status"], coaches(&then)],
                [after["id"], coaches(&after)]
            ]),
            json!([
                204,
                [before["id"], "active", ["Bo Example"]],
                [before["id"], ["Cia Example"]]
            ])
        );
    });
}

#[test]
fn a_sync_leaves_manual_teams_as_they_are_also_one_named_as_a_listed_team() {
    run(async {
        let site = club().await;
        let (app, admin) = app_reading(&site, 0).await;
        synced(&app, &admin).await;
        let added = app
            .send(&admin, "POST", "/admin/teams", json!({ "name": "B" }))
            .await;
        let manual = |teams: Vec<Value>| {
            teams
                .into_iter()
                .find(|team| team["id"] == added.body["id"])
        };
        let before = manual(admin_teams(&app, &admin).await).expect("the manual team");
        let ran = synced(&app, &admin).await;
        let teams = admin_teams(&app, &admin).await;
        assert_eq!(
            json!([ran["added"], ran["updated"], teams.len()]),
            json!([0, 0, 3])
        );
        assert_eq!(manual(teams), Some(before));
    });
}

#[test]
fn a_sync_that_adds_changes_or_removes_entries_leaves_the_manual_ones() {
    run(async {
        let site = club().await;
        let (app, admin) = app_reading(&site, 0).await;
        synced(&app, &admin).await;
        let team = admin_team(&app, &admin, "A").await["id"].clone();
        for (what, entry) in [
            ("coaches", json!({ "name": "Kim Sample", "role": "" })),
            (
                "practices",
                json!({ "weekday": "friday", "starts_at": "17:00", "ends_at": "18:00" }),
            ),
        ] {
            let path = format!("/admin/teams/{team}/{what}");
            let added = app.send(&admin, "POST", &path, entry).await;
            assert_eq!(added.status, 201);
        }
        let mut seen = Vec::new();
        for lines in [
            &["Coaches", "Cia Example", "", "M\u{e5}ndag 17.00-18.00"][..],
            &["Coaches", "Bo Example", "", "Tisdag 17.00-18.00"],
            &["Welcome"],
        ] {
            site.serve("/a", 200, &team_page(lines));
            synced(&app, &admin).await;
            let team = admin_team(&app, &admin, "A").await;
            let listed = |what: &str, by: &str| -> Vec<Value> {
                let entries = team[what].as_array().expect("entries").iter();
                entries.map(|entry| entry[by].clone()).collect()
            };
            seen.push(json!([
                listed("coaches", "name"),
                listed("practices", "weekday")
            ]));
        }
        assert_eq!(
            json!(seen),
            json!([
                [["Cia Example", "Kim Sample"], ["monday", "friday"]],
                [["Bo Example", "Kim Sample"], ["tuesday", "friday"]],
                [["Kim Sample"], ["friday"]]
            ])
        );
    });
}
