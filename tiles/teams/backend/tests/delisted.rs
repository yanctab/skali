//! Teams that leave the team list, and a list that moves: through skali's
//! real router and command line, against a local site.

#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use std::time::Duration;

use site::Site;
use skali_module_api::serde_json::{self, Value};
use skali_testing::{json, run, Caller, TestApp};

const ADMIN: &str = "admin@club.example";

/// Serves a team list of the teams with these paths, each named by its path's
/// last part in upper case, and a page for each with one coach.
fn list(site: &Site, paths: &[&str]) {
    let items: String = paths
        .iter()
        .map(|path| {
            let name = path[1..].to_uppercase();
            site.serve(
                path,
                200,
                &format!(
                    "<div class=\"colMid\"><div class=\"section-content published\">\
                     <div class=\"template template-type-1\"><div class=\"template-text\">\
                     <p>Coaches</p><p>Coach {name}</p></div></div></div></div>"
                ),
            );
            format!(
                "<div class=\"list-group-item\">\
                 <a href=\"{path}\" class=\"ListLinkGrey\"><b>{name}</b></a></div>"
            )
        })
        .collect();
    site.serve(
        "/our-teams",
        200,
        &format!(
            "<div class=\"panel panel-default\"><div class=\"panel-collapse\">\
             <div class=\"list-group\">{items}</div></div></div>"
        ),
    );
}

/// The settings of a source with its list at `address`.
fn source(address: &str) -> Value {
    json!({
        "address": address,
        "coach_headings": ["Coaches"],
        "other_headings": ["Contact"],
        "pause_ms": 0
    })
}

/// A site with the teams A and B, the module reading it, synced once.
async fn club() -> (Site, TestApp, Caller) {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    list(&site, &["/a", "/b"]);
    let app = TestApp::new(tile_teams::module()).await;
    let admin = app.admin().await;
    let address = format!("{}/our-teams", site.address);
    let saved = app
        .send(&admin, "PUT", "/admin/source", source(&address))
        .await;
    assert_eq!(saved.status, 200);
    synced(&app, &admin).await;
    (site, app, admin)
}

/// Presses Sync now and gives the run once it has ended.
async fn synced(app: &TestApp, caller: &Caller) -> Value {
    let started = app.send(caller, "POST", "/admin/sync", json!({})).await;
    assert_eq!(started.status, 202);
    for _ in 0..500 {
        let runs = app.get(caller, "/admin/runs").await;
        let latest = runs.body["runs"][0].clone();
        if latest["status"] != "running" {
            return latest;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the sync does not end");
}

/// Each team as the Teams tab has it.
async fn admin_teams(app: &TestApp, caller: &Caller) -> Vec<Value> {
    let answer = app.get(caller, "/admin/teams").await;
    answer.body["teams"].as_array().expect("teams").clone()
}

/// The team of that name, as the Teams tab has it.
async fn team(app: &TestApp, caller: &Caller, name: &str) -> Value {
    let teams = admin_teams(app, caller).await;
    let team = teams.into_iter().find(|team| team["name"] == name);
    team.unwrap_or_else(|| panic!("no team {name}"))
}

/// The names of the teams members see.
async fn shown(app: &TestApp, caller: &Caller) -> Vec<Value> {
    let answer = app.get(caller, "/teams").await;
    let teams = answer.body["teams"].as_array().expect("teams");
    teams.iter().map(|team| team["name"].clone()).collect()
}

/// Does this to the team of that name.
async fn act(app: &TestApp, caller: &Caller, method: &str, name: &str, what: &str) -> (u16, Value) {
    let id = team(app, caller, name).await["id"].clone();
    let path = format!("/admin/teams/{id}{what}");
    let answer = app.send(caller, method, &path, json!({})).await;
    (answer.status, answer.body)
}

async fn add_coach(app: &TestApp, caller: &Caller, team_name: &str, name: &str) {
    let id = team(app, caller, team_name).await["id"].clone();
    let path = format!("/admin/teams/{id}/coaches");
    let body = json!({ "name": name, "role": "Ledare" });
    let added = app.send(caller, "POST", &path, body).await;
    assert_eq!(added.status, 201);
}

/// Each coach of the team and whether they were added by hand.
fn coaches(team: &Value) -> Vec<(Value, Value)> {
    let coaches = team["coaches"].as_array().expect("coaches");
    let pair = |coach: &Value| (coach["name"].clone(), coach["manual"].clone());
    coaches.iter().map(pair).collect()
}

#[test]
fn a_team_that_left_the_list_is_delisted_and_shown_to_no_member_or_llm() {
    run(async {
        let (site, app, admin) = club().await;
        app.mcp_settings(true, true).await;
        app.grant_to_public("teams").await;
        list(&site, &["/a"]);
        synced(&app, &admin).await;
        let params = json!({ "name": "list_teams", "arguments": {} });
        let answer = app.mcp("tools/call", params).await;
        let text = answer.body["result"]["content"][0]["text"].as_str();
        let listed: Value = serde_json::from_str(text.expect("an answer")).expect("teams");
        assert_eq!(
            json!([
                team(&app, &admin, "B").await["status"],
                shown(&app, &admin).await,
                listed.as_array().map(Vec::len)
            ]),
            json!(["delisted", ["A"], 1])
        );
    });
}

#[test]
fn a_manual_team_is_never_delisted_and_a_removed_one_stays_removed() {
    run(async {
        let (site, app, admin) = club().await;
        let body = json!({ "name": "Walkers" });
        app.send(&admin, "POST", "/admin/teams", body).await;
        act(&app, &admin, "DELETE", "B", "").await;
        list(&site, &["/a"]);
        synced(&app, &admin).await;
        let off_the_list = team(&app, &admin, "B").await["status"].clone();
        list(&site, &["/a", "/b"]);
        synced(&app, &admin).await;
        assert_eq!(
            json!([
                team(&app, &admin, "Walkers").await["status"],
                off_the_list,
                team(&app, &admin, "B").await["status"]
            ]),
            json!(["active", "removed", "removed"])
        );
    });
}

#[test]
fn a_team_back_on_the_list_is_active_with_its_id_and_manual_entries() {
    run(async {
        let (site, app, admin) = club().await;
        add_coach(&app, &admin, "B", "Hand Added").await;
        let id = team(&app, &admin, "B").await["id"].clone();
        list(&site, &["/a"]);
        synced(&app, &admin).await;
        list(&site, &["/a", "/b"]);
        synced(&app, &admin).await;
        let back = team(&app, &admin, "B").await;
        assert_eq!(
            json!([back["id"] == id, back["status"], coaches(&back)]),
            json!([true, "active", [["Coach B", false], ["Hand Added", true]]])
        );
    });
}

#[test]
fn a_failed_or_empty_list_delists_nothing() {
    run(async {
        let (site, app, admin) = club().await;
        site.serve("/our-teams", 500, "");
        synced(&app, &admin).await;
        list(&site, &[]);
        synced(&app, &admin).await;
        assert_eq!(shown(&app, &admin).await, [json!("A"), json!("B")]);
    });
}

#[test]
fn a_restored_team_that_is_still_not_on_the_list_is_delisted_again() {
    run(async {
        let (site, app, admin) = club().await;
        list(&site, &["/a"]);
        synced(&app, &admin).await;
        act(&app, &admin, "DELETE", "B", "").await;
        act(&app, &admin, "POST", "B", "/restore").await;
        let restored = team(&app, &admin, "B").await["status"].clone();
        let ran = synced(&app, &admin).await;
        assert_eq!(
            json!([
                restored,
                team(&app, &admin, "B").await["status"],
                ran["delisted"]
            ]),
            json!(["active", "delisted", 1])
        );
    });
}

#[test]
fn a_run_and_the_command_name_the_delisted_and_returned_teams() {
    run(async {
        let (site, app, admin) = club().await;
        list(&site, &["/a", "/c"]);
        let dry = app.command(ADMIN, &["sync", "--dry-run"]).await.unwrap();
        let after_dry = team(&app, &admin, "B").await["status"].clone();
        let json = app.command(ADMIN, &["sync", "--dry-run", "--json"]).await;
        let json: Value = serde_json::from_str(&json.unwrap()).unwrap();
        let ran = synced(&app, &admin).await;
        list(&site, &["/a", "/b"]);
        let dry_back = app.command(ADMIN, &["sync", "--dry-run"]).await.unwrap();
        let back = app.command(ADMIN, &["sync"]).await.unwrap();
        let again = app.get(&admin, "/admin/runs").await.body["runs"][0].clone();
        assert!(dry.contains("would delist: B /b"), "{dry}");
        assert!(dry_back.contains("would bring back: B /b"), "{dry_back}");
        assert!(back.contains("delisted: C /c"), "{back}");
        assert!(back.contains("back on the list: B /b"), "{back}");
        assert_eq!(
            json!([
                after_dry,
                json["delisted"],
                ran["delisted"],
                ran["teams"]["delisted"],
                again["returned"],
                again["teams"]["returned"]
            ]),
            json!(["active", [{ "name": "B", "path": "/b" }], 1, ["B"], 1, ["B"]])
        );
    });
}

#[test]
fn a_kept_team_is_manual_left_alone_and_imported_anew_when_listed_again() {
    run(async {
        let (site, app, admin) = club().await;
        add_coach(&app, &admin, "B", "Hand Added").await;
        list(&site, &["/a"]);
        synced(&app, &admin).await;
        let id = team(&app, &admin, "B").await["id"].clone();
        let answer = act(&app, &admin, "POST", "B", "/keep").await;
        synced(&app, &admin).await;
        let kept = team(&app, &admin, "B").await;
        let expected = [["Coach B", "true"], ["Hand Added", "true"]];
        assert_eq!(
            json!([answer.0, kept["status"], kept["manual"], coaches(&kept)]),
            json!([
                204,
                "active",
                true,
                expected.map(|[name, _]| json!([name, true]))
            ])
        );
        list(&site, &["/a", "/b"]);
        synced(&app, &admin).await;
        let teams = admin_teams(&app, &admin).await;
        let both: Vec<_> = teams
            .iter()
            .filter(|team| team["name"] == "B")
            .map(|team| (team["manual"].clone(), team["id"] == id))
            .collect();
        assert_eq!(
            both,
            [(json!(false), false), (json!(true), true)],
            "the new one in the list's order, the kept one after it"
        );
    });
}

#[test]
fn remove_and_keep_are_audited_without_names_and_keep_needs_a_delisted_team() {
    run(async {
        let (site, app, admin) = club().await;
        let not_delisted = act(&app, &admin, "POST", "A", "/keep").await;
        let unknown = app
            .send(&admin, "POST", "/admin/teams/999999/keep", json!({}))
            .await;
        list(&site, &["/c"]);
        synced(&app, &admin).await;
        let a = team(&app, &admin, "A").await["id"].clone();
        let b = team(&app, &admin, "B").await["id"].clone();
        act(&app, &admin, "DELETE", "A", "").await;
        act(&app, &admin, "POST", "B", "/keep").await;
        let audited: Vec<(String, String, Value)> = skali_module_api::sqlx::query_as(
            "SELECT action, target_id, details FROM skali.audit_log
             WHERE action LIKE 'teams.team.%' ORDER BY id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(
            (not_delisted, unknown.status),
            ((409, json!({ "reason": "team_not_delisted" })), 404)
        );
        assert_eq!(
            audited,
            [
                ("teams.team.removed".to_string(), a.to_string(), json!({})),
                ("teams.team.kept".to_string(), b.to_string(), json!({})),
            ]
        );
    });
}

#[test]
fn an_address_on_another_website_is_saved_only_when_confirmed() {
    run(async {
        let (site, app, admin) = club().await;
        let other = source("https://other.example/our-teams");
        let refused = app
            .send(&admin, "PUT", "/admin/source", other.clone())
            .await;
        let read = app.get(&admin, "/admin/source").await.body;
        let mut confirmed = other;
        confirmed["confirmed"] = json!(true);
        let saved = app.send(&admin, "PUT", "/admin/source", confirmed).await;
        let audited: i64 = skali_module_api::sqlx::query_scalar(
            "SELECT count(*) FROM skali.audit_log WHERE action = 'teams.source.updated'",
        )
        .fetch_one(app.db())
        .await
        .unwrap();
        assert_eq!(
            (refused.status, refused.body),
            (
                409,
                json!({ "reason": "address_elsewhere", "crawled_teams": 2 })
            )
        );
        assert_eq!(
            json!([
                read["source"]["address"],
                read["crawled_teams"],
                saved.status,
                saved.body["address"],
                audited
            ]),
            json!([
                format!("{}/our-teams", site.address),
                2,
                200,
                "https://other.example/our-teams",
                2
            ])
        );
    });
}

#[test]
fn the_same_website_or_no_crawled_team_needs_no_confirmation() {
    run(async {
        let app = TestApp::new(tile_teams::module()).await;
        let admin = app.admin().await;
        let save = |address: &str| app.send(&admin, "PUT", "/admin/source", source(address));
        let mut answers = vec![save("https://club.example/our-teams").await.status];
        // No crawled team yet
        answers.push(save("https://old.example/our-teams").await.status);
        skali_module_api::sqlx::query(
            "INSERT INTO teams.team (name, origin, source_ref) VALUES ('A', 'svenskalag', '/a')",
        )
        .execute(app.db())
        .await
        .unwrap();
        answers.push(save("https://www.old.example/our-teams").await.status);
        answers.push(save("http://old.example/teams").await.status);
        answers.push(save("https://club.example/our-teams").await.status);
        assert_eq!(answers, [200, 200, 200, 200, 409]);
    });
}
