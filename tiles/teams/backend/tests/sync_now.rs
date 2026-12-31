//! Sync now and the runs, through skali's real router, against a local site.

#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use std::time::Duration;

use site::{Site, SILENT};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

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
async fn set_source(app: &TestApp, admin: &Caller, site: &Site) {
    let source = json!({
        "address": format!("{}/our-teams", site.address),
        "coach_headings": ["Coaches"],
        "other_headings": ["Contact"],
        "pause_ms": 0
    });
    let saved = app.send(admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
}

/// The module with a source at `site`, and an admin.
async fn app_reading(site: &Site) -> (TestApp, Caller) {
    let app = TestApp::new(tile_teams::module()).await;
    let admin = app.admin().await;
    set_source(&app, &admin, site).await;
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

/// Waits for the site to have been asked for `path` this many times.
async fn asked_for(site: &Site, path: &str, times: usize) {
    for _ in 0..500 {
        if times_asked(site, path) >= times {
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
    let (app, admin) = app_reading(&site).await;
    sync_now(&app, &admin).await;
    asked_for(&site, "/b", 1).await;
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
        site.hold("/b");
        let (app, admin) = app_reading(&site).await;
        let (status, answer) = sync_now(&app, &admin).await;
        let going = latest(&app, &admin).await;
        asked_for(&site, "/b", 1).await;
        site.release("/b").await;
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
        let (app, admin) = app_reading(&site).await;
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

/// Lets another user than `admin` run a sync.
async fn synced_by_another(app: &TestApp) {
    let other = app.user("other@club.example").await;
    app.grant_to_user("teams-admin", "other@club.example").await;
    synced(app, &other).await;
}

/// Leaves of that user what deleting an account leaves (ADR 0016).
async fn delete_the_other(app: &TestApp) {
    sqlx::query(
        "UPDATE skali.users SET status = 'deleted', deleted_at = now(), email = NULL,
             display_name = NULL WHERE email = 'other@club.example'",
    )
    .execute(app.db())
    .await
    .unwrap();
}

#[test]
fn a_run_names_who_started_it_also_when_that_account_is_deleted() {
    run(async {
        let site = club().await;
        let (app, admin) = app_reading(&site).await;
        synced_by_another(&app).await;
        delete_the_other(&app).await;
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
fn a_run_of_a_deleted_account_says_so_in_swedish_when_swedish_is_in_force() {
    run(async {
        let site = club().await;
        let (app, admin) = app_reading(&site).await;
        synced_by_another(&app).await;
        delete_the_other(&app).await;
        app.set_language("sv").await;
        let run = latest(&app, &admin).await;
        assert_eq!(run["started_by_name"], "ett raderat konto");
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
        let (app, _admin) = app_reading(&site).await;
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
        let (app, admin) = app_reading(&site).await;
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
        let (app, admin) = app_reading(&site).await;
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
        let (app, admin) = app_reading(&site).await;
        synced(&app, &admin).await;
        site.serve("/b", 200, &team_page(&["Coaches", "Cia Example"]));
        site.hold("/b");
        sync_now(&app, &admin).await;
        // Not before the sync has read which teams are removed: it is at the
        // pages then, and stays there until the page of B is let go
        asked_for(&site, "/b", 2).await;
        remove(&app, &admin, "B").await;
        let going = latest(&app, &admin).await["status"].clone();
        site.release("/b").await;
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
        let (app, admin) = app_reading(&site).await;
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
        let (app, admin) = app_reading(&site).await;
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
        let (app, admin) = app_reading(&site).await;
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

/// Each coach of this team with their user's id, as the Teams tab gets them.
async fn linked(app: &TestApp, admin: &Caller, team: &str) -> Vec<(Value, Value)> {
    let coaches = admin_team(app, admin, team).await["coaches"].clone();
    let coaches = coaches.as_array().expect("coaches");
    coaches
        .iter()
        .map(|coach| (coach["name"].clone(), coach["user"]["id"].clone()))
        .collect()
}

/// A club whose team A has Anna Example, Bo Example and Cia Example as
/// coaches, and team B nobody.
async fn three_coaches() -> (Site, TestApp, Caller) {
    let site = club().await;
    let page = team_page(&["Coaches", "Anna Example", "Bo Example", "Cia Example"]);
    site.serve("/a", 200, &page);
    site.serve("/b", 200, &team_page(&[]));
    let (app, admin) = app_reading(&site).await;
    (site, app, admin)
}

/// An active user with this name.
async fn active_user(app: &TestApp, email: &str, name: &str) -> i64 {
    app.user(email).await;
    let id = app.user_id(email).await;
    sqlx::query("UPDATE skali.users SET display_name = $2 WHERE id = $1")
        .bind(id)
        .bind(name)
        .execute(app.db())
        .await
        .unwrap();
    id
}

#[test]
fn a_sync_links_a_coach_only_when_exactly_one_active_user_has_the_name() {
    run(async {
        let (_site, app, admin) = three_coaches().await;
        let anna = app.register_user("anna  EXAMPLE").await;
        // A disabled user is not active, so this Anna does not stand in the way
        let gone = active_user(&app, "gone@club.example", "Anna Example").await;
        sqlx::query("UPDATE skali.users SET status = 'disabled' WHERE id = $1")
            .bind(gone)
            .execute(app.db())
            .await
            .unwrap();
        app.register_user("Bo Example").await;
        active_user(&app, "bo@club.example", "Bo Example").await;
        let ran = synced(&app, &admin).await;
        assert_eq!(
            (linked(&app, &admin, "A").await, ran["not_linked"].clone()),
            (
                vec![
                    (json!("Anna Example"), json!(anna)),
                    (json!("Bo Example"), Value::Null),
                    (json!("Cia Example"), Value::Null),
                ],
                json!([
                    { "team": "A", "coach": "Bo Example", "why": "several_users" },
                    { "team": "A", "coach": "Cia Example", "why": "no_user" },
                ])
            )
        );
    });
}

#[test]
fn a_dry_run_says_what_it_would_link_and_links_nothing() {
    run(async {
        let (_site, app, admin) = three_coaches().await;
        synced(&app, &admin).await;
        app.register_user("Anna Example").await;
        app.register_user("Bo Example").await;
        app.register_user("Bo Example").await;
        let said = app
            .command("admin@club.example", &["sync", "--dry-run"])
            .await
            .unwrap();
        let lines: Vec<&str> = said
            .lines()
            .filter(|line| line.starts_with("would link: ") || line.starts_with("not linked: "))
            .collect();
        assert_eq!(
            (lines, linked(&app, &admin, "A").await[0].1.clone()),
            (
                vec![
                    "would link: A Anna Example",
                    "not linked: A Bo Example: several users have the name",
                    "not linked: A Cia Example: no user has the name",
                ],
                Value::Null
            )
        );
    });
}

#[test]
fn a_link_or_unlink_by_hand_stays_and_a_later_account_is_linked_at_the_next_sync() {
    run(async {
        let (_site, app, admin) = three_coaches().await;
        app.register_user("Anna Example").await;
        synced(&app, &admin).await;
        let other = app.register_user("Robin Example").await;
        let team = admin_team(&app, &admin, "A").await;
        let link_of = |at: usize| {
            format!(
                "/admin/teams/{}/coaches/{}/user",
                team["id"], team["coaches"][at]["id"]
            )
        };
        // Anna is unlinked by hand, and Bo linked to a user of another name
        let unlinked = app.send(&admin, "DELETE", &link_of(0), json!({})).await;
        let by_hand = app
            .send(&admin, "PUT", &link_of(1), json!({ "user": other }))
            .await;
        assert_eq!((unlinked.status, by_hand.status), (204, 204));
        app.register_user("Bo Example").await;
        let cia = app.register_user("Cia Example").await;
        // Twice: what one sync keeps, the next must keep too
        synced(&app, &admin).await;
        synced(&app, &admin).await;
        assert_eq!(
            linked(&app, &admin, "A").await,
            [
                (json!("Anna Example"), Value::Null),
                (json!("Bo Example"), json!(other)),
                (json!("Cia Example"), json!(cia)),
            ]
        );
    });
}

#[test]
fn a_team_unticked_for_a_user_is_not_linked_again_by_a_sync() {
    run(async {
        let (_site, app, admin) = three_coaches().await;
        let anna = app.register_user("Anna Example").await;
        synced(&app, &admin).await;
        let path = format!("/admin/users/{anna}/teams");
        app.send(&admin, "PUT", &path, json!({ "teams": [] })).await;
        synced(&app, &admin).await;
        assert_eq!(linked(&app, &admin, "A").await[0].1, Value::Null);
    });
}

#[test]
fn a_link_a_sync_makes_is_audited_and_shows_nobody_more_than_the_name() {
    run(async {
        let (_site, app, admin) = three_coaches().await;
        let anna = active_user(&app, "anna@club.example", "Anna Example").await;
        synced(&app, &admin).await;
        assert_eq!(linked(&app, &admin, "A").await[0].1, json!(anna));
        let audited: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM skali.audit_log WHERE action = 'teams.coach.linked'",
        )
        .fetch_one(app.db())
        .await
        .unwrap();
        assert_eq!(audited, 1);
        // The page and MCP: the name and the role, no address and no user
        app.grant_to_public("teams").await;
        app.mcp_settings(true, true).await;
        let page = app.get(&admin, "/teams").await.body;
        let params = json!({ "name": "list_teams", "arguments": {} });
        let said = app.mcp("tools/call", params).await.body;
        let coach = &page["teams"][0]["coaches"][0];
        assert_eq!(*coach, json!({ "name": "Anna Example", "role": "Coaches" }));
        let said = said.to_string();
        assert!(said.contains("Anna Example"), "{said}");
        for hidden in ["anna@club.example", "user"] {
            assert!(!said.contains(hidden), "{said}");
        }
    });
}

#[test]
fn a_coach_keeps_their_name_on_the_team_when_the_linked_user_is_deleted() {
    run(async {
        let (_site, app, admin) = three_coaches().await;
        let anna = app.register_user("Anna Example").await;
        synced(&app, &admin).await;
        assert_eq!(app.delete_user(anna).await, Ok(()));
        assert_eq!(
            linked(&app, &admin, "A").await[0],
            (json!("Anna Example"), Value::Null)
        );
    });
}
