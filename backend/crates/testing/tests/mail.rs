//! Mail a tile sends, read back from the test app's outbox (ADR 0031).

use skali_module_api::axum::Json;
use skali_module_api::sqlx;
use skali_module_api::{
    Attachment, Ctx, Mail, MailError, MailState, MailToAdmins, MailToUser, Module, Permission,
    Route, Rule, Tile, Tool, ToolResult, UserId,
};
use skali_testing::{json, run, TestApp};

/// What the route answers with: a result per address, or why nothing was sent.
async fn sent(ctx: &Ctx, mail: Mail) -> Json<serde_json::Value> {
    Json(match ctx.mail().send(mail).await {
        Ok(results) => json!({ "results": results
            .into_iter()
            .map(|(address, result)| json!([address, result.is_ok()]))
            .collect::<Vec<_>>() }),
        Err(error) => json!({ "error": error.to_string() }),
    })
}

fn news() -> Mail {
    Mail {
        to: vec![
            "ann@club.example".to_string(),
            "bob@club.example".to_string(),
        ],
        subject: "News".to_string(),
        text: "Hello".to_string(),
        attachments: vec![Attachment {
            name: "news.txt".to_string(),
            content_type: "text/plain".to_string(),
            bytes: b"all of it".to_vec(),
        }],
    }
}

async fn send_news(ctx: Ctx) -> Json<serde_json::Value> {
    sent(&ctx, news()).await
}

async fn tell_admins(ctx: &Ctx) -> Result<usize, MailError> {
    let mail = news();
    ctx.mail()
        .send_to_admins(MailToAdmins {
            subject: mail.subject,
            text: mail.text,
            attachments: mail.attachments,
        })
        .await
}

async fn send_to_admins(ctx: Ctx) -> Json<serde_json::Value> {
    Json(match tell_admins(&ctx).await {
        Ok(reached) => json!({ "reached": reached, "link": ctx.page_url("/notes/all") }),
        Err(error) => json!({ "error": error.to_string() }),
    })
}

async fn send_to_admins_tool(ctx: Ctx, _args: serde_json::Value) -> ToolResult {
    tell_admins(&ctx)
        .await
        .map(|reached| json!(reached))
        .map_err(|error| error.to_string())
}

async fn send_news_tool(ctx: Ctx, _args: serde_json::Value) -> ToolResult {
    let sent = ctx.mail().send(news()).await;
    sent.map(|_| json!("sent"))
        .map_err(|error| error.to_string())
}

async fn mail_state_tool(ctx: Ctx, _args: serde_json::Value) -> ToolResult {
    let state = ctx.mail().state().await;
    state
        .map(|state| json!(format!("{state:?}")))
        .map_err(|error| error.to_string())
}

fn notes() -> Module {
    Module::new("notes")
        .tile(Tile::new("notes").available_with("notes.tell"))
        .permissions([
            Permission::new("read", Rule::LoggedIn),
            Permission::new("tell", Rule::Public),
        ])
        .routes([
            Route::get("/news", "read", send_news),
            Route::get("/admins", "read", send_to_admins),
        ])
        .tools([
            Tool::new(
                "tell_admins",
                "Mails the admins",
                json!({ "type": "object" }),
                "tell",
                send_to_admins_tool,
            ),
            Tool::new(
                "send_news",
                "Sends the news",
                json!({ "type": "object" }),
                "tell",
                send_news_tool,
            ),
            Tool::new(
                "mail_state",
                "Says whether mail is set up",
                json!({ "type": "object" }),
                "tell",
                mail_state_tool,
            ),
        ])
}

#[test]
fn a_mail_a_route_sends_is_in_the_outbox_with_a_result_per_address() {
    run(async {
        let app = TestApp::new(notes()).await;
        let admin = app.admin().await;
        let answer = app.get(&admin, "/news").await;
        assert_eq!(
            (answer.body, app.outbox()),
            (
                json!({ "results": [["ann@club.example", true], ["bob@club.example", true]] }),
                vec![news()]
            )
        );
    });
}

/// News to these addresses.
fn to(addresses: &[&str]) -> Mail {
    Mail {
        to: addresses
            .iter()
            .map(|address| address.to_string())
            .collect(),
        ..news()
    }
}

/// News with attachments of these sizes.
fn carrying(sizes: &[usize]) -> Mail {
    Mail {
        attachments: sizes
            .iter()
            .map(|size| Attachment {
                name: "big.bin".to_string(),
                content_type: "application/octet-stream".to_string(),
                bytes: vec![0; *size],
            })
            .collect(),
        ..news()
    }
}

const TEN_MB: usize = 10 * 1024 * 1024;

#[test]
fn a_mail_that_is_not_valid_is_refused_and_nothing_reaches_the_mailer() {
    let fifty_one = vec!["ann@club.example"; 51];
    let mut refused = vec![
        (to(&[]), MailError::NoRecipients),
        (to(&fifty_one), MailError::TooManyRecipients),
        (
            carrying(&[TEN_MB / 2, TEN_MB / 2 + 1]),
            MailError::AttachmentsTooLarge,
        ),
    ];
    for address in [
        "",
        "ann",
        "ann@",
        "@club.example",
        "ann@@club.example",
        "ann smith@club.example",
        "ann@club..example",
        "ann@club.example.",
        "ann@-club.example",
        ".ann@club.example",
        "Ann <ann@club.example>",
        "ann@club.example,bob@club.example",
        "ann@club.example\r\nBcc: eve@club.example",
    ] {
        // One bad address refuses the whole mail
        let mail = to(&["bob@club.example", address]);
        refused.push((mail, MailError::InvalidAddress));
    }
    run(async {
        let app = TestApp::new(notes()).await;
        let ctx = app.system_context().await;
        let (mails, expected): (Vec<_>, Vec<_>) = refused.into_iter().unzip();
        let mut errors = Vec::new();
        for mail in mails {
            errors.push(ctx.mail().send(mail).await.err());
        }
        let expected: Vec<_> = expected.into_iter().map(Some).collect();
        assert_eq!((errors, app.outbox()), (expected, Vec::new()));
    });
}

#[test]
fn fifty_addresses_and_attachments_of_ten_megabytes_are_sent() {
    let fifty = vec!["ann.o'neil+news@mail.club-one.example"; 50];
    let mail = Mail {
        to: to(&fifty).to,
        ..carrying(&[TEN_MB])
    };
    run(async {
        let app = TestApp::new(notes()).await;
        let sent = app.system_context().await.mail().send(mail).await;
        assert_eq!(sent.map(|results| results.len()), Ok(50));
    });
}

#[test]
fn an_mcp_tool_may_not_send_mail() {
    run(async {
        let app = TestApp::new(notes()).await;
        app.grant_to_public("notes").await;
        app.mcp_settings(true, true).await;
        let call = json!({ "name": "send_news", "arguments": {} });
        let answer = app.mcp("tools/call", call).await;
        let result = &answer.body["result"];
        assert_eq!(
            (
                &result["content"][0]["text"],
                &result["isError"],
                app.outbox()
            ),
            (
                &json!("mail is not available to MCP tools"),
                &json!(true),
                Vec::new()
            )
        );
    });
}

#[test]
fn a_mail_has_no_from_no_reply_to_and_no_html_body() {
    // Without `..` this stops compiling when a mail gets another field
    let Mail {
        to,
        subject,
        text,
        attachments,
    } = news();
    let mail = Mail {
        to,
        subject,
        text,
        attachments,
    };
    assert_eq!(mail, news());
}

#[test]
fn a_tile_reads_whether_mail_is_set_up() {
    run(async {
        let app = TestApp::new(notes()).await;
        let ctx = app.system_context().await;
        let at_start = ctx.mail().state().await;
        app.set_mail_state(MailState::NotConfigured);
        assert_eq!(
            (at_start, ctx.mail().state().await),
            (Ok(MailState::Configured), Ok(MailState::NotConfigured))
        );
    });
}

#[test]
fn an_mcp_tool_may_not_read_whether_mail_is_set_up_either() {
    run(async {
        let app = TestApp::new(notes()).await;
        app.grant_to_public("notes").await;
        app.mcp_settings(true, true).await;
        let call = json!({ "name": "mail_state", "arguments": {} });
        let answer = app.mcp("tools/call", call).await;
        assert_eq!(
            answer.body["result"]["content"][0]["text"],
            json!("mail is not available to MCP tools")
        );
    });
}

#[test]
fn a_mail_to_the_admins_reaches_each_active_one_and_gives_their_number() {
    run(async {
        let app = TestApp::new(notes()).await;
        let admin = app.admin().await;
        app.user("bea@club.example").await;
        app.user("old@club.example").await;
        app.user("bob@club.example").await;
        for change in [
            "UPDATE skali.users SET is_admin = true
             WHERE email IN ('bea@club.example', 'old@club.example')",
            "UPDATE skali.users SET status = 'disabled' WHERE email = 'old@club.example'",
        ] {
            sqlx::query(change).execute(app.db()).await.unwrap();
        }
        let answer = app.get(&admin, "/admins").await.body;
        let to: Vec<_> = app.outbox().into_iter().map(|mail| mail.to).collect();
        assert_eq!(
            (answer, to),
            (
                json!({ "reached": 2, "link": "https://skali.example.org/notes/all" }),
                vec![vec![
                    "admin@club.example".to_string(),
                    "bea@club.example".to_string()
                ]]
            )
        );
    });
}

#[test]
fn with_no_admin_nothing_is_sent_to_the_admins() {
    run(async {
        let app = TestApp::new(notes()).await;
        let bob = app.user("bob@club.example").await;
        app.grant_to_logged_in("notes").await;
        app.mcp_settings(true, true).await;
        // The settings were changed by an admin, who is one no longer
        sqlx::query("UPDATE skali.users SET is_admin = false")
            .execute(app.db())
            .await
            .unwrap();
        let answer = app.get(&bob, "/admins").await.body;
        assert_eq!(
            (answer["reached"].clone(), app.outbox()),
            (json!(0), vec![])
        );
    });
}

#[test]
fn an_mcp_tool_may_not_mail_the_admins() {
    run(async {
        let app = TestApp::new(notes()).await;
        app.admin().await;
        app.grant_to_public("notes").await;
        app.mcp_settings(true, true).await;
        let call = json!({ "name": "tell_admins", "arguments": {} });
        let answer = app.mcp("tools/call", call).await.body.to_string();
        assert_eq!(
            (
                answer.contains("mail is not available to MCP tools"),
                app.outbox()
            ),
            (true, vec![])
        );
    });
}

/// A mail to each of these users.
fn to_users(users: &[UserId]) -> Vec<MailToUser> {
    users
        .iter()
        .map(|&to| MailToUser {
            to,
            subject: "News".to_string(),
            text: format!("Hello {to}"),
            attachments: Vec::new(),
        })
        .collect()
}

#[test]
fn a_user_is_mailed_by_id_and_one_without_an_address_gets_no_mail() {
    run(async {
        let app = TestApp::new(notes()).await;
        app.admin().await;
        let bo = app.user_id("bo@club.example").await;
        let registered = app.register_user("Cy Berg").await;
        let ctx = app.system_context().await;
        let sent = ctx
            .mail()
            .send_to_users(to_users(&[registered, bo, 999]))
            .await;
        let got: Vec<_> = app
            .outbox()
            .into_iter()
            .map(|mail| (mail.to, mail.text))
            .collect();
        assert_eq!(
            (sent, got),
            (
                Ok(vec![
                    (registered, Err(MailError::NoAddress)),
                    (bo, Ok(())),
                    (999, Err(MailError::NoAddress)),
                ]),
                vec![(vec!["bo@club.example".to_string()], format!("Hello {bo}"))]
            )
        );
    });
}

#[test]
fn a_call_to_users_has_one_to_fifty_mails() {
    run(async {
        let app = TestApp::new(notes()).await;
        let ctx = app.system_context().await;
        let mut errors = Vec::new();
        for mails in [to_users(&[]), to_users(&[1; 51])] {
            errors.push(ctx.mail().send_to_users(mails).await.err());
        }
        assert_eq!(
            errors,
            [
                Some(MailError::NoRecipients),
                Some(MailError::TooManyRecipients)
            ]
        );
    });
}

async fn reply_to_me(ctx: Ctx) -> Json<serde_json::Value> {
    let user = ctx.actor().user().map(|user| user.id).unwrap_or_default();
    let by_id = ctx
        .mail()
        .reply_to_actor()
        .send_to_users(to_users(&[user]))
        .await;
    let by_address = ctx.mail().reply_to_actor().send(news()).await;
    Json(json!({ "sent": by_id.is_ok() && by_address.is_ok() }))
}

#[test]
fn a_mail_sent_by_hand_can_be_answered_to_the_person_who_sends_it() {
    run(async {
        let module = notes().routes([Route::get("/reply", "read", reply_to_me)]);
        let app = TestApp::new(module).await;
        let admin = app.admin().await;
        app.get(&admin, "/reply").await;
        app.get(&admin, "/news").await;
        let me = Some("admin@club.example".to_string());
        // One to the user, one to each of the two addresses, and two that
        // ask for no Reply-To
        assert_eq!(app.reply_tos(), [me.clone(), me.clone(), me, None]);
    });
}

#[test]
fn a_mail_the_system_sends_has_nobody_to_answer_to() {
    run(async {
        let app = TestApp::new(notes()).await;
        let ctx = app.system_context().await;
        let sent = ctx.mail().reply_to_actor().send(news()).await;
        assert_eq!(
            (sent.err(), app.outbox()),
            (Some(MailError::NoPersonActing), Vec::new())
        );
    });
}

#[test]
fn a_test_can_make_every_mail_fail() {
    run(async {
        let app = TestApp::new(notes()).await;
        let bo = app.user_id("bo@club.example").await;
        let failed = MailError::Failed("the server is away".to_string());
        app.fail_mail(failed.clone());
        let ctx = app.system_context().await;
        let sent = ctx.mail().send_to_users(to_users(&[bo])).await;
        assert_eq!(
            (sent, app.outbox()),
            (Ok(vec![(bo, Err(failed))]), Vec::new())
        );
    });
}
