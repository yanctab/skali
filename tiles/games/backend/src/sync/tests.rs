//! The sync on a test database, fed with made-up text, with "now" given.

use chrono::{DateTime, NaiveDate, Utc};
use skali_module_api::sqlx::PgPool;
use skali_testing::{run, TestApp};

use super::*;
use crate::repo;
use crate::season::Half;
use crate::source::{Source, Svenskalag};

/// Noon on a day of 2098, the year of the seasons here.
fn on(month: u32, day: u32) -> DateTime<Utc> {
    let day = NaiveDate::from_ymd_opt(2098, month, day).unwrap();
    day.and_hms_opt(12, 0, 0).unwrap().and_utc()
}

async fn season(db: &PgPool, half: Half) -> Season {
    let name = half.default_name(2098);
    let dates = half.dates(2098).unwrap();
    let season = repo::insert(db, &name, half, 2098, dates, &[])
        .await
        .unwrap();
    let source = Source::Svenskalag(Svenskalag {
        url: "https://calendar.example/feed.ics?key=private-key".into(),
        team_suffix: "Example Club".into(),
        cup_words: vec!["Cup".into()],
        timezone: "Europe/Stockholm".into(),
    });
    repo::set_source(db, season.id, &source)
        .await
        .unwrap()
        .unwrap()
}

/// A match at ten on `day` (`MMDD`) of 2098, with any further lines.
fn game(uid: &str, day: &str, more: &str) -> String {
    format!(
        "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:Match // F11 Example Club\n\
         DTSTART:2098{day}T100000\n{more}\nEND:VEVENT\n"
    )
}

fn calendar(events: &[String]) -> Vec<u8> {
    let events = events.concat();
    format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n").into_bytes()
}

async fn synced(db: &PgPool, season: &Season, feed: Vec<u8>, now: DateTime<Utc>) -> Run {
    let feed = async { Ok(feed) };
    sync(db, season, feed, Trigger::Cli, None, now)
        .await
        .expect("the sync runs")
}

/// The id, source id, day and status of each stored game, the earliest first.
async fn stored(db: &PgPool) -> Vec<(i64, String, String, &'static str)> {
    let games = list_games(db, &Filter::default()).await.unwrap();
    games
        .into_iter()
        .map(|Stored { id, game }| {
            let day = game.starts_at.format("%m%d").to_string();
            (id, game.source_ref, day, game.status.as_str())
        })
        .collect()
}

fn counts(added: i32, updated: i32, cancelled: i32, deleted: i32) -> Counts {
    Counts {
        added,
        updated,
        cancelled,
        deleted,
    }
}

#[test]
fn a_sync_adds_updates_cancels_and_deletes_and_leaves_earlier_games() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let season = season(app.db(), Half::Autumn).await;
        let first = calendar(&[
            game("past", "0715", ""),
            game("moved", "0910", ""),
            game("off", "0911", ""),
            game("gone", "0912", ""),
            game("same", "0913", ""),
        ]);
        synced(app.db(), &season, first, on(7, 1)).await;
        let before = stored(app.db()).await;
        // Seen from 1 September, the window starts on 2 August
        let second = calendar(&[
            game("off", "0911", "STATUS:CANCELLED"),
            game("same", "0913", ""),
            game("moved", "0920", ""),
            game("new", "0925", ""),
        ]);
        let run = synced(app.db(), &season, second, on(9, 1)).await;
        let after = stored(app.db()).await;
        let id = |uid: &str| before.iter().find(|game| game.1 == uid).unwrap().0;
        let new_id = after.last().unwrap().0;
        let is = |id, uid: &str, day: &str, status| (id, uid.to_string(), day.to_string(), status);
        assert_eq!(
            (run.result, run.counts, after),
            (
                Outcome::Ok,
                counts(1, 1, 1, 1),
                vec![
                    is(id("past"), "past", "0715", "scheduled"),
                    is(id("off"), "off", "0911", "cancelled"),
                    is(id("same"), "same", "0913", "scheduled"),
                    is(id("moved"), "moved", "0920", "scheduled"),
                    is(new_id, "new", "0925", "scheduled"),
                ]
            )
        );
    });
}

#[test]
fn a_stored_game_that_the_feed_moved_out_of_the_window_is_deleted() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let season = season(app.db(), Half::Autumn).await;
        let first = calendar(&[
            game("earlier", "0910", ""),
            game("later", "0911", ""),
            game("a", "0912", ""),
            game("b", "0913", ""),
        ]);
        synced(app.db(), &season, first, on(7, 1)).await;
        // One moved before the window, one past the end of the season
        let moved = game("later", "0911", "").replace("20980911", "20990111");
        let second = calendar(&[
            game("earlier", "0715", ""),
            moved,
            game("a", "0912", ""),
            game("b", "0913", ""),
        ]);
        let run = synced(app.db(), &season, second, on(9, 1)).await;
        let left: Vec<String> = stored(app.db()).await.into_iter().map(|g| g.1).collect();
        assert_eq!(
            (run.counts, left),
            (counts(0, 0, 0, 2), vec!["a".to_string(), "b".to_string()])
        );
    });
}
