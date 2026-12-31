//! Test support for tiles.
//!
//! A tile lists this crate under `[dev-dependencies]` only; the program
//! never contains it. A test starts the tile on a fresh database, sets up
//! who is calling and what they were granted, and calls the tile's routes
//! through skali's real router, so a passing test means a deployment
//! answers the same.
//!
//! ```ignore
//! use skali_testing::{json, run, TestApp};
//!
//! #[test]
//! fn a_user_without_the_tile_is_refused() {
//!     run(async {
//!         let app = TestApp::new(crate::module()).await;
//!         let bob = app.user("bob@club.example").await;
//!         assert_eq!(app.get(&bob, "/greeting").await.status, 403);
//!
//!         app.join("bob@club.example", "members").await;
//!         app.grant_to_group("hello", "members").await;
//!         let answer = app.get(&bob, "/greeting").await;
//!         assert_eq!((answer.status, answer.body), (200, json!({ "text": "Hello" })));
//!     });
//! }
//! ```
//!
//! A test that reads log lines calls [`record_logs`], and never sets a
//! subscriber of its own (`tracing::subscriber::set_default`): tracing would
//! then let tests running beside it decide which lines it gets to see.
//!
//! ```ignore
//! // On a current-thread runtime, so that the lines are caught
//! let logs = record_logs();
//! app.tick().await.unwrap();
//! assert!(logs.text().contains("nothing was due"));
//! ```
//!
//! A tile that declares `on_user_deleted` deletes an account as an admin
//! would, with [`TestApp::delete_user`]; [`TestApp::register_user`] makes a
//! user without an email and [`TestApp::user_id`] gives the id of one by email.
//!
//! ```ignore
//! let bo = app.register_user("Bo Berg").await;
//! assert_eq!(app.delete_user(bo).await, Ok(()));
//! ```
//!
//! A tile that needs what another module offers gives the answer itself
//! (ADR 0036), and one that offers reads its own with [`TestApp::offered`].
//!
//! ```ignore
//! let app = TestApp::with_offer(crate::module(), Roster, vec![team]).await;
//! let teams = TestApp::new(crate::module()).await.offered(Roster).await;
//! ```
//!
//! [`TestApp::mcp`] calls `/mcp`, whose callers are all anonymous;
//! [`TestApp::tool_as`] calls a tool as a logged-in user.
//!
//! No test sends mail: [`TestApp::outbox`] holds what the tile sent.
//!
//! ```ignore
//! app.get(&admin, "/invite").await;
//! assert_eq!(app.outbox()[0].to, ["ann@club.example"]);
//! ```
//!
//! [`TestApp::reply_tos`] says who each of them was to be answered to, and
//! [`TestApp::fail_mail`] makes every later mail fail.
//!
//! `ctx.mail().state()` reads `Configured`, and [`TestApp::set_mail_state`]
//! sets what it reads, for what a tile says when mail is not set up.
//!
//! ```ignore
//! app.set_mail_state(MailState::TestInbox);
//! ```
//!
//! `ctx.mail().sender()` reads `noreply@example.org` without a name, and
//! [`TestApp::set_mail_sender_name`] gives it one.
//!
//! The database is the Postgres at `SKALI_DATABASE_URL`; `just test` sets
//! it. Each [`TestApp`] has a database of its own, dropped with it.

pub use serde_json::json;
pub use skali_server::testing::{record_logs, run, Answer, Caller, Logs, TestApp};
