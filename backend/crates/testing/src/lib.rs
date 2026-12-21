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
//! The database is the Postgres at `SKALI_DATABASE_URL`; `just test` sets
//! it. Each [`TestApp`] has a database of its own, dropped with it.

pub use serde_json::json;
pub use skali_server::testing::{run, Answer, Caller, TestApp};
