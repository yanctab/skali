//! Sync now and the runs, through skali's real router, against a local site.

#[path = "support/site.rs"]
#[allow(dead_code)]
mod site;

use std::time::Duration;

use site::Site;
use skali_module_api::serde_json::Value;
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
            (202, &done["id"], &json!("running"), &json!("done"), &json!(2))
        );
    });
}
