//! The sent requests for new times, through the real router: who sees them,
//! what the handler does with one, and the requester's taking one back.

mod common;

use common::{team, with_teams};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};

const COACH: &str = "coach@club.example";
const OTHER: &str = "other@club.example";
const MEMBER: &str = "member@club.example";
const HANDLER: &str = "handler@club.example";
/// The ids of the users made after the admin.
const COACH_ID: i64 = 3;
const OTHER_ID: i64 = 4;
/// The games: F11 on 10 August 2098 at 10, P12 the same day at 15, both in the
/// North Hall.
const F11: i64 = 1;
const P12: i64 = 2;

struct Club {
    app: TestApp,
    admin: Caller,
    /// Coaches F11.
    coach: Caller,
    /// Coaches P12.
    other: Caller,
    /// A user who coaches nothing.
    member: Caller,
    /// Holds `games-handle`, and is the responsible user.
    handler: Caller,
}

async fn club() -> Club {
    club_where(OTHER_ID).await
}

/// [`club`], where the user with that id coaches P12.
async fn club_where(coach_of_p12: i64) -> Club {
    let coached = |id, name, user| {
        let mut team = team(id, name, &["Kim Berg"]);
        team.coaches[0].user = Some(user);
        team
    };
    let app = with_teams(vec![
        coached(1, "F11", COACH_ID),
        coached(2, "P12", coach_of_p12),
    ])
    .await;
    let admin = app.admin().await;
    let coach = app.user(COACH).await;
    let other = app.user(OTHER).await;
    for email in [COACH, OTHER] {
        app.grant_to_user("games", email).await;
    }
    assert_eq!(
        (app.user_id(COACH).await, app.user_id(OTHER).await),
        (COACH_ID, OTHER_ID)
    );
    let member = app.user(MEMBER).await;
    app.grant_to_user("games", MEMBER).await;
    let handler = app.user(HANDLER).await;
    app.grant_to_user("games", HANDLER).await;
    app.grant_to_user("games-handle", HANDLER).await;
    app.grant_to_public("games").await;
    let club = Club {
        app,
        admin,
        coach,
        other,
        member,
        handler,
    };
    club.add("F11", "10").await;
    club.add("P12", "15").await;
    let responsible = json!({ "responsible": club.app.user_id(HANDLER).await, "margin": 30 });
    club.put(&club.admin, "/admin/game-changes", responsible)
        .await;
    club
}

impl Club {
    async fn add(&self, team: &str, hour: &str) {
        let event = json!({
            "kind": "match", "team": team, "title": "A game", "venue": "North Hall",
            "starts_at": format!("2098-08-10T{hour}:00"),
            "ends_at": format!("2098-08-10T{hour}:50")
        });
        let added = self.app.send(&self.admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }

    async fn put(&self, caller: &Caller, path: &str, body: Value) {
        let saved = self.app.send(caller, "PUT", path, body).await;
        assert_eq!(saved.status, 204, "{}", saved.body);
    }

    /// The caller asks for 8 September of a game, and the request is sent.
    async fn ask(&self, caller: &Caller, game: i64) {
        let path = format!("/games/requests/drafts/{game}");
        let body = json!({
            "suggestions": [{ "date": "2098-09-08", "from": "10:00" }],
            "comment": "The hall is taken"
        });
        self.put(caller, &path, body).await;
        let sent = self
            .app
            .send(caller, "POST", "/games/requests/send", json!({}))
            .await;
        assert_eq!(sent.body["requests"], 1, "{}", sent.body);
    }

    /// The sent requests as the caller gets them.
    async fn sent(&self, caller: &Caller) -> Vec<Value> {
        let answer = self.app.get(caller, "/games/requests/sent").await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        answer.body["requests"]
            .as_array()
            .expect("requests")
            .clone()
    }

    /// The team of each request the caller gets.
    async fn teams_seen(&self, caller: &Caller) -> Vec<Value> {
        let sent = self.sent(caller).await;
        sent.iter().map(|one| one["game"]["team"].clone()).collect()
    }

    /// The team of each game the Game schedule lists with Requests ticked.
    async fn listed(&self, caller: &Caller) -> Vec<Value> {
        let answer = self.app.get(caller, "/games?requests=true").await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let games = answer.body["games"].as_array().expect("games");
        games.iter().map(|game| game["team"].clone()).collect()
    }

    async fn sql(&self, statement: &str) {
        sqlx::query(statement).execute(self.app.db()).await.unwrap();
    }
}

#[test]
fn the_handler_sees_every_request_with_what_was_asked() {
    run(async {
        let club = club().await;
        club.ask(&club.coach, F11).await;
        club.ask(&club.other, P12).await;

        let sent = club.sent(&club.handler).await;

        assert_eq!(
            (
                club.teams_seen(&club.handler).await,
                &sent[0]["state"],
                &sent[0]["games"],
                &sent[0]["details"]["suggestions"],
                &sent[0]["details"]["comment"],
                &sent[0]["details"]["mine"],
                club.listed(&club.handler).await,
            ),
            (
                vec![json!("F11"), json!("P12")],
                &json!("requested"),
                &json!([F11]),
                &json!([{ "date": "2098-09-08", "from": "10:00" }]),
                &json!("The hall is taken"),
                &json!(false),
                vec![json!("F11"), json!("P12")],
            )
        );
    });
}

#[test]
fn a_coach_sees_their_own_requests_and_those_of_their_teams_games_only() {
    run(async {
        let club = club().await;
        // The admin's request is for the coach's team
        club.ask(&club.admin, F11).await;
        club.ask(&club.other, P12).await;

        assert_eq!(
            (
                club.teams_seen(&club.coach).await,
                club.listed(&club.coach).await,
                club.teams_seen(&club.other).await,
            ),
            (vec![json!("F11")], vec![json!("F11")], vec![json!("P12")])
        );
    });
}

#[test]
fn a_visitor_and_a_user_who_coaches_nothing_get_no_open_request() {
    run(async {
        let club = club().await;
        club.ask(&club.coach, F11).await;
        let visitor = club.app.anonymous();

        assert_eq!(
            (
                club.sent(&visitor).await,
                club.listed(&visitor).await,
                club.sent(&club.member).await,
                club.listed(&club.member).await,
            ),
            (vec![], vec![], vec![], vec![])
        );
    });
}

impl Club {
    /// The handler's answer to a request, and its status and reason.
    async fn answer(&self, caller: &Caller, id: i64, body: Value) -> (u16, Value) {
        let path = format!("/games/requests/{id}/state");
        let answer = self.app.send(caller, "POST", &path, body).await;
        (answer.status, answer.body["reason"].clone())
    }

    /// The handler answers the request, which is taken.
    async fn handle(&self, id: i64, body: Value) {
        let answer = self.answer(&self.handler, id, body).await;
        assert_eq!(answer.0, 204, "{}", answer.1);
    }

    /// The id of the only request.
    async fn request(&self, caller: &Caller, game: i64) -> i64 {
        self.ask(caller, game).await;
        let sent = self.sent(&self.handler).await;
        sent.last().expect("a request")["id"]
            .as_i64()
            .expect("an id")
    }

    /// The only request the caller gets.
    async fn one(&self, caller: &Caller) -> Value {
        let mut sent = self.sent(caller).await;
        assert_eq!(sent.len(), 1, "{sent:?}");
        sent.remove(0)
    }

    /// When the game starts in the calendar.
    async fn starts(&self, game: i64) -> Value {
        let answer = self.app.get(&self.admin, "/games").await;
        let games = answer.body["games"].as_array().expect("games");
        let found = games.iter().find(|one| one["id"] == game);
        found.expect("the game")["starts_at"].clone()
    }

    /// The game comes from a source.
    async fn imported(&self, game: i64) {
        let added = self
            .app
            .send(
                &self.admin,
                "POST",
                "/admin/sources",
                common::source("Feed"),
            )
            .await;
        let update = format!(
            "UPDATE calendar.event SET origin = 'svenskalag', source_ref = 'one', source_id = {}
             WHERE id = {game}",
            added.body["id"]
        );
        self.sql(&update).await;
    }
}

fn accept(starts_at: &str) -> Value {
    json!({ "state": "accepted", "starts_at": starts_at, "comment": "Agreed" })
}

fn decline() -> Value {
    json!({ "state": "declined", "comment": "No hall" })
}

#[test]
fn the_handler_sets_a_request_in_progress_with_a_comment() {
    run(async {
        let club = club().await;
        let id = club.request(&club.coach, F11).await;

        club.handle(
            id,
            json!({ "state": "in_progress", "comment": "Asked them" }),
        )
        .await;

        let seen = club.one(&club.coach).await;
        assert_eq!(
            (&seen["state"], &seen["details"]["answer"]),
            (&json!("in_progress"), &json!("Asked them"))
        );
    });
}

#[test]
fn an_accepted_imported_game_stays_and_a_visitor_sees_only_that_it_moves() {
    run(async {
        let club = club().await;
        club.imported(F11).await;
        let id = club.request(&club.coach, F11).await;

        club.handle(id, accept("2098-09-20T18:00")).await;

        let public = club.one(&club.app.anonymous()).await;
        assert_eq!(
            (
                &public["state"],
                &public["agreed_at"],
                &public["game"]["starts_at"],
                public.get("details"),
                club.listed(&club.app.anonymous()).await,
            ),
            (
                &json!("accepted"),
                &json!("2098-09-20T18:00:00+02:00"),
                &json!("2098-08-10T10:00:00+02:00"),
                None,
                vec![json!("F11")],
            )
        );
    });
}

#[test]
fn an_accepted_manual_game_moves_at_once_and_back_when_it_is_declined() {
    run(async {
        let club = club().await;
        let id = club.request(&club.coach, F11).await;

        club.handle(id, accept("2098-09-20T18:00")).await;
        let accepted = club.starts(F11).await;
        club.handle(id, accept("2098-09-21T19:00")).await;
        let again = club.starts(F11).await;
        club.handle(id, decline()).await;

        assert_eq!(
            (accepted, again, club.starts(F11).await),
            (
                json!("2098-09-20T18:00:00+02:00"),
                json!("2098-09-21T19:00:00+02:00"),
                json!("2098-08-10T10:00:00+02:00"),
            )
        );
    });
}

#[test]
fn a_decline_stays_declined_unless_it_suggests_another_time() {
    run(async {
        let club = club().await;
        let first = club.request(&club.coach, F11).await;
        let second = club.request(&club.other, P12).await;
        let offer = json!({ "date": "2098-10-01", "from": "18:00" });

        club.handle(first, decline()).await;
        let offered = json!({ "state": "declined", "suggestion": offer, "comment": "Try this" });
        club.handle(second, offered).await;

        let coach = club.one(&club.coach).await;
        let other = club.one(&club.other).await;
        assert_eq!(
            (
                &coach["state"],
                &other["state"],
                &other["details"]["offer"],
                &other["details"]["answer"],
                club.answer(&club.handler, first, accept("2098-09-20T18:00"))
                    .await,
            ),
            (
                &json!("declined"),
                &json!("in_progress"),
                &offer,
                &json!("Try this"),
                (409, json!("request_closed")),
            )
        );
    });
}

/// The colour of the coach's suggestion of a day for P12.
async fn room(club: &Club, date: &str, from: &str) -> Value {
    let check = json!({ "game": F11, "suggestions": [{ "date": date, "from": from }] });
    let path = "/games/requests/check";
    let answer = club.app.send(&club.admin, "POST", path, check).await;
    answer.body["verdicts"][0]["colour"].clone()
}

#[test]
fn only_the_handlers_suggestion_counts_after_a_decline_with_one() {
    run(async {
        // One coach for both, so that the two games can clash
        let club = club_where(COACH_ID).await;
        let id = club.request(&club.admin, P12).await;
        let offered = json!({
            "state": "declined",
            "suggestion": { "date": "2098-10-01", "from": "18:00" },
            "comment": ""
        });
        let before = room(&club, "2098-10-01", "18:00").await;

        club.handle(id, offered).await;

        assert_eq!(
            (before, room(&club, "2098-10-01", "18:00").await),
            (json!("green"), json!("red"))
        );
    });
}

#[test]
fn an_exact_time_with_a_clash_is_warned_of_and_still_accepted() {
    run(async {
        // One coach for both, so that the two games can clash
        let club = club_where(COACH_ID).await;
        let id = club.request(&club.admin, F11).await;
        let path = format!("/games/requests/{id}/check");
        let at = json!({ "starts_at": "2098-08-10T15:00" });

        let checked = club.app.send(&club.handler, "POST", &path, at).await;
        club.handle(id, accept("2098-08-10T15:00")).await;

        assert_eq!(
            (checked.status, &checked.body["verdict"]["colour"]),
            (200, &json!("red"))
        );
    });
}

#[test]
fn a_comment_of_the_handler_is_not_logged() {
    run(async {
        let club = club().await;
        let id = club.request(&club.coach, F11).await;

        club.handle(id, accept("2098-09-20T18:00")).await;

        let logged: String = sqlx::query_scalar(
            "SELECT details::text FROM skali.audit_log
             WHERE action = 'calendar.request.state_set'",
        )
        .fetch_one(club.app.db())
        .await
        .unwrap();
        assert!(!logged.contains("Agreed"), "{logged}");
    });
}

#[test]
fn only_the_handler_answers_a_request() {
    run(async {
        let club = club().await;
        let id = club.request(&club.coach, F11).await;
        let visitor = club.app.anonymous();
        let check = format!("/games/requests/{id}/check");
        let at = json!({ "starts_at": "2098-09-20T18:00" });

        let mut answers = Vec::new();
        for caller in [&visitor, &club.member, &club.coach] {
            let checked = club.app.send(caller, "POST", &check, at.clone()).await;
            answers.push((club.answer(caller, id, decline()).await.0, checked.status));
        }

        assert_eq!(answers, [(401, 401), (403, 403), (403, 403)]);
    });
}

impl Club {
    /// The status and answer of taking a request back.
    async fn take_back(&self, caller: &Caller, id: i64) -> (u16, Value) {
        let path = format!("/games/requests/{id}/take-back");
        let answer = self.app.send(caller, "POST", &path, json!({})).await;
        (answer.status, answer.body)
    }
}

#[test]
fn a_taken_back_request_is_gone_counts_no_more_and_is_mailed_once() {
    run(async {
        let club = club_where(COACH_ID).await;
        let id = club.request(&club.coach, P12).await;
        let before = room(&club, "2098-09-08", "10:00").await;
        let mails = club.app.outbox().len();

        let taken = club.take_back(&club.coach, id).await;

        let mail = club.app.outbox().last().expect("a mail").clone();
        assert_eq!(
            (
                taken,
                club.sent(&club.handler).await,
                club.app.outbox().len() - mails,
                mail.to,
                club.app.reply_tos().pop(),
                mail.text.contains("taken back"),
                before,
                room(&club, "2098-09-08", "10:00").await,
            ),
            (
                (200, json!({ "mailed": true })),
                vec![],
                1,
                vec![HANDLER.to_string()],
                Some(Some(COACH.to_string())),
                true,
                json!("red"),
                json!("green"),
            )
        );
    });
}

#[test]
fn a_taken_back_game_can_be_asked_for_again() {
    run(async {
        let club = club().await;
        let id = club.request(&club.coach, F11).await;
        club.handle(id, json!({ "state": "in_progress" })).await;

        let taken = club.take_back(&club.coach, id).await.0;
        club.ask(&club.coach, F11).await;

        assert_eq!(taken, 200);
    });
}

#[test]
fn nobody_but_the_requester_takes_a_request_back() {
    run(async {
        let club = club().await;
        let id = club.request(&club.coach, F11).await;
        let visitor = club.app.anonymous();

        let mut answers = Vec::new();
        for caller in [&visitor, &club.member, &club.other, &club.handler] {
            answers.push(club.take_back(caller, id).await.0);
        }

        assert_eq!(
            (answers, club.sent(&club.handler).await.len()),
            (vec![401, 404, 404, 404], 1)
        );
    });
}

#[test]
fn an_accepted_or_declined_request_is_not_taken_back() {
    run(async {
        let club = club().await;
        let accepted = club.request(&club.coach, F11).await;
        let declined = club.request(&club.other, P12).await;
        club.handle(accepted, accept("2098-09-20T18:00")).await;
        club.handle(declined, decline()).await;

        assert_eq!(
            (
                club.take_back(&club.coach, accepted).await,
                club.take_back(&club.other, declined).await,
            ),
            (
                (409, json!({ "reason": "request_closed" })),
                (409, json!({ "reason": "request_closed" })),
            )
        );
    });
}

#[test]
fn a_request_is_taken_back_also_when_the_handler_can_get_no_mail() {
    run(async {
        let club = club().await;
        let id = club.request(&club.coach, F11).await;
        club.sql("UPDATE calendar.game_changes SET responsible = NULL")
            .await;

        let taken = club.take_back(&club.coach, id).await;

        assert_eq!(
            (taken, club.sent(&club.handler).await),
            ((200, json!({ "mailed": false })), vec![])
        );
    });
}

impl Club {
    /// The status and reason of saving a draft of the game.
    async fn draft(&self, caller: &Caller, game: i64) -> (u16, Value) {
        let path = format!("/games/requests/drafts/{game}");
        let body = json!({ "suggestions": [{ "date": "2098-09-15" }], "comment": "" });
        let answer = self.app.send(caller, "PUT", &path, body).await;
        (answer.status, answer.body["reason"].clone())
    }
}

#[test]
fn a_handler_may_ask_for_any_game() {
    run(async {
        let club = club().await;
        // P9 is no team of `teams`, so it is unpaired
        club.add("P9", "20").await;

        let mine = club.app.get(&club.handler, "/games/requests").await.body;

        assert_eq!(
            (
                &mine["any"],
                club.draft(&club.handler, 3).await.0,
                club.draft(&club.coach, 3).await.0,
            ),
            (&json!(true), 204, 403)
        );
    });
}

#[test]
fn a_game_with_an_open_request_is_not_asked_for_again() {
    run(async {
        let club = club().await;
        let id = club.request(&club.coach, F11).await;

        let requested = club.draft(&club.admin, F11).await;
        club.handle(id, json!({ "state": "in_progress" })).await;
        let in_progress = club.draft(&club.coach, F11).await;
        club.handle(id, decline()).await;

        assert_eq!(
            (requested, in_progress, club.draft(&club.coach, F11).await.0),
            (
                (409, json!("request_open")),
                (409, json!("request_open")),
                204
            )
        );
    });
}

#[test]
fn a_draft_of_a_game_that_got_an_open_request_stops_the_sending() {
    run(async {
        let club = club().await;
        assert_eq!(club.draft(&club.admin, F11).await.0, 204);
        club.ask(&club.coach, F11).await;

        let sent = club
            .app
            .send(&club.admin, "POST", "/games/requests/send", json!({}))
            .await;

        assert_eq!(
            (
                &sent.body["blocked"][0]["why"],
                club.sent(&club.handler).await.len()
            ),
            (&json!("request_open"), 1)
        );
    });
}

#[test]
fn the_page_is_told_whether_its_reader_handles_the_requests() {
    run(async {
        let club = club().await;
        let visitor = club.app.anonymous();

        let mut told = Vec::new();
        for caller in [&visitor, &club.coach, &club.handler] {
            let answer = club.app.get(caller, "/games/requests/sent").await;
            told.push(answer.body["handles"].clone());
        }

        assert_eq!(told, [json!(false), json!(false), json!(true)]);
    });
}
