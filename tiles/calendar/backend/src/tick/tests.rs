//! The tick on a test database, fed with made-up text, with "now" given.

use skali_testing::{run, TestApp};

use super::*;
use crate::repo;

const ADMIN: &str = "admin@club.example";
const URL: &str = "https://calendar.example/feed.ics";

#[test]
fn every_source_that_syncs_daily_is_synced_once_by_the_schedule() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        app.admin().await;
        for (name, daily) in [("a", "true"), ("b", "false"), ("c", "true")] {
            let add = ["source", "add", name, "--url", URL, "--sync-daily", daily];
            app.command(ADMIN, &add).await.unwrap();
        }
        let ctx = app.system_context().await;
        let now = "2098-08-01T03:00:00Z".parse().unwrap();
        run_due(&ctx, now, |_| async {
            Ok(b"BEGIN:VCALENDAR\nEND:VCALENDAR\n".to_vec())
        })
        .await
        .unwrap();
        let mut runs = Vec::new();
        for source in api::sources(&ctx).await.unwrap() {
            let of_source = repo::runs(ctx.db(), source.id, None).await.unwrap();
            let said = of_source.iter().map(|run| {
                let user = run.actor_user_id.map_or("no user", |_| "a user");
                format!("{} {user} {}", run.trigger, run.result.as_str())
            });
            runs.push((source.name, said.collect::<Vec<_>>()));
        }
        let synced = vec!["schedule no user ok".to_string()];
        assert_eq!(
            runs,
            [
                ("a".to_string(), synced.clone()),
                ("b".to_string(), vec![]),
                ("c".to_string(), synced)
            ]
        );
    });
}
