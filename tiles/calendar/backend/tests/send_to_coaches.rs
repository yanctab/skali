//! Send to coaches, through the real router.

mod common;

use common::{team, with_teams};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};
use tile_teams_api::Coach;

const COACH: &str = "coach@club.example";
const OTHER: &str = "other@club.example";
const HANDLER: &str = "handler@club.example";
/// The ids of the users made after the admin.
const COACH_ID: i64 = 3;
const OTHER_ID: i64 = 4;
/// The games: F11 on 10 August 2098 at 10, P12 the same day at 15.
const F11: i64 = 1;
const P12: i64 = 2;
const SEND: &str = "/games/requests/send-to-coaches";

struct Club {
    app: TestApp,
    admin: Caller,
    /// Kim Berg: coaches F11.
    coach: Caller,
    /// Alex Lind: coaches P12.
    other: Caller,
    handler: Caller,
}

/// F11 is coached by `coach` and by Bo Berg, who is no user; P12 by `other`
/// and `coach`.
/// The handler is the responsible user.
async fn club() -> Club {
    let coached = |id, name, coaches: &[(&str, Option<i64>)]| {
        let mut team = team(id, name, &[]);
        team.coaches = coaches
            .iter()
            .map(|&(name, user)| Coach {
                name: name.to_string(),
                user,
            })
            .collect();
        team
    };
    let app = with_teams(vec![
        coached(1, "F11", &[("Kim Berg", Some(COACH_ID)), ("Bo Berg", None)]),
        coached(
            2,
            "P12",
            &[("Alex Lind", Some(OTHER_ID)), ("Kim Berg", Some(COACH_ID))],
        ),
    ])
    .await;
    let admin = app.admin().await;
    let coach = app.user(COACH).await;
    let other = app.user(OTHER).await;
    let handler = app.user(HANDLER).await;
    for email in [COACH, OTHER, HANDLER] {
        app.grant_to_user("games", email).await;
    }
    app.grant_to_user("games-handle", HANDLER).await;
    assert_eq!(
        (app.user_id(COACH).await, app.user_id(OTHER).await),
        (COACH_ID, OTHER_ID)
    );
    let club = Club {
        app,
        admin,
        coach,
        other,
        handler,
    };
    for (team, hour) in [("F11", "10"), ("P12", "15")] {
        let event = json!({
            "kind": "match", "team": team, "title": "A game", "venue": "North Hall",
            "starts_at": format!("2098-08-10T{hour}:00"),
            "ends_at": format!("2098-08-10T{hour}:50")
        });
        let added = club.app.send(&club.admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
    let responsible = json!({ "responsible": club.app.user_id(HANDLER).await, "margin": 30 });
    club.done(&club.admin, "PUT", "/admin/game-changes", responsible)
        .await;
    club
}

impl Club {
    async fn done(&self, caller: &Caller, method: &str, path: &str, body: Value) {
        let answer = self.app.send(caller, method, path, body).await;
        assert!(answer.status < 300, "{}", answer.body);
    }

    /// The caller asks for a day in September of a game, each game its own so
    /// that a shared coach is free, and the request is sent. Gives its id.
    async fn ask(&self, caller: &Caller, game: i64) -> i64 {
        let path = format!("/games/requests/drafts/{game}");
        let body = json!({
            "suggestions": [{ "date": format!("2098-09-0{game}"), "from": "10:00" }],
            "comment": "The hall is taken"
        });
        self.done(caller, "PUT", &path, body).await;
        let sent = self
            .app
            .send(caller, "POST", "/games/requests/send", json!({}))
            .await;
        assert_eq!(sent.body["requests"], 1, "{}", sent.body);
        sqlx::query_scalar("SELECT max(id) FROM calendar.request")
            .fetch_one(self.app.db())
            .await
            .unwrap()
    }

    /// The handler answers the request.
    async fn answer(&self, id: i64, body: Value) {
        let path = format!("/games/requests/{id}/state");
        self.done(&self.handler, "POST", &path, body).await;
    }

    /// Whether each request the caller sees is one to send, by its id.
    async fn to_send(&self, caller: &Caller) -> Vec<(i64, bool)> {
        let answer = self.app.get(caller, "/games/requests/sent").await;
        let requests = answer.body["requests"].as_array().expect("requests");
        let mut to_send: Vec<(i64, bool)> = requests
            .iter()
            .map(|one| (one["id"].as_i64().unwrap(), one["to_send"] == true))
            .collect();
        to_send.sort();
        to_send
    }

    /// The handler presses Send to coaches with these requests ticked.
    async fn send(&self, ids: &[i64]) -> (u16, Value) {
        let body = json!({ "requests": ids });
        let answer = self.app.send(&self.handler, "POST", SEND, body).await;
        (answer.status, answer.body)
    }
}

#[test]
fn only_an_answered_request_is_one_to_send() {
    run(async {
        let club = club().await;
        let first = club.ask(&club.coach, F11).await;
        let second = club.ask(&club.other, P12).await;
        club.answer(first, json!({ "state": "in_progress" })).await;
        let mails = club.app.outbox().len();

        let refused = club.send(&[first, second]).await;

        assert_eq!(
            (
                club.to_send(&club.handler).await,
                club.to_send(&club.coach).await,
                (refused.0, refused.1["reason"].clone()),
                club.app.outbox().len() - mails,
            ),
            (
                vec![(first, true), (second, false)],
                vec![(first, false), (second, false)],
                (409, json!("request_unchanged")),
                0,
            )
        );
    });
}

impl Club {
    /// The mails that were sent after the first `before`, by address.
    fn mails_after(&self, before: usize) -> Vec<(String, String, String)> {
        let mut mails: Vec<(String, String, String)> = self
            .app
            .outbox()
            .split_off(before)
            .into_iter()
            .map(|mail| (mail.to.join(","), mail.subject, mail.text))
            .collect();
        mails.sort();
        mails
    }
}

#[test]
fn each_person_gets_one_mail_with_their_games_by_state() {
    run(async {
        let club = club().await;
        let first = club.ask(&club.coach, F11).await;
        let second = club.ask(&club.other, P12).await;
        club.answer(
            first,
            json!({ "state": "declined", "comment": "The hall is full" }),
        )
        .await;
        club.answer(
            second,
            json!({ "state": "declined", "comment": "Try later",
                    "suggestion": { "date": "2098-09-20", "from": "12:00" } }),
        )
        .await;
        let before = club.app.outbox().len();

        let sent = club.send(&[first, second]).await;

        let mails = club.mails_after(before);
        let to: Vec<&str> = mails.iter().map(|mail| mail.0.as_str()).collect();
        assert_eq!(
            (sent.0, to, mails[0].1.as_str(), mails[0].2.as_str()),
            (
                200,
                vec![COACH, OTHER],
                "Answers about new game times (2 games)",
                "Answers to the requests for new game times.\n\
                 \n\
                 In progress\n\
                 \n\
                 P12: A game\n\
                 Now: Sunday 10 August 2098 15:00, North Hall\n\
                 New suggestion: Saturday 20 September 2098, gathering 12:00\n\
                 Comment: Try later\n\
                 \n\
                 Declined\n\
                 \n\
                 F11: A game\n\
                 Now: Sunday 10 August 2098 10:00, North Hall\n\
                 Comment: The hall is full\n\
                 \n\
                 The requests are in the Game schedule:\n\
                 https://skali.example.org/calendar/games?requests=true"
            )
        );
    });
}

#[test]
fn an_accepted_game_is_told_with_its_agreed_time() {
    run(async {
        let club = club().await;
        let request = club.ask(&club.other, P12).await;
        club.answer(
            request,
            json!({ "state": "accepted", "starts_at": "2098-09-20T18:00" }),
        )
        .await;
        let before = club.app.outbox().len();

        club.send(&[request]).await;

        let mails = club.mails_after(before);
        assert!(
            mails[0].2.contains(
                "Accepted\n\nP12: A game\nAgreed time: Saturday 20 September 2098 18:00, North Hall\n\n"
            ),
            "{}",
            mails[0].2
        );
    });
}

#[test]
fn an_answer_to_the_mail_goes_to_the_handler() {
    run(async {
        let club = club().await;
        let request = club.ask(&club.other, P12).await;
        club.answer(request, json!({ "state": "in_progress" }))
            .await;
        let before = club.app.outbox().len();

        club.send(&[request]).await;

        let replies = club.app.reply_tos().split_off(before);
        assert_eq!(replies, vec![Some(HANDLER.to_string()); 2]);
    });
}

#[test]
fn a_coach_without_a_user_or_an_address_gets_no_mail_and_is_listed() {
    run(async {
        let club = club().await;
        let first = club.ask(&club.coach, F11).await;
        let second = club.ask(&club.admin, P12).await;
        for id in [first, second] {
            club.answer(id, json!({ "state": "in_progress" })).await;
        }
        // Alex is a user with a name only
        sqlx::query("UPDATE skali.users SET status = 'registered', email = NULL WHERE id = $1")
            .bind(OTHER_ID)
            .execute(club.app.db())
            .await
            .unwrap();
        let before = club.app.outbox().len();

        let sent = club.send(&[first, second]).await;

        let mails = club.mails_after(before);
        let to: Vec<&str> = mails.iter().map(|mail| mail.0.as_str()).collect();
        assert_eq!(
            (to, sent.1["mailed"].clone(), sent.1["without_mail"].clone()),
            (
                vec!["admin@club.example", COACH],
                json!(2),
                json!([
                    { "name": "Alex Lind", "why": "no_address" },
                    { "name": "Bo Berg", "why": "no_user" }
                ])
            )
        );
    });
}

#[test]
fn a_sent_game_is_not_offered_again_until_the_handler_answers_it() {
    run(async {
        let club = club().await;
        let request = club.ask(&club.other, P12).await;
        club.answer(request, json!({ "state": "in_progress" }))
            .await;
        club.send(&[request]).await;

        let sent = club.to_send(&club.handler).await;
        let again = club.send(&[request]).await.0;
        club.answer(request, json!({ "state": "declined" })).await;
        let answered = club.to_send(&club.handler).await;
        let before = club.app.outbox().len();
        club.send(&[request]).await;

        assert_eq!(
            (sent, again, answered, club.mails_after(before).len()),
            (vec![(request, false)], 409, vec![(request, true)], 2)
        );
    });
}

#[test]
fn a_played_game_is_not_offered_to_send() {
    run(async {
        let club = club().await;
        let played = club.ask(&club.coach, F11).await;
        let coming = club.ask(&club.other, P12).await;
        club.answer(played, json!({ "state": "declined" })).await;
        club.answer(coming, json!({ "state": "declined" })).await;
        sqlx::query(
            "UPDATE calendar.event SET starts_at = now() - interval '2 hours',
                 ends_at = now() - interval '1 hour'
             WHERE id = $1",
        )
        .bind(F11)
        .execute(club.app.db())
        .await
        .unwrap();
        let mails = club.app.outbox().len();

        let offered = club.to_send(&club.handler).await;
        let refused = club.send(&[played]).await;

        assert_eq!(
            (
                offered,
                (refused.0, refused.1["reason"].clone()),
                club.app.outbox().len() - mails,
            ),
            (
                vec![(played, false), (coming, true)],
                (409, json!("request_unchanged")),
                0,
            )
        );
    });
}

#[test]
fn a_game_whose_mail_fails_is_sent_again_to_the_failed_only() {
    run(async {
        let club = club().await;
        let first = club.ask(&club.coach, F11).await;
        let second = club.ask(&club.admin, P12).await;
        for id in [first, second] {
            club.answer(id, json!({ "state": "in_progress" })).await;
        }
        let address = "UPDATE skali.users SET email = $2 WHERE id = $1";
        sqlx::query(address)
            .bind(OTHER_ID)
            .bind("not an address")
            .execute(club.app.db())
            .await
            .unwrap();

        let failed = club.send(&[first, second]).await;
        let left = club.to_send(&club.handler).await;
        sqlx::query(address)
            .bind(OTHER_ID)
            .bind(OTHER)
            .execute(club.app.db())
            .await
            .unwrap();
        let before = club.app.outbox().len();
        club.send(&[second]).await;

        let mails = club.mails_after(before);
        let to: Vec<&str> = mails.iter().map(|mail| mail.0.as_str()).collect();
        assert_eq!(
            (
                failed.1["without_mail"][0].clone(),
                left,
                to,
                club.to_send(&club.handler).await,
            ),
            (
                json!({ "name": "Alex Lind", "why": "failed" }),
                vec![(first, false), (second, true)],
                vec![OTHER],
                vec![(first, false), (second, false)],
            )
        );
    });
}

#[test]
fn the_audit_log_has_request_ids_counts_and_user_ids_only() {
    run(async {
        let club = club().await;
        let request = club.ask(&club.other, P12).await;
        club.answer(
            request,
            json!({ "state": "declined", "comment": "The hall is full" }),
        )
        .await;

        club.send(&[request]).await;

        let details: Value = sqlx::query_scalar(
            "SELECT details FROM skali.audit_log
             WHERE action = 'calendar.request.sent_to_coaches'",
        )
        .fetch_one(club.app.db())
        .await
        .unwrap();
        assert_eq!(
            details,
            json!({
                "requests": [request],
                "recipients": 2,
                "users": [COACH_ID, OTHER_ID],
                "without_mail": 0
            })
        );
    });
}
