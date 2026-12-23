//! The season routes, called through skali's real router.

use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Answer, TestApp};

const SEASONS: &str = "/admin/seasons";

fn refused(answer: Answer) -> (u16, Value) {
    (answer.status, answer.body["reason"].clone())
}

#[test]
fn an_admin_creates_a_season_and_it_is_listed_with_its_dates() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let season = json!({ "half": "autumn", "year": 2027, "name": "HT-27" });
        let created = app.send(&admin, "POST", SEASONS, season).await;
        let listed = app.get(&admin, SEASONS).await;
        assert_eq!(
            (created.status, listed.body),
            (
                201,
                json!({ "seasons": [{
                    "id": created.body["id"],
                    "name": "HT-27",
                    "half": "autumn",
                    "year": 2027,
                    "starts_on": "2027-07-01",
                    "ends_on": "2027-12-31",
                    "source": null,
                    // What is planned depends on the day; see below
                    "sync_dates": created.body["sync_dates"],
                    "games": 0,
                }] })
            )
        );
    });
}

#[test]
fn a_name_in_use_a_blank_name_and_an_impossible_year_are_refused_with_a_reason() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let season =
            |name: &str, year: i32| json!({ "half": "autumn", "year": year, "name": name });
        app.send(&admin, "POST", SEASONS, season("HT-27", 2027))
            .await;
        let taken = app
            .send(&admin, "POST", SEASONS, season(" HT-27 ", 2027))
            .await;
        let blank = app.send(&admin, "POST", SEASONS, season("   ", 2027)).await;
        let year = app
            .send(&admin, "POST", SEASONS, season("Later", 20270))
            .await;
        assert_eq!(
            (refused(taken), refused(blank), refused(year)),
            (
                (409, json!("name_taken")),
                (400, json!("name_empty")),
                (400, json!("year_invalid"))
            )
        );
    });
}

#[test]
fn a_user_without_games_admin_may_neither_read_nor_create_seasons() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let bob = app.user("bob@club.example").await;
        let season = json!({ "half": "autumn", "year": 2027, "name": "HT-27" });
        let read = app.get(&bob, SEASONS).await;
        let created = app.send(&bob, "POST", SEASONS, season).await;
        assert_eq!(
            (refused(read), refused(created)),
            ((403, json!("forbidden")), (403, json!("forbidden")))
        );
    });
}

#[test]
fn creating_a_season_is_audited_with_the_user_and_the_season() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let season = json!({ "half": "autumn", "year": 2027, "name": "HT-27" });
        let created = app.send(&admin, "POST", SEASONS, season).await;
        let entries: Vec<(String, bool, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT a.action, u.is_admin, a.target_kind, a.target_id
             FROM skali.audit_log a LEFT JOIN skali.users u ON u.id = a.actor_user_id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(
            entries,
            [(
                "games.season.created".to_string(),
                true,
                Some("season".to_string()),
                Some(created.body["id"].to_string())
            )]
        );
    });
}

#[test]
fn the_form_is_told_the_name_and_dates_of_a_half_year() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let answer = app
            .get(&admin, "/admin/seasons/defaults?half=spring&year=2028")
            .await;
        assert_eq!(
            (answer.status, answer.body),
            (
                200,
                json!({ "name": "VT-28", "starts_on": "2028-01-01", "ends_on": "2028-06-30" })
            )
        );
    });
}

#[test]
fn the_panel_shows_games_admin_to_those_who_may_use_it_only() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let bob = app.user("bob@club.example").await;
        let admin = app.admin().await;
        let shown = |answer: Answer| answer.body.to_string().contains("games-admin");
        assert_eq!(
            (shown(app.panel(&bob).await), shown(app.panel(&admin).await)),
            (false, true)
        );
    });
}

/// Makes HT-27 and gives the path of its source.
async fn a_season(app: &TestApp) -> String {
    let admin = app.admin().await;
    let season = json!({ "half": "autumn", "year": 2027, "name": "HT-27" });
    let created = app.send(&admin, "POST", SEASONS, season).await;
    format!("{SEASONS}/{}/source", created.body["id"])
}

const URL: &str = "https://calendar.example/feed.ics?key=private-key";

fn source(url: &str) -> Value {
    json!({
        "kind": "svenskalag",
        "url": url,
        "team_suffix": "Example Club",
        "cup_words": ["Cup", "Summer games"],
    })
}

#[test]
fn a_saved_source_is_listed_with_the_season_and_the_default_timezone() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season(&app).await;
        let admin = app.admin().await;
        let saved = app.send(&admin, "PUT", &path, source(URL)).await;
        let listed = app.get(&admin, SEASONS).await;
        let mut expected = source(URL);
        expected["timezone"] = json!("Europe/Stockholm");
        assert_eq!(
            (saved.status, &listed.body["seasons"][0]["source"]),
            (200, &expected)
        );
    });
}

#[test]
fn a_webcal_address_is_stored_as_https_and_a_bad_address_or_timezone_is_refused() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season(&app).await;
        let admin = app.admin().await;
        let webcal = source("webcal://calendar.example/feed.ics?key=private-key");
        let stored = app.send(&admin, "PUT", &path, webcal).await;
        let http = source("http://calendar.example/feed.ics?key=private-key");
        let http = app.send(&admin, "PUT", &path, http).await;
        let mut nowhere = source(URL);
        nowhere["timezone"] = json!("Europe/Nowhere");
        let nowhere = app.send(&admin, "PUT", &path, nowhere).await;
        assert_eq!(
            (
                stored.body["source"]["url"].clone(),
                refused(http),
                refused(nowhere)
            ),
            (
                json!(URL),
                (400, json!("url_not_https")),
                (400, json!("timezone_unknown"))
            )
        );
    });
}

#[test]
fn a_user_without_games_admin_may_not_set_a_source() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season(&app).await;
        let bob = app.user("bob@club.example").await;
        let answer = app.send(&bob, "PUT", &path, source(URL)).await;
        assert_eq!(refused(answer), (403, json!("forbidden")));
    });
}

#[test]
fn a_saved_source_is_audited_with_the_season_and_without_the_address() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season(&app).await;
        let admin = app.admin().await;
        let saved = app.send(&admin, "PUT", &path, source(URL)).await;
        let entries: Vec<(String, Option<String>, Option<String>, String)> = sqlx::query_as(
            "SELECT action, target_kind, target_id, details::text
             FROM skali.audit_log WHERE action <> 'games.season.created'",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(
            entries,
            [(
                "games.season.source_set".to_string(),
                Some("season".to_string()),
                Some(saved.body["id"].to_string()),
                r#"{"source": "svenskalag"}"#.to_string()
            )]
        );
    });
}

#[test]
fn no_refusal_repeats_the_address() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season(&app).await;
        let admin = app.admin().await;
        // An address where a list belongs, which serde would quote
        let mut misplaced = source(URL);
        misplaced["cup_words"] = json!(URL);
        let mut zone = source(URL);
        zone["timezone"] = json!(URL);
        let mut answers = Vec::new();
        for body in [misplaced, zone] {
            let answer = app.send(&admin, "PUT", &path, body).await;
            answers.push((answer.status, answer.body));
        }
        assert_eq!(
            answers,
            [
                (400, json!({ "reason": "source_invalid" })),
                (400, json!({ "reason": "timezone_unknown" }))
            ]
        );
    });
}

#[test]
fn a_new_season_is_listed_with_its_default_sync_dates_as_planned() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        // Far ahead, so that no default is before the day the test runs
        let season = json!({ "half": "autumn", "year": 2098, "name": "HT-98" });
        let created = app.send(&admin, "POST", SEASONS, season).await;
        let listed = app.get(&admin, SEASONS).await;
        let planned = json!([
            { "date": "2098-07-01", "status": "planned" },
            { "date": "2098-10-01", "status": "planned" },
        ]);
        assert_eq!(
            (
                &created.body["sync_dates"],
                &listed.body["seasons"][0]["sync_dates"]
            ),
            (&planned, &planned)
        );
    });
}

/// Makes HT-98, far ahead of the day the test runs, and gives the path of
/// its sync dates.
async fn a_season_ahead(app: &TestApp) -> String {
    let admin = app.admin().await;
    let season = json!({ "half": "autumn", "year": 2098, "name": "HT-98" });
    let created = app.send(&admin, "POST", SEASONS, season).await;
    format!("{SEASONS}/{}/dates", created.body["id"])
}

fn planned(date: &str) -> Value {
    json!({ "date": date, "status": "planned" })
}

#[test]
fn an_admin_replaces_the_sync_dates_of_a_season_also_with_none() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season_ahead(&app).await;
        let admin = app.admin().await;
        // One added before the start, one kept, one changed
        let dates = json!({ "dates": ["2098-10-15", "2098-07-01", "2098-06-15"] });
        let saved = app.send(&admin, "PUT", &path, dates).await;
        let listed = app.get(&admin, SEASONS).await;
        let none = app.send(&admin, "PUT", &path, json!({ "dates": [] })).await;
        let expected = json!([
            planned("2098-06-15"),
            planned("2098-07-01"),
            planned("2098-10-15")
        ]);
        assert_eq!(
            (
                saved.status,
                &saved.body["sync_dates"],
                &listed.body["seasons"][0]["sync_dates"],
                &none.body["sync_dates"]
            ),
            (200, &expected, &expected, &json!([]))
        );
    });
}

#[test]
fn a_done_date_stays_done_and_a_failed_one_stays_failed_while_it_is_listed() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season_ahead(&app).await;
        let admin = app.admin().await;
        // Nothing runs a sync yet, so the statuses are set by hand
        sqlx::query(
            "UPDATE games.planned_sync
             SET status = CASE date WHEN '2098-07-01' THEN 'done' ELSE 'failed' END",
        )
        .execute(app.db())
        .await
        .unwrap();
        // The done date is submitted again, the failed one is unchanged
        let dates = json!({ "dates": ["2098-07-01", "2098-10-01"] });
        let again = app.send(&admin, "PUT", &path, dates).await;
        let none = app.send(&admin, "PUT", &path, json!({ "dates": [] })).await;
        let done = json!({ "date": "2098-07-01", "status": "done" });
        let failed = json!({ "date": "2098-10-01", "status": "failed" });
        assert_eq!(
            (&again.body["sync_dates"], &none.body["sync_dates"]),
            (&json!([done, failed]), &json!([done]))
        );
    });
}

#[test]
fn dates_that_cannot_be_read_or_a_season_that_is_not_there_are_refused() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season_ahead(&app).await;
        let admin = app.admin().await;
        let mut refusals = Vec::new();
        for date in ["2098-02-30", "0098-07-01"] {
            let answer = app
                .send(&admin, "PUT", &path, json!({ "dates": [date] }))
                .await;
            refusals.push(refused(answer));
        }
        let gone = format!("{SEASONS}/0/dates");
        let gone = app.send(&admin, "PUT", &gone, json!({ "dates": [] })).await;
        refusals.push(refused(gone));
        assert_eq!(
            refusals,
            [
                (400, json!("date_invalid")),
                (400, json!("date_invalid")),
                (404, json!("season_unknown"))
            ]
        );
    });
}

#[test]
fn the_same_date_twice_is_refused_and_changes_nothing() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season_ahead(&app).await;
        let admin = app.admin().await;
        let dates = json!({ "dates": ["2098-08-01", "2098-09-01", "2098-08-01"] });
        let answer = app.send(&admin, "PUT", &path, dates).await;
        let listed = app.get(&admin, SEASONS).await;
        assert_eq!(
            (refused(answer), &listed.body["seasons"][0]["sync_dates"]),
            (
                (400, json!("date_twice")),
                &json!([planned("2098-07-01"), planned("2098-10-01")])
            )
        );
    });
}

#[test]
fn a_user_without_games_admin_may_not_set_sync_dates() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season_ahead(&app).await;
        let bob = app.user("bob@club.example").await;
        let answer = app.send(&bob, "PUT", &path, json!({ "dates": [] })).await;
        assert_eq!(refused(answer), (403, json!("forbidden")));
    });
}

#[test]
fn a_change_of_sync_dates_is_audited_with_the_season_as_target() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let path = a_season_ahead(&app).await;
        let admin = app.admin().await;
        let dates = json!({ "dates": ["2098-08-01"] });
        let saved = app.send(&admin, "PUT", &path, dates).await;
        let entries: Vec<(String, Option<String>, Option<String>, String)> = sqlx::query_as(
            "SELECT action, target_kind, target_id, details::text
             FROM skali.audit_log WHERE action <> 'games.season.created'",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!(
            entries,
            [(
                "games.season.dates_set".to_string(),
                Some("season".to_string()),
                Some(saved.body["id"].to_string()),
                "{}".to_string()
            )]
        );
    });
}
