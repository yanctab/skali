//! Users registered without an email address (ADR 0037).

use super::*;
use crate::fake_smtp::FakeSmtp;
use axum::extract::Query;
use skali_module_api::{DeletionResult, UserId, UsersError};
use std::collections::HashMap;

const REGISTERED: &str = "/api/admin/users/registered";

/// An admin's skali and her cookie.
async fn admins_skali(db: &crate::testdb::TestDb) -> (AppState, String) {
    let state = state_with_admin(db, "correct horse").await;
    let cookie = ann_cookie(&state).await;
    (state, cookie)
}

/// Registers a user with this name and gives the answer.
async fn register(state: &AppState, cookie: &str, name: &str) -> (StatusCode, serde_json::Value) {
    send_json(state, "POST", REGISTERED, cookie, json!({ "name": name })).await
}

/// The listed users, each as its name, address and status.
async fn listed(state: &AppState, cookie: &str) -> Vec<serde_json::Value> {
    let (_, body) = get_with_cookie(state, "/api/admin/users", Some(cookie)).await;
    body["users"]
        .as_array()
        .expect("a list of users")
        .iter()
        .map(|user| json!([user["display_name"], user["email"], user["status"]]))
        .collect()
}

#[tokio::test]
async fn an_admin_registers_a_user_with_a_name_and_no_address() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    let (status, body) = register(&state, &cookie, "  Bo Berg ").await;
    assert_eq!(
        (
            status,
            body["user"]["status"].clone(),
            listed(&state, &cookie).await
        ),
        (
            StatusCode::CREATED,
            json!("registered"),
            vec![
                json!(["ann", "ann@club.example", "active"]),
                json!(["Bo Berg", null, "registered"]),
            ]
        )
    );
}

#[tokio::test]
async fn the_users_are_listed_with_the_date_each_was_added() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    let before = chrono::Utc::now() - chrono::Duration::minutes(1);
    register(&state, &cookie, "Bo Berg").await;
    let after = chrono::Utc::now() + chrono::Duration::minutes(1);
    let (_, body) = get_with_cookie(&state, "/api/admin/users", Some(&cookie)).await;
    let added: Vec<bool> = body["users"]
        .as_array()
        .expect("a list of users")
        .iter()
        .filter(|user| user["display_name"] == "Bo Berg")
        .map(|user| {
            user["created_at"]
                .as_str()
                .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
                .is_some_and(|at| before < at && at < after)
        })
        .collect();
    assert_eq!(added, [true]);
}

#[tokio::test]
async fn a_disabled_user_is_listed_with_whether_a_password_was_ever_set() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    let (_, never) = invite(&state, &cookie, "bo@club.example").await;
    let (_, once) = invite(&state, &cookie, "dee@club.example").await;
    redeem(&state, &secret_of(&once), "dees own passphrase").await;
    for invited in [&never, &once] {
        let path = format!("/api/admin/users/{}/disable", invited["user"]["id"]);
        send_json(&state, "POST", &path, &cookie, json!(null)).await;
    }
    let (_, body) = get_with_cookie(&state, "/api/admin/users", Some(&cookie)).await;
    let listed: Vec<serde_json::Value> = body["users"]
        .as_array()
        .expect("a list of users")
        .iter()
        .filter(|user| user["status"] == "disabled")
        .map(|user| json!([user["email"], user["has_password"]]))
        .collect();
    assert_eq!(
        listed,
        [
            json!(["bo@club.example", false]),
            json!(["dee@club.example", true]),
        ]
    );
}

#[tokio::test]
async fn a_user_cannot_be_registered_without_a_name() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    assert_eq!(
        register(&state, &cookie, "  ").await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "reason": "name_required" })
        )
    );
}

/// An admin's skali that sends its mail to this server, and her cookie.
async fn mailing_skali(db: &crate::testdb::TestDb, server: &FakeSmtp) -> (AppState, String) {
    let port = server.port.to_string();
    let state = mail_state(
        db,
        &[
            ("SKALI_SMTP_HOST", "127.0.0.1"),
            ("SKALI_SMTP_PORT", port.as_str()),
            ("SKALI_SMTP_TLS", "none"),
            ("SKALI_SMTP_FROM", "panel@club.example"),
        ],
    )
    .await;
    let cookie = ann_cookie(&state).await;
    (state, cookie)
}

/// Registers a user and gives the id.
async fn registered_id(state: &AppState, cookie: &str, name: &str) -> i64 {
    let (_, body) = register(state, cookie, name).await;
    body["user"]["id"].as_i64().expect("an id")
}

#[tokio::test]
async fn a_registered_user_gets_no_link_and_no_mail_and_cannot_be_made_able_to_log_in() {
    let db = crate::testdb::TestDb::new().await;
    let server = FakeSmtp::accepting().await;
    let (state, cookie) = mailing_skali(&db, &server).await;
    let bo = registered_id(&state, &cookie, "Bo Berg").await;
    let mut answers = Vec::new();
    for action in ["password-link", "disable", "enable", "admin"] {
        let path = format!("/api/admin/users/{bo}/{action}");
        answers.push(send_json(&state, "POST", &path, &cookie, json!(null)).await);
    }
    let links: i64 =
        sqlx::query_scalar("SELECT count(*) FROM skali.one_time_links WHERE user_id = $1")
            .bind(bo)
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert_eq!(
        (
            answers,
            links,
            server.mails().len(),
            listed(&state, &cookie).await[1].clone()
        ),
        (
            vec![(StatusCode::CONFLICT, json!({ "reason": "registered" })); 4],
            0,
            0,
            json!(["Bo Berg", null, "registered"])
        )
    );
}

fn email_path(id: i64) -> String {
    format!("/api/admin/users/{id}/email")
}

/// Gives the user with this id this address and gives the answer.
async fn add_address(
    state: &AppState,
    cookie: &str,
    id: i64,
    email: &str,
) -> (StatusCode, serde_json::Value) {
    let body = json!({ "email": email });
    send_json(state, "PUT", &email_path(id), cookie, body).await
}

#[tokio::test]
async fn adding_an_address_invites_the_user_who_is_active_once_a_password_is_set() {
    let db = crate::testdb::TestDb::new().await;
    let server = FakeSmtp::accepting().await;
    let (state, cookie) = mailing_skali(&db, &server).await;
    let bo = registered_id(&state, &cookie, "Bo Berg").await;
    let (status, added) = add_address(&state, &cookie, bo, " Bo@Club.example ").await;
    let invited = listed(&state, &cookie).await[1].clone();
    let mails = server.mails();
    // The mail's lines are folded, so only the start of the link is looked for
    let mailed = (
        mails.len(),
        mails[0].recipients.clone(),
        mails[0].data.contains("http://localhost:8080/setup#"),
    );
    let redeemed = redeem(&state, &secret_of(&added), "bos own passphrase").await;
    assert_eq!(
        (
            status,
            added["user"]["id"].as_i64(),
            added["mail"].clone(),
            invited,
            mailed,
            redeemed,
            listed(&state, &cookie).await[1].clone(),
        ),
        (
            StatusCode::OK,
            Some(bo),
            json!("sent"),
            json!(["Bo Berg", "bo@club.example", "invited"]),
            (1, vec!["bo@club.example".to_string()], true),
            StatusCode::NO_CONTENT,
            json!(["Bo Berg", "bo@club.example", "active"]),
        )
    );
}

#[tokio::test]
async fn without_mail_set_up_the_admin_still_gets_the_link() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    let bo = registered_id(&state, &cookie, "Bo Berg").await;
    let (status, added) = add_address(&state, &cookie, bo, "bo@club.example").await;
    assert_eq!(
        (status, added["mail"].clone(), secret_of(&added).len()),
        (StatusCode::OK, json!("not_configured"), 64)
    );
}

#[tokio::test]
async fn two_users_are_registered_without_an_address_but_none_gets_one_that_is_taken() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    registered_id(&state, &cookie, "Bo Berg").await;
    let cy = registered_id(&state, &cookie, "Bo Berg").await;
    let taken = add_address(&state, &cookie, cy, "ANN@club.example").await;
    let no_address = add_address(&state, &cookie, cy, "not an address").await;
    assert_eq!(
        (taken, no_address, listed(&state, &cookie).await),
        (
            (StatusCode::CONFLICT, json!({ "reason": "email_taken" })),
            (
                StatusCode::BAD_REQUEST,
                json!({ "reason": "invalid_email" })
            ),
            vec![
                json!(["ann", "ann@club.example", "active"]),
                json!(["Bo Berg", null, "registered"]),
                json!(["Bo Berg", null, "registered"]),
            ]
        )
    );
}

#[tokio::test]
async fn correcting_or_removing_an_invited_users_address_cancels_the_links_issued() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    let bo = registered_id(&state, &cookie, "Bo Berg").await;
    let (_, first) = add_address(&state, &cookie, bo, "bo@club.exmaple").await;
    let (_, second) = add_address(&state, &cookie, bo, "bo@club.example").await;
    let corrected = redeem(&state, &secret_of(&first), "bos own passphrase").await;
    let removed = send_json(&state, "DELETE", &email_path(bo), &cookie, json!(null)).await;
    let gone = redeem(&state, &secret_of(&second), "bos own passphrase").await;
    assert_eq!(
        (
            corrected,
            removed.0,
            gone,
            listed(&state, &cookie).await[1].clone()
        ),
        (
            StatusCode::BAD_REQUEST,
            StatusCode::NO_CONTENT,
            StatusCode::BAD_REQUEST,
            json!(["Bo Berg", null, "registered"])
        )
    );
}

#[tokio::test]
async fn the_address_of_an_account_in_use_is_not_changed() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    let ann: i64 = sqlx::query_scalar("SELECT id FROM skali.users")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    let refused = (StatusCode::CONFLICT, json!({ "reason": "address_fixed" }));
    assert_eq!(
        (
            add_address(&state, &cookie, ann, "anna@club.example").await,
            send_json(&state, "DELETE", &email_path(ann), &cookie, json!(null)).await,
            add_address(&state, &cookie, ann + 100, "dee@club.example")
                .await
                .0,
        ),
        (refused.clone(), refused, StatusCode::NOT_FOUND)
    );
}

#[tokio::test]
async fn an_invited_admin_keeps_an_address() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    let bo = registered_id(&state, &cookie, "Bo Berg").await;
    add_address(&state, &cookie, bo, "bo@club.example").await;
    let path = format!("/api/admin/users/{bo}/admin");
    send_json(&state, "POST", &path, &cookie, json!(null)).await;
    assert_eq!(
        send_json(&state, "DELETE", &email_path(bo), &cookie, json!(null)).await,
        (
            StatusCode::CONFLICT,
            json!({ "reason": "admin_needs_address" })
        )
    );
}

#[tokio::test]
async fn each_step_with_an_address_is_audited_without_it() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = admins_skali(&db).await;
    let bo = registered_id(&state, &cookie, "Bo Berg").await;
    add_address(&state, &cookie, bo, "bo@club.exmaple").await;
    add_address(&state, &cookie, bo, "bo@club.example").await;
    send_json(&state, "DELETE", &email_path(bo), &cookie, json!(null)).await;
    let entries: Vec<(String, String)> = sqlx::query_as(
        "SELECT action, details::text FROM skali.audit_log
         WHERE target_kind = 'user' AND target_id = $1 ORDER BY id",
    )
    .bind(bo.to_string())
    .fetch_all(&state.pool)
    .await
    .unwrap();
    let actions: Vec<&str> = entries.iter().map(|(action, _)| action.as_str()).collect();
    assert_eq!(
        (
            actions,
            entries.iter().any(|(_, details)| details.contains('@'))
        ),
        (
            vec![
                "user.created",
                "user.address_added",
                "link.issued",
                "user.address_changed",
                "link.issued",
                "user.address_removed",
            ],
            false
        )
    );
}

/// A module that keeps a note about a user and forgets it when the user is
/// deleted, or says why it cannot.
fn keeping_module(id: &str, fails: bool) -> Module {
    let module = Module::new(id).migrations([Migration::new(
        1,
        "create notes",
        "CREATE TABLE note (user_id bigint NOT NULL);",
    )]);
    if fails {
        module.on_user_deleted(cannot_forget)
    } else {
        module.on_user_deleted(forget)
    }
}

// The table is named without its schema: the hook runs with the module's
async fn forget(db: &mut sqlx::PgConnection, user: UserId) -> DeletionResult {
    sqlx::query("DELETE FROM note WHERE user_id = $1")
        .bind(user)
        .execute(db)
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

async fn cannot_forget(_db: &mut sqlx::PgConnection, _user: UserId) -> DeletionResult {
    Err("the notes are locked".to_string())
}

/// An admin's skali with these modules, a registered user and a note about
/// them in each module.
async fn with_notes(db: &crate::testdb::TestDb, modules: Vec<Module>) -> (AppState, String, i64) {
    let (mut state, cookie) = admins_skali(db).await;
    crate::database::migrate_command(Some(&db.url()), &modules)
        .await
        .unwrap();
    let bo = registered_id(&state, &cookie, "Bo Berg").await;
    for module in &modules {
        sqlx::query(&format!("INSERT INTO {}.note VALUES ($1)", module.id))
            .bind(bo)
            .execute(&state.pool)
            .await
            .unwrap();
    }
    state.modules = Arc::new(modules);
    (state, cookie, bo)
}

async fn notes_of(state: &AppState, module: &str) -> i64 {
    sqlx::query_scalar(&format!("SELECT count(*) FROM {module}.note"))
        .fetch_one(&state.pool)
        .await
        .unwrap()
}

async fn delete(state: &AppState, cookie: &str, id: i64) -> (StatusCode, serde_json::Value) {
    let path = format!("/api/admin/users/{id}");
    send_json(state, "DELETE", &path, cookie, json!(null)).await
}

#[tokio::test]
async fn deleting_a_registered_user_anonymises_it_and_the_module_forgets() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie, bo) = with_notes(&db, vec![keeping_module("teams", false)]).await;
    let (status, _) = delete(&state, &cookie, bo).await;
    let row: (String, Option<String>) =
        sqlx::query_as("SELECT status, display_name FROM skali.users WHERE id = $1")
            .bind(bo)
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert_eq!(
        (status, row, notes_of(&state, "teams").await),
        (StatusCode::NO_CONTENT, ("deleted".to_string(), None), 0)
    );
}

#[tokio::test]
async fn a_module_that_fails_stops_the_deletion_and_is_named() {
    let db = crate::testdb::TestDb::new().await;
    let modules = vec![
        keeping_module("teams", false),
        keeping_module("requests", true),
    ];
    let (state, cookie, bo) = with_notes(&db, modules).await;
    let answer = delete(&state, &cookie, bo).await;
    assert_eq!(
        (
            answer,
            listed(&state, &cookie).await[1].clone(),
            notes_of(&state, "teams").await
        ),
        (
            (
                StatusCode::CONFLICT,
                json!({ "reason": "module_failed", "module": "requests" })
            ),
            json!(["Bo Berg", null, "registered"]),
            1
        )
    );
}

/// What `ctx.users().list` gives, as a tile's route would pass it on.
async fn listed_to_a_tile(ctx: Ctx, like: Option<&str>) -> Result<String, UsersError> {
    let users = ctx.users().list(like).await?;
    let mut users = serde_json::to_value(users).unwrap();
    // The date added differs from run to run
    for user in users.as_array_mut().into_iter().flatten() {
        user.as_object_mut().map(|user| user.remove("added"));
    }
    Ok(users.to_string())
}

/// A module that lists and registers users through the contract, from a
/// route, a tick and an MCP tool.
fn teams() -> Module {
    let tool = |name: &str, register: bool| {
        skali_module_api::Tool::new(name, "Users", json!({}), "read", move |ctx, _| async move {
            let result = if register {
                ctx.users().register("Bo Berg").await.map(|_| String::new())
            } else {
                listed_to_a_tile(ctx, None).await
            };
            result
                .map(serde_json::Value::String)
                .map_err(|error| error.to_string())
        })
    };
    Module::new("teams")
        .tile(Tile::new("teams").available_with("teams.read"))
        .permissions([Permission::new("read", Rule::LoggedIn)])
        .routes([
            Route::get(
                "/users",
                "read",
                |ctx: Ctx, Query(query): Query<HashMap<String, String>>| async move {
                    listed_to_a_tile(ctx, query.get("like").map(String::as_str)).await
                },
            ),
            Route::post("/users", "read", |ctx: Ctx, name: String| async move {
                let id = ctx.users().register(&name).await?;
                Ok::<_, UsersError>(id.to_string())
            }),
        ])
        .tools([tool("list_them", false), tool("register_one", true)])
        .tick(|ctx| async move {
            match ctx.users().register("Bo Berg").await {
                Err(UsersError::NotAdmin) => listed_to_a_tile(ctx, None)
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string()),
                other => Err(format!("the tick registered: {other:?}")),
            }
        })
}

/// An admin's skali with the `teams` module, and her cookie.
async fn with_teams(db: &crate::testdb::TestDb) -> (AppState, String) {
    let (mut state, cookie) = admins_skali(db).await;
    state.modules = Arc::new(vec![teams()]);
    crate::auth::store::record_tiles_seen(&state.pool, &state.modules)
        .await
        .unwrap();
    (state, cookie)
}

async fn call_route(
    state: &AppState,
    cookie: &str,
    method: &str,
    path: &str,
    body: &str,
) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, "http://localhost:8080")
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router(state.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn a_tile_lists_users_by_id_name_and_status_with_the_matching_ones_first() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = with_teams(&db).await;
    let cy = registered_id(&state, &cookie, "Cy Carlsson").await;
    let bo = registered_id(&state, &cookie, "Bo  Berg").await;
    let gone = registered_id(&state, &cookie, "Bo Berg").await;
    delete(&state, &cookie, gone).await;
    let ann: i64 = sqlx::query_scalar("SELECT id FROM skali.users WHERE is_admin")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    let (status, body) = call_route(
        &state,
        &cookie,
        "GET",
        "/api/modules/teams/users?like=bo%20%20BERG",
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, unsorted) = call_route(&state, &cookie, "GET", "/api/modules/teams/users", "").await;
    let ids = |body: &str| -> Vec<i64> {
        serde_json::from_str::<Vec<serde_json::Value>>(body)
            .unwrap()
            .iter()
            .map(|user| user["id"].as_i64().unwrap())
            .collect()
    };
    assert_eq!(
        (
            ids(&body),
            ids(&unsorted),
            serde_json::from_str::<serde_json::Value>(&body).unwrap()[0].clone()
        ),
        (
            vec![bo, ann, cy],
            vec![ann, bo, cy],
            json!({ "id": bo, "name": "Bo  Berg", "status": "registered" })
        )
    );
}

#[tokio::test]
async fn a_tile_registers_a_user_for_an_admin_only() {
    let db = crate::testdb::TestDb::new().await;
    let (state, cookie) = with_teams(&db).await;
    let (status, id) = call_route(
        &state,
        &cookie,
        "POST",
        "/api/modules/teams/users",
        "Bo Berg",
    )
    .await;
    // Dee may use the tile and is no admin
    let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
    redeem(&state, &secret_of(&invited), "dees own passphrase").await;
    let dee = invited["user"]["id"].as_i64().unwrap();
    crate::auth::store::add_grant(&state.pool, "teams", &crate::auth::access::Grant::User(dee))
        .await
        .unwrap();
    let login = post_json(
        &state,
        "/api/auth/login",
        json!({ "email": "dee@club.example", "password": "dees own passphrase" }),
    )
    .await;
    let dees = session_cookie(&login);
    let dees = dees.split(';').next().unwrap();
    let (refused, _) = call_route(
        &state,
        dees,
        "POST",
        "/api/modules/teams/users",
        "Cy Carlsson",
    )
    .await;
    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM skali.audit_log WHERE action = 'user.created' AND target_id = $1",
    )
    .bind(&id)
    .fetch_one(&state.pool)
    .await
    .unwrap();
    assert_eq!(
        (
            status,
            refused,
            audited,
            listed(&state, &cookie)
                .await
                .iter()
                .filter(|user| user[2] == "registered")
                .count()
        ),
        (StatusCode::OK, StatusCode::FORBIDDEN, 1, 1)
    );
}

#[tokio::test]
async fn the_tick_lists_users_and_cannot_register_one() {
    let db = crate::testdb::TestDb::new().await;
    let (state, _) = with_teams(&db).await;
    assert_eq!(crate::tick::run(state).await, Ok(()));
}

#[tokio::test]
async fn an_mcp_tool_can_neither_list_nor_register_users() {
    let db = crate::testdb::TestDb::new().await;
    let (state, _) = with_teams(&db).await;
    let call = |tool| crate::mcp::call(&state, Some("ann@club.example"), tool, "{}");
    let refused = "the users are not available to MCP tools";
    let answers = (call("list_them").await, call("register_one").await);
    for answer in [&answers.0, &answers.1] {
        assert!(
            answer.as_ref().is_err_and(|why| why.contains(refused)),
            "{answer:?}"
        );
    }
}
