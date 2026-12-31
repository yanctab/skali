//! Send request, through the real router.

mod common;

use common::{team, with_teams};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_module_api::MailError;
use skali_testing::{json, run, Caller, TestApp};

const COACH: &str = "coach@club.example";
const HANDLER: &str = "handler@club.example";
/// The id of the user made after the admin.
const COACH_ID: i64 = 3;
const SEND: &str = "/games/requests/send";
const SETTINGS: &str = "/admin/game-changes";

struct Club {
    app: TestApp,
    admin: Caller,
    coach: Caller,
    handler: i64,
}

/// F11 and P12 share their coach, `coach`, and each has a game on 10 August
/// 2098: F11 at 10 in the North Hall (game 1) and P12 at 15 (game 2). Bo, no
/// user, coaches P9, with a game of 1 September at 12 (game 3). The handler is
/// the responsible user.
async fn club() -> Club {
    let coached = |id, name| {
        let mut team = team(id, name, &["Kim Berg"]);
        team.coaches[0].user = Some(COACH_ID);
        team
    };
    let teams = vec![
        coached(1, "F11"),
        coached(2, "P12"),
        team(3, "P9", &["Bo Berg"]),
    ];
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    let coach = app.user(COACH).await;
    app.grant_to_user("games", COACH).await;
    assert_eq!(app.user_id(COACH).await, COACH_ID);
    for (team, day, hour, venue) in [
        ("F11", "08-10", "10", "North Hall"),
        ("P12", "08-10", "15", "North Hall"),
        ("P9", "09-01", "12", "North Hall"),
    ] {
        let event = json!({
            "kind": "match", "team": team, "title": "A game", "venue": venue,
            "starts_at": format!("2098-{day}T{hour}:00"),
            "ends_at": format!("2098-{day}T{hour}:50")
        });
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
    app.grant_to_user("games-handle", HANDLER).await;
    let handler = app.user_id(HANDLER).await;
    let club = Club {
        app,
        admin,
        coach,
        handler,
    };
    club.responsible(Some(handler)).await;
    club
}

impl Club {
    async fn responsible(&self, user: Option<i64>) {
        let body = json!({ "responsible": user, "margin": 30 });
        let saved = self.app.send(&self.admin, "PUT", SETTINGS, body).await;
        assert_eq!(saved.status, 204, "{}", saved.body);
    }

    async fn draft(&self, game: i64, suggestions: Value) {
        let path = format!("/games/requests/drafts/{game}");
        let body = json!({ "suggestions": suggestions, "comment": "The hall is taken" });
        let saved = self.app.send(&self.coach, "PUT", &path, body).await;
        assert_eq!(saved.status, 204, "{}", saved.body);
    }

    /// A draft of game 1 with a day that is free.
    async fn free_draft(&self) {
        self.draft(1, json!([{ "date": "2098-09-08" }])).await;
    }

    /// The status and reason of sending.
    async fn send(&self) -> (u16, Value) {
        let answer = self.app.send(&self.coach, "POST", SEND, json!({})).await;
        (answer.status, answer.body["reason"].clone())
    }

    /// How many drafts the coach has.
    async fn drafts(&self) -> usize {
        let mine = self.app.get(&self.coach, "/games/requests").await;
        mine.body["drafts"].as_array().expect("drafts").len()
    }

    /// What sending came to, how many mails went and how many drafts are left.
    async fn refused(&self) -> ((u16, Value), usize, usize) {
        (
            self.send().await,
            self.app.outbox().len(),
            self.drafts().await,
        )
    }

    async fn sql(&self, statement: &str) {
        sqlx::query(statement).execute(self.app.db()).await.unwrap();
    }
}

#[test]
fn with_no_responsible_user_nothing_is_sent() {
    run(async {
        let club = club().await;
        club.responsible(None).await;
        club.free_draft().await;
        assert_eq!(club.refused().await, ((409, json!("no_responsible")), 0, 1));
    });
}

#[test]
fn a_responsible_user_without_an_address_or_disabled_gets_nothing() {
    run(async {
        let mut answers = Vec::new();
        for change in [
            "SET status = 'registered', email = NULL",
            "SET status = 'disabled'",
        ] {
            let club = club().await;
            club.free_draft().await;
            let update = format!("UPDATE skali.users {change} WHERE id = {}", club.handler);
            club.sql(&update).await;
            answers.push(club.refused().await);
        }
        assert_eq!(
            answers,
            vec![((409, json!("responsible_unavailable")), 0, 1); 2]
        );
    });
}

#[test]
fn a_responsible_user_who_no_longer_holds_the_handlers_tile_gets_nothing() {
    run(async {
        let club = club().await;
        club.free_draft().await;
        club.sql("DELETE FROM skali.tile_grants WHERE tile_id = 'games-handle'")
            .await;
        assert_eq!(
            club.refused().await,
            ((409, json!("responsible_unavailable")), 0, 1)
        );
    });
}

#[test]
fn a_mail_that_fails_leaves_the_drafts_as_they_were() {
    run(async {
        let club = club().await;
        club.free_draft().await;
        club.app
            .fail_mail(MailError::Failed("the server is away".to_string()));
        let failed = club.refused().await;
        let logged: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM skali.audit_log WHERE action = 'calendar.request.sent'",
        )
        .fetch_one(club.app.db())
        .await
        .unwrap();
        assert_eq!((failed, logged), (((502, json!("mail_failed")), 0, 1), 0));
    });
}

#[test]
fn with_no_drafts_there_is_nothing_to_send() {
    run(async {
        let club = club().await;
        assert_eq!(
            club.refused().await,
            ((400, json!("nothing_to_send")), 0, 0)
        );
    });
}

#[test]
fn a_visitor_sends_nothing() {
    run(async {
        let club = club().await;
        club.app.grant_to_public("games").await;
        let anonymous = club.app.anonymous();
        let answer = club.app.send(&anonymous, "POST", SEND, json!({})).await;
        assert_eq!((answer.status, club.app.outbox().len()), (401, 0));
    });
}

/// Each draft that stops the sending: its game, why, and the colour of each
/// suggestion.
async fn blocked(club: &Club) -> Vec<Value> {
    let answer = club.app.send(&club.coach, "POST", SEND, json!({})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let drafts = answer.body["blocked"].as_array().expect("blocked drafts");
    drafts
        .iter()
        .map(|draft| {
            let colours: Vec<Value> = draft["verdicts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|verdict| verdict["colour"].clone())
                .collect();
            json!([draft["game"]["id"], draft["why"], colours])
        })
        .collect()
}

#[test]
fn drafts_that_clash_with_each_other_are_listed_and_nothing_is_sent() {
    run(async {
        let club = club().await;
        let same = json!([{ "date": "2098-09-08", "from": "10:00", "to": "14:00" }]);
        club.draft(1, same.clone()).await;
        club.draft(2, same).await;
        assert_eq!(
            (
                blocked(&club).await,
                club.app.outbox().len(),
                club.drafts().await
            ),
            (
                vec![json!([1, "clash", ["red"]]), json!([2, "clash", ["red"]])],
                0,
                2
            )
        );
    });
}

#[test]
fn a_draft_with_one_red_suggestion_stops_the_sending() {
    run(async {
        let club = club().await;
        // P12 moved onto F11's game, after a free day
        club.draft(
            2,
            json!([{ "date": "2098-09-08" }, { "date": "2098-08-10", "from": "10:00" }]),
        )
        .await;
        assert_eq!(
            (blocked(&club).await, club.app.outbox().len()),
            (vec![json!([2, "clash", ["green", "red"]])], 0)
        );
    });
}

#[test]
fn a_draft_whose_game_is_gone_or_day_has_passed_stops_the_sending() {
    run(async {
        let club = club().await;
        club.draft(1, json!([{ "date": "2098-09-08" }])).await;
        club.draft(2, json!([{ "date": "2098-09-09" }])).await;
        club.sql("DELETE FROM calendar.event WHERE id = 1").await;
        club.sql(
            "UPDATE calendar.request_suggestion SET day = '2001-01-01' WHERE day = '2098-09-09'",
        )
        .await;
        assert_eq!(
            (blocked(&club).await, club.app.outbox().len()),
            (
                vec![json!([1, "game_gone", []]), json!([2, "date_past", []])],
                0
            )
        );
    });
}

#[test]
fn one_mail_goes_to_the_responsible_user_with_each_game_and_the_requester_answered() {
    run(async {
        let club = club().await;
        // F11 has a second game that day, in another hall
        let event = json!({
            "kind": "match", "team": "F11", "title": "Cup final", "venue": "South Hall",
            "starts_at": "2098-08-10T18:00", "ends_at": "2098-08-10T18:50"
        });
        club.app.send(&club.admin, "POST", "/events", event).await;
        // Tight against P9's match, which shares no coach: the second is free
        club.draft(
            1,
            json!([
                { "date": "2098-09-08", "from": "10:00", "to": "14:00" },
                { "date": "2098-09-09" }
            ]),
        )
        .await;
        club.draft(2, json!([{ "date": "2098-09-15", "from": "09:30" }]))
            .await;
        let answer = club.app.send(&club.coach, "POST", SEND, json!({})).await;
        assert_eq!((answer.status, &answer.body["requests"]), (200, &json!(2)));
        let mails = club.app.outbox();
        let mail = &mails[0];
        assert_eq!(
            (
                mails.len(),
                &mail.to,
                club.app.reply_tos(),
                mail.subject.as_str(),
                mail.text.as_str()
            ),
            (
                1,
                &vec![HANDLER.to_string()],
                vec![Some(COACH.to_string())],
                "Request for new game times (2 games)",
                "coach asks for new game times.\n\
                 \n\
                 F11: A game\n\
                 Now: Sunday 10 August 2098 10:00, North Hall\n\
                 Clashes today:\n\
                 - Clash: F11, Cup final, Sunday 10 August 2098 18:00\n\
                 Suggested times, the best first:\n\
                 1. Monday 8 September 2098, between 10:00 and 14:00\n\
                 2. Tuesday 9 September 2098, any time\n\
                 Comment: The hall is taken\n\
                 \n\
                 P12: A game\n\
                 Now: Sunday 10 August 2098 15:00, North Hall\n\
                 Suggested times, the best first:\n\
                 1. Monday 15 September 2098, gathering 09:30\n\
                 Comment: The hall is taken\n\
                 \n\
                 The request is in the Game schedule:\n\
                 https://skali.example.org/calendar/games?requests=true"
            )
        );
    });
}

#[test]
fn a_suggestion_with_little_room_is_sent_with_its_warning() {
    run(async {
        let club = club().await;
        // In another hall than F11's, 20 minutes after it ends
        let event = json!({
            "kind": "match", "team": "F11", "title": "Cup final", "venue": "South Hall",
            "starts_at": "2098-09-08T10:00", "ends_at": "2098-09-08T10:50"
        });
        club.app.send(&club.admin, "POST", "/events", event).await;
        club.draft(2, json!([{ "date": "2098-09-08", "from": "11:10" }]))
            .await;
        club.send().await;
        let text = club.app.outbox()[0].text.clone();
        assert!(
            text.contains(
                "1. Monday 8 September 2098, gathering 11:10\n   \
                 Warning, little room:\n   \
                 - Tight: F11, Cup final, Monday 8 September 2098 10:00\n"
            ),
            "{text}"
        );
    });
}

#[test]
fn the_sent_games_are_requested_and_count_in_the_checks_of_others() {
    run(async {
        let club = club().await;
        let window = json!([{ "date": "2098-09-08", "from": "10:00", "to": "14:00" }]);
        club.draft(1, window.clone()).await;
        club.send().await;
        let states: Vec<String> = sqlx::query_scalar("SELECT state FROM calendar.request")
            .fetch_all(club.app.db())
            .await
            .unwrap();
        // The admin asks for a time of P12's game, whose coach F11's also is
        let body = json!({ "game": 2, "suggestions": window });
        let checked = club
            .app
            .send(&club.admin, "POST", "/games/requests/check", body)
            .await;
        let verdict = &checked.body["verdicts"][0];
        assert_eq!(
            (
                states,
                club.drafts().await,
                &verdict["colour"],
                &verdict["games"][0]["asked"]
            ),
            (
                vec!["requested".to_string()],
                0,
                &json!("red"),
                &json!(true)
            )
        );
    });
}

#[test]
fn the_mail_is_in_the_interface_language() {
    run(async {
        let club = club().await;
        club.app.set_language("sv").await;
        club.free_draft().await;
        club.send().await;
        let mail = club.app.outbox().remove(0);
        assert_eq!(
            (mail.subject.as_str(), mail.text.as_str()),
            (
                "Begäran om nya matchtider (1 match)",
                "coach ber om nya matchtider.\n\
                 \n\
                 F11: A game\n\
                 Nu: söndag 10 augusti 2098 10:00, North Hall\n\
                 Föreslagna tider, den bästa först:\n\
                 1. måndag 8 september 2098, valfri tid\n\
                 Kommentar: The hall is taken\n\
                 \n\
                 Begäran finns i matchschemat:\n\
                 https://skali.example.org/calendar/games?requests=true"
            )
        );
    });
}

#[test]
fn the_audit_log_has_the_request_ids_and_their_number_only() {
    run(async {
        let club = club().await;
        club.free_draft().await;
        club.send().await;
        let (request,): (i64,) = sqlx::query_as("SELECT id FROM calendar.request")
            .fetch_one(club.app.db())
            .await
            .unwrap();
        let details: Value = sqlx::query_scalar(
            "SELECT details FROM skali.audit_log WHERE action = 'calendar.request.sent'",
        )
        .fetch_one(club.app.db())
        .await
        .unwrap();
        assert_eq!(details, json!({ "requests": [request], "count": 1 }));
    });
}
