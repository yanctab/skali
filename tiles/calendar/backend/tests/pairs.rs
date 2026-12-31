//! The calendar and the teams of the `teams` module: a sync waits for them,
//! and each team of the calendar is paired with one (ADR 0036).

mod common;

use common::{source, team, with_teams, Feed, ADMIN};
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};
use tile_teams_api::Team;

/// The calendar, with a source, in a build where `teams` has these teams.
async fn calendar(teams: Vec<Team>) -> (TestApp, Caller) {
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    app.send(&admin, "POST", "/admin/sources", source("club"))
        .await;
    (app, admin)
}

/// Adds a match of each of these teams, as an admin would by hand.
async fn games_of(app: &TestApp, admin: &Caller, teams: &[&str]) {
    for team in teams {
        let event = json!({
            "kind": "match", "team": team, "title": "A game",
            "starts_at": "2098-08-10T10:00", "ends_at": "2098-08-10T11:00"
        });
        let added = app.send(admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
}

/// The calendar's team of this name, as the Teams tab gets it.
async fn listed(app: &TestApp, admin: &Caller, name: &str) -> Value {
    let answer = app.get(admin, "/admin/teams").await;
    let teams = answer.body["teams"].as_array().expect("teams");
    let team = teams.iter().find(|team| team["name"] == name);
    let mut team = team.expect("the team").clone();
    // Of the pair only: the colour has its tests in `colours.rs`
    team.as_object_mut().expect("a team").remove("colour");
    team
}

async fn runs(app: &TestApp, admin: &Caller) -> usize {
    let status = app.get(admin, "/sync/sources/1").await;
    status.body["runs"].as_array().expect("runs").len()
}

#[test]
fn sync_now_is_refused_until_teams_has_a_team() {
    run(async {
        let (app, admin) = calendar(Vec::new()).await;
        let answer = app
            .send(
                &admin,
                "POST",
                "/sync/sources/1",
                json!({ "confirm": false }),
            )
            .await;
        assert_eq!(
            (answer.status, answer.body, runs(&app, &admin).await),
            (409, json!({ "reason": "teams_first" }), 0)
        );
    });
}

#[test]
fn the_sync_command_is_refused_until_teams_has_a_team_also_as_a_dry_run() {
    run(async {
        let (app, admin) = calendar(Vec::new()).await;
        let feed = Feed::with(&["a"]);
        let synced = app
            .command(ADMIN, &["sync", "club", "--file", feed.path()])
            .await;
        let tried = app
            .command(ADMIN, &["sync", "club", "--file", feed.path(), "--dry-run"])
            .await;
        let why = Err("set up and sync the teams first, in the teams settings".to_string());
        assert_eq!(
            (synced, tried, runs(&app, &admin).await),
            (why.clone(), why, 0)
        );
    });
}

#[test]
fn the_daily_sync_is_skipped_until_teams_has_a_team() {
    run(async {
        let (app, admin) = calendar(Vec::new()).await;
        let ticked = app.tick().await;
        assert_eq!((ticked, runs(&app, &admin).await), (Ok(()), 0));
    });
}

#[test]
fn a_calendar_team_is_paired_by_name_ignoring_case_spaces_and_punctuation() {
    run(async {
        let (app, admin) = calendar(vec![team(7, "P-12 Vit", &["Kim Berg"])]).await;
        games_of(&app, &admin, &["p12 vit."]).await;
        assert_eq!(
            listed(&app, &admin, "p12 vit.").await,
            json!({
                "name": "p12 vit.", "team_id": 7, "by_hand": false,
                "name_match": 7, "coaches": ["Kim Berg"]
            })
        );
    });
}

#[test]
fn a_calendar_team_that_is_unpaired_has_no_coaches() {
    run(async {
        // Two teams whose names are the same but for the case pair with neither
        let teams = vec![
            team(1, "F11", &["Kim Berg"]),
            team(2, "f 11", &["Ann Berg"]),
            team(3, "P9", &["Bo Berg"]),
        ];
        let (app, admin) = calendar(teams).await;
        games_of(&app, &admin, &["F11", "Juniors"]).await;
        let unpaired = |name| {
            json!({
                "name": name, "team_id": null, "by_hand": false,
                "name_match": null, "coaches": []
            })
        };
        assert_eq!(
            (
                listed(&app, &admin, "F11").await,
                listed(&app, &admin, "Juniors").await
            ),
            (unpaired("F11"), unpaired("Juniors"))
        );
    });
}

#[test]
fn the_teams_tab_is_given_the_teams_to_pair_with() {
    run(async {
        let mut youth = team(3, "P9", &[]);
        youth.group = "Youth".to_string();
        let (app, admin) = calendar(vec![youth]).await;
        assert_eq!(
            app.get(&admin, "/admin/teams").await.body,
            json!({ "teams": [], "roster": [{ "id": 3, "name": "P9", "group": "Youth" }] })
        );
    });
}

#[test]
fn an_admin_pairs_a_calendar_team_by_hand_and_back_to_its_name() {
    run(async {
        let teams = vec![team(1, "U19", &["Kim Berg"]), team(2, "Juniors", &[])];
        let (app, admin) = calendar(teams).await;
        games_of(&app, &admin, &["Juniors"]).await;
        let paired = json!({ "team": "Juniors", "team_id": 1 });
        let by_hand = app.send(&admin, "PUT", "/admin/teams/pair", paired).await;
        let after = listed(&app, &admin, "Juniors").await;
        let back = json!({ "team": "Juniors", "team_id": null });
        app.send(&admin, "PUT", "/admin/teams/pair", back).await;
        let again = listed(&app, &admin, "Juniors").await;
        assert_eq!(
            (by_hand.status, after, again["team_id"].clone()),
            (
                204,
                json!({
                    "name": "Juniors", "team_id": 1, "by_hand": true,
                    "name_match": 2, "coaches": ["Kim Berg"]
                }),
                json!(2)
            )
        );
    });
}

#[test]
fn a_pair_with_a_team_that_is_not_there_is_refused() {
    run(async {
        let (app, admin) = calendar(vec![team(1, "U19", &[])]).await;
        games_of(&app, &admin, &["Juniors"]).await;
        let mut answers = Vec::new();
        for pair in [
            json!({ "team": "Juniors", "team_id": 9 }),
            json!({ "team": "Nobody", "team_id": 1 }),
        ] {
            let answer = app.send(&admin, "PUT", "/admin/teams/pair", pair).await;
            answers.push((answer.status, answer.body["reason"].clone()));
        }
        assert_eq!(
            answers,
            [
                (400, json!("team_unknown")),
                (404, json!("calendar_team_unknown"))
            ]
        );
    });
}

#[test]
fn only_those_who_configure_the_calendar_see_and_change_the_pairs() {
    run(async {
        let (app, _) = calendar(vec![team(1, "U19", &[])]).await;
        let office = app.user("office@club.example").await;
        app.grant_to_user("calendar-sync", "office@club.example")
            .await;
        let pair = json!({ "team": "Juniors", "team_id": 1 });
        assert_eq!(
            (
                app.get(&office, "/admin/teams").await.status,
                app.send(&office, "PUT", "/admin/teams/pair", pair)
                    .await
                    .status,
                app.get(&app.anonymous(), "/admin/teams").await.status
            ),
            (403, 403, 401)
        );
    });
}

#[test]
fn an_admin_sets_no_team_for_a_calendar_team_that_its_name_pairs_and_back_to_its_name() {
    run(async {
        let (app, admin) = calendar(vec![team(2, "Juniors", &["Kim Berg"])]).await;
        games_of(&app, &admin, &["Juniors"]).await;
        let none = json!({ "team": "Juniors", "team_id": null, "unpaired": true });
        let set = app.send(&admin, "PUT", "/admin/teams/pair", none).await;
        let after = listed(&app, &admin, "Juniors").await;
        let back = json!({ "team": "Juniors", "team_id": null });
        app.send(&admin, "PUT", "/admin/teams/pair", back).await;
        let again = listed(&app, &admin, "Juniors").await;
        assert_eq!(
            (set.status, after, again["team_id"].clone()),
            (
                204,
                json!({
                    "name": "Juniors", "team_id": null, "by_hand": true,
                    "name_match": 2, "coaches": []
                }),
                json!(2)
            )
        );
    });
}

#[test]
fn no_team_with_a_team_is_refused() {
    run(async {
        let (app, admin) = calendar(vec![team(2, "Juniors", &[])]).await;
        games_of(&app, &admin, &["Juniors"]).await;
        let both = json!({ "team": "Juniors", "team_id": 2, "unpaired": true });
        let answer = app.send(&admin, "PUT", "/admin/teams/pair", both).await;
        assert_eq!(
            (answer.status, answer.body["reason"].clone()),
            (400, json!("pair_invalid"))
        );
    });
}

#[test]
fn a_pair_by_hand_whose_team_is_gone_counts_as_unpaired_not_paired_by_name() {
    run(async {
        let (app, admin) = calendar(vec![team(2, "Juniors", &["Kim Berg"])]).await;
        games_of(&app, &admin, &["Juniors"]).await;
        // Chosen when team 9 was there; `teams` no longer has it (ADR 0036 §5)
        skali_module_api::sqlx::query(
            "INSERT INTO calendar.team_pair (team, team_id) VALUES ('Juniors', 9)",
        )
        .execute(app.db())
        .await
        .expect("the pair is stored");
        assert_eq!(
            listed(&app, &admin, "Juniors").await,
            json!({
                "name": "Juniors", "team_id": null, "by_hand": true,
                "name_match": 2, "coaches": []
            })
        );
    });
}

#[test]
fn a_coach_with_no_name_of_their_own_is_named_as_their_user() {
    run(async {
        // The id the next user of the app is given, which is asserted below
        let kim = 4;
        let mut red = team(7, "P12", &[""]);
        red.coaches[0].user = Some(kim);
        let (app, admin) = calendar(vec![red]).await;
        assert_eq!(app.register_user("Kim Sample").await, kim);
        games_of(&app, &admin, &["P12"]).await;
        let games = app.get(&admin, "/games/clashes").await;
        let named = json!(["Kim Sample"]);
        assert_eq!(
            (
                listed(&app, &admin, "P12").await["coaches"].clone(),
                games.body["coaches"].clone()
            ),
            (named.clone(), json!({ "P12": named })),
            "{}",
            games.body
        );
    });
}
