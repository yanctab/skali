//! A Clash or Tight mark that a coach sets aside, through the real router.

mod common;

use common::{team, with_teams};
use skali_module_api::serde_json::Value;
use skali_testing::{json, run, Caller, TestApp};

/// P12 against F11, both at 10 on the 10th: F11 is the first game added.
const PAIR: &str = "/games/set-aside/1/2";

struct Club {
    app: TestApp,
    admin: Caller,
    /// Coaches P12 and F11, so the two clash for them.
    kim: Caller,
    /// Coaches F11 alone.
    sam: Caller,
    /// Coaches P9, which clashes with nothing.
    bo: Caller,
}

/// F11 (game 1) and P12 (game 2) play at the same time in two halls.
async fn club() -> Club {
    let mut teams = vec![
        team(1, "P12", &["Kim Berg"]),
        team(2, "F11", &["Kim Berg", "Sam Ek"]),
        team(3, "P9", &["Bo Ask"]),
    ];
    // The users made after the admin
    for coach in teams.iter_mut().flat_map(|team| &mut team.coaches) {
        coach.user = Some(match coach.name.as_str() {
            "Kim Berg" => 3,
            "Sam Ek" => 4,
            _ => 5,
        });
    }
    let app = with_teams(teams).await;
    let admin = app.admin().await;
    let emails = ["kim@club.example", "sam@club.example", "bo@club.example"];
    let mut users = Vec::new();
    // All made first: looking one up again uses up an id
    for email in emails {
        users.push(app.user(email).await);
    }
    for (email, id) in emails.into_iter().zip(3..) {
        assert_eq!(app.user_id(email).await, id);
        app.grant_to_user("games", email).await;
    }
    for (team, hall, day) in [
        ("F11", "North Hall", 10),
        ("P12", "South Hall", 10),
        ("P9", "North Hall", 20),
    ] {
        let event = game(team, hall, &format!("2098-08-{day}T10:00"));
        let added = app.send(&admin, "POST", "/events", event).await;
        assert_eq!(added.status, 201, "{}", added.body);
    }
    app.grant_to_public("games").await;
    let Ok([kim, sam, bo]) = <[Caller; 3]>::try_from(users) else {
        panic!("three users");
    };
    Club {
        app,
        admin,
        kim,
        sam,
        bo,
    }
}

/// A game of an hour.
fn game(team: &str, hall: &str, starts_at: &str) -> Value {
    let ends_at = starts_at.replace("T10:", "T11:");
    json!({
        "kind": "match", "team": team, "title": "A game", "venue": hall,
        "starts_at": starts_at, "ends_at": ends_at
    })
}

impl Club {
    async fn read(&self, caller: &Caller) -> Value {
        let answer = self.app.get(caller, "/games/clashes").await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        answer.body
    }

    /// The status of setting the pair aside.
    async fn set_aside(&self, caller: &Caller) -> u16 {
        self.app.send(caller, "PUT", PAIR, json!({})).await.status
    }
}

/// Whether the caller is offered to set each clash aside, game by game.
fn offered(body: &Value) -> Vec<bool> {
    let games = body["games"].as_array().expect("games");
    games
        .iter()
        .flat_map(|game| game["clashes"].as_array().expect("clashes"))
        .map(|clash| clash["may_set_aside"] == true)
        .collect()
}

#[test]
fn only_a_coach_of_one_of_the_two_teams_is_offered_to_set_a_clash_aside() {
    run(async {
        let club = club().await;
        let mut got = Vec::new();
        for caller in [
            &club.kim,
            &club.sam,
            &club.bo,
            &club.admin,
            &club.app.anonymous(),
        ] {
            got.push(offered(&club.read(caller).await));
        }
        let (yes, no) = (vec![true, true], vec![false, false]);
        assert_eq!(got, [yes.clone(), yes, no.clone(), no.clone(), no]);
    });
}

#[test]
fn a_coach_of_one_of_the_two_teams_sets_a_clash_aside_and_nobody_else_can() {
    run(async {
        let club = club().await;
        let mut got = Vec::new();
        for caller in [&club.app.anonymous(), &club.bo, &club.admin, &club.sam] {
            got.push(club.set_aside(caller).await);
        }
        assert_eq!(got, [403, 403, 403, 204]);
    });
}

#[test]
fn only_a_clash_or_a_tight_is_set_aside() {
    run(async {
        let club = club().await;
        // Games of different days: no clash at all
        let none = club
            .app
            .send(&club.kim, "PUT", "/games/set-aside/1/3", json!({}))
            .await;
        // A match without a venue: Not final
        let event = game("F11", "", "2098-08-10T10:00");
        let path = "/events/1";
        let changed = club.app.send(&club.admin, "PUT", path, event).await;
        assert_eq!(changed.status, 200, "{}", changed.body);
        let not_final = club.app.send(&club.kim, "PUT", PAIR, json!({})).await;
        assert_eq!(
            [none, not_final].map(|answer| (answer.status, answer.body["reason"].clone())),
            [(); 2].map(|()| (409, json!("not_clashing")))
        );
    });
}

/// Each set-aside pair: the two games' ids, its mark and who set it aside.
fn aside(body: &Value) -> Vec<Value> {
    let pairs = body["set_aside"].as_array().expect("set_aside");
    pairs
        .iter()
        .map(|pair| {
            let games = [&pair["games"][0]["id"], &pair["games"][1]["id"]];
            json!([games, pair["mark"], pair["by"]])
        })
        .collect()
}

#[test]
fn a_set_aside_pair_has_no_mark_and_is_not_counted_for_anyone() {
    run(async {
        let club = club().await;
        assert_eq!(club.set_aside(&club.kim).await, 204);
        for caller in [&club.sam, &club.admin, &club.app.anonymous()] {
            let body = club.read(caller).await;
            assert_eq!(
                (&body["games"], &body["count"]["clashing"]),
                (&json!([]), &json!(0))
            );
        }
    });
}

#[test]
fn a_set_aside_pair_is_told_with_its_mark_and_to_a_logged_in_reader_who_set_it_aside() {
    run(async {
        let club = club().await;
        assert_eq!(club.set_aside(&club.kim).await, 204);
        let told = [
            aside(&club.read(&club.sam).await),
            aside(&club.read(&club.app.anonymous()).await),
        ];
        assert_eq!(
            told,
            [json!("kim"), Value::Null].map(|by| vec![json!([[1, 2], "clash", by])])
        );
        let body = club.read(&club.sam).await;
        assert!(body["set_aside"][0]["at"].is_string(), "{body}");
    });
}

#[test]
fn the_clashes_box_does_not_list_a_set_aside_pair() {
    run(async {
        let club = club().await;
        assert_eq!(club.set_aside(&club.kim).await, 204);
        let listed = club.app.get(&club.kim, "/games?clashes=true").await;
        assert_eq!(listed.body["games"], json!([]), "{}", listed.body);
    });
}

#[test]
fn group_mode_does_not_hold_a_coach_by_a_set_aside_pair() {
    run(async {
        let club = club().await;
        let path = "/games/clashes?coach=kim&coach=sam";
        let busy = |body: Value| -> Vec<Value> {
            let games = body["group"]["games"].as_array().expect("group games");
            games.iter().map(|game| game["busy"].clone()).collect()
        };
        let before = busy(club.app.get(&club.kim, path).await.body);
        assert_eq!(before[0][0]["coach"], "kim", "{before:?}");
        assert_eq!(club.set_aside(&club.kim).await, 204);
        let after = busy(club.app.get(&club.kim, path).await.body);
        assert_eq!(after, [json!([])]);
    });
}

impl Club {
    /// The colour that Kim's check of a time for the F11 game comes out as. The
    /// game is from 10:00 to 11:00 on the 10th, as P12's is.
    async fn checked(&self, from: &str, to: &str) -> Value {
        let asked = json!({
            "game": 1,
            "suggestions": [{ "date": "2098-08-10", "from": from, "to": to }]
        });
        let path = "/games/requests/check";
        let answer = self.app.send(&self.kim, "POST", path, asked).await;
        answer.body["verdicts"][0]["colour"].clone()
    }
}

#[test]
fn the_check_of_the_games_own_time_does_not_count_a_set_aside_pair() {
    run(async {
        let club = club().await;
        let before = club.checked("10:00", "11:00").await;
        assert_eq!(club.set_aside(&club.kim).await, 204);
        let after = club.checked("10:00", "11:00").await;
        assert_eq!([before, after], [json!("red"), json!("green")]);
    });
}

#[test]
fn the_check_of_another_time_counts_a_set_aside_pair_as_any_other() {
    run(async {
        let club = club().await;
        assert_eq!(club.set_aside(&club.kim).await, 204);
        assert_eq!(club.checked("10:15", "11:15").await, json!("red"));
    });
}

#[test]
fn a_window_around_the_games_own_time_finds_room_there() {
    run(async {
        let club = club().await;
        assert_eq!(club.set_aside(&club.kim).await, 204);
        assert_eq!(club.checked("09:45", "11:15").await, json!("green"));
    });
}

#[test]
fn the_mail_of_a_request_names_no_set_aside_clash() {
    run(async {
        let club = club().await;
        assert_eq!(club.set_aside(&club.kim).await, 204);
        club.app
            .grant_to_user("games-handle", "handler@club.example")
            .await;
        let handler = club.app.user_id("handler@club.example").await;
        let body = json!({ "responsible": handler, "margin": 30 });
        let app = &club.app;
        let saved = app
            .send(&club.admin, "PUT", "/admin/game-changes", body)
            .await;
        assert_eq!(saved.status, 204, "{}", saved.body);
        let draft = json!({ "suggestions": [{ "date": "2098-09-08" }], "comment": "" });
        let path = "/games/requests/drafts/1";
        let kept = app.send(&club.kim, "PUT", path, draft).await;
        assert_eq!(kept.status, 204, "{}", kept.body);
        let sent = app
            .send(&club.kim, "POST", "/games/requests/send", json!({}))
            .await;
        assert_eq!(sent.status, 200, "{}", sent.body);
        let mail = app.outbox().pop().expect("a mail");
        assert!(!mail.text.contains("Clash"), "{}", mail.text);
    });
}

/// The marks of the games, and how many pairs are set aside, after the F11 game
/// is written anew.
async fn after_writing(club: &Club, event: Value) -> (usize, usize) {
    assert_eq!(club.set_aside(&club.kim).await, 204);
    let changed = club.app.send(&club.admin, "PUT", "/events/1", event).await;
    assert_eq!(changed.status, 200, "{}", changed.body);
    let body = club.read(&club.kim).await;
    let games = body["games"].as_array().expect("games");
    (games.len(), aside(&body).len())
}

#[test]
fn a_set_aside_lapses_when_a_game_gets_a_new_time() {
    run(async {
        let club = club().await;
        let moved = game("F11", "North Hall", "2098-08-10T10:15");
        assert_eq!(after_writing(&club, moved).await, (2, 0));
    });
}

#[test]
fn a_set_aside_lapses_when_a_game_gets_a_new_venue() {
    run(async {
        let club = club().await;
        let moved = game("F11", "West Hall", "2098-08-10T10:00");
        assert_eq!(after_writing(&club, moved).await, (2, 0));
    });
}

#[test]
fn a_set_aside_stays_when_a_game_is_changed_in_another_way() {
    run(async {
        let club = club().await;
        let mut renamed = game("F11", "North Hall", "2098-08-10T10:00");
        renamed["title"] = json!("The derby");
        assert_eq!(after_writing(&club, renamed).await, (0, 1));
    });
}

impl Club {
    /// The status of undoing the set-aside of the pair.
    async fn undo(&self, caller: &Caller) -> u16 {
        self.app
            .send(caller, "DELETE", PAIR, json!({}))
            .await
            .status
    }
}

#[test]
fn who_set_a_pair_aside_and_an_admin_are_offered_to_undo_it() {
    run(async {
        let club = club().await;
        assert_eq!(club.set_aside(&club.kim).await, 204);
        let mut got = Vec::new();
        for caller in [&club.kim, &club.admin, &club.sam, &club.app.anonymous()] {
            got.push(club.read(caller).await["set_aside"][0]["may_undo"] == true);
        }
        assert_eq!(got, [true, true, false, false]);
    });
}

#[test]
fn nobody_else_undoes_a_set_aside() {
    run(async {
        let club = club().await;
        assert_eq!(club.set_aside(&club.kim).await, 204);
        let mut got = Vec::new();
        for caller in [&club.app.anonymous(), &club.sam, &club.bo] {
            got.push(club.undo(caller).await);
        }
        let left = aside(&club.read(&club.kim).await).len();
        assert_eq!((got, left), (vec![403, 403, 403], 1));
    });
}

#[test]
fn who_set_a_pair_aside_undoes_it_and_so_does_an_admin() {
    run(async {
        let club = club().await;
        for caller in [&club.kim, &club.admin] {
            assert_eq!(club.set_aside(&club.kim).await, 204);
            assert_eq!(club.undo(caller).await, 204);
            let body = club.read(&club.kim).await;
            let games = body["games"].as_array().expect("games");
            assert_eq!((games.len(), aside(&body).len()), (2, 0));
        }
        let none = club.app.send(&club.admin, "DELETE", PAIR, json!({})).await;
        assert_eq!(
            (none.status, &none.body["reason"]),
            (409, &json!("not_set_aside"))
        );
    });
}
