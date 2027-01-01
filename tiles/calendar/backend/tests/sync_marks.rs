//! What a sync says of the requests whose game it moves or removes, and what
//! the handler then does with them, through the real router.

mod common;

use common::{team, with_teams, Feed, ADMIN, URL};
use skali_module_api::serde_json::Value;
use skali_module_api::sqlx;
use skali_testing::{json, run, Caller, TestApp};
use tile_teams_api::Coach;

const COACH: &str = "coach@club.example";
const HANDLER: &str = "handler@club.example";
/// The id of the first user made after the admin.
const COACH_ID: i64 = 3;

struct Club {
    app: TestApp,
    admin: Caller,
    coach: Caller,
    handler: Caller,
}

/// A game of the feed: its uid and when it starts, as `20980810T100000`.
type Game<'a> = (&'a str, &'a str);

fn feed(hall: &str, games: &[Game]) -> Feed {
    let events: String = games
        .iter()
        .map(|(uid, start)| {
            format!(
                "BEGIN:VEVENT\nUID:{uid}\nSUMMARY:Match: Example Club - {uid} IF // F11 Example Club\n\
                 DTSTART:{start}\nLOCATION:{hall}\nEND:VEVENT\n"
            )
        })
        .collect();
    Feed::of(&events)
}

/// The games North and South on two days of August 2098, synced, with F11
/// and P12 coached by `coach`, and the handler the responsible user.
async fn club() -> Club {
    let mut f11 = team(1, "F11", &[]);
    f11.coaches = vec![Coach {
        name: "Kim Berg".to_string(),
        user: Some(COACH_ID),
    }];
    let mut p12 = team(2, "P12", &[]);
    p12.coaches = f11.coaches.clone();
    let app = with_teams(vec![f11, p12]).await;
    let admin = app.admin().await;
    let coach = app.user(COACH).await;
    let handler = app.user(HANDLER).await;
    for email in [COACH, HANDLER] {
        app.grant_to_user("games", email).await;
    }
    app.grant_to_user("games-handle", HANDLER).await;
    app.grant_to_public("games").await;
    assert_eq!(app.user_id(COACH).await, COACH_ID);
    let club = Club {
        app,
        admin,
        coach,
        handler,
    };
    let add = [
        "source",
        "add",
        "club",
        "--url",
        URL,
        "--team-suffix",
        "Example Club",
    ];
    club.app.command(ADMIN, &add).await.unwrap();
    club.sync(&[NORTH, SOUTH]).await;
    let responsible = json!({ "responsible": club.app.user_id(HANDLER).await, "margin": 30 });
    club.done(&club.admin, "PUT", "/admin/game-changes", responsible)
        .await;
    club
}

const NORTH: Game = ("North", "20980810T100000");
const SOUTH: Game = ("South", "20980817T100000");

impl Club {
    async fn done(&self, caller: &Caller, method: &str, path: &str, body: Value) {
        let answer = self.app.send(caller, method, path, body).await;
        assert!(answer.status < 300, "{}", answer.body);
    }

    /// The source's feed now has these games.
    async fn sync(&self, games: &[Game<'_>]) {
        self.sync_in("North Hall", games).await;
    }

    async fn sync_in(&self, hall: &str, games: &[Game<'_>]) {
        let feed = feed(hall, games);
        let sync = ["sync", "club", "--file", feed.path(), "--confirm"];
        self.app.command(ADMIN, &sync).await.unwrap();
    }

    /// The coach asks for a new time of the game against that opponent. Gives
    /// the id of the request.
    async fn ask(&self, uid: &str) -> i64 {
        let game: i64 = sqlx::query_scalar("SELECT id FROM calendar.event WHERE source_ref = $1")
            .bind(uid)
            .fetch_one(self.app.db())
            .await
            .unwrap();
        let path = format!("/games/requests/drafts/{game}");
        let body = json!({ "suggestions": [{ "date": "2098-09-01" }], "comment": "" });
        self.done(&self.coach, "PUT", &path, body).await;
        self.done(&self.coach, "POST", "/games/requests/send", json!({}))
            .await;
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

    /// The sent requests as the caller sees them, by their id.
    async fn sent(&self, caller: &Caller) -> Vec<Value> {
        let answer = self.app.get(caller, "/games/requests/sent").await;
        let mut requests = answer.body["requests"]
            .as_array()
            .expect("requests")
            .clone();
        requests.sort_by_key(|one| one["id"].as_i64());
        requests
    }
}

/// What a request says of its game after a sync: its review mark, and the
/// start the game now has and the one agreed to.
fn said(request: &Value) -> [Value; 3] {
    [
        request["review"].clone(),
        request["game"]["starts_at"].clone(),
        request["agreed_at"].clone(),
    ]
}

#[test]
fn a_moved_game_is_to_review_with_its_new_time_and_the_agreed_one() {
    run(async {
        let club = club().await;
        let north = club.ask("North").await;
        let south = club.ask("South").await;
        let accept = json!({ "state": "accepted", "starts_at": "2098-08-24T18:00" });
        club.answer(north, accept.clone()).await;
        club.answer(south, accept).await;

        club.sync(&[("North", "20980824T180000"), ("South", "20980825T120000")])
            .await;

        let sent = club.sent(&club.handler).await;
        assert_eq!(
            sent.iter().map(said).collect::<Vec<_>>(),
            [
                [
                    json!("moved"),
                    json!("2098-08-24T18:00:00+02:00"),
                    json!("2098-08-24T18:00:00+02:00")
                ],
                [
                    json!("moved"),
                    json!("2098-08-25T12:00:00+02:00"),
                    json!("2098-08-24T18:00:00+02:00")
                ],
            ]
        );
    });
}

#[test]
fn a_removed_game_is_to_review_and_shown_from_the_copy() {
    run(async {
        let club = club().await;
        let north = club.ask("North").await;
        let accept = json!({ "state": "accepted", "starts_at": "2098-08-24T18:00" });
        club.answer(north, accept).await;
        let visitor = club.app.anonymous();

        club.sync(&[SOUTH]).await;

        let sent = club.sent(&club.handler).await;
        let game = &sent[0]["game"];
        assert_eq!(
            [
                sent[0]["review"].clone(),
                sent[0]["removed"].clone(),
                game["away"].clone(),
                game["starts_at"].clone(),
                json!(club.sent(&visitor).await),
            ],
            [
                json!("gone"),
                json!(true),
                json!("North IF"),
                json!("2098-08-10T10:00:00+02:00"),
                // There is no game to show the agreed time of
                json!([]),
            ]
        );
    });
}

#[test]
fn a_game_that_did_not_change_is_not_marked_and_the_sync_closes_nothing() {
    run(async {
        let club = club().await;
        club.ask("South").await;

        // North, which has no request, is moved, and South only gets another hall
        club.sync_in("South Hall", &[("North", "20980824T180000"), SOUTH])
            .await;

        let sent = club.sent(&club.handler).await;
        let said: Vec<_> = sent
            .iter()
            .map(|one| [one["state"].clone(), one["review"].clone()])
            .collect();
        assert_eq!(said, [[json!("requested"), Value::Null]]);
    });
}

const CLOSE: &str = "/games/requests/close";

/// The id of each sent request and its review mark.
fn marked(sent: &[Value]) -> Vec<(i64, Value)> {
    sent.iter()
        .map(|one| (one["id"].as_i64().unwrap(), one["review"].clone()))
        .collect()
}

#[test]
fn the_handler_closes_the_ticked_requests_which_are_then_gone() {
    run(async {
        let club = club().await;
        let north = club.ask("North").await;
        let south = club.ask("South").await;
        club.sync(&[("North", "20980824T180000"), ("South", "20980825T120000")])
            .await;

        let ticked = json!({ "requests": [north, south] });
        club.done(&club.handler, "POST", CLOSE, ticked).await;

        assert_eq!(
            [club.sent(&club.handler).await, club.sent(&club.coach).await],
            [Vec::<Value>::new(), Vec::new()]
        );
    });
}

#[test]
fn a_request_kept_open_is_no_longer_to_review_until_its_game_moves_again() {
    run(async {
        let club = club().await;
        let north = club.ask("North").await;
        club.sync(&[("North", "20980824T180000"), SOUTH]).await;

        let path = format!("/games/requests/{north}/keep-open");
        club.done(&club.handler, "POST", &path, json!({})).await;
        let kept = marked(&club.sent(&club.handler).await);
        club.sync(&[("North", "20980825T180000"), SOUTH]).await;

        assert_eq!(
            [kept, marked(&club.sent(&club.handler).await)],
            [vec![(north, Value::Null)], vec![(north, json!("moved"))]]
        );
    });
}

#[test]
fn only_the_handler_closes_and_keeps_open() {
    run(async {
        let club = club().await;
        let north = club.ask("North").await;
        club.sync(&[("North", "20980824T180000"), SOUTH]).await;

        let mut refused = Vec::new();
        let keep = format!("/games/requests/{north}/keep-open");
        for (path, body) in [
            (CLOSE, json!({ "requests": [north] })),
            (keep.as_str(), json!({})),
        ] {
            let answer = club.app.send(&club.coach, "POST", path, body).await;
            refused.push(answer.status);
        }

        assert_eq!(refused, [403, 403]);
    });
}

const SEND: &str = "/games/requests/send-to-coaches";

impl Club {
    /// Whether each request is one the handler can tick in Send to coaches.
    async fn to_send(&self) -> Vec<bool> {
        let sent = self.sent(&self.handler).await;
        sent.iter().map(|one| one["to_send"] == true).collect()
    }

    /// The handler ticks the request and sends. Gives the text the coach got.
    async fn send(&self, id: i64) -> String {
        let before = self.app.outbox().len();
        let ticked = json!({ "requests": [id] });
        self.done(&self.handler, "POST", SEND, ticked).await;
        let mails = self.app.outbox().split_off(before);
        let to_coach = mails.into_iter().find(|mail| mail.to == [COACH]);
        to_coach.expect("a mail to the coach").text
    }
}

#[test]
fn a_moved_game_without_an_answer_is_sent_to_the_coaches_once() {
    run(async {
        let club = club().await;
        let north = club.ask("North").await;
        club.sync(&[("North", "20980824T180000"), SOUTH]).await;

        let before = club.to_send().await;
        let text = club.send(north).await;

        assert!(text.contains("The game has moved."), "{text}");
        assert!(text.contains("24 August 2098 18:00"), "{text}");
        assert_eq!((before, club.to_send().await), (vec![true], vec![false]));
    });
}

#[test]
fn a_removed_game_is_sent_again_after_an_answer_that_was_sent() {
    run(async {
        let club = club().await;
        let north = club.ask("North").await;
        club.answer(north, json!({ "state": "declined" })).await;
        club.send(north).await;

        club.sync(&[SOUTH]).await;
        let before = club.to_send().await;
        let text = club.send(north).await;

        assert!(
            text.contains("The game is no longer in the calendar."),
            "{text}"
        );
        assert_eq!(before, [true]);
    });
}

/// The colour of the coach's suggestion of a time for P12's game, which the
/// coach of F11 coaches too.
async fn room(club: &Club, game: i64, date: &str, from: &str) -> Value {
    let check = json!({ "game": game, "suggestions": [{ "date": date, "from": from }] });
    let path = "/games/requests/check";
    let answer = club.app.send(&club.coach, "POST", path, check).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    answer.body["verdicts"][0]["colour"].clone()
}

#[test]
fn a_request_whose_game_is_removed_counts_in_no_check() {
    run(async {
        let club = club().await;
        let north = club.ask("North").await;
        let accept = json!({ "state": "accepted", "starts_at": "2098-08-24T18:00" });
        club.answer(north, accept).await;
        let event = json!({
            "kind": "match", "team": "P12", "title": "A game", "venue": "North Hall",
            "starts_at": "2098-08-30T10:00", "ends_at": "2098-08-30T10:50"
        });
        let added = club.app.send(&club.admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
        let p12 = added.body["id"].as_i64().expect("id");
        let free = room(&club, p12, "2098-08-26", "18:00").await;
        let before = room(&club, p12, "2098-08-24", "18:00").await;

        club.sync(&[SOUTH]).await;

        assert_ne!(before, free, "the agreed time of North is taken");
        assert_eq!(room(&club, p12, "2098-08-24", "18:00").await, free);
    });
}
