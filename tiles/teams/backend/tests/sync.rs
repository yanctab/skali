//! `skali teams sync` against a local site.

#[path = "support/site.rs"]
mod site;

use site::Site;
use skali_module_api::serde_json::{self, Value};
use skali_module_api::sqlx;
use skali_testing::{json, run, TestApp};

const ADMIN: &str = "admin@club.example";

/// A list of teams under several headings, one of them linked twice.
const LIST: &str = include_str!("fixtures/team-list.html");

/// Saves a source with its list at `address`, without a pause between
/// requests.
async fn set_address(app: &TestApp, address: &str) {
    let admin = app.admin().await;
    let source = json!({
        "address": address,
        "coach_headings": ["Coaches"],
        "other_headings": [],
        "pause_ms": 0
    });
    let saved = app.send(&admin, "PUT", "/admin/source", source).await;
    assert_eq!(saved.status, 200);
}

/// A site with this team list at `/our-teams`, and a module set up to read
/// it.
async fn club(list: &str) -> (Site, TestApp) {
    let site = Site::start().await;
    site.serve("/robots.txt", 200, "");
    site.serve("/our-teams", 200, list);
    let app = TestApp::new(tile_teams::module()).await;
    set_address(&app, &format!("{}/our-teams", site.address)).await;
    (site, app)
}

async fn sync(app: &TestApp) -> Result<String, String> {
    app.command(ADMIN, &["sync"]).await
}

/// The name, group and path of each stored team, in the order of the list.
async fn stored(app: &TestApp) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT name, group_heading, source_ref FROM teams.team ORDER BY position, id",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

fn team(name: &str, group: &str, path: &str) -> (String, String, String) {
    (name.to_string(), group.to_string(), path.to_string())
}

#[test]
fn a_sync_stores_every_team_on_the_list_with_its_group_and_path() {
    run(async {
        let (_site, app) = club(LIST).await;
        sync(&app).await.unwrap();
        assert_eq!(
            stored(&app).await,
            [
                team("Youth Red", "Youth", "/youth-red"),
                team("Youth Blue", "Youth", "/youth-blue"),
                team("Seniors Åsa & Co", "Seniors", "/seniors"),
                team("Walking group", "", "/walking"),
            ]
        );
    });
}

/// A list page with a menu and these items in one panel.
fn list_of(items: &[(&str, &str)]) -> String {
    let items: String = items
        .iter()
        .map(|(href, name)| {
            format!(
                "<div class=\"list-group-item\"><a href=\"{href}\" class=\"ListLinkGrey\">\
                 <b>{name}</b> <span class=\"sz14\"></span></a></div>"
            )
        })
        .collect();
    format!(
        "<ul class=\"nav\"><li><a href=\"/menu-team\">Menu team</a></li></ul>\
         <div class=\"panel panel-default\"><div class=\"panel-heading\">Youth</div>\
         <div class=\"panel-collapse\"><div class=\"list-group\">{items}</div></div></div>"
    )
}

#[test]
fn links_that_are_no_teams_are_not_imported() {
    run(async {
        let (_site, app) = club(&list_of(&[
            ("/youth-red", "Youth Red"),
            ("/youth-red/profil/1", "Anna Example"),
            ("/youth-red/formular/2", "Sign up"),
            ("https://other.example/youth-red-2", "Friends"),
            ("mailto:club@club.example", "Mail"),
        ]))
        .await;
        sync(&app).await.unwrap();
        assert_eq!(stored(&app).await, [team("Youth Red", "Youth", "/youth-red")]);
    });
}

/// Each stored team's `id` and name, group and path.
async fn with_ids(app: &TestApp) -> Vec<(i64, String, String, String)> {
    sqlx::query_as(
        "SELECT id, name, group_heading, source_ref FROM teams.team ORDER BY position, id",
    )
    .fetch_all(app.db())
    .await
    .unwrap()
}

#[test]
fn a_second_sync_with_nothing_changed_changes_nothing() {
    run(async {
        let (_site, app) = club(LIST).await;
        let first = sync(&app).await.unwrap();
        let before = with_ids(&app).await;
        let second = sync(&app).await.unwrap();
        assert_eq!(
            (first.as_str(), second.as_str(), with_ids(&app).await),
            ("4 added, 0 updated", "0 added, 0 updated", before)
        );
    });
}

#[test]
fn a_new_name_or_group_updates_the_team_which_keeps_its_id() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red"), ("/b", "B")])).await;
        sync(&app).await.unwrap();
        let before = with_ids(&app).await;
        let changed = list_of(&[("/youth-red", "Youth Green"), ("/b", "B")])
            .replace(">Youth</div>", ">Juniors</div>");
        site.serve("/our-teams", 200, &changed);
        let said = sync(&app).await.unwrap();
        let expected = vec![
            (before[0].0, "Youth Green".to_string(), "Juniors".to_string(), "/youth-red".to_string()),
            (before[1].0, "B".to_string(), "Juniors".to_string(), "/b".to_string()),
        ];
        assert_eq!((said.as_str(), with_ids(&app).await), ("0 added, 2 updated", expected));
    });
}

async fn dry_run(app: &TestApp) -> String {
    app.command(ADMIN, &["sync", "--dry-run"]).await.unwrap()
}

#[test]
fn a_dry_run_says_what_would_change_and_stores_nothing() {
    run(async {
        let (site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        let first = dry_run(&app).await;
        let nothing = stored(&app).await;
        sync(&app).await.unwrap();
        site.serve(
            "/our-teams",
            200,
            &list_of(&[("/youth-red", "Youth Green"), ("/b", "B")]),
        );
        let then = dry_run(&app).await;
        assert_eq!(
            (first.as_str(), nothing, then.as_str(), stored(&app).await),
            (
                "would add: Youth Red (Youth) /youth-red\n1 would be added, 0 updated",
                vec![],
                "would update: Youth Green (Youth) /youth-red\nwould add: B (Youth) /b\n\
                 1 would be added, 1 updated",
                vec![team("Youth Red", "Youth", "/youth-red")]
            )
        );
    });
}

#[test]
fn json_prints_the_result_as_json() {
    run(async {
        let (_site, app) = club(&list_of(&[("/youth-red", "Youth Red")])).await;
        let printed = app.command(ADMIN, &["sync", "--json"]).await.unwrap();
        let printed: Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(
            printed,
            json!({
                "added": 1,
                "updated": 0,
                "teams": [
                    { "change": "added", "name": "Youth Red", "group": "Youth", "path": "/youth-red" }
                ]
            })
        );
    });
}

#[test]
fn a_list_that_answers_an_error_or_has_no_teams_fails_and_changes_nothing() {
    run(async {
        let (site, app) = club(LIST).await;
        sync(&app).await.unwrap();
        let before = with_ids(&app).await;
        let mut failures = Vec::new();
        for (status, body) in [(500, ""), (404, ""), (200, "<p>We have moved things.</p>")] {
            site.serve("/our-teams", status, body);
            failures.push(sync(&app).await.unwrap_err());
        }
        assert_eq!(
            (failures, with_ids(&app).await),
            (
                vec![
                    "the site answered 500".to_string(),
                    "the site has no page at the address".to_string(),
                    "there are no teams on the list".to_string(),
                ],
                before
            )
        );
    });
}
