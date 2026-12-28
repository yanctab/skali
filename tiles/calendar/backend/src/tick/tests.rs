//! The tick on a test database, fed with made-up text, with "now" given.

use skali_module_api::serde_json::{json, Value};
use skali_module_api::{sqlx, Mail, MailError};
use skali_testing::{record_logs, run, TestApp};

use super::*;
use crate::repo;

const ADMIN: &str = "admin@club.example";
const URL: &str = "https://calendar.example/feed.ics";

#[test]
fn every_source_that_syncs_daily_is_synced_once_by_the_schedule() {
    run(async {
        let app = TestApp::new(crate::module()).await;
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
        let app = TestApp::new(crate::module()).await;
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

/// The calendar with a source, a home venue and one address on the mail's
/// list, and the weekly mail on. The mail's weekday is Sunday.
async fn mailing() -> TestApp {
    let app = TestApp::new(crate::module()).await;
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
    let answer = app.get(&admin, "/admin/weekend-post/mail/sendings").await;
    answer.body["sendings"].clone()
}

#[test]
fn only_one_who_may_configure_reads_the_last_five_sendings() {
    run(async {
        let app = mailing().await;
        // Six Sundays in a row
        for day in ["07-06", "07-13", "07-20", "07-27", "08-03", "08-10"] {
            tick_at(&app, &format!("2098-{day}T03:00:00Z")).await;
        }
        let bob = app.user("bob@club.example").await;
        let refused = app
            .get(&bob, "/admin/weekend-post/mail/sendings")
            .await
            .status;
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
                json!([{ "saturday": "2098-08-09", "result": "no_games", "reason": null }])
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
                json!([{ "saturday": "2098-08-16", "result": "no_recipients", "reason": null }])
            )
        );
    });
}

#[test]
fn without_a_picture_the_mail_has_the_text_and_says_why() {
    run(async {
        let app = mailing().await;
        let sent = tick_at(&app, "2098-08-10T03:00:00Z").await;
        let start = "Här är veckans inlägg om hemmamatcherna.\n\n\
                     Bilden kunde inte göras: det finns ingen bakgrundsbild.\n\n\
                     🏀 Helgens hemmamatcher! 🏀\n";
        assert_eq!(
            (sent[0].text.starts_with(start), &sent[0].attachments),
            (true, &vec![]),
            "{}",
            sent[0].text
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
                    "reason": "an address of the mail is not well formed"
                }]),
                1,
                json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null }])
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
                    "reason": "an address of the mail is not well formed"
                }]),
                vec![vec!["bo@club.example".to_string()]],
                json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null }])
            )
        );
    });
}

#[test]
fn send_now_does_not_stand_in_for_the_weekends_scheduled_sending() {
    run(async {
        let app = mailing().await;
        sync_games(&app).await;
        let ctx = app.system_context().await;
        // A Monday: both sendings are about the weekend of 16–17 August
        let now = "2098-08-11T03:00:00Z".parse().unwrap();
        let me = "admin@club.example".to_string();
        let sender = app.system_context().await;
        mail::send_now(&ctx, now, me, |mail| async move {
            sender.mail().send(mail).await
        })
        .await
        .unwrap();
        let before = sendings(&app).await;
        let to: Vec<_> = tick_at(&app, "2098-08-11T03:00:00Z")
            .await
            .into_iter()
            .map(|mail| mail.to)
            .collect();
        assert_eq!(
            (before, to, sendings(&app).await),
            (
                json!([]),
                vec![
                    vec!["admin@club.example".to_string()],
                    vec!["ann@club.example".to_string()]
                ],
                json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null }])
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
                json!([{ "saturday": "2098-08-16", "result": "interrupted", "reason": null }])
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

/// What the dialog of "Send now to everyone" shows now, confirmed.
async fn saw(ctx: &Ctx) -> mail::Saw {
    let coming = mail::coming(ctx, MONDAY.parse().unwrap()).await.unwrap();
    mail::Saw {
        saturday: coming.saturday,
        sent_at: coming.sent_at,
    }
}

/// A press of "Send to everyone" in a dialog that showed `saw`, and what it
/// answered: the sending's result, or why nothing was sent.
async fn press(ctx: &Ctx, saw: mail::Saw) -> &'static str {
    let send = |mail| async { ctx.mail().send(mail).await };
    let pressed = mail::send_to_all(ctx, MONDAY.parse().unwrap(), saw, send);
    match pressed.await.unwrap() {
        mail::ToAll::Sent(sent) => sent.outcome.result,
        mail::ToAll::Nothing(why) | mail::ToAll::Refused(why) => why,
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
                json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null }])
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
        let sent = json!([{ "saturday": "2098-08-16", "result": "sent", "reason": null }]);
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
        let first = mail::send_to_all(&ctx, MONDAY.parse().unwrap(), shown.clone(), |mail| {
            let (ctx, during) = (&ctx, &mut during);
            async move {
                *during = press(ctx, shown).await;
                ctx.mail().send(mail).await
            }
        });
        first.await.unwrap();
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
        mail::send_to_all(&ctx, MONDAY.parse().unwrap(), shown, |mail| async {
            tick_at(&pressed, MONDAY).await;
            ctx.mail().send(mail).await
        })
        .await
        .unwrap();

        assert_eq!(
            (during, ticking.outbox().len(), pressed.outbox().len()),
            ("sending_under_way", 1, 1)
        );
    });
}

#[test]
fn a_press_with_nothing_to_send_leaves_the_weekend_to_the_tick() {
    run(async {
        let app = mailing().await;
        let ctx = app.system_context().await;
        // No sync yet, so no games
        let without_games = press(&ctx, saw(&ctx).await).await;
        sync_games(&app).await;
        remove_recipient(&app).await;
        let without_recipients = press(&ctx, saw(&ctx).await).await;
        add_recipient(&app, "bo@club.example").await;
        assert_eq!(
            (
                without_games,
                without_recipients,
                tick_at(&app, MONDAY).await.len()
            ),
            ("no_games", "no_recipients", 1)
        );
    });
}

/// 16 August 2098 is a Saturday, 17 August a Sunday. The weekly mail goes
/// out on Sundays, so on both days it sends the post of 23–24 August.
const SATURDAY: &str = "2098-08-16T09:00:00Z";
const SUNDAY: &str = "2098-08-17T09:00:00Z";

/// The Saturdays of the sendings, in the order they were recorded.
async fn sent_saturdays(app: &TestApp) -> Vec<String> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT saturday::text FROM calendar.post_sending ORDER BY at")
            .fetch_all(app.db())
            .await
            .unwrap();
    rows.into_iter().map(|(saturday,)| saturday).collect()
}

#[test]
fn on_a_saturday_send_now_sends_the_weekend_the_weekly_mail_sends_next() {
    run(async {
        let app = mailing().await;
        sync_games(&app).await;
        let ctx = app.system_context().await;
        let now = SATURDAY.parse().unwrap();
        let me = ADMIN.to_string();
        let sender = app.system_context().await;
        let sent = mail::send_now(&ctx, now, me, |mail| async move {
            sender.mail().send(mail).await
        })
        .await
        .unwrap();
        let shown = mail::coming(&ctx, now).await.unwrap();
        assert_eq!(
            (
                sent.result,
                sent_saturdays(&app).await,
                shown.saturday.to_string(),
                shown.sunday.to_string()
            ),
            (
                "sent",
                vec!["2098-08-23".to_string()],
                "2098-08-23".to_string(),
                "2098-08-24".to_string()
            )
        );
    });
}

#[test]
fn on_a_sunday_send_to_everyone_is_the_weekly_mails_sending_and_a_tick_sends_nothing_more() {
    run(async {
        let app = mailing().await;
        sync_games(&app).await;
        let ctx = app.system_context().await;
        let now = SUNDAY.parse().unwrap();
        let coming = mail::coming(&ctx, now).await.unwrap();
        let shown = mail::Saw {
            saturday: coming.saturday,
            sent_at: coming.sent_at,
        };
        let send = |mail| async { ctx.mail().send(mail).await };
        let pressed = match mail::send_to_all(&ctx, now, shown, send).await.unwrap() {
            mail::ToAll::Sent(sent) => sent.outcome.result,
            mail::ToAll::Nothing(why) | mail::ToAll::Refused(why) => why,
        };
        let after_press = app.outbox().len();
        let after_tick = tick_at(&app, SUNDAY).await.len();
        assert_eq!(
            (
                coming.saturday.to_string(),
                pressed,
                after_press,
                after_tick,
                sendings(&app).await
            ),
            (
                "2098-08-23".to_string(),
                "sent",
                1,
                1,
                json!([{ "saturday": "2098-08-23", "result": "sent", "reason": null }])
            )
        );
    });
}
