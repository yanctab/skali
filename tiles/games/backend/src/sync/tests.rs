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
    run_of(db, season, feed, false, now).await
}

async fn run_of(
    db: &PgPool,
    season: &Season,
    feed: Vec<u8>,
    confirmed: bool,
    now: DateTime<Utc>,
) -> Run {
    let feed = async { Ok(feed) };
    let by = By {
        trigger: Trigger::Cli,
        actor: None,
        confirmed,
    };
    sync(db, season, feed, by, now)
        .await
        .expect("the sync runs")
}

/// The id, source id, day and status of each stored game, the earliest first.
async fn stored(db: &PgPool) -> Vec<(i64, String, String, &'static str)> {
    let games = list_games(db, &Filter::default()).await.unwrap();
    games
        .into_iter()
        .map(|Stored { id, game, .. }| {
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

#[test]
fn a_sync_that_would_delete_more_than_half_stops_unless_it_is_confirmed() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let season = season(app.db(), Half::Autumn).await;
        let first = calendar(&[
            game("a", "0910", ""),
            game("b", "0911", ""),
            game("c", "0912", ""),
            game("d", "0913", ""),
        ]);
        synced(app.db(), &season, first, on(9, 1)).await;
        let before = stored(app.db()).await;
        let second = calendar(&[game("a", "0920", ""), game("new", "0925", "")]);
        let stopped = synced(app.db(), &season, second.clone(), on(9, 1)).await;
        let unchanged = stored(app.db()).await == before;
        let confirmed = run_of(app.db(), &season, second, true, on(9, 1)).await;
        assert_eq!(
            (
                (stopped.result, stopped.counts, stopped.error.as_deref()),
                unchanged,
                (
                    confirmed.result,
                    confirmed.counts,
                    stored(app.db()).await.len()
                )
            ),
            (
                (
                    Outcome::Stopped,
                    counts(1, 1, 0, 3),
                    Some(
                        "it would delete 3 of the 4 stored games from 2098-08-02 to 2098-12-31, \
                         which is more than half"
                    )
                ),
                true,
                (Outcome::Ok, counts(1, 1, 0, 3), 2)
            )
        );
    });
}

#[test]
fn a_feed_without_games_does_not_delete_the_only_stored_one() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let season = season(app.db(), Half::Autumn).await;
        synced(
            app.db(),
            &season,
            calendar(&[game("a", "0910", "")]),
            on(9, 1),
        )
        .await;
        let run = synced(app.db(), &season, calendar(&[]), on(9, 1)).await;
        assert_eq!(
            (run.result, stored(app.db()).await.len()),
            (Outcome::Stopped, 1)
        );
    });
}

#[test]
fn a_stored_game_whose_event_cannot_be_read_is_kept() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let season = season(app.db(), Half::Autumn).await;
        let first = calendar(&[game("a", "0910", ""), game("b", "0911", "")]);
        synced(app.db(), &season, first, on(9, 1)).await;
        let before = stored(app.db()).await;
        // No readable start, and no team after //
        let unread = [
            game("a", "0910", "").replace("DTSTART:2098", "DTSTART:?"),
            game("b", "0911", "").replace(" // F11 Example Club", ""),
        ];
        let run = synced(app.db(), &season, calendar(&unread), on(9, 1)).await;
        assert_eq!(
            (run.result, run.counts, stored(app.db()).await),
            (Outcome::Ok, counts(0, 0, 0, 0), before)
        );
    });
}

#[test]
fn a_game_from_before_the_window_that_turns_up_inside_it_is_updated() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let season = season(app.db(), Half::Autumn).await;
        synced(
            app.db(),
            &season,
            calendar(&[game("a", "0715", "")]),
            on(7, 1),
        )
        .await;
        let id = stored(app.db()).await[0].0;
        let second = calendar(&[game("a", "0920", "")]);
        let run = synced(app.db(), &season, second, on(9, 1)).await;
        assert_eq!(
            (run.counts, stored(app.db()).await),
            (
                counts(0, 1, 0, 0),
                vec![(id, "a".into(), "0920".into(), "scheduled")]
            )
        );
    });
}

#[test]
fn a_feed_that_cannot_be_parsed_is_logged_as_failed_and_changes_nothing() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let season = season(app.db(), Half::Autumn).await;
        let whole = calendar(&[game("a", "0910", ""), game("b", "0911", "")]);
        synced(app.db(), &season, whole.clone(), on(9, 1)).await;
        let before = stored(app.db()).await;
        let cut = whole[..whole.len() - 20].to_vec();
        let run = synced(app.db(), &season, cut, on(9, 1)).await;
        assert_eq!(
            (
                run.result,
                run.counts,
                run.error.as_deref(),
                stored(app.db()).await
            ),
            (
                Outcome::Failed,
                counts(0, 0, 0, 0),
                Some("the file is not a calendar, or it is cut off"),
                before
            )
        );
    });
}

#[test]
fn games_that_cannot_all_be_written_are_none_of_them_changed() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let season = season(app.db(), Half::Autumn).await;
        let first = calendar(&[game("a", "0910", ""), game("b", "0911", "")]);
        synced(app.db(), &season, first, on(9, 1)).await;
        let before = stored(app.db()).await;
        // The database takes no NUL character, so the last game fails after
        // one has been deleted and one moved
        let second = calendar(&[game("a", "0920", ""), game("new\0", "0925", "")]);
        let run = synced(app.db(), &season, second, on(9, 1)).await;
        assert_eq!(
            (run.result, run.error.as_deref(), stored(app.db()).await),
            (
                Outcome::Failed,
                Some("the games could not be written"),
                before
            )
        );
    });
}

#[test]
fn a_second_sync_of_a_season_is_refused_while_one_runs_and_another_season_is_not() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let db = app.db();
        let autumn = season(db, Half::Autumn).await;
        let spring = season(db, Half::Spring).await;
        let by = By {
            trigger: Trigger::Cli,
            actor: None,
            confirmed: false,
        };
        // The others are started while the first is reading its feed
        let feed = async {
            let unread = async { panic!("the second sync does not read its feed") };
            let second = sync(db, &autumn, unread, by, on(9, 1)).await;
            assert!(
                matches!(second, Err(SyncError::AlreadyRunning)),
                "{second:?}"
            );
            let other = synced(db, &spring, calendar(&[]), on(1, 1)).await;
            assert_eq!(other.result, Outcome::Ok);
            Ok(calendar(&[]))
        };
        let first = sync(db, &autumn, feed, by, on(9, 1)).await.unwrap();
        // And one after it is over is let in
        let later = synced(db, &autumn, calendar(&[]), on(9, 1)).await;
        let runs: i64 = skali_module_api::sqlx::query_scalar("SELECT count(*) FROM games.run")
            .fetch_one(db)
            .await
            .unwrap();
        assert_eq!(
            (first.result, later.result, runs),
            (Outcome::Ok, Outcome::Ok, 3)
        );
    });
}

#[test]
fn games_are_listed_by_season_team_day_and_status() {
    run(async {
        let app = TestApp::new(crate::module()).await;
        let season = season(app.db(), Half::Autumn).await;
        let feed = calendar(&[
            game("a", "0910", ""),
            game("b", "0911", "STATUS:CANCELLED"),
            game("c", "0912", ""),
        ]);
        synced(app.db(), &season, feed, on(9, 1)).await;
        let listed = |filter: Filter| {
            let db = app.db();
            async move {
                let games = list_games(db, &filter).await.unwrap();
                let refs = games.into_iter().map(|stored| stored.game.source_ref);
                refs.collect::<String>()
            }
        };
        let day = |day| NaiveDate::from_ymd_opt(2098, 9, day);
        assert_eq!(
            (
                listed(Filter {
                    season: Some(season.id),
                    team: Some("F11".into()),
                    from: day(11),
                    to: day(12),
                    status: Some(Status::Scheduled),
                })
                .await,
                listed(Filter {
                    team: Some("P12".into()),
                    ..Filter::default()
                })
                .await,
                listed(Filter {
                    season: Some(season.id + 1),
                    ..Filter::default()
                })
                .await,
            ),
            ("c".into(), String::new(), String::new())
        );
    });
}
