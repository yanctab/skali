//! The tick on a test database, fed with made-up text, with "now" given.

use chrono::{DateTime, Utc};
use skali_module_api::serde_json::{json, Value};
use skali_module_api::{sqlx, Mail, MailError, Sent};
use skali_testing::{record_logs, run, TestApp};

use super::*;
use crate::repo;

const ADMIN: &str = "admin@club.example";
const URL: &str = "https://calendar.example/feed.ics";

#[test]
fn every_source_that_syncs_daily_is_synced_once_by_the_schedule() {
    run(async {
        let app = crate::test_support::app().await;
        app.admin().await;
        for (name, daily) in [("a", "true"), ("b", "false"), ("c", "true")] {
            let add = ["source", "add", name, "--url", URL, "--sync-daily", daily];
            app.command(ADMIN, &add).await.unwrap();
        }
        let ctx = app.system_context().await;
        let now = "2098-08-01T03:00:00Z".parse().unwrap();
        run_due(&ctx, now, |_| async {
            Ok(b"BEGIN:VCALENDAR\nEND:VCALENDAR\n".to_vec())
        })
        .await
        .unwrap();
        let mut runs = Vec::new();
        for source in api::sources(&ctx).await.unwrap() {
            let of_source = repo::runs(ctx.db(), source.id, None).await.unwrap();
            let said = of_source.iter().map(|run| {
                let user = run.actor_user_id.map_or("no user", |_| "a user");
                format!("{} {user} {}", run.trigger, run.result.as_str())
            });
            runs.push((source.name, said.collect::<Vec<_>>()));
        }
        let synced = vec!["schedule no user ok".to_string()];
        assert_eq!(
            runs,
            [
                ("a".to_string(), synced.clone()),
                ("b".to_string(), vec![]),
                ("c".to_string(), synced)
            ]
        );
    });
}

#[test]
fn the_tick_logs_how_many_events_were_skipped_and_no_title() {
    let logs = record_logs();
    run(async {
        let app = crate::test_support::app().await;
        app.admin().await;
        app.command(ADMIN, &["source", "add", "a", "--url", URL])
            .await
            .unwrap();
        let ctx = app.system_context().await;
        let now = "2098-08-01T03:00:00Z".parse().unwrap();
        run_due(&ctx, now, |_| async {
            Ok(
                b"BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:x\nSUMMARY:Utan tid\nEND:VEVENT\nEND:VCALENDAR\n"
                    .to_vec(),
            )
        })
        .await
        .unwrap();
        let logged = logs.text();
        assert_eq!(
            (
                logged.contains("\"skipped\":1"),
                logged.contains("Utan tid")
            ),
            (true, false),
            "{}",
            logged
                .lines()
                .filter(|line| line.contains("scheduled sync"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    });
}

/// The calendar with all that the weekly mail needs, and the mail on: a
/// source, a home venue, a background and one address on the mail's list. The
/// mail's weekday is Sunday.
async fn mailing() -> TestApp {
    let app = mailing_without_background().await;
    add_background(&app).await;
    app
}

async fn add_background(app: &TestApp) {
    let admin = app.admin().await;
    app.post_file(&admin, "/admin/weekend-post/background", PNG.to_vec())
        .await;
}

/// As [`mailing`], but the picture cannot be made: there is no background.
async fn mailing_without_background() -> TestApp {
    let app = crate::test_support::app().await;
    let admin = app.admin().await;
    app.set_language("sv").await;
    let add = [
        "source",
        "add",
        "club",
        "--url",
        URL,
        "--team-suffix",
        "Example Club",
    ];
    app.command(ADMIN, &add).await.unwrap();
    let venues = json!({ "home_venues": ["sport hall"] });
    app.send(&admin, "PUT", "/admin/weekend-post/settings", venues)
        .await;
    let address = json!({ "address": "ann@club.example" });
    app.send(
        &admin,
        "POST",
        "/admin/weekend-post/mail/recipients",
        address,
    )
    .await;
    let on = json!({ "enabled": true });
    app.send(&admin, "PUT", "/admin/weekend-post/mail", on)
        .await;
    app
}

async fn add_recipient(app: &TestApp, address: &str) {
    let admin = app.admin().await;
    let recipient = json!({ "address": address });
    let path = "/admin/weekend-post/mail/recipients";
    app.send(&admin, "POST", path, recipient).await;
}

/// Home games on the weekends of 16–17 and 23–24 August 2098, each against a
/// team of its own.
fn home_games() -> Vec<u8> {
    let events: String = [
        ("20980816T100000", "North IF", "P12"),
        ("20980817T130000", "South BK", "F11"),
        ("20980823T100000", "East SK", "P12"),
    ]
    .iter()
    .map(|(starts, opponent, team)| {
        format!(
            "BEGIN:VEVENT\nUID:{opponent}\n\
             SUMMARY:Match: Example Club - {opponent} // {team} Example Club\n\
             DTSTART;TZID=Europe/Stockholm:{starts}\nLOCATION:Sport Hall\nEND:VEVENT\n"
        )
    })
    .collect();
    format!("BEGIN:VCALENDAR\n{events}END:VCALENDAR\n").into_bytes()
}

/// The daily sync, without the mail.
async fn sync_games(app: &TestApp) {
    // A Saturday, on which no weekend post is mailed
    tick_at(app, "2098-08-02T03:00:00Z").await;
}

/// A tick at `now`, after which the mails sent so far are answered.
async fn tick_at(app: &TestApp, now: &str) -> Vec<Mail> {
    let ctx = app.system_context().await;
    run_due(&ctx, now.parse().unwrap(), |_| async { Ok(home_games()) })
        .await
        .unwrap();
    app.outbox()
}

/// 10 August 2098 is a Sunday.
#[test]
fn the_post_is_mailed_from_the_weekday_until_the_weekend_starts() {
    run(async {
        let on_time = mailing().await;
        let before = tick_at(&on_time, "2098-08-09T12:00:00Z").await.len();
        // Sunday in Stockholm, still Saturday in UTC
        let on_the_day = tick_at(&on_time, "2098-08-09T22:30:00Z").await.len();
        let late = mailing().await;
        let missed = tick_at(&late, "2098-08-12T03:00:00Z").await.len();
        let too_late = mailing().await;
        let started = tick_at(&too_late, "2098-08-16T03:00:00Z").await.len();
        assert_eq!((before, on_the_day, missed, started), (0, 1, 1, 0));
    });
}

/// The mail step of two ticks at once, on games already synced: what two
/// whole ticks do when neither finds the other's sync running.
#[test]
fn the_same_weekend_is_mailed_once_also_by_two_ticks_at_the_same_time() {
    run(async {
        let app = mailing().await;
        sync_games(&app).await;
        let ctx = app.system_context().await;
        let now = "2098-08-10T03:00:00Z".parse().unwrap();
        let mail_it = || mail::scheduled(&ctx, now, |mail| async { ctx.mail().send(mail).await });
        let (one, other) = tokio::join!(mail_it(), mail_it());
        one.and(other).unwrap();
        let sent = tick_at(&app, "2098-08-11T03:00:00Z").await.len();
        assert_eq!(sent, 1);
    });
}

#[test]
fn nothing_is_mailed_while_the_mail_is_off() {
    run(async {
        let app = mailing().await;
        let admin = app.admin().await;
        let off = json!({ "enabled": false });
        app.send(&admin, "PUT", "/admin/weekend-post/mail", off)
            .await;
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        assert_eq!(sent, []);
    });
}

/// A background of 320 by 240.
const PNG: &[u8] = include_bytes!("../../tests/fixtures/background.png");

#[test]
fn the_mail_has_the_subject_the_post_text_and_the_picture() {
    run(async {
        let app = mailing().await;
        let admin = app.admin().await;
        app.post_file(&admin, "/admin/weekend-post/background", PNG.to_vec())
            .await;
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let [mail] = sent.as_slice() else {
            panic!("not one mail: {}", sent.len());
        };
        let attached: Vec<_> = mail
            .attachments
            .iter()
            .map(|file| {
                (
                    file.name.as_str(),
                    file.content_type.as_str(),
                    file.bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                )
            })
            .collect();
        assert_eq!(
            (mail.subject.as_str(), mail.text.as_str(), attached),
            (
                "Hemmamatcher helgen 16–17 augusti",
                "Här är veckans inlägg om hemmamatcherna.\n\n\
                 🏀 Helgens hemmamatcher! 🏀\n\n\
                 Lördag 16 aug\n10:00 P12 – North IF\n\n\
                 Söndag 17 aug\n13:00 F11 – South BK\n\n\
                 Kom och heja! 📣",
                vec![("hemmamatcher-2098-08-16.png", "image/png", true)]
            )
        );
    });
}

#[test]
fn the_weekly_mail_names_both_clubs_of_a_game_without_one_of_our_teams() {
    run(async {
        let app = mailing().await;
        let admin = app.admin().await;
        app.post_file(&admin, "/admin/weekend-post/background", PNG.to_vec())
            .await;
        let theirs = json!({
            "kind": "match", "home": "South BK", "away": "West IBK", "venue": "Sport Hall",
            "starts_at": "2098-08-16T18:00", "ends_at": "2098-08-16T19:00",
        });
        let added = app.send(&admin, "POST", "/events", theirs).await;
        assert_eq!(added.status, 201);
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let [mail] = sent.as_slice() else {
            panic!("not one mail: {}", sent.len());
        };
        assert!(
            mail.text.contains("\n18:00 South BK – West IBK\n"),
            "{}",
            mail.text
        );
    });
}

#[test]
fn with_english_the_mail_the_post_and_the_picture_are_english() {
    run(async {
        let app = mailing().await;
        app.set_language("en").await;
        let admin = app.admin().await;
        app.post_file(&admin, "/admin/weekend-post/background", PNG.to_vec())
            .await;
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let [mail] = sent.as_slice() else {
            panic!("not one mail: {}", sent.len());
        };
        let out = std::env::temp_dir().join(format!("post-english-{}.png", std::process::id()));
        let out_text = out.to_str().unwrap();
        let render = [
            "post",
            "render",
            "--weekend",
            "2098-08-16",
            "--language",
            "en",
        ];
        let render = [&render[..], &["--out", out_text]].concat();
        app.command(ADMIN, &render).await.unwrap();
        let english_picture = std::fs::read(&out).unwrap();
        std::fs::remove_file(&out).unwrap();
        let [picture] = mail.attachments.as_slice() else {
            panic!("not one attachment: {}", mail.attachments.len());
        };
        assert_eq!(
            (
                mail.subject.as_str(),
                mail.text.as_str(),
                picture.name.as_str(),
                picture.bytes == english_picture
            ),
            (
                "Home games, 16–17 August",
                "Here is this week's post about the home games.\n\n\
                 🏀 This weekend's home games! 🏀\n\n\
                 Saturday 16 Aug\n10:00 P12 – North IF\n\n\
                 Sunday 17 Aug\n13:00 F11 – South BK\n\n\
                 Come and cheer! 📣",
                "home-games-2098-08-16.png",
                true
            )
        );
    });
}

/// The templates and the subject are Swedish, the language English.
#[test]
fn a_saved_subject_and_saved_templates_are_used_as_written() {
    run(async {
        let app = mailing().await;
        app.set_language("en").await;
        let admin = app.admin().await;
        let subject = json!({ "subject_template": "Matcher {datum}" });
        app.send(&admin, "PUT", "/admin/weekend-post/mail", subject)
            .await;
        let templates = json!({
            "post_template": "Matcher:\n{days}",
            "line_template": "{team} mot {opponent}",
            "day_template": "Dag {day}",
        });
        app.send(&admin, "PUT", "/admin/weekend-post/settings", templates)
            .await;
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let [mail] = sent.as_slice() else {
            panic!("not one mail: {}", sent.len());
        };
        let post = "Matcher:\nDag 16\nP12 mot North IF\n\nDag 17\nF11 mot South BK";
        assert_eq!(
            (mail.subject.as_str(), mail.text.ends_with(post)),
            ("Matcher 16–17 August", true),
            "{}",
            mail.text
        );
    });
}

#[test]
fn on_a_sunday_the_post_is_that_of_six_and_seven_days_later() {
    run(async {
        let app = mailing().await;
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let games = ["North IF", "South BK", "East SK"].map(|game| sent[0].text.contains(game));
        assert_eq!(games, [true, true, false]);
    });
}

/// The last sendings, as an admin reads them.
async fn sendings(app: &TestApp) -> Value {
    let admin = app.admin().await;
    let answer = app.get(&admin, "/weekend-post/mail/sendings").await;
    answer.body["sendings"].clone()
}

#[test]
fn only_one_who_may_send_reads_the_last_five_sendings() {
    run(async {
        let app = mailing().await;
        // Six Sundays in a row
        for day in ["07-06", "07-13", "07-20", "07-27", "08-03", "08-10"] {
            tick_at(&app, &format!("2098-{day}T03:00:00Z")).await;
        }
        let bob = app.user("bob@club.example").await;
        let refused = app.get(&bob, "/weekend-post/mail/sendings").await.status;
        let listed = sendings(&app).await;
        let weekends: Vec<_> = listed
            .as_array()
            .into_iter()
            .flatten()
            .map(|sending| sending["saturday"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(
            (refused, weekends),
            (
                403,
                vec![
                    "2098-08-16",
                    "2098-08-09",
                    "2098-08-02",
                    "2098-07-26",
                    "2098-07-19"
                ]
            )
        );
    });
}

/// 3 August 2098 is a Sunday, and the weekend after it has no games.
#[test]
fn a_weekend_with_no_home_games_is_recorded_and_not_mailed() {
    run(async {
        let app = mailing().await;
        tick_at(&app, "2098-08-03T03:00:00Z").await;
        let sent = tick_at(&app, "2098-08-04T03:00:00Z").await;
        assert_eq!(
            (sent, sendings(&app).await),
            (
                vec![],
                json!([{ "saturday": "2098-08-09", "result": "no_games", "reason": null, "by": null }])
            )
        );
    });
}

/// Removes the one address on the mail's list.
async fn remove_recipient(app: &TestApp) {
    let admin = app.admin().await;
    let mail = app.get(&admin, "/admin/weekend-post/mail").await.body;
    let id = &mail["recipients"][0]["id"];
    let path = format!("/admin/weekend-post/mail/recipients/{id}");
    app.send(&admin, "DELETE", &path, json!({})).await;
}

#[test]
fn with_no_recipients_nothing_is_sent_and_that_is_recorded() {
    run(async {
        let app = mailing().await;
        remove_recipient(&app).await;
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        assert_eq!(
            (sent, sendings(&app).await),
            (
                vec![],
                json!([{ "saturday": "2098-08-16", "result": "no_recipients", "reason": null, "by": null }])
            )
        );
    });
}

#[test]
fn a_picture_that_cannot_be_made_holds_the_mail_and_says_why() {
    run(async {
        let app = mailing_without_background().await;
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let to_recipients = sent.iter().filter(|mail| mail.to == ["ann@club.example"]);
        assert_eq!(
            (to_recipients.count(), sendings(&app).await),
            (
                0,
                json!([{ "saturday": "2098-08-16", "result": "held", "reason": "no_background", "by": null }])
            )
        );
    });
}

/// Puts an address on the list of those told when the weekly mail is held.
async fn add_to_tell(app: &TestApp, address: &str) {
    let admin = app.admin().await;
    let body = json!({ "address": address });
    let path = "/admin/weekend-post/mail/held-recipients";
    app.send(&admin, "POST", path, body).await;
}

/// The mail that tells that the weekend of 16–17 August is held, with why.
fn told(why: &str) -> (String, String) {
    told_with(why, BY_HAND)
}

/// What to do about a missing background, and about a picture that the games
/// do not fit.
const UPLOAD: &str = "Ladda upp en bakgrund på fliken Bild i Inställningar för helginlägget. \
     Mejlet skickas sedan, fram till att helgen börjar.";
const BY_HAND: &str = "Skicka det nu genom att mejla inlägget för hand från sidan Helginlägg, \
     där du kan korta ett namn och avmarkera matcher för det utskicket. Veckoutskicket går iväg av \
     sig självt bara om kalendern eller bildinställningarna ändras så att bilden kan göras, innan \
     helgen börjar.";

fn told_with(why: &str, todo: &str) -> (String, String) {
    (
        "Veckoutskicket hålls: 16–17 augusti".to_string(),
        format!(
            "Veckoutskicket med inlägget om hemmamatcherna 16–17 augusti har inte skickats: \
             bilden kunde inte göras.\n\n{why}\n\n\
             {todo}\n\n\
             https://skali.example.org/calendar/weekend-post"
        ),
    )
}

/// Who each mail went to, its subject and its text.
fn said(mails: &[Mail]) -> Vec<(Vec<String>, String, String)> {
    mails
        .iter()
        .map(|mail| (mail.to.clone(), mail.subject.clone(), mail.text.clone()))
        .collect()
}

#[test]
fn those_on_the_held_list_are_told_once_a_weekend() {
    run(async {
        let app = mailing_without_background().await;
        add_to_tell(&app, "eve@club.example").await;
        tick_at(&app, "2098-08-10T03:00:00Z").await;
        let mails = tick_at(&app, "2098-08-11T03:00:00Z").await;
        let (subject, text) = told_with("Det finns ingen bakgrundsbild.", UPLOAD);
        assert_eq!(
            said(&mails),
            [(vec!["eve@club.example".to_string()], subject, text)]
        );
    });
}

#[test]
fn with_nobody_on_the_held_list_every_admin_is_told() {
    run(async {
        let app = mailing_without_background().await;
        let mails = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let to: Vec<_> = mails.iter().map(|mail| mail.to.clone()).collect();
        assert_eq!(to, [vec![ADMIN.to_string()]]);
    });
}

#[test]
fn a_telling_mail_that_fails_is_sent_by_a_later_tick() {
    run(async {
        let app = mailing_without_background().await;
        add_to_tell(&app, "eve@club.example").await;
        let address = "UPDATE calendar.post_mail_held SET address = $1";
        // Behind the routes, which refuse a malformed one
        let set = |to: &'static str| sqlx::query(address).bind(to).execute(app.db());
        set("not an address").await.unwrap();
        let failed = tick_at(&app, "2098-08-10T03:00:00Z").await.len();
        set("eve@club.example").await.unwrap();
        let later = tick_at(&app, "2098-08-11T03:00:00Z").await.len();
        assert_eq!((failed, later), (0, 1));
    });
}

#[test]
fn the_telling_mail_says_whose_name_is_too_wide_and_in_which_game() {
    run(async {
        let app = mailing().await;
        let ctx = app.system_context().await;
        let feed = format!(
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:far\n\
             SUMMARY:Match: Example Club - {} // P12 Example Club\n\
             DTSTART;TZID=Europe/Stockholm:20980816T100000\nLOCATION:Sport Hall\n\
             END:VEVENT\nEND:VCALENDAR\n",
            "Far ".repeat(60).trim()
        );
        let now = "2098-08-10T03:00:00Z".parse().unwrap();
        run_due(&ctx, now, |_| async { Ok(feed.clone().into_bytes()) })
            .await
            .unwrap();
        let text = app.outbox().pop().map(|mail| mail.text).unwrap_or_default();
        let why = format!(
            "Motståndarens namn är för brett i lördag kl. 10:00 P12 – {}.",
            "Far ".repeat(60).trim()
        );
        assert_eq!(text, told(&why).1);
    });
}

/// The page is read in the language in force, not in that of the tick that
/// held the weekend.
#[test]
fn a_held_games_name_is_in_the_language_the_page_is_read_in() {
    run(async {
        let app = mailing().await;
        let ctx = app.system_context().await;
        let opponent = "Far ".repeat(60).trim().to_string();
        let feed = format!(
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:far\n\
             SUMMARY:Match: Example Club - {opponent} // P12 Example Club\n\
             DTSTART;TZID=Europe/Stockholm:20980816T100000\nLOCATION:Sport Hall\n\
             END:VEVENT\nEND:VCALENDAR\n"
        );
        let now = "2098-08-10T03:00:00Z".parse().unwrap();
        run_due(&ctx, now, |_| async { Ok(feed.clone().into_bytes()) })
            .await
            .unwrap();
        app.set_language("en").await;
        let english = held(&app).await["game"].clone();
        app.set_language("sv").await;
        let swedish = held(&app).await["game"].clone();
        assert_eq!(
            (english, swedish),
            (
                json!(format!("Saturday 10:00 P12 – {opponent}")),
                json!(format!("lördag kl. 10:00 P12 – {opponent}"))
            )
        );
    });
}

/// The mail's line says which name is too wide, not that the games do not fit.
#[test]
fn the_mail_step_says_whose_name_is_too_wide_in_the_mails_line() {
    run(async {
        let app = mailing().await;
        let ctx = app.system_context().await;
        // The step is about the coming weekend as of now
        let now = Utc::now();
        let (saturday, _) = crate::post::weekend_of(&ctx, None);
        let starts = saturday.format("%Y%m%dT100000");
        let opponent = "Far ".repeat(60).trim().to_string();
        let feed = format!(
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:far\n\
             SUMMARY:Match: Example Club - {opponent} // P12 Example Club\n\
             DTSTART;TZID=Europe/Stockholm:{starts}\nLOCATION:Sport Hall\n\
             END:VEVENT\nEND:VCALENDAR\n"
        );
        run_due(&ctx, now, |_| async { Ok(feed.clone().into_bytes()) })
            .await
            .unwrap();
        let admin = app.admin().await;
        let post = app.get(&admin, "/weekend-post").await.body;
        let rows = json!({ "rows": [post["days"][0]["rows"][0]["id"].clone()] });
        let mut lines = Vec::new();
        for language in ["sv", "en"] {
            app.set_language(language).await;
            let path = "/weekend-post/mail/preview";
            let answer = app.send(&admin, "POST", path, rows.clone()).await;
            lines.push(answer.body["no_picture_line"].clone());
        }
        assert_eq!(
            lines,
            [
                json!(format!(
                    "Bilden kunde inte göras: motståndarens namn är för brett i \
                     lördag kl. 10:00 P12 – {opponent}."
                )),
                json!(format!(
                    "The picture could not be made: the opponent's name is too wide in \
                     Saturday 10:00 P12 – {opponent}."
                )),
            ]
        );
    });
}

/// What to do about a background that cannot be drawn.
const NEW_BACKGROUND: &str = "Ladda upp en ny bakgrund på fliken Bild i Inställningar för \
     helginlägget. Mejlet skickas sedan, fram till att helgen börjar.";

/// A weekend post whose stored background is cut off, so it cannot be drawn.
async fn mailing_with_broken_background() -> TestApp {
    let app = mailing_without_background().await;
    let admin = app.admin().await;
    app.post_file(&admin, "/admin/weekend-post/background", PNG[..40].to_vec())
        .await;
    app
}

#[test]
fn the_telling_mail_says_the_picture_could_not_be_drawn_and_what_to_do() {
    run(async {
        let app = mailing_with_broken_background().await;
        let mails = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let text = mails
            .last()
            .map(|mail| mail.text.clone())
            .unwrap_or_default();
        assert_eq!(
            text,
            told_with("Bilden gick inte att rita.", NEW_BACKGROUND).1
        );
    });
}

#[test]
fn in_english_the_telling_mail_says_the_picture_could_not_be_drawn() {
    run(async {
        let app = mailing_with_broken_background().await;
        app.set_language("en").await;
        let mails = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let text = mails
            .last()
            .map(|mail| mail.text.clone())
            .unwrap_or_default();
        let todo = "Upload a new background on the Picture tab of Weekend post settings. \
                    The mail is then sent, until the weekend starts.";
        assert!(
            text.contains(&format!("The picture could not be drawn.\n\n{todo}\n\n")),
            "{text}"
        );
    });
}

#[test]
fn a_held_weekend_is_mailed_by_a_later_tick_once_the_picture_fits() {
    run(async {
        let app = mailing_without_background().await;
        tick_at(&app, "2098-08-10T03:00:00Z").await;
        add_background(&app).await;
        let mails = tick_at(&app, "2098-08-11T03:00:00Z").await;
        let to_recipients = mails.iter().filter(|mail| mail.to == ["ann@club.example"]);
        assert_eq!(
            (to_recipients.count(), sendings(&app).await),
            (
                1,
                json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null, "by": null }])
            )
        );
    });
}

#[test]
fn a_held_weekend_that_was_sent_by_hand_is_not_mailed_by_the_tick() {
    run(async {
        let app = mailing_without_background().await;
        tick_at(&app, "2098-08-10T03:00:00Z").await;
        add_background(&app).await;
        let ctx = app.system_context().await;
        let pressed = press(&ctx, saw(&ctx).await).await;
        let before = app.outbox().len();
        let after = tick_at(&app, MONDAY).await.len();
        assert_eq!((pressed, after - before), ("sent", 0));
    });
}

#[test]
fn a_held_weekend_is_not_mailed_once_it_has_started() {
    run(async {
        let app = mailing_without_background().await;
        tick_at(&app, "2098-08-10T03:00:00Z").await;
        add_background(&app).await;
        let before = app.outbox().len();
        let after = tick_at(&app, "2098-08-16T03:00:00Z").await.len();
        assert_eq!(after - before, 0);
    });
}

/// What those left missed stays recorded, so that the sending is not lost.
#[test]
fn a_partly_sent_weekend_whose_picture_then_fails_sends_nothing_and_stays_partly_sent() {
    run(async {
        let app = mailing().await;
        add_recipient(&app, "bob@club.example").await;
        let ctx = app.system_context().await;
        sync_games(&app).await;
        let now = "2098-08-10T03:00:00Z".parse().unwrap();
        mail::scheduled(&ctx, now, |mail| async {
            let mut results: Vec<_> = mail.to.into_iter().map(|to| (to, Ok(()))).collect();
            results[1].1 = Err(MailError::Failed("refused".to_string()));
            Ok(results)
        })
        .await
        .unwrap();
        sqlx::query("DELETE FROM calendar.post_image")
            .execute(app.db())
            .await
            .unwrap();
        let mails = tick_at(&app, "2098-08-11T03:00:00Z").await;
        assert_eq!(
            (mails, sendings(&app).await[0]["result"].clone()),
            (vec![], json!("partly_failed"))
        );
    });
}

/// What the Weekend post page reads of a held weekend.
async fn held(app: &TestApp) -> Value {
    let admin = app.admin().await;
    let answer = app.get(&admin, "/weekend-post/mail/sendings").await;
    answer.body["held"].clone()
}

/// The note on the admin's Weekend post card.
async fn note(app: &TestApp) -> Value {
    let admin = app.admin().await;
    let panel = app.panel(&admin).await.body;
    panel["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|section| section["tiles"].as_array().into_iter().flatten())
        .find(|tile| tile["id"] == "weekend-post")
        .expect("the tile is on the panel")["note"]
        .clone()
}

#[test]
fn a_held_weekend_is_said_by_the_card_and_read_by_the_page() {
    run(async {
        let app = mailing_without_background().await;
        tick_at(&app, "2098-08-10T03:00:00Z").await;
        assert_eq!(
            (note(&app).await, held(&app).await),
            (
                json!({ "text": "Veckoutskicket hålls", "tone": "attention" }),
                json!({
                    "saturday": "2098-08-16",
                    "reason": "no_background",
                    "game": null,
                    "side": null
                })
            )
        );
    });
}

#[test]
fn a_held_weekend_that_has_started_is_no_longer_said() {
    run(async {
        let app = mailing().await;
        sqlx::query(
            "INSERT INTO calendar.post_sending (saturday, result, reason)
             VALUES ('2020-08-15', 'held', 'no_background')",
        )
        .execute(app.db())
        .await
        .unwrap();
        let text = note(&app).await["text"].clone();
        assert_eq!(
            (text == json!("Veckoutskicket hålls"), held(&app).await),
            (false, Value::Null)
        );
    });
}

/// Changes the stored address behind the routes, which refuse a malformed
/// one: the only way to have the test's mail refused.
async fn set_address(app: &TestApp, address: &str) {
    sqlx::query("UPDATE calendar.post_mail_recipient SET address = $1")
        .bind(address)
        .execute(app.db())
        .await
        .unwrap();
}

#[test]
fn a_send_that_fails_is_recorded_with_the_reason_and_tried_again() {
    run(async {
        let app = mailing().await;
        set_address(&app, "not an address").await;
        tick_at(&app, "2098-08-10T03:00:00Z").await;
        let failed = sendings(&app).await;
        set_address(&app, "ann@club.example").await;
        let sent = tick_at(&app, "2098-08-11T03:00:00Z").await.len();
        assert_eq!(
            (failed, sent, sendings(&app).await),
            (
                json!([{
                    "saturday": "2098-08-16",
                    "result": "failed",
                    "reason": "an address of the mail is not well formed", "by": null
                }]),
                1,
                json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null, "by": null }])
            )
        );
    });
}

#[test]
fn a_send_that_partly_fails_is_tried_again_for_those_that_failed() {
    run(async {
        let app = mailing().await;
        add_recipient(&app, "bo@club.example").await;
        let ctx = app.system_context().await;
        let now = "2098-08-10T03:00:00Z".parse().unwrap();
        // The calendar has no games before a sync
        sync_games(&app).await;
        // Bo's address fails, the others get the mail
        mail::scheduled(&ctx, now, |mail| async move {
            let results = mail.to.into_iter().map(|address| {
                let failed = address.starts_with("bo@");
                let sent = if failed {
                    Err(MailError::InvalidAddress)
                } else {
                    Ok(())
                };
                (address, sent)
            });
            Ok(results.collect())
        })
        .await
        .unwrap();
        let first = sendings(&app).await;
        add_recipient(&app, "cid@club.example").await;
        let again = tick_at(&app, "2098-08-11T03:00:00Z").await;
        let to: Vec<_> = again.into_iter().map(|mail| mail.to).collect();
        assert_eq!(
            (first, to, sendings(&app).await),
            (
                json!([{
                    "saturday": "2098-08-16",
                    "result": "partly_failed",
                    "reason": "an address of the mail is not well formed", "by": null
                }]),
                vec![vec!["bo@club.example".to_string()]],
                json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null, "by": null }])
            )
        );
    });
}

#[test]
fn a_recorded_failure_is_no_tick_error_but_a_database_failure_is() {
    run(async {
        let app = mailing().await;
        set_address(&app, "not an address").await;
        let ctx = app.system_context().await;
        let feed = |_: &SourceRecord| async { Ok(home_games()) };
        let now = "2098-08-10T03:00:00Z".parse().unwrap();
        let recorded = run_due(&ctx, now, feed).await;
        // From here on no result can be written
        sqlx::query("ALTER TABLE calendar.post_sending ADD CHECK (result IS NULL) NOT VALID")
            .execute(app.db())
            .await
            .unwrap();
        let unrecorded = run_due(&ctx, now, feed).await;
        assert_eq!(
            (recorded, unrecorded),
            (
                Ok(()),
                Err("could not mail the weekend post: the database failed".to_string())
            )
        );
    });
}

/// A sending whose result was never written, as when the program stops.
#[test]
fn a_sending_with_no_result_is_listed_as_interrupted_once_it_is_old() {
    run(async {
        let app = mailing().await;
        let ctx = app.system_context().await;
        sqlx::query("ALTER TABLE calendar.post_sending ADD CHECK (result IS NULL) NOT VALID")
            .execute(app.db())
            .await
            .unwrap();
        let feed = |_: &SourceRecord| async { Ok(home_games()) };
        let now = "2098-08-10T03:00:00Z".parse().unwrap();
        assert!(run_due(&ctx, now, feed).await.is_err());
        // It may still be under way
        let fresh = sendings(&app).await;
        sqlx::query("UPDATE calendar.post_sending SET at = at - interval '61 minutes'")
            .execute(app.db())
            .await
            .unwrap();
        assert_eq!(
            (fresh, sendings(&app).await),
            (
                json!([]),
                json!([{ "saturday": "2098-08-16", "result": "interrupted", "reason": null, "by": null }])
            )
        );
    });
}

/// The sync's lock is held by the test, as by another tick or "Sync now" whose
/// events are not committed yet.
#[test]
fn a_tick_that_finds_a_sync_running_leaves_the_mail_to_a_later_one() {
    run(async {
        let app = mailing().await;
        let ctx = app.system_context().await;
        let source = api::sources(&ctx).await.unwrap().remove(0);
        let mut other = app.db().begin().await.unwrap();
        assert!(repo::lock_sync(&mut other, source.id).await.unwrap());
        let during = tick_at(&app, "2098-08-10T03:00:00Z").await.len();
        let listed = sendings(&app).await;
        other.rollback().await.unwrap();
        let after = tick_at(&app, "2098-08-10T04:00:00Z").await.len();
        assert_eq!((during, listed, after), (0, json!([]), 1));
    });
}

/// A Monday: the coming weekend is that of 16–17 August, as for the tick.
const MONDAY: &str = "2098-08-11T03:00:00Z";

/// What the dialog of "To everyone" shows of that weekend now.
async fn saw(ctx: &Ctx) -> mail::Saw {
    let saturday = "2098-08-16".parse().unwrap();
    let sent: Option<(Option<DateTime<Utc>>,)> = sqlx::query_as(
        "SELECT CASE WHEN result IN ('sent', 'partly_failed') THEN at END
         FROM calendar.post_sending WHERE scheduled AND saturday = $1",
    )
    .bind(saturday)
    .fetch_optional(ctx.db())
    .await
    .unwrap();
    mail::Saw {
        saturday,
        sent_at: sent.and_then(|(at,)| at),
    }
}

/// A press of "To everyone" in a dialog that showed `saw`, and what it
/// answered: the sending's result, or why nothing was sent.
async fn press(ctx: &Ctx, saw: mail::Saw) -> &'static str {
    pressing(ctx, saw, |mail| async { ctx.mail().send(mail).await }).await
}

/// [`press`] with a send of the test's own.
async fn pressing<F>(ctx: &Ctx, saw: mail::Saw, send: impl FnOnce(Mail) -> F) -> &'static str
where
    F: std::future::Future<Output = Sent>,
{
    let listed: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, address FROM calendar.post_mail_recipient ORDER BY id")
            .fetch_all(ctx.db())
            .await
            .unwrap();
    let (ids, addresses): (Vec<i64>, Vec<String>) = listed.into_iter().unzip();
    let mail = Mail {
        to: Vec::new(),
        subject: "Matcher".to_string(),
        text: "Matcherna".to_string(),
        attachments: Vec::new(),
    };
    let sent =
        mail::send_as_weekends(ctx, saw.saturday, saw.sent_at, mail, &ids, addresses, send).await;
    match sent.unwrap() {
        mail::ToAll::Sent(sent) => sent.outcome.result,
        mail::ToAll::Refused(why) => why,
    }
}

#[test]
fn send_to_everyone_is_the_weekends_sending_so_the_tick_does_not_send_it_again() {
    run(async {
        let app = mailing().await;
        sync_games(&app).await;
        let ctx = app.system_context().await;
        let pressed = press(&ctx, saw(&ctx).await).await;
        let mails = tick_at(&app, MONDAY).await.len();
        assert_eq!(
            (pressed, mails, sendings(&app).await),
            (
                "sent",
                1,
                json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null, "by": null }])
            )
        );
    });
}

#[test]
fn send_to_everyone_replaces_a_weekend_that_nobody_got() {
    run(async {
        let app = mailing().await;
        sync_games(&app).await;
        let ctx = app.system_context().await;
        let mut replaced = Vec::new();
        // As the tick leaves a weekend: the last is a sending with no result
        for left in [
            "UPDATE calendar.post_sending SET result = 'no_games'",
            "UPDATE calendar.post_sending SET result = 'no_recipients'",
            "UPDATE calendar.post_sending SET result = 'failed'",
            "UPDATE calendar.post_sending SET result = NULL, at = now() - interval '61 minutes'",
        ] {
            for query in [
                "DELETE FROM calendar.post_sending",
                "INSERT INTO calendar.post_sending (saturday, result) VALUES ('2098-08-16', 'sent')",
                left,
            ] {
                sqlx::query(query).execute(app.db()).await.unwrap();
            }
            replaced.push((press(&ctx, saw(&ctx).await).await, sendings(&app).await));
        }
        let sent =
            json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null, "by": null }]);
        assert_eq!(replaced, vec![("sent", sent); 4]);
    });
}

#[test]
fn a_weekend_that_has_gone_out_is_sent_again_only_when_the_dialog_said_so() {
    run(async {
        let app = mailing().await;
        sync_games(&app).await;
        let ctx = app.system_context().await;
        let before = saw(&ctx).await;
        tick_at(&app, MONDAY).await;
        let unaware = press(&ctx, before).await;
        let told = saw(&ctx).await;
        let when = told.sent_at.is_some();
        let again = press(&ctx, told.clone()).await;
        let twice = press(&ctx, told).await;
        assert_eq!(
            (unaware, when, again, twice, app.outbox().len()),
            ("sent_since", true, "sent", "sent_since", 2)
        );
    });
}

#[test]
fn a_press_while_the_weekend_is_being_mailed_sends_nothing() {
    run(async {
        let app = mailing().await;
        sync_games(&app).await;
        let ctx = app.system_context().await;
        let shown = saw(&ctx).await;
        let mut during = "";
        // A second press while the first is still sending
        let first = pressing(&ctx, shown.clone(), |mail| {
            let (ctx, during) = (&ctx, &mut during);
            async move {
                *during = press(ctx, shown).await;
                ctx.mail().send(mail).await
            }
        });
        first.await;
        assert_eq!((during, app.outbox().len()), ("sending_under_way", 1));
    });
}

#[test]
fn a_press_and_a_tick_send_the_weekend_once_whichever_comes_first() {
    run(async {
        let ticking = mailing().await;
        sync_games(&ticking).await;
        let ctx = ticking.system_context().await;
        let shown = saw(&ctx).await;
        let mut during = "";
        mail::scheduled(&ctx, MONDAY.parse().unwrap(), |mail| {
            let (ctx, during) = (&ctx, &mut during);
            async move {
                *during = press(ctx, shown).await;
                ctx.mail().send(mail).await
            }
        })
        .await
        .unwrap();

        let pressed = mailing().await;
        sync_games(&pressed).await;
        let ctx = pressed.system_context().await;
        let shown = saw(&ctx).await;
        pressing(&ctx, shown, |mail| async {
            tick_at(&pressed, MONDAY).await;
            ctx.mail().send(mail).await
        })
        .await;

        assert_eq!(
            (during, ticking.outbox().len(), pressed.outbox().len()),
            ("sending_under_way", 1, 1)
        );
    });
}

/// A request of the admin's for a new time of a match on 10 August 2098 at 10,
/// sent, and its id.
async fn asked_for(app: &TestApp) -> i64 {
    let admin = app.admin().await;
    app.grant_to_user("games-handle", ADMIN).await;
    let event = json!({
        "kind": "match", "team": "F11", "title": "A game", "venue": "North Hall",
        "starts_at": "2098-08-10T10:00", "ends_at": "2098-08-10T10:50"
    });
    app.send(&admin, "POST", "/events", event).await;
    let responsible = json!({ "responsible": app.user_id(ADMIN).await, "margin": 30 });
    app.send(&admin, "PUT", "/admin/game-changes", responsible)
        .await;
    let game: i64 = sqlx::query_scalar("SELECT id FROM calendar.event")
        .fetch_one(app.db())
        .await
        .unwrap();
    let path = format!("/games/requests/drafts/{game}");
    let draft = json!({ "suggestions": [{ "date": "2098-09-01" }] });
    app.send(&admin, "PUT", &path, draft).await;
    let sent = app
        .send(&admin, "POST", "/games/requests/send", json!({}))
        .await;
    assert_eq!(sent.body["requests"], 1, "{}", sent.body);
    sqlx::query_scalar("SELECT id FROM calendar.request")
        .fetch_one(app.db())
        .await
        .unwrap()
}

/// Runs the tick at `now`.
async fn close_tick(app: &TestApp, now: &str) {
    let ctx = app.system_context().await;
    let feed = |_: &SourceRecord| async { Ok(Vec::new()) };
    run_due(&ctx, now.parse().unwrap(), feed).await.unwrap();
}

/// How many sent requests the admin sees.
async fn open_requests(app: &TestApp) -> usize {
    let admin = app.admin().await;
    let sent = app.get(&admin, "/games/requests/sent").await;
    sent.body["requests"].as_array().expect("requests").len()
}

/// How many requests are stored, open and closed.
async fn stored_requests(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM calendar.request")
        .fetch_one(app.db())
        .await
        .unwrap()
}

#[test]
fn the_tick_closes_a_request_the_day_after_its_game_in_the_clubs_timezone() {
    run(async {
        let app = crate::test_support::app().await;
        asked_for(&app).await;

        // 23:00 on the day of the game, and 01:00 the day after
        close_tick(&app, "2098-08-10T21:00:00Z").await;
        let on_the_day = open_requests(&app).await;
        close_tick(&app, "2098-08-10T23:00:00Z").await;

        assert_eq!((on_the_day, open_requests(&app).await), (1, 0));
    });
}

#[test]
fn an_accepted_request_stays_open_until_the_agreed_time_has_passed() {
    run(async {
        let app = crate::test_support::app().await;
        let id = asked_for(&app).await;
        // As for an imported game, which the feed has not moved yet
        sqlx::query(
            "UPDATE calendar.request SET state = 'accepted', agreed_at = '2098-08-24T16:00Z'
             WHERE id = $1",
        )
        .bind(id)
        .execute(app.db())
        .await
        .unwrap();

        close_tick(&app, "2098-08-12T03:00:00Z").await;
        let before = open_requests(&app).await;
        close_tick(&app, "2098-08-25T03:00:00Z").await;

        assert_eq!((before, open_requests(&app).await), (1, 0));
    });
}

#[test]
fn the_tick_deletes_requests_closed_more_than_12_months_ago() {
    run(async {
        let app = crate::test_support::app().await;
        asked_for(&app).await;
        close_tick(&app, "2098-08-11T03:00:00Z").await;

        close_tick(&app, "2099-08-11T02:00:00Z").await;
        let within = stored_requests(&app).await;
        close_tick(&app, "2099-08-12T03:00:00Z").await;

        assert_eq!((within, stored_requests(&app).await), (1, 0));
    });
}
