//! The `skali games ...` commands, run like the program runs them.

use skali_module_api::{serde_json, sqlx};
use skali_testing::{json, run, TestApp};

const ADMIN: &str = "admin@club.example";

const ADD_AUTUMN: [&str; 6] = ["seasons", "add", "--half", "autumn", "--year", "2027"];

#[test]
fn an_added_season_gets_its_default_name_and_is_listed_as_text_and_json() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        let spring = [
            "seasons",
            "add",
            "--half",
            "spring",
            "--year",
            "2028",
            "--name",
            "Cup spring",
        ];
        app.command(ADMIN, &spring).await.unwrap();
        let text = app.command(ADMIN, &["seasons", "list"]).await.unwrap();
        let printed = app
            .command(ADMIN, &["seasons", "list", "--json"])
            .await
            .unwrap();
        let listed: serde_json::Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(
            (text.as_str(), &listed["seasons"][1]),
            (
                "Cup spring  2028-01-01 to 2028-06-30\nHT-27  2027-07-01 to 2027-12-31",
                &json!({
                    "id": listed["seasons"][1]["id"],
                    "name": "HT-27",
                    "half": "autumn",
                    "year": 2027,
                    "starts_on": "2027-07-01",
                    "ends_on": "2027-12-31",
                    "source": null,
                })
            )
        );
    });
}

#[test]
fn an_unknown_email_and_a_user_without_the_permission_are_refused_and_add_nothing() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        app.admin().await;
        app.user("bob@club.example").await;
        let unknown = app.command("nobody@club.example", &ADD_AUTUMN).await;
        let bob = app.command("bob@club.example", &ADD_AUTUMN).await;
        let seasons = app.command(ADMIN, &["seasons", "list"]).await;
        assert_eq!(
            (unknown, bob, seasons),
            (
                Err("nobody@club.example is not an active account".to_string()),
                Err("bob@club.example may not run `games seasons`: \
                     it takes games.configure"
                    .to_string()),
                Ok(String::new())
            )
        );
    });
}

#[test]
fn a_season_added_by_command_has_the_audit_entry_of_one_made_by_the_route() {
    run(async {
        let app = TestApp::new(tile_games::module()).await;
        let admin = app.admin().await;
        let season = json!({ "half": "spring", "year": 2028, "name": "VT-28" });
        app.send(&admin, "POST", "/admin/seasons", season).await;
        app.command(ADMIN, &ADD_AUTUMN).await.unwrap();
        // Everything but the target's id, which is each season's own
        let entries: Vec<String> = sqlx::query_scalar(
            "SELECT json_build_array(a.action, a.actor_kind, a.actor_user_id, a.target_kind,
                                     s.name IS NOT NULL, a.details, a.ip)::text
             FROM skali.audit_log a
             LEFT JOIN games.season s ON s.id::text = a.target_id
             ORDER BY a.id",
        )
        .fetch_all(app.db())
        .await
        .unwrap();
        assert_eq!((entries.len(), &entries[0]), (2, &entries[1]));
    });
}
