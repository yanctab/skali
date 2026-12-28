//! `skali tick`: each module's tick function once, one after the other, as
//! the system (ADR 0018).

use sqlx::PgConnection;

use crate::http::{system_context, AppState};

/// Holds off a migration for as long as the connection given back is open.
/// The server releases the lock when the connection ends, also when the
/// process is killed. Refused while a migration runs or waits.
pub(crate) async fn lock(database_url: Option<&str>) -> Result<PgConnection, String> {
    let mut conn = crate::database::connect(database_url).await?;
    let locked = crate::migrate::lock_for_tick(&mut conn)
        .await
        .map_err(|error| format!("could not take the tick's lock: {error}"))?;
    if !locked {
        return Err("a migration is running or waiting; run the tick again after it".to_string());
    }
    Ok(conn)
}

/// Runs the tick of every module that has one, whether its tiles are on or
/// off. Each runs as a task of its own, so that one that panics does not
/// take the others with it. Fails when one of them erred or panicked.
pub(crate) async fn run(state: AppState) -> Result<(), String> {
    let mut failed = Vec::new();
    for module in state.modules.iter() {
        let Some(tick) = module.tick.clone() else {
            continue;
        };
        let id = module.id.as_str();
        let ctx = match system_context(state.clone(), id.to_string()).await {
            Ok(ctx) => ctx,
            Err(error) => {
                tracing::error!(module = id, %error, "the tick failed: could not read the settings");
                failed.push(id);
                continue;
            }
        };
        match tokio::spawn(async move { tick.run(ctx).await }).await {
            Ok(Ok(())) => tracing::info!(module = id, "tick done"),
            Ok(Err(error)) => {
                tracing::error!(module = id, %error, "the tick failed");
                failed.push(id);
            }
            // The panic itself is already on stderr
            Err(error) => {
                tracing::error!(module = id, %error, "the tick panicked");
                failed.push(id);
            }
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("failed for: {}", failed.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use std::process::ExitCode;
    use std::sync::{mpsc, Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::Duration;

    use skali_module_api::{
        Actor, Migration, Module, Permission, Refused, Rule, Scope, ScopeType, Tile,
    };
    use tokio::sync::Semaphore;

    use crate::testdb::TestDb;
    use crate::{auth::store, run_from, Build};

    /// What the tick functions of a test say they saw.
    type Seen = Arc<Mutex<Vec<String>>>;

    fn module(id: &str) -> Module {
        Module::new(id).tile(Tile::new(id).available_with(format!("{id}.read")))
    }

    /// A module whose tick says that it ran and then ends as `ends` does.
    fn ticking(id: &'static str, seen: &Seen, ends: fn() -> Result<(), String>) -> Module {
        let seen = seen.clone();
        module(id)
            .permissions([Permission::new("read", Rule::LoggedIn)])
            .tick(move |_| {
                let seen = seen.clone();
                async move {
                    seen.lock().unwrap().push(id.to_string());
                    ends()
                }
            })
    }

    /// A database migrated for `modules`.
    async fn migrated(modules: &[Module]) -> TestDb {
        let db = TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), modules)
            .await
            .unwrap();
        db
    }

    /// The exit code of `skali tick` on the database at `url`.
    fn tick(url: &str, modules: Vec<Module>) -> String {
        let build = Build {
            variant: "test",
            panel: br#"{"name": "Example Club"}"#,
            panel_file: "/repo/panel-test.json",
        };
        let line = ["skali", "tick", "--database-url", url];
        format!("{:?}", run_from(line, |_| None, build, modules))
    }

    fn exit(code: ExitCode) -> String {
        format!("{code:?}")
    }

    /// `skali tick` on a database of its own: the exit code and what ran.
    fn ticked(modules: impl Fn(&Seen) -> Vec<Module>) -> (String, Vec<String>) {
        let seen = Seen::default();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let db = runtime.block_on(migrated(&modules(&seen)));
        let code = tick(&db.url(), modules(&seen));
        // Dropped on a runtime, which dropping the database needs
        runtime.block_on(async { drop(db) });
        let ran = seen.lock().unwrap().clone();
        (code, ran)
    }

    #[test]
    fn every_tick_function_runs_once_in_turn_and_the_exit_code_is_zero() {
        let got = ticked(|seen| {
            vec![
                ticking("notes", seen, || Ok(())),
                // One without a tick is passed over
                module("board").permissions([Permission::new("read", Rule::LoggedIn)]),
                ticking("lists", seen, || Ok(())),
            ]
        });
        assert_eq!(
            got,
            (
                exit(ExitCode::SUCCESS),
                vec!["notes".into(), "lists".into()]
            )
        );
    }

    #[test]
    fn after_a_tick_that_errs_or_panics_the_others_run_and_the_exit_code_is_not_zero() {
        let erring = ticked(|seen| {
            vec![
                ticking("notes", seen, || Err("out of paper".into())),
                ticking("lists", seen, || Ok(())),
            ]
        });
        let panicking = ticked(|seen| {
            vec![
                ticking("notes", seen, || panic!("a bug in the tick")),
                ticking("lists", seen, || Ok(())),
            ]
        });
        let expected = (
            exit(ExitCode::FAILURE),
            vec!["notes".into(), "lists".into()],
        );
        assert_eq!((erring, panicking), (expected.clone(), expected));
    }

    #[test]
    fn a_tick_without_a_reachable_or_migrated_database_does_not_start() {
        let seen = Seen::default();
        let unreachable = tick(
            "postgres://nobody@127.0.0.1:1/none",
            vec![ticking("notes", &seen, || Ok(()))],
        );
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let db = runtime.block_on(TestDb::new());
        let not_migrated = tick(&db.url(), vec![ticking("notes", &seen, || Ok(()))]);
        runtime.block_on(async { drop(db) });
        let failure = exit(ExitCode::FAILURE);
        assert_eq!(
            (unreachable, not_migrated, seen.lock().unwrap().len()),
            (failure.clone(), failure, 0)
        );
    }

    /// A module whose tick tries what the system may and may not do, and
    /// writes to the audit log.
    fn probing(seen: &Seen) -> Module {
        let seen = seen.clone();
        module("notes")
            .scope_types([ScopeType::new("team", "Team")])
            .permissions([
                Permission::new("read", Rule::LoggedIn),
                Permission::new("write", Rule::scoped("coach", "team")),
            ])
            .tick(move |ctx| {
                let seen = seen.clone();
                async move {
                    let team = Scope::new("team", "u12-white");
                    let tried = [
                        ctx.authorize("read", None).await,
                        ctx.authorize("write", Some(&team)).await,
                        // Not declared; another module's, by its short and
                        // its full name
                        ctx.authorize("erase", None).await,
                        ctx.authorize("post", None).await,
                        ctx.authorize("board.post", None).await,
                    ];
                    let system = *ctx.actor() == Actor::System && ctx.actor().user().is_none();
                    ctx.audit("notes.ticked", None, serde_json::json!({}))
                        .await
                        .map_err(|error| format!("{error:?}"))?;
                    seen.lock().unwrap().push(format!("{system} {tried:?}"));
                    Ok(())
                }
            })
    }

    #[test]
    fn the_system_may_do_its_modules_actions_and_nothing_else_also_with_the_tile_off() {
        let seen = Seen::default();
        let modules = || {
            vec![
                probing(&seen),
                module("board").permissions([
                    Permission::new("read", Rule::LoggedIn),
                    Permission::new("post", Rule::LoggedIn),
                ]),
            ]
        };
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (db, pool) = runtime.block_on(async {
            let db = migrated(&modules()).await;
            let pool = db.pool().await;
            store::record_tiles_seen(&pool, &modules()).await.unwrap();
            store::set_tile_enabled(&pool, "notes", false)
                .await
                .unwrap();
            (db, pool)
        });
        tick(&db.url(), modules());
        let entry: (String, Option<i64>, bool) = runtime.block_on(async {
            sqlx::query_as(
                "SELECT actor_kind, actor_user_id, ip IS NULL FROM skali.audit_log
                 WHERE action = 'notes.ticked'",
            )
            .fetch_one(&pool)
            .await
            .unwrap()
        });
        runtime.block_on(async { drop((pool, db)) });
        let forbidden = Err::<(), _>(Refused::Forbidden);
        let expected = [Ok(()), Ok(()), forbidden, forbidden, forbidden];
        assert_eq!(
            (seen.lock().unwrap().clone(), entry),
            (
                vec![format!("true {expected:?}")],
                ("system".to_string(), None, true)
            )
        );
    }

    /// A `skali tick` that is under way: its module's tick function waits.
    struct Running {
        tick: JoinHandle<String>,
        release: Arc<Semaphore>,
    }

    impl Running {
        /// Lets the tick end, and gives its exit code.
        fn finish(self) -> String {
            self.release.add_permits(1);
            self.tick.join().unwrap()
        }
    }

    /// Starts a tick on the migrated database at `url`, and returns once
    /// its module's tick function runs.
    fn start_tick(url: String) -> Running {
        let release = Arc::new(Semaphore::new(0));
        let (started, has_started) = mpsc::channel();
        let held = release.clone();
        let notes = module("notes")
            .permissions([Permission::new("read", Rule::LoggedIn)])
            .tick(move |_| {
                let (started, held) = (started.clone(), held.clone());
                async move {
                    started.send(()).unwrap();
                    held.acquire().await.unwrap().forget();
                    Ok(())
                }
            });
        let tick = std::thread::spawn(move || tick(&url, vec![notes]));
        has_started.recv_timeout(Duration::from_secs(30)).unwrap();
        Running { tick, release }
    }

    /// The next version of the running tick's module: it adds a table.
    fn newer() -> Module {
        module("notes").migrations([Migration::new(
            1,
            "create notes",
            "CREATE TABLE note (id int);",
        )])
    }

    async fn pending(db: &TestDb) -> bool {
        crate::migrate::pending(&mut db.connect().await, &[newer()])
            .await
            .unwrap()
    }

    /// Returns once a lock in the database is being waited for.
    async fn until_one_waits(db: &TestDb) {
        let mut conn = db.connect().await;
        let waiting = async {
            while !sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM pg_locks l JOIN pg_database d ON d.oid = l.database
                 WHERE d.datname = current_database() AND NOT l.granted)",
            )
            .fetch_one(&mut conn)
            .await
            .unwrap()
            {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(30), waiting)
            .await
            .unwrap();
    }

    /// Starts a tick of the running version: its exit code, if it ends
    /// without being let, and how many tick functions ran.
    fn late_tick(url: String) -> (Option<String>, usize) {
        let seen = Seen::default();
        let notes = ticking("notes", &seen, || Ok(()));
        let (ended, has_ended) = mpsc::channel();
        std::thread::spawn(move || ended.send(tick(&url, vec![notes])));
        let code = has_ended.recv_timeout(Duration::from_secs(20)).ok();
        let ran = seen.lock().unwrap().len();
        (code, ran)
    }

    #[tokio::test]
    async fn a_migration_changes_nothing_until_a_running_tick_has_ended() {
        let db = migrated(&[]).await;
        let running = start_tick(db.url());
        let url = db.url();
        let migrating =
            tokio::spawn(
                async move { crate::database::migrate_command(Some(&url), &[newer()]).await },
            );
        until_one_waits(&db).await;
        let waited = !migrating.is_finished();
        let untouched = pending(&db).await;
        running.finish();
        migrating.await.unwrap().unwrap();
        assert_eq!((waited, untouched, pending(&db).await), (true, true, false));
    }

    #[tokio::test]
    async fn a_tick_that_starts_while_a_migration_waits_fails_and_calls_no_module() {
        let db = migrated(&[]).await;
        let running = start_tick(db.url());
        let url = db.url();
        let migrating =
            tokio::spawn(
                async move { crate::database::migrate_command(Some(&url), &[newer()]).await },
            );
        until_one_waits(&db).await;
        let late = late_tick(db.url());
        running.finish();
        migrating.await.unwrap().unwrap();
        assert_eq!(late, (Some(exit(ExitCode::FAILURE)), 0));
    }

    #[tokio::test]
    async fn a_tick_that_starts_during_a_migration_fails_and_calls_no_module() {
        let db = migrated(&[]).await;
        // The migration stays under way for as long as the test holds this
        let mut gate = db.connect().await;
        sqlx::query("SELECT pg_advisory_lock(1)")
            .execute(&mut gate)
            .await
            .unwrap();
        let url = db.url();
        let migrating = tokio::spawn(async move {
            let slow = module("notes").migrations([Migration::new(
                1,
                "create notes, slowly",
                "SELECT pg_advisory_xact_lock(1);",
            )]);
            crate::database::migrate_command(Some(&url), &[slow]).await
        });
        until_one_waits(&db).await;
        let late = late_tick(db.url());
        sqlx::Connection::close(gate).await.unwrap();
        migrating.await.unwrap().unwrap();
        assert_eq!(late, (Some(exit(ExitCode::FAILURE)), 0));
    }

    /// Migrates to the next version, which must not have to wait long.
    async fn migrate_at_once(db: &TestDb) {
        let url = db.url();
        let modules = [newer()];
        let migrating = crate::database::migrate_command(Some(&url), &modules);
        tokio::time::timeout(Duration::from_secs(30), migrating)
            .await
            .expect("no lock is left behind")
            .unwrap();
    }

    #[tokio::test]
    async fn a_tick_that_fails_leaves_no_lock_behind() {
        let db = migrated(&[]).await;
        let url = db.url();
        let code = std::thread::spawn(move || {
            let seen = Seen::default();
            tick(&url, vec![ticking("notes", &seen, || panic!("a bug"))])
        });
        assert_eq!(code.join().unwrap(), exit(ExitCode::FAILURE));
        migrate_at_once(&db).await;
    }

    #[tokio::test]
    async fn a_tick_that_is_killed_leaves_no_lock_behind() {
        let db = migrated(&[]).await;
        let lock = super::lock(Some(&db.url())).await.unwrap();
        // All that is left of a killed process: its connection ends, with
        // nothing unlocked and no goodbye
        drop(lock);
        migrate_at_once(&db).await;
    }
}
