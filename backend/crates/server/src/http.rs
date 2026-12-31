//! The HTTP API: a health check, login, the current user and the panel.
//!
//! The panel answers per visitor, see [`crate::auth::panel`].

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, State};
use axum::handler::Handler;
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use axum::Extension;
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::auth::access::Grant;
use crate::auth::admin::{
    self, AddressError, GroupError, InviteError, PasswordLink, RegisterError, TileGrantError,
};
use crate::auth::audit::{self, Actor};
use crate::auth::csrf;
use crate::auth::extractor::session_cookie;
use crate::auth::links::{self, Purpose};
use crate::auth::panel::panel_for;
use crate::auth::ScopedRole;
use crate::auth::{hashing, password_rules, sessions, store, throttle, Principal};
use crate::config::{Config, Unusable};
use crate::images::{self, ImageError, ImageKind};
use crate::invitation_mail;
use crate::language::{self, Language};
use crate::mail_command::send_to_me;
use crate::mail_settings::{self, MailChange, SetError as MailSetError};
use crate::mcp;
use crate::mcp_limit::Limiter;
use crate::mcp_settings::{self, ChangeError, McpSettings, McpSettingsChange};
use crate::settings::{self, SetError};
use crate::theme::{self, Part, Theme, ThemeChange, ThemeError};
use crate::PanelLayout;
use routes::Routes;
use skali_module_api::{Mailer, Module};

mod error;
mod routes;

pub use error::ApiError;
use routes::add_notes;
pub(crate) use routes::{context, may, system_context, tool_context, NoContext};
pub use routes::{Declared, RouteRule};

/// What every request handler can reach.
#[derive(Clone)]
pub struct AppState {
    pub modules: Arc<Vec<Module>>,
    /// The panel config of the build.
    pub layout: Arc<PanelLayout>,
    pub pool: PgPool,
    pub config: Config,
    /// What sends the mails of modules.
    pub mailer: Arc<dyn Mailer>,
    /// The mail settings and the key of the deployment.
    pub(crate) mail: mail_settings::Deployment,
}

pub fn router(state: AppState) -> Router {
    routes(state.clone())
        .into_router()
        .layer(middleware::from_fn_with_state(
            state.config.clone(),
            csrf::same_origin,
        ))
        // Outside the check above: an MCP client sends no Origin, so /mcp
        // checks the one there is itself
        .route(
            "/mcp",
            any(mcp::serve).layer(Extension(Arc::new(Limiter::default()))),
        )
        .with_state(state)
}

/// Every route: the platform's own, then each module's under
/// `/api/modules/<id>`, guarded by the permission the route names.
fn routes(state: AppState) -> Routes {
    let modules = state.modules.clone();
    let mut routes = platform_routes(Routes::new(state));
    for module in modules.iter() {
        for route in &module.routes {
            routes = routes.module(&module.id, &route.path, route.handler(), &route.permission);
        }
    }
    routes
}

/// The platform's own routes and their rules, for `describe`.
pub fn platform_route_list() -> Vec<Declared> {
    platform_routes(Routes::listing()).declared().to_vec()
}

/// Every route of the platform with the rule that says who may call it.
fn platform_routes(routes: Routes) -> Routes {
    routes
        .get("/api/healthz", healthz, RouteRule::Public)
        .get("/api/panel", panel, RouteRule::Public)
        .get("/api/theme", get_theme, RouteRule::Public)
        .patch("/api/admin/theme", change_theme, RouteRule::Admin)
        .delete("/api/admin/theme", reset_theme, RouteRule::Admin)
        .get("/api/admin/theme/undo", get_theme_undo, RouteRule::Admin)
        .post("/api/admin/theme/undo", undo_theme, RouteRule::Admin)
        .put("/api/admin/theme/logo", set_logo, RouteRule::Admin)
        .delete("/api/admin/theme/logo", remove_logo, RouteRule::Admin)
        .get("/api/images/logo", get_logo, RouteRule::Public)
        .put(
            "/api/admin/theme/background-image",
            // axum's own limit for a body is below the background's
            set_background_image.layer(DefaultBodyLimit::max(
                ImageKind::Background.max_bytes() + 1024,
            )),
            RouteRule::Admin,
        )
        .delete(
            "/api/admin/theme/background-image",
            remove_background_image,
            RouteRule::Admin,
        )
        .get(
            "/api/images/background",
            get_background_image,
            RouteRule::Public,
        )
        .get("/api/admin/mcp", get_mcp_settings, RouteRule::Admin)
        .patch("/api/admin/mcp", change_mcp_settings, RouteRule::Admin)
        .get("/api/admin/settings", get_settings, RouteRule::Admin)
        .put("/api/admin/settings", set_settings, RouteRule::Admin)
        .get("/api/admin/mail", get_mail, RouteRule::Admin)
        .put("/api/admin/mail", set_mail, RouteRule::Admin)
        .post("/api/admin/mail/test", send_to_me, RouteRule::Admin)
        .get("/api/me", me, RouteRule::LoggedIn)
        .post("/api/auth/login", login, RouteRule::Public)
        .post("/api/auth/links/redeem", redeem_link, RouteRule::Public)
        .post("/api/auth/logout", logout, RouteRule::LoggedIn)
        .get("/api/me/sessions", my_sessions, RouteRule::LoggedIn)
        .delete("/api/me/sessions/{id}", end_my_session, RouteRule::LoggedIn)
        .post("/api/me/password", change_password, RouteRule::LoggedIn)
        .get("/api/admin/audit", audit_log, RouteRule::Admin)
        .post("/api/admin/users", invite_user, RouteRule::Admin)
        .get("/api/admin/users", list_users, RouteRule::Admin)
        .post(
            "/api/admin/users/registered",
            register_user,
            RouteRule::Admin,
        )
        .put(
            "/api/admin/users/{id}/email",
            set_user_address,
            RouteRule::Admin,
        )
        .delete(
            "/api/admin/users/{id}/email",
            remove_user_address,
            RouteRule::Admin,
        )
        .get("/api/admin/users/{id}/tiles", user_tiles, RouteRule::Admin)
        .delete("/api/admin/users/{id}", delete_user, RouteRule::Admin)
        .post(
            "/api/admin/users/{id}/password-link",
            make_password_link,
            RouteRule::Admin,
        )
        .post(
            "/api/admin/users/{id}/disable",
            disable_user,
            RouteRule::Admin,
        )
        .post(
            "/api/admin/users/{id}/enable",
            enable_user,
            RouteRule::Admin,
        )
        .post(
            "/api/admin/users/{id}/logout-everywhere",
            logout_user_everywhere,
            RouteRule::Admin,
        )
        .post("/api/admin/users/{id}/admin", make_admin, RouteRule::Admin)
        .delete(
            "/api/admin/users/{id}/admin",
            revoke_admin,
            RouteRule::Admin,
        )
        .post("/api/admin/tiles/{id}/grants", grant_tile, RouteRule::Admin)
        .delete(
            "/api/admin/tiles/{id}/grants/{kind}",
            revoke_tile,
            RouteRule::Admin,
        )
        .delete(
            "/api/admin/tiles/{id}/grants/group/{name}",
            revoke_group_grant,
            RouteRule::Admin,
        )
        .delete(
            "/api/admin/tiles/{id}/grants/user/{user}",
            revoke_user_grant,
            RouteRule::Admin,
        )
        .get("/api/admin/tiles", list_tiles, RouteRule::Admin)
        .patch("/api/admin/tiles/{id}", change_tile, RouteRule::Admin)
        .get("/api/admin/roles", list_roles, RouteRule::Admin)
        .post(
            "/api/admin/users/{id}/scoped-roles",
            assign_scoped_role,
            RouteRule::Admin,
        )
        .delete(
            "/api/admin/users/{id}/scoped-roles",
            remove_scoped_role,
            RouteRule::Admin,
        )
        .get("/api/admin/groups", list_groups, RouteRule::Admin)
        .post("/api/admin/groups", create_group, RouteRule::Admin)
        .patch("/api/admin/groups/{name}", rename_group, RouteRule::Admin)
        .delete("/api/admin/groups/{name}", remove_group, RouteRule::Admin)
        .put(
            "/api/admin/groups/{name}/members/{user_id}",
            add_member,
            RouteRule::Admin,
        )
        .delete(
            "/api/admin/groups/{name}/members/{user_id}",
            remove_member,
            RouteRule::Admin,
        )
}

#[derive(Deserialize)]
struct GrantBody {
    kind: GrantKind,
    group: Option<String>,
    user: Option<store::UserId>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum GrantKind {
    Group,
    User,
    LoggedIn,
    Public,
}

impl GrantBody {
    fn grant(self) -> Option<Grant> {
        match self.kind {
            GrantKind::Group => self.group.map(Grant::Group),
            GrantKind::User => self.user.map(Grant::User),
            GrantKind::LoggedIn => Some(Grant::LoggedIn),
            GrantKind::Public => Some(Grant::Public),
        }
    }
}

fn tile_grant_response(result: Result<(), TileGrantError>, success: StatusCode) -> Response {
    match result {
        Ok(()) => success.into_response(),
        Err(TileGrantError::TileNotPublic) => ApiError::tile_not_public().into_response(),
        Err(TileGrantError::NotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(TileGrantError::Database(error)) => {
            tracing::error!(%error, "could not change the tile grants");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn grant_tile(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(tile): Path<String>,
    Json(body): Json<GrantBody>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let Some(grant) = body.grant() else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result = admin::grant_tile(
        &state.pool,
        &state.modules,
        admin.id,
        &tile,
        &grant,
        Some(ip),
    )
    .await;
    tile_grant_response(result, StatusCode::NO_CONTENT)
}

async fn revoke_tile(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path((tile, kind)): Path<(String, Grant)>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result = admin::revoke_tile(&state.pool, admin.id, &tile, &kind, Some(ip)).await;
    tile_grant_response(result, StatusCode::NO_CONTENT)
}

async fn revoke_group_grant(
    state: State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path((tile, name)): Path<(String, String)>,
) -> Response {
    revoke_tile(
        state,
        peer,
        headers,
        principal,
        Path((tile, Grant::Group(name))),
    )
    .await
}

async fn revoke_user_grant(
    state: State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path((tile, user)): Path<(String, store::UserId)>,
) -> Response {
    revoke_tile(
        state,
        peer,
        headers,
        principal,
        Path((tile, Grant::User(user))),
    )
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TileBody {
    enabled: Option<bool>,
}

async fn change_tile(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(tile): Path<String>,
    Json(body): Json<TileBody>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result = match body.enabled {
        Some(enabled) => {
            admin::change_tile(
                &state.pool,
                &state.modules,
                admin.id,
                &tile,
                enabled,
                Some(ip),
            )
            .await
        }
        None => Ok(()),
    };
    tile_grant_response(result, StatusCode::NO_CONTENT)
}

async fn list_tiles(State(state): State<AppState>) -> Response {
    let answer = async {
        let language = language::in_force(&state.pool, &state.layout).await?;
        admin::list_tiles(&state.pool, &state.modules, &state.layout, Some(language)).await
    };
    match answer.await {
        Ok(tiles) => Json(serde_json::json!({ "tiles": tiles })).into_response(),
        Err(error) => {
            tracing::error!(%error, "could not list the tiles");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The settings as the admin page shows them, with what an empty field
/// stands for and the address a client is given.
#[derive(serde::Serialize)]
struct McpAnswer {
    #[serde(flatten)]
    settings: McpSettings,
    default_name: String,
    default_instructions: String,
    address: String,
}

async fn get_mcp_settings(State(state): State<AppState>) -> Response {
    match mcp_settings::load(&state.pool).await {
        Ok(settings) => {
            let name = settings.effective_name(&state.layout);
            Json(McpAnswer {
                default_instructions: mcp_settings::default_instructions(name),
                default_name: state.layout.name.clone(),
                address: format!("{}/mcp", state.config.public_url.trim_end_matches('/')),
                settings,
            })
            .into_response()
        }
        Err(error) => {
            tracing::error!(%error, "could not load the MCP settings");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn change_mcp_settings(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Json(body): Json<McpSettingsChange>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match mcp_settings::change(&state.pool, admin.id, &body, Some(ip)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(ChangeError::RequestsPerMinuteOutOfRange) => {
            ApiError::invalid_requests_per_minute().into_response()
        }
        Err(ChangeError::Database(error)) => {
            tracing::error!(%error, "could not change the MCP settings");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn get_settings(State(state): State<AppState>) -> Response {
    match settings::load(&state.pool, &state.layout).await {
        Ok(settings) => Json(settings).into_response(),
        Err(error) => {
            tracing::error!(%error, "could not load the general settings");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsChange {
    /// What is left out stays as it is.
    timezone: Option<String>,
    language: Option<String>,
}

async fn set_settings(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Json(body): Json<SettingsChange>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    // Read before anything is stored, so that a refused change stores nothing
    let language = match body.language.as_deref() {
        Some(code) => match Language::from_code(code) {
            Some(language) => Some(language),
            None => return ApiError::language_unknown().into_response(),
        },
        None => None,
    };
    if let Some(timezone) = &body.timezone {
        match settings::set_timezone(&state.pool, admin.id, timezone, Some(ip)).await {
            Ok(()) => {}
            Err(SetError::TimezoneUnknown) => return ApiError::timezone_unknown().into_response(),
            Err(SetError::Database(error)) => {
                tracing::error!(%error, "could not set the timezone");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        }
    }
    if let Some(language) = language {
        if let Err(error) = settings::set_language(&state.pool, admin.id, language, Some(ip)).await
        {
            tracing::error!(%error, "could not set the language");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn get_mail(State(state): State<AppState>) -> Response {
    match mail_settings::view(&state.pool, &state.mail).await {
        Ok(mail) => Json(mail).into_response(),
        Err(error) => {
            tracing::error!(%error, "could not load the mail settings");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// Stores all the settings at once. A password that is left out, or empty,
/// is not typed: the stored one is kept if it is for the same server.
async fn set_mail(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Json(mut change): Json<MailChange>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    change.password = change.password.filter(|password| !password.is_empty());
    match mail_settings::set(&state.pool, &state.mail, admin.id, &change, Some(ip)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(MailSetError::DeploymentInForce) => ApiError::mail_set_by_deployment().into_response(),
        Err(MailSetError::Invalid(why)) => {
            let reason = match why {
                Unusable::NoHost => "mail_no_host",
                Unusable::NoSender => "mail_no_sender",
                Unusable::NoHostNorSender => "mail_no_host_nor_sender",
                Unusable::BadSender => "mail_bad_sender",
                Unusable::NoPassword => "mail_no_password",
                Unusable::NoUser => "mail_no_user",
                Unusable::UnencryptedLogin => "mail_unencrypted_login",
                Unusable::UnknownTls => "mail_unknown_tls",
            };
            ApiError::mail_refused(reason).into_response()
        }
        Err(MailSetError::NoKey) => ApiError::mail_refused("mail_no_key").into_response(),
        Err(MailSetError::Database(error)) => {
            tracing::error!(%error, "could not set the mail settings");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// What every page reads before it is drawn: the theme, and the language.
#[derive(Serialize)]
struct PublicTheme {
    #[serde(flatten)]
    theme: Theme,
    language: Language,
}

async fn get_theme(State(state): State<AppState>) -> Response {
    let answer = async {
        Ok::<_, sqlx::Error>(PublicTheme {
            theme: theme::load(&state.pool).await?,
            language: language::in_force(&state.pool, &state.layout).await?,
        })
    };
    match answer.await {
        Ok(answer) => Json(answer).into_response(),
        Err(error) => {
            tracing::error!(%error, "could not load the theme");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn change_theme(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Json(body): Json<ThemeChange>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match theme::change(&state.pool, admin.id, &body, Some(ip)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(ThemeError::InvalidColour(part)) => ApiError::invalid_colour(match part {
            Part::Hero => "invalid_colour_hero",
            Part::Accent => "invalid_colour_accent",
            Part::Primary => "invalid_colour_primary",
            Part::Secondary => "invalid_colour_secondary",
            Part::Page => "invalid_colour_page",
        })
        .into_response(),
        Err(ThemeError::LowContrast(part)) => ApiError::low_contrast(match part {
            Part::Hero => "low_contrast_hero",
            Part::Accent => "low_contrast_accent",
            Part::Primary => "low_contrast_primary",
            Part::Secondary => "low_contrast_secondary",
            Part::Page => "low_contrast_page",
        })
        .into_response(),
        Err(ThemeError::AccentOnHero) => {
            ApiError::low_contrast("low_contrast_accent_on_hero").into_response()
        }
        Err(ThemeError::NoBackgroundImage) => ApiError::no_background_image().into_response(),
        // Only an undo says this
        Err(ThemeError::NothingToUndo) => ApiError::nothing_to_undo().into_response(),
        Err(ThemeError::Database(error)) => {
            tracing::error!(%error, "could not change the theme");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn reset_theme(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match theme::reset(&state.pool, admin.id, Some(ip)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => {
            tracing::error!(%error, "could not reset the theme");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// Whether there are earlier colours to bring back.
async fn get_theme_undo(State(state): State<AppState>) -> Response {
    match theme::can_undo(&state.pool).await {
        Ok(available) => Json(serde_json::json!({ "available": available })).into_response(),
        Err(error) => {
            tracing::error!(%error, "could not look for colours to bring back");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn undo_theme(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match theme::undo(&state.pool, admin.id, Some(ip)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(ThemeError::NothingToUndo) => ApiError::nothing_to_undo().into_response(),
        Err(error) => {
            tracing::error!(?error, "could not undo the change of the theme");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn set_logo(
    state: State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    set_image(ImageKind::Logo, state, peer, headers, principal, body).await
}

async fn set_background_image(
    state: State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    let kind = ImageKind::Background;
    set_image(kind, state, peer, headers, principal, body).await
}

async fn set_image(
    kind: ImageKind,
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let bytes = match body {
        Ok(bytes) => bytes,
        // Over the route's limit for a body, which is not below the image's
        Err(rejection) if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return ApiError::image_too_large().into_response()
        }
        Err(rejection) => return rejection.into_response(),
    };
    match images::set(&state.pool, kind, admin.id, &bytes, Some(ip)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(ImageError::TooLarge) => ApiError::image_too_large().into_response(),
        Err(ImageError::UnsupportedType) => ApiError::unsupported_image().into_response(),
        Err(ImageError::Database(error)) => {
            tracing::error!(%error, "could not store the image");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn remove_logo(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match images::remove(&state.pool, ImageKind::Logo, admin.id, Some(ip)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => {
            tracing::error!(%error, "could not remove the logo");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn remove_background_image(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match theme::remove_background(&state.pool, admin.id, Some(ip)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => {
            tracing::error!(%error, "could not remove the background image");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn get_logo(state: State<AppState>) -> Response {
    get_image(ImageKind::Logo, state).await
}

async fn get_background_image(state: State<AppState>) -> Response {
    get_image(ImageKind::Background, state).await
}

/// The theme names an image with its version, so it may be kept for good.
async fn get_image(kind: ImageKind, State(state): State<AppState>) -> Response {
    match images::load(&state.pool, kind).await {
        Ok(Some(image)) => (
            [
                (header::CONTENT_TYPE, image.content_type.as_str()),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            image.bytes,
        )
            .into_response(),
        Ok(None) => ApiError::not_found().into_response(),
        Err(error) => {
            tracing::error!(%error, "could not load the image");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn list_roles(State(state): State<AppState>) -> Response {
    Json(serde_json::json!({ "modules": admin::declared_roles(&state.modules) })).into_response()
}

fn scoped_role_response(result: Result<(), admin::ScopedRoleError>) -> Response {
    match result {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(admin::ScopedRoleError::NotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(admin::ScopedRoleError::UnknownRole) => ApiError::unknown_role().into_response(),
        Err(admin::ScopedRoleError::UnknownScopeType) => {
            ApiError::unknown_scope_type().into_response()
        }
        Err(admin::ScopedRoleError::Database(error)) => {
            tracing::error!(%error, "could not change the scoped role");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn assign_scoped_role(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(user): Path<store::UserId>,
    Json(body): Json<ScopedRole>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result =
        admin::assign_scoped_role(&state.pool, &state.modules, admin.id, user, &body, Some(ip))
            .await;
    scoped_role_response(result)
}

async fn remove_scoped_role(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(user): Path<store::UserId>,
    Json(body): Json<ScopedRole>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result = admin::remove_scoped_role(&state.pool, admin.id, user, &body, Some(ip)).await;
    scoped_role_response(result)
}

async fn list_groups(State(state): State<AppState>) -> Response {
    match store::list_groups(&state.pool, &state.modules).await {
        Ok(groups) => Json(serde_json::json!({ "groups": groups })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn group_response(result: Result<(), GroupError>, success: StatusCode) -> Response {
    match result {
        Ok(()) => success.into_response(),
        Err(GroupError::InvalidName) => ApiError::invalid_name().into_response(),
        Err(GroupError::Reserved) => ApiError::reserved_name().into_response(),
        Err(GroupError::NameTaken) => ApiError::name_taken().into_response(),
        Err(GroupError::NotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(GroupError::Database(error)) => {
            tracing::error!(%error, "could not change the group");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(Deserialize)]
struct NewGroup {
    name: String,
    title: Option<String>,
}

async fn create_group(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Json(body): Json<NewGroup>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result = admin::create_group(
        &state.pool,
        admin.id,
        &body.name,
        body.title.as_deref(),
        Some(ip),
    )
    .await;
    group_response(result, StatusCode::CREATED)
}

#[derive(Deserialize)]
struct GroupRename {
    name: String,
}

async fn rename_group(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(name): Path<String>,
    Json(body): Json<GroupRename>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result = admin::rename_group(&state.pool, admin.id, &name, &body.name, Some(ip)).await;
    group_response(result, StatusCode::NO_CONTENT)
}

async fn remove_group(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(name): Path<String>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result = admin::remove_group(&state.pool, admin.id, &name, Some(ip)).await;
    group_response(result, StatusCode::NO_CONTENT)
}

async fn add_member(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path((name, user)): Path<(String, store::UserId)>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result = admin::add_member(&state.pool, admin.id, &name, user, Some(ip)).await;
    group_response(result, StatusCode::NO_CONTENT)
}

async fn remove_member(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path((name, user)): Path<(String, store::UserId)>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let result = admin::remove_member(&state.pool, admin.id, &name, user, Some(ip)).await;
    group_response(result, StatusCode::NO_CONTENT)
}

async fn list_users(State(state): State<AppState>) -> Response {
    match store::list_users(&state.pool).await {
        Ok(users) => Json(serde_json::json!({ "users": users })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn user_tiles(State(state): State<AppState>, Path(user): Path<store::UserId>) -> Response {
    let answer = async {
        let language = language::in_force(&state.pool, &state.layout).await?;
        admin::user_tiles(&state.pool, &state.modules, &state.layout, user, language).await
    };
    match answer.await {
        Ok(Some(tiles)) => Json(tiles).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!(%error, "could not list the user's tiles");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(Deserialize)]
struct InviteUser {
    email: String,
    name: Option<String>,
}

async fn invite_user(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Json(body): Json<InviteUser>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match admin::invite(
        &state.pool,
        admin.id,
        &body.email,
        body.name.as_deref(),
        &state.config.public_url,
        Some(ip),
        Utc::now(),
    )
    .await
    {
        Ok(invitation) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "user": invitation.user, "link": invitation.link })),
        )
            .into_response(),
        Err(InviteError::EmailTaken) => ApiError::email_taken().into_response(),
        Err(InviteError::Database(error)) => {
            tracing::error!(%error, "could not invite the user");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(Deserialize)]
struct RegisterUser {
    name: String,
}

async fn register_user(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Json(body): Json<RegisterUser>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match admin::register(&state.pool, admin.id, &body.name, Some(ip)).await {
        Ok(user) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "user": user })),
        )
            .into_response(),
        Err(RegisterError::NameRequired) => ApiError::name_required().into_response(),
        Err(RegisterError::Database(error)) => {
            tracing::error!(%error, "could not register the user");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(Deserialize)]
struct Address {
    email: String,
}

async fn set_user_address(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(user): Path<store::UserId>,
    Json(body): Json<Address>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let added = admin::set_address(
        &state.pool,
        admin.id,
        user,
        &body.email,
        &state.config.public_url,
        Some(ip),
        Utc::now(),
    )
    .await;
    match added {
        Ok(invitation) => {
            let user = invitation.user;
            let to = user.email.as_deref().unwrap_or_default();
            let mail =
                invitation_mail::send(&state, to, &user.display_name, &invitation.link).await;
            Json(serde_json::json!({ "user": user, "link": invitation.link, "mail": mail }))
                .into_response()
        }
        Err(error) => address_refusal(error),
    }
}

async fn remove_user_address(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(user): Path<store::UserId>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match admin::remove_address(&state.pool, admin.id, user, Some(ip)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => address_refusal(error),
    }
}

fn address_refusal(error: AddressError) -> Response {
    use store::AddressError as Refused;
    match error {
        AddressError::Invalid => ApiError::invalid_email().into_response(),
        AddressError::Store(Refused::NotFound) => StatusCode::NOT_FOUND.into_response(),
        AddressError::Store(Refused::Fixed) => ApiError::address_fixed().into_response(),
        AddressError::Store(Refused::Registered) => ApiError::registered().into_response(),
        AddressError::Store(Refused::Taken) => ApiError::email_taken().into_response(),
        AddressError::Store(Refused::AdminNeedsAddress) => {
            ApiError::admin_needs_address().into_response()
        }
        AddressError::Store(Refused::Database(error)) => {
            tracing::error!(%error, "could not change the address of the user");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn disable_user(
    state: State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    user: Path<store::UserId>,
) -> Response {
    change_status(
        state,
        peer,
        headers,
        principal,
        user,
        store::Status::Disabled,
    )
    .await
}

async fn enable_user(
    state: State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    user: Path<store::UserId>,
) -> Response {
    change_status(state, peer, headers, principal, user, store::Status::Active).await
}

async fn change_status(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(user): Path<store::UserId>,
    status: store::Status,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match admin::set_status(&state.pool, admin.id, user, status, Some(ip), Utc::now()).await {
        Ok(change) => change_response(change),
        Err(error) => {
            tracing::error!(%error, "could not change the status of the user");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn make_admin(
    state: State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    user: Path<store::UserId>,
) -> Response {
    change_admin(state, peer, headers, principal, user, true).await
}

async fn revoke_admin(
    state: State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    user: Path<store::UserId>,
) -> Response {
    change_admin(state, peer, headers, principal, user, false).await
}

async fn change_admin(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(user): Path<store::UserId>,
    is_admin: bool,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match admin::set_admin(&state.pool, admin.id, user, is_admin, Some(ip)).await {
        Ok(change) => change_response(change),
        Err(error) => {
            tracing::error!(%error, "could not change the admin flag of the user");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

fn change_response(change: store::Change) -> Response {
    match change {
        store::Change::Done => StatusCode::NO_CONTENT.into_response(),
        store::Change::NotFound => StatusCode::NOT_FOUND.into_response(),
        store::Change::LastAdmin => ApiError::last_admin().into_response(),
        store::Change::Registered => ApiError::registered().into_response(),
    }
}

async fn delete_user(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(user): Path<store::UserId>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match admin::delete_user(&state.pool, &state.modules, admin.id, user, Some(ip)).await {
        Ok(store::Erasure::Done) => StatusCode::NO_CONTENT.into_response(),
        Ok(store::Erasure::NotFound) => StatusCode::NOT_FOUND.into_response(),
        Ok(store::Erasure::LastAdmin) => ApiError::last_admin().into_response(),
        Ok(store::Erasure::OwnAccount) => ApiError::own_account().into_response(),
        Ok(store::Erasure::ModuleFailed(module)) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "reason": "module_failed", "module": module })),
        )
            .into_response(),
        Err(error) => {
            tracing::error!(%error, "could not delete the user");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn logout_user_everywhere(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(user): Path<store::UserId>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match admin::logout_everywhere(&state.pool, admin.id, user, Some(ip), Utc::now()).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!(%error, "could not log the user out");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn make_password_link(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
    Path(user): Path<store::UserId>,
) -> Response {
    let Principal::User(admin) = principal else {
        return ApiError::login_required().into_response();
    };
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    match admin::password_link(
        &state.pool,
        admin.id,
        user,
        &state.config.public_url,
        Some(ip),
        Utc::now(),
    )
    .await
    {
        Ok(PasswordLink::Issued(link)) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "link": link })),
        )
            .into_response(),
        Ok(PasswordLink::NotFound) => StatusCode::NOT_FOUND.into_response(),
        Ok(PasswordLink::Registered) => ApiError::registered().into_response(),
        Err(error) => {
            tracing::error!(%error, "could not make a password link");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(Deserialize)]
struct AuditQuery {
    user: Option<String>,
    action: Option<String>,
    before: Option<i64>,
    limit: Option<i64>,
}

/// Entries per page when the request names no limit, and the most it may ask for.
const AUDIT_PAGE: i64 = 50;
const AUDIT_MAX_PAGE: i64 = 200;

async fn audit_log(
    State(state): State<AppState>,
    axum::extract::Query(query): axum::extract::Query<AuditQuery>,
) -> Response {
    let filter = audit::Filter {
        user: query.user,
        action: query.action,
        before: query.before,
        limit: query.limit.unwrap_or(AUDIT_PAGE).clamp(1, AUDIT_MAX_PAGE),
    };
    match audit::list(&state.pool, &filter).await {
        Ok(entries) => Json(serde_json::json!({ "entries": entries })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[derive(Deserialize)]
struct ChangePassword {
    current: String,
    new: String,
}

async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    principal: Principal,
    Json(body): Json<ChangePassword>,
) -> Response {
    let (Principal::User(user), Some(cookie)) = (principal, session_cookie(&headers)) else {
        return ApiError::login_required().into_response();
    };
    let stored = match store::find_by_email(&state.pool, &user.email).await {
        Ok(account) => account.and_then(|a| a.password_hash),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if !hashing::verify(&body.current, stored.as_deref()) {
        return ApiError::invalid_credentials().into_response();
    }
    if let Err(weakness) = password_rules::check(&body.new, &user.email) {
        return ApiError::weak_password(weakness).into_response();
    }
    let hash = hashing::hash(&body.new);
    if store::set_password_hash(&state.pool, user.id, &hash)
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    match sessions::end_all_except(
        &state.pool,
        user.id,
        &links::hash_secret(cookie),
        Utc::now(),
    )
    .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn end_my_session(
    State(state): State<AppState>,
    principal: Principal,
    Path(handle): Path<String>,
) -> StatusCode {
    let Principal::User(user) = principal else {
        return StatusCode::UNAUTHORIZED;
    };
    match sessions::end_own(&state.pool, user.id, &handle, Utc::now()).await {
        Ok(true) => StatusCode::NO_CONTENT,
        Ok(false) => StatusCode::NOT_FOUND,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

async fn my_sessions(
    State(state): State<AppState>,
    headers: HeaderMap,
    principal: Principal,
) -> Response {
    let (Principal::User(user), Some(cookie)) = (principal, session_cookie(&headers)) else {
        return ApiError::login_required().into_response();
    };
    match sessions::list(&state.pool, user.id, cookie, Utc::now()).await {
        Ok(list) => Json(list).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn logout(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    principal: Principal,
) -> StatusCode {
    let Some(cookie) = session_cookie(&headers) else {
        return StatusCode::UNAUTHORIZED;
    };
    match sessions::end(&state.pool, cookie, Utc::now()).await {
        Ok(()) => {
            if let Principal::User(user) = principal {
                let peer =
                    peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
                let _ = audit::record(
                    &state.pool,
                    Actor::User(user.id),
                    "session.logged_out",
                    None,
                    serde_json::json!({}),
                    Some(state.config.client_ip(&headers, peer)),
                )
                .await;
            }
            StatusCode::NO_CONTENT
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

async fn me(principal: Principal) -> Response {
    match principal {
        Principal::User(user) => Json(user).into_response(),
        Principal::Anonymous => StatusCode::UNAUTHORIZED.into_response(),
    }
}

#[derive(Deserialize)]
struct Login {
    email: String,
    password: String,
    #[serde(default)]
    stay_logged_in: bool,
}

async fn login(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Json(body): Json<Login>,
) -> Response {
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    let account_key = store::normalise_email(&body.email);
    if let Err(wait) = throttle::check(&state.pool, &account_key, ip, Utc::now()).await {
        return too_many_attempts(wait);
    }
    let account = match store::find_by_email(&state.pool, &body.email).await {
        Ok(account) => account,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let stored = account.as_ref().and_then(|a| a.password_hash.as_deref());
    let verified = hashing::verify(&body.password, stored);
    let _ = throttle::record(
        &state.pool,
        &account_key,
        ip,
        verified && account.is_some(),
        Utc::now(),
    )
    .await;
    let (actor, action) = match (verified, &account) {
        (true, Some(account)) => (Actor::User(account.id), "login.succeeded"),
        (_, Some(account)) => (Actor::User(account.id), "login.failed"),
        _ => (Actor::Anonymous, "login.failed"),
    };
    let _ = audit::record(
        &state.pool,
        actor,
        action,
        None,
        serde_json::json!({ "email": account_key }),
        Some(ip),
    )
    .await;
    if let (true, Some(account)) = (verified, &account) {
        let _ = store::record_login(&state.pool, account.id, Utc::now()).await;
        let user_agent = headers
            .get(header::USER_AGENT)
            .and_then(|value| value.to_str().ok());
        let session = match sessions::create(
            &state.pool,
            account.id,
            body.stay_logged_in,
            user_agent,
            Some(&ip.to_string()),
            Utc::now(),
        )
        .await
        {
            Ok(session) => session,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
        let secure = if state.config.cookie_secure() {
            "; Secure"
        } else {
            ""
        };
        let max_age = if body.stay_logged_in {
            format!("; Max-Age={}", sessions::STAY_LOGGED_IN.num_seconds())
        } else {
            String::new()
        };
        (
            StatusCode::OK,
            [(
                header::SET_COOKIE,
                format!(
                    "{}={session}; Path=/; HttpOnly; SameSite=Lax{max_age}{secure}",
                    sessions::COOKIE
                ),
            )],
        )
            .into_response()
    } else {
        invalid_credentials()
    }
}

fn too_many_attempts(wait: chrono::Duration) -> Response {
    let seconds = (wait.num_milliseconds() + 999) / 1000;
    (
        StatusCode::TOO_MANY_REQUESTS,
        [(header::RETRY_AFTER, seconds.max(1).to_string())],
        Json(serde_json::json!({ "reason": "too_many_attempts" })),
    )
        .into_response()
}

fn invalid_credentials() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "reason": "invalid_credentials" })),
    )
        .into_response()
}

#[derive(Deserialize)]
struct Redeem {
    secret: String,
    password: String,
}

async fn redeem_link(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Json(body): Json<Redeem>,
) -> Response {
    let peer = peer.map_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)), |info| info.0 .0);
    let ip = state.config.client_ip(&headers, peer);
    // An unknown secret has no purpose; redeeming it as any answers Unknown
    let purpose = links::purpose_of(&state.pool, &body.secret)
        .await
        .unwrap_or(Purpose::Setup);
    if let Some(email) = links::pending_owner_email(&state.pool, &body.secret, purpose).await {
        if let Err(weakness) = password_rules::check(&body.password, &email) {
            return ApiError::weak_password(weakness).into_response();
        }
    }
    match links::redeem(&state.pool, &body.secret, purpose, Utc::now()).await {
        Ok(user) => {
            let _ = audit::record(
                &state.pool,
                Actor::User(user),
                "link.redeemed",
                Some(("user", &user.to_string())),
                serde_json::json!({ "purpose": purpose.name() }),
                Some(ip),
            )
            .await;
            let saved =
                store::set_password_hash(&state.pool, user, &hashing::hash(&body.password)).await;
            let ended = if purpose == Purpose::Password {
                sessions::end_all(&state.pool, user, Utc::now()).await
            } else {
                Ok(())
            };
            match saved
                .and(store::activate(&state.pool, user).await)
                .and(ended)
            {
                Ok(()) => StatusCode::NO_CONTENT,
                Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
            }
        }
        Err(error) => {
            let reason = match error {
                links::RedeemError::Expired => "expired",
                links::RedeemError::AlreadyUsed => "used",
                links::RedeemError::Unknown => "unknown",
                links::RedeemError::Database => "error",
            };
            let _ = audit::record(
                &state.pool,
                Actor::Anonymous,
                "link.refused",
                None,
                serde_json::json!({ "reason": reason }),
                Some(ip),
            )
            .await;
            if error != links::RedeemError::Database {
                return ApiError::link_refused(reason).into_response();
            }
            StatusCode::BAD_REQUEST
        }
    }
    .into_response()
}

async fn healthz() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn panel(State(state): State<AppState>, principal: Principal) -> Response {
    let read = async {
        let settings = store::load_tile_settings(&state.pool).await?;
        let language = language::in_force(&state.pool, &state.layout).await?;
        Ok::<_, sqlx::Error>((settings, language))
    };
    match read.await {
        Ok((settings, language)) => {
            let mut panel = panel_for(
                &principal,
                &state.modules,
                &state.layout,
                &settings,
                language,
            );
            add_notes(&state, &principal, &mut panel).await;
            Json(panel).into_response()
        }
        Err(error) => {
            tracing::error!(%error, "could not load the panel");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::extract::RawQuery;
    use axum::http::{Request, StatusCode};
    use serde_json::json;
    use skali_module_api::{
        Ctx, Migration, Permission, Refused, Route, Rule, ScopeType, Tile, Visibility,
    };
    use sqlx::Row;
    use tower::ServiceExt;

    mod holding_test;
    mod language_test;
    mod mail_test;
    mod note_test;
    mod registered_test;

    fn modules() -> Vec<Module> {
        vec![
            Module::new("hello")
                .tile(
                    Tile::new("hello")
                        .title("Hello")
                        .available_with("hello.read")
                        .route("/hello"),
                )
                .permissions([Permission::new("read", Rule::Public)]),
            Module::new("board")
                .tile(
                    Tile::new("board")
                        .title("Board")
                        .available_with("board.read")
                        .route("/board"),
                )
                .tile(
                    Tile::new("board-secret")
                        .available_with("board.secret")
                        .visibility(Visibility::Hidden)
                        .route("/board/secret"),
                )
                .permissions([
                    Permission::new("read", Rule::LoggedIn),
                    Permission::new("secret", Rule::role("board")),
                    Permission::new("coach", Rule::scoped("coach", "team")),
                ])
                .scope_types([ScopeType::new("team", "Team")]),
        ]
    }

    fn test_state(pool: PgPool) -> AppState {
        AppState {
            modules: Arc::new(modules()),
            layout: Arc::new(PanelLayout::of_all(&modules())),
            pool,
            config: Config {
                public_url: "http://localhost:8080".to_string(),
                environment: crate::config::Environment::Development,
                client_ip_header: None,
            },
            mailer: crate::mail::not_configured(),
            mail: Default::default(),
        }
    }

    /// A state whose database is never reached.
    fn offline_state() -> AppState {
        test_state(PgPool::connect_lazy("postgres://nobody@127.0.0.1:1/none").unwrap())
    }

    async fn get_json(path: &str) -> (StatusCode, serde_json::Value) {
        let response = router(offline_state())
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, json)
    }

    #[tokio::test]
    async fn every_route_of_the_router_has_a_declared_rule() {
        let state = offline_state();
        let routes = routes(state.clone());
        let declared = routes.declared().to_vec();
        assert!(!declared.is_empty());
        let router = routes.into_router().with_state(state);
        for route in declared {
            let request = Request::builder()
                .method(route.method.clone())
                .uri(route.path)
                .body(Body::empty())
                .unwrap();
            let status = router.clone().oneshot(request).await.unwrap().status();
            assert_ne!(
                status,
                StatusCode::NOT_FOUND,
                "{} is not served",
                route.path
            );
            assert_ne!(
                status,
                StatusCode::METHOD_NOT_ALLOWED,
                "{} {} is not served",
                route.method,
                route.path
            );
        }
    }

    #[tokio::test]
    async fn the_existing_routes_are_registered_with_their_rules() {
        let routes = routes(offline_state());
        let declared: Vec<(String, &str, RouteRule)> = routes
            .declared()
            .iter()
            .map(|r| (r.method.to_string(), r.path, r.rule))
            .collect();
        assert_eq!(
            declared,
            [
                ("GET".to_string(), "/api/healthz", RouteRule::Public),
                ("GET".to_string(), "/api/panel", RouteRule::Public),
                ("GET".to_string(), "/api/theme", RouteRule::Public),
                ("PATCH".to_string(), "/api/admin/theme", RouteRule::Admin),
                ("DELETE".to_string(), "/api/admin/theme", RouteRule::Admin),
                ("GET".to_string(), "/api/admin/theme/undo", RouteRule::Admin),
                (
                    "POST".to_string(),
                    "/api/admin/theme/undo",
                    RouteRule::Admin,
                ),
                ("PUT".to_string(), "/api/admin/theme/logo", RouteRule::Admin),
                (
                    "DELETE".to_string(),
                    "/api/admin/theme/logo",
                    RouteRule::Admin
                ),
                ("GET".to_string(), "/api/images/logo", RouteRule::Public),
                (
                    "PUT".to_string(),
                    "/api/admin/theme/background-image",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/theme/background-image",
                    RouteRule::Admin
                ),
                (
                    "GET".to_string(),
                    "/api/images/background",
                    RouteRule::Public
                ),
                ("GET".to_string(), "/api/admin/mcp", RouteRule::Admin),
                ("PATCH".to_string(), "/api/admin/mcp", RouteRule::Admin),
                ("GET".to_string(), "/api/admin/settings", RouteRule::Admin),
                ("PUT".to_string(), "/api/admin/settings", RouteRule::Admin),
                ("GET".to_string(), "/api/admin/mail", RouteRule::Admin),
                ("PUT".to_string(), "/api/admin/mail", RouteRule::Admin),
                ("POST".to_string(), "/api/admin/mail/test", RouteRule::Admin),
                ("GET".to_string(), "/api/me", RouteRule::LoggedIn),
                ("POST".to_string(), "/api/auth/login", RouteRule::Public),
                (
                    "POST".to_string(),
                    "/api/auth/links/redeem",
                    RouteRule::Public
                ),
                ("POST".to_string(), "/api/auth/logout", RouteRule::LoggedIn),
                ("GET".to_string(), "/api/me/sessions", RouteRule::LoggedIn),
                (
                    "DELETE".to_string(),
                    "/api/me/sessions/{id}",
                    RouteRule::LoggedIn
                ),
                ("POST".to_string(), "/api/me/password", RouteRule::LoggedIn),
                ("GET".to_string(), "/api/admin/audit", RouteRule::Admin),
                ("POST".to_string(), "/api/admin/users", RouteRule::Admin),
                ("GET".to_string(), "/api/admin/users", RouteRule::Admin),
                (
                    "POST".to_string(),
                    "/api/admin/users/registered",
                    RouteRule::Admin
                ),
                (
                    "PUT".to_string(),
                    "/api/admin/users/{id}/email",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/users/{id}/email",
                    RouteRule::Admin
                ),
                (
                    "GET".to_string(),
                    "/api/admin/users/{id}/tiles",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/users/{id}",
                    RouteRule::Admin
                ),
                (
                    "POST".to_string(),
                    "/api/admin/users/{id}/password-link",
                    RouteRule::Admin
                ),
                (
                    "POST".to_string(),
                    "/api/admin/users/{id}/disable",
                    RouteRule::Admin
                ),
                (
                    "POST".to_string(),
                    "/api/admin/users/{id}/enable",
                    RouteRule::Admin
                ),
                (
                    "POST".to_string(),
                    "/api/admin/users/{id}/logout-everywhere",
                    RouteRule::Admin
                ),
                (
                    "POST".to_string(),
                    "/api/admin/users/{id}/admin",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/users/{id}/admin",
                    RouteRule::Admin
                ),
                (
                    "POST".to_string(),
                    "/api/admin/tiles/{id}/grants",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/tiles/{id}/grants/{kind}",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/tiles/{id}/grants/group/{name}",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/tiles/{id}/grants/user/{user}",
                    RouteRule::Admin
                ),
                ("GET".to_string(), "/api/admin/tiles", RouteRule::Admin),
                (
                    "PATCH".to_string(),
                    "/api/admin/tiles/{id}",
                    RouteRule::Admin
                ),
                ("GET".to_string(), "/api/admin/roles", RouteRule::Admin),
                (
                    "POST".to_string(),
                    "/api/admin/users/{id}/scoped-roles",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/users/{id}/scoped-roles",
                    RouteRule::Admin
                ),
                ("GET".to_string(), "/api/admin/groups", RouteRule::Admin),
                ("POST".to_string(), "/api/admin/groups", RouteRule::Admin),
                (
                    "PATCH".to_string(),
                    "/api/admin/groups/{name}",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/groups/{name}",
                    RouteRule::Admin
                ),
                (
                    "PUT".to_string(),
                    "/api/admin/groups/{name}/members/{user_id}",
                    RouteRule::Admin
                ),
                (
                    "DELETE".to_string(),
                    "/api/admin/groups/{name}/members/{user_id}",
                    RouteRule::Admin
                ),
            ]
        );
    }

    async fn secret() -> &'static str {
        "secret"
    }

    async fn answer_to(
        rule: RouteRule,
        cookie: Option<&str>,
        state: AppState,
    ) -> (StatusCode, serde_json::Value) {
        let router = Routes::new(state.clone())
            .get("/api/secret", secret, rule)
            .into_router()
            .with_state(state);
        let mut request = Request::get("/api/secret");
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let response = router
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        (response.status(), body_of(response).await)
    }

    #[tokio::test]
    async fn a_logged_in_only_route_answers_401_to_an_anonymous_request() {
        let (status, json) = answer_to(RouteRule::LoggedIn, None, offline_state()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(json, serde_json::json!({ "reason": "login_required" }));
    }

    #[tokio::test]
    async fn an_admin_only_route_answers_401_to_an_anonymous_request() {
        let (status, json) = answer_to(RouteRule::Admin, None, offline_state()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(json, serde_json::json!({ "reason": "login_required" }));
    }

    #[tokio::test]
    async fn an_admin_only_route_answers_403_to_a_logged_in_non_admin() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let user = store::create_or_get_user(&state.pool, "bob@club.example", None)
            .await
            .unwrap();
        let id = sessions::create(&state.pool, user, false, None, None, Utc::now())
            .await
            .unwrap();
        let cookie = format!("{}={id}", sessions::COOKIE);
        let (status, json) = answer_to(RouteRule::Admin, Some(&cookie), state).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(json, serde_json::json!({ "reason": "forbidden" }));
    }

    #[tokio::test]
    async fn the_health_check_answers_ok() {
        let (status, json) = get_json("/api/healthz").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["status"], "ok");
    }

    #[tokio::test]
    async fn a_visitor_sees_every_tile_as_login_required() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let (status, json) = {
            let response = router(state)
                .oneshot(Request::get("/api/panel").body(Body::empty()).unwrap())
                .await
                .unwrap();
            (response.status(), body_of(response).await)
        };
        assert_eq!(status, StatusCode::OK);
        let tiles = &json["sections"][0]["tiles"];
        assert_eq!(tiles[0]["id"], "hello");
        assert_eq!(tiles[0]["state"], "login_required");
        assert_eq!(tiles[0]["route"], "/hello");
        assert_eq!(tiles[1]["id"], "board");
        assert_eq!(tiles[1]["state"], "login_required");
    }

    #[tokio::test]
    async fn a_hidden_tile_is_left_out_for_a_visitor() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let ids: Vec<String> = panel_states(&state, None)
            .await
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(ids, ["hello", "board"]);
    }

    #[tokio::test]
    async fn an_admin_sees_every_tile_as_available() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let cookie = cookie.split(';').next().unwrap();
        let response = router(state.clone())
            .oneshot(
                Request::get("/api/panel")
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let json = body_of(response).await;
        let states: Vec<&str> = panel_tiles(&json)
            .map(|t| t["state"].as_str().unwrap())
            .collect();
        assert_eq!(states, ["available", "available", "available"]);
    }

    /// The tiles of a panel answer, across its sections.
    fn panel_tiles(panel: &serde_json::Value) -> impl Iterator<Item = &serde_json::Value> {
        panel["sections"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|section| section["tiles"].as_array().unwrap())
    }

    async fn panel_states(state: &AppState, cookie: Option<&str>) -> Vec<(String, String)> {
        let mut request = Request::get("/api/panel");
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let response = router(state.clone())
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        panel_tiles(&body_of(response).await)
            .map(|t| {
                (
                    t["id"].as_str().unwrap().to_string(),
                    t["state"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn a_tile_without_a_page_is_on_the_panel_of_an_admin_only_even_when_granted() {
        let db = crate::testdb::TestDb::new().await;
        let mut modules = modules();
        modules.push(
            Module::new("library")
                .tile(Tile::new("library").available_with("library.read"))
                .permissions([Permission::new("read", Rule::LoggedIn)]),
        );
        let state = AppState {
            layout: Arc::new(PanelLayout::of_all(&modules)),
            modules: Arc::new(modules),
            ..state_with_admin(&db, "correct horse").await
        };
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        store::add_grant(
            &state.pool,
            "library",
            &crate::auth::access::Grant::LoggedIn,
        )
        .await
        .unwrap();
        let bob = bob_cookie(&state).await;
        let ann = session_cookie(&login_as_ann(&state).await);
        let ann = ann.split(';').next().unwrap();
        let ids =
            |panel: Vec<(String, String)>| panel.into_iter().map(|(id, _)| id).collect::<Vec<_>>();
        assert_eq!(
            (
                ids(panel_states(&state, Some(&bob)).await),
                ids(panel_states(&state, Some(ann)).await),
            ),
            (
                vec!["hello".to_string(), "board".to_string()],
                ["hello", "board", "board-secret", "library"]
                    .map(String::from)
                    .to_vec()
            )
        );
    }

    #[tokio::test]
    async fn a_tile_granted_to_the_public_is_available_to_an_anonymous_visitor() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        store::add_grant(&state.pool, "hello", &crate::auth::access::Grant::Public)
            .await
            .unwrap();
        let panel = panel_states(&state, None).await;
        assert_eq!(
            panel,
            [
                ("hello".to_string(), "available".to_string()),
                ("board".to_string(), "login_required".to_string())
            ]
        );
    }

    async fn bob_cookie(state: &AppState) -> String {
        let user = store::create_or_get_user(&state.pool, "bob@club.example", None)
            .await
            .unwrap();
        let id = sessions::create(&state.pool, user, false, None, None, Utc::now())
            .await
            .unwrap();
        format!("{}={id}", sessions::COOKIE)
    }

    #[tokio::test]
    async fn a_tile_granted_to_logged_in_users_is_available_to_them_and_login_required_for_visitors(
    ) {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        store::add_grant(&state.pool, "board", &crate::auth::access::Grant::LoggedIn)
            .await
            .unwrap();
        let bob = bob_cookie(&state).await;
        let as_bob = panel_states(&state, Some(&bob)).await;
        let as_visitor = panel_states(&state, None).await;
        assert_eq!(
            (as_bob, as_visitor),
            (
                vec![
                    ("hello".to_string(), "not_permitted".to_string()),
                    ("board".to_string(), "available".to_string())
                ],
                vec![
                    ("hello".to_string(), "login_required".to_string()),
                    ("board".to_string(), "login_required".to_string())
                ]
            )
        );
    }

    async fn cookie_of(state: &AppState, email: &str) -> String {
        let user = store::create_or_get_user(&state.pool, email, None)
            .await
            .unwrap();
        let id = sessions::create(&state.pool, user, false, None, None, Utc::now())
            .await
            .unwrap();
        format!("{}={id}", sessions::COOKIE)
    }

    async fn board_state_for(state: &AppState, cookie: &str) -> String {
        panel_states(state, Some(cookie))
            .await
            .into_iter()
            .find(|(id, _)| id == "board")
            .unwrap()
            .1
    }

    async fn make_group_with(state: &AppState, name: &str, email: &str) {
        store::create_group(&state.pool, name, name).await.unwrap();
        let user = store::find_user_id(&state.pool, email)
            .await
            .unwrap()
            .unwrap();
        store::add_member(&state.pool, name, user).await.unwrap();
    }

    #[tokio::test]
    async fn a_tile_granted_to_a_group_is_available_to_its_members_and_not_to_others() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let cy = cookie_of(&state, "cy@club.example").await;
        make_group_with(&state, "board", "bob@club.example").await;
        let granted = send_json(
            &state,
            "POST",
            "/api/admin/tiles/board/grants",
            &cookie,
            serde_json::json!({ "kind": "group", "group": "board" }),
        )
        .await;
        let member = board_state_for(&state, &bob).await;
        let other = board_state_for(&state, &cy).await;
        assert_eq!(
            (granted.0, member.as_str(), other.as_str()),
            (StatusCode::NO_CONTENT, "available", "not_permitted")
        );
    }

    #[tokio::test]
    async fn a_tile_granted_to_two_groups_is_lost_by_removing_either_grant_or_group() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let cy = cookie_of(&state, "cy@club.example").await;
        make_group_with(&state, "board", "bob@club.example").await;
        make_group_with(&state, "staff", "cy@club.example").await;
        for group in ["board", "staff"] {
            send_json(
                &state,
                "POST",
                "/api/admin/tiles/board/grants",
                &cookie,
                serde_json::json!({ "kind": "group", "group": group }),
            )
            .await;
        }
        let both = (
            board_state_for(&state, &bob).await,
            board_state_for(&state, &cy).await,
        );
        let revoked =
            delete_with_cookie(&state, "/api/admin/tiles/board/grants/group/board", &cookie).await;
        let removed = delete_with_cookie(&state, "/api/admin/groups/staff", &cookie).await;
        let after = (
            board_state_for(&state, &bob).await,
            board_state_for(&state, &cy).await,
        );
        assert_eq!(
            (both, revoked, removed, after),
            (
                ("available".to_string(), "available".to_string()),
                StatusCode::NO_CONTENT,
                StatusCode::NO_CONTENT,
                ("not_permitted".to_string(), "not_permitted".to_string())
            )
        );
    }

    #[tokio::test]
    async fn a_group_lists_the_tiles_granted_to_it_until_they_are_revoked() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        // A grant left over from a tile that is no longer in the build
        sqlx::query("INSERT INTO skali.tile_settings (tile_id) VALUES ('retired')")
            .execute(&state.pool)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let group = serde_json::json!({ "name": "staff" });
        send_json(&state, "POST", "/api/admin/groups", &cookie, group).await;
        store::add_grant(
            &state.pool,
            "retired",
            &crate::auth::access::Grant::Group("staff".to_string()),
        )
        .await
        .unwrap();
        let tiles = |json: serde_json::Value| json["groups"][0]["tiles"].clone();
        let grant = serde_json::json!({ "kind": "group", "group": "staff" });
        send_json(
            &state,
            "POST",
            "/api/admin/tiles/board/grants",
            &cookie,
            grant,
        )
        .await;
        let granted = tiles(json_get(&state, "/api/admin/groups", &cookie).await);
        let uri = "/api/admin/tiles/board/grants/group/staff";
        delete_with_cookie(&state, uri, &cookie).await;
        let revoked = tiles(json_get(&state, "/api/admin/groups", &cookie).await);
        let audited = (
            audit_entries(&state, "tile.granted").await.len(),
            audit_entries(&state, "tile.revoked").await.len(),
        );
        assert_eq!(
            (granted, revoked, audited),
            (serde_json::json!(["board"]), serde_json::json!([]), (1, 1))
        );
    }

    async fn id_of(state: &AppState, email: &str) -> store::UserId {
        store::find_user_id(&state.pool, email)
            .await
            .unwrap()
            .unwrap()
    }

    async fn grant_board_to_user(
        state: &AppState,
        cookie: &str,
        user: store::UserId,
    ) -> StatusCode {
        send_json(
            state,
            "POST",
            "/api/admin/tiles/board/grants",
            cookie,
            serde_json::json!({ "kind": "user", "user": user }),
        )
        .await
        .0
    }

    #[tokio::test]
    async fn a_tile_granted_to_a_user_is_available_to_that_user_and_to_no_one_else() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let cy = cookie_of(&state, "cy@club.example").await;
        let bob_id = id_of(&state, "bob@club.example").await;
        // Granting twice keeps one grant.
        let granted = (
            grant_board_to_user(&state, &cookie, bob_id).await,
            grant_board_to_user(&state, &cookie, bob_id).await,
        );
        let listed = json_get(&state, "/api/admin/tiles", &cookie).await;
        let visitor = panel_states(&state, None)
            .await
            .into_iter()
            .find(|(id, _)| id == "board")
            .unwrap()
            .1;
        assert_eq!(
            (
                granted,
                listed["tiles"][1]["grants"].clone(),
                board_state_for(&state, &bob).await.as_str(),
                board_state_for(&state, &cy).await.as_str(),
                visitor.as_str(),
            ),
            (
                (StatusCode::NO_CONTENT, StatusCode::NO_CONTENT),
                serde_json::json!([{ "user": bob_id }]),
                "available",
                "not_permitted",
                "login_required"
            )
        );
    }

    #[tokio::test]
    async fn revoking_a_user_grant_takes_the_tile_away_and_both_changes_are_audited() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let bob_id = id_of(&state, "bob@club.example").await;
        grant_board_to_user(&state, &cookie, bob_id).await;
        let uri = format!("/api/admin/tiles/board/grants/user/{bob_id}");
        let revoked = delete_with_cookie(&state, &uri, &cookie).await;
        let again = delete_with_cookie(&state, &uri, &cookie).await;
        let entries = crate::auth::audit::list(
            &state.pool,
            &crate::auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        // Newest first
        let audited: Vec<(String, serde_json::Value)> = entries
            .into_iter()
            .filter(|e| e.action.starts_with("tile."))
            .map(|e| (e.action, e.details))
            .collect();
        let grant = serde_json::json!({ "grant": { "user": bob_id } });
        assert_eq!(
            (
                revoked,
                again,
                board_state_for(&state, &bob).await.as_str(),
                audited
            ),
            (
                StatusCode::NO_CONTENT,
                StatusCode::NOT_FOUND,
                "not_permitted",
                vec![
                    ("tile.revoked".to_string(), grant.clone()),
                    ("tile.granted".to_string(), grant)
                ]
            )
        );
    }

    #[tokio::test]
    async fn a_grant_to_an_unknown_or_deleted_user_is_refused() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        cookie_of(&state, "bob@club.example").await;
        let bob = id_of(&state, "bob@club.example").await;
        delete_with_cookie(&state, &format!("/api/admin/users/{bob}"), &cookie).await;
        assert_eq!(
            (
                grant_board_to_user(&state, &cookie, 999).await,
                grant_board_to_user(&state, &cookie, bob).await,
            ),
            (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
        );
    }

    #[tokio::test]
    async fn a_users_tiles_are_listed_with_every_reason_they_have_them() {
        use crate::auth::access::Grant;
        let db = crate::testdb::TestDb::new().await;
        let mut state = state_with_admin(&db, "correct horse").await;
        // Only board is on this panel
        state.layout = Arc::new(
            serde_json::from_value(serde_json::json!({
                "name": "Example Club", "tiles": [{ "id": "board" }]
            }))
            .unwrap(),
        );
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        cookie_of(&state, "bob@club.example").await;
        let bob = id_of(&state, "bob@club.example").await;
        make_group_with(&state, "staff", "bob@club.example").await;
        // hello's rule is public and board's is not, so board's public grant
        // gives nobody anything
        for (tile, grant) in [
            ("hello", Grant::User(bob)),
            ("hello", Grant::Group("staff".to_string())),
            ("hello", Grant::LoggedIn),
            ("hello", Grant::Public),
            ("board", Grant::Public),
        ] {
            store::add_grant(&state.pool, tile, &grant).await.unwrap();
        }
        let listed = json_get(&state, &format!("/api/admin/users/{bob}/tiles"), &cookie).await;
        let all = json_get(&state, "/api/admin/tiles", &cookie).await;
        let on_panel: Vec<bool> = all["tiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tile| tile["on_panel"].as_bool().unwrap())
            .collect();
        let unknown = get_with_cookie(&state, "/api/admin/users/999/tiles", Some(&cookie)).await;
        assert_eq!(
            (listed, on_panel, unknown.0),
            (
                serde_json::json!({ "admin": false, "tiles": [
                    { "id": "hello", "module": "hello", "title": "Hello", "enabled": true,
                      "on_panel": false,
                      "reasons": ["direct", { "group": "staff" }, "logged_in", "public"] },
                ] }),
                vec![false, true, false],
                StatusCode::NOT_FOUND
            )
        );
    }

    #[tokio::test]
    async fn deleting_an_account_removes_its_tile_grants_and_no_one_elses() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        cookie_of(&state, "bob@club.example").await;
        cookie_of(&state, "cy@club.example").await;
        let bob = id_of(&state, "bob@club.example").await;
        let cy = id_of(&state, "cy@club.example").await;
        grant_board_to_user(&state, &cookie, bob).await;
        grant_board_to_user(&state, &cookie, cy).await;
        let deleted = delete_with_cookie(&state, &format!("/api/admin/users/{bob}"), &cookie).await;
        let listed = json_get(&state, "/api/admin/tiles", &cookie).await;
        assert_eq!(
            (deleted, listed["tiles"][1]["grants"].clone()),
            (StatusCode::NO_CONTENT, serde_json::json!([{ "user": cy }]))
        );
    }

    #[tokio::test]
    async fn deleting_a_user_row_removes_the_users_tile_grants() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let bob = store::create_or_get_user(&state.pool, "bob@club.example", None)
            .await
            .unwrap();
        grant_board_to_user(&state, &cookie, bob).await;
        // Nothing in skali removes a user row, so the test does it itself.
        sqlx::query("DELETE FROM skali.users WHERE id = $1")
            .bind(bob)
            .execute(&state.pool)
            .await
            .unwrap();
        let listed = json_get(&state, "/api/admin/tiles", &cookie).await;
        assert_eq!(listed["tiles"][1]["grants"], serde_json::json!([]));
    }

    #[tokio::test]
    async fn a_public_grant_on_a_tile_whose_rule_is_not_public_is_refused() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let refused = send_json(
            &state,
            "POST",
            "/api/admin/tiles/board/grants",
            &cookie,
            serde_json::json!({ "kind": "public" }),
        )
        .await;
        let allowed = send_json(
            &state,
            "POST",
            "/api/admin/tiles/hello/grants",
            &cookie,
            serde_json::json!({ "kind": "public" }),
        )
        .await;
        assert_eq!(
            (refused, allowed.0),
            (
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    serde_json::json!({ "reason": "tile_not_public" })
                ),
                StatusCode::NO_CONTENT
            )
        );
    }

    #[tokio::test]
    async fn removing_a_grant_takes_the_tile_away_again() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let bob = bob_cookie(&state).await;
        let board_for_bob = |panel: Vec<(String, String)>| {
            panel.into_iter().find(|(id, _)| id == "board").unwrap().1
        };
        send_json(
            &state,
            "POST",
            "/api/admin/tiles/board/grants",
            &cookie,
            serde_json::json!({ "kind": "logged_in" }),
        )
        .await;
        let granted = board_for_bob(panel_states(&state, Some(&bob)).await);
        let removed =
            delete_with_cookie(&state, "/api/admin/tiles/board/grants/logged_in", &cookie).await;
        let after = board_for_bob(panel_states(&state, Some(&bob)).await);
        assert_eq!(
            (granted.as_str(), removed, after.as_str()),
            ("available", StatusCode::NO_CONTENT, "not_permitted")
        );
    }

    #[tokio::test]
    async fn the_admin_lists_every_tile_with_its_rule_state_and_grants() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        send_json(
            &state,
            "POST",
            "/api/admin/tiles/hello/grants",
            &cookie,
            serde_json::json!({ "kind": "public" }),
        )
        .await;
        let listed = json_get(&state, "/api/admin/tiles", &cookie).await;
        assert_eq!(
            listed,
            serde_json::json!({ "tiles": [
                { "id": "hello", "module": "hello", "title": "Hello",
                  "rule": { "kind": "public" }, "enabled": true, "grants": ["public"],
                  "permission": "hello.read", "on_panel": true },
                { "id": "board", "module": "board", "title": "Board",
                  "rule": { "kind": "logged_in" }, "enabled": true, "grants": [],
                  "permission": "board.read", "on_panel": true },
                { "id": "board-secret", "module": "board", "title": "",
                  "rule": { "kind": "role", "role": "board" }, "enabled": true, "grants": [],
                  "permission": "board.secret", "on_panel": true },
            ] })
        );
    }

    #[tokio::test]
    async fn the_router_refuses_a_post_from_another_site() {
        let response = router(offline_state())
            .oneshot(
                Request::post("/api/auth/logout")
                    .header("origin", "https://evil.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            body_of(response).await,
            serde_json::json!({ "reason": "cross_site" })
        );
    }

    #[tokio::test]
    async fn an_unknown_path_is_not_found() {
        let (status, _) = get_json("/api/nothing").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    async fn post_json(
        state: &AppState,
        path: &str,
        body: serde_json::Value,
    ) -> axum::response::Response {
        router(state.clone())
            .oneshot(
                Request::post(path)
                    .header("origin", state.config.public_url.as_str())
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_new_installation_has_the_timezone_europe_stockholm() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let settings = json_get(&state, "/api/admin/settings", &cookie).await;
        assert_eq!(
            settings,
            serde_json::json!({ "timezone": "Europe/Stockholm", "language": "en" })
        );
    }

    #[tokio::test]
    async fn a_settings_row_that_cannot_be_read_fails_instead_of_giving_the_default() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        sqlx::query("DROP TABLE IF EXISTS skali.general_settings")
            .execute(&state.pool)
            .await
            .unwrap();
        let (status, _) = get_with_cookie(&state, "/api/admin/settings", Some(&cookie)).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }

    async fn put_timezone(
        state: &AppState,
        cookie: &str,
        name: &str,
    ) -> (StatusCode, serde_json::Value) {
        let body = serde_json::json!({ "timezone": name });
        send_json(state, "PUT", "/api/admin/settings", cookie, body).await
    }

    #[tokio::test]
    async fn the_admin_sets_the_timezone_and_reads_it_back() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (status, _) = put_timezone(&state, &cookie, "Pacific/Auckland").await;
        let settings = json_get(&state, "/api/admin/settings", &cookie).await;
        assert_eq!(
            (status, settings),
            (
                StatusCode::NO_CONTENT,
                serde_json::json!({ "timezone": "Pacific/Auckland", "language": "en" })
            )
        );
    }

    #[tokio::test]
    async fn a_name_not_in_the_tz_database_is_refused_and_stores_nothing() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        put_timezone(&state, &cookie, "Pacific/Auckland").await;
        let refused = put_timezone(&state, &cookie, "Europe/Atlantis").await;
        let settings = json_get(&state, "/api/admin/settings", &cookie).await;
        assert_eq!(
            (refused, settings),
            (
                (
                    StatusCode::BAD_REQUEST,
                    serde_json::json!({ "reason": "timezone_unknown" })
                ),
                serde_json::json!({ "timezone": "Pacific/Auckland", "language": "en" })
            )
        );
    }

    #[tokio::test]
    async fn a_stored_zone_the_tz_database_lacks_reads_as_the_default_and_is_logged() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        // No interface stores such a name: it stands for one that a later tz
        // database has dropped
        sqlx::query("UPDATE skali.general_settings SET timezone = 'Europe/Atlantis'")
            .execute(&state.pool)
            .await
            .unwrap();
        let logs = crate::recording::record_logs();
        let settings = json_get(&state, "/api/admin/settings", &cookie).await;
        let named = logs
            .text()
            .lines()
            .any(|line| line.contains(r#""level":"ERROR""#) && line.contains("Europe/Atlantis"));
        assert_eq!(
            (settings, named),
            (
                serde_json::json!({ "timezone": "Europe/Stockholm", "language": "en" }),
                true
            )
        );
    }

    #[tokio::test]
    async fn setting_the_timezone_is_audited_with_the_admin_and_from_and_to() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        put_timezone(&state, &cookie, "Pacific/Auckland").await;
        put_timezone(&state, &cookie, "Europe/Atlantis").await;
        put_timezone(&state, &cookie, "Europe/Helsinki").await;
        let ann = id_of(&state, "ann@club.example").await;
        let path = "/api/admin/audit?action=settings.timezone_set";
        let log = json_get(&state, path, &cookie).await;
        // Newest first
        let entries: Vec<_> = log["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| (entry["actor_user_id"].clone(), entry["details"].clone()))
            .collect();
        assert_eq!(
            entries,
            [
                (
                    serde_json::json!(ann),
                    serde_json::json!({ "from": "Pacific/Auckland", "to": "Europe/Helsinki" })
                ),
                (
                    serde_json::json!(ann),
                    serde_json::json!({ "from": "Europe/Stockholm", "to": "Pacific/Auckland" })
                ),
            ]
        );
    }

    #[tokio::test]
    async fn only_an_admin_reads_or_sets_the_timezone() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let path = "/api/admin/settings";
        let read = get_with_cookie(&state, path, Some(&bob)).await.0;
        let set = put_timezone(&state, &bob, "Pacific/Auckland").await.0;
        let anonymous = get_with_cookie(&state, path, None).await.0;
        assert_eq!(
            (read, set, anonymous),
            (
                StatusCode::FORBIDDEN,
                StatusCode::FORBIDDEN,
                StatusCode::UNAUTHORIZED
            )
        );
    }

    const SECRET_KEY: &str = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";
    const MAIL_PASSWORD: &str = "s3cret-password";

    /// An admin's skali in a deployment with these variables, sending by the
    /// settings in force.
    async fn mail_state(db: &crate::testdb::TestDb, set: &[(&str, &str)]) -> AppState {
        let mut state = state_with_admin(db, "correct horse").await;
        state.mail = crate::mail_settings::Deployment::read(|variable| {
            set.iter()
                .find(|(name, _)| variable == *name)
                .map(|(_, value)| value.to_string())
        })
        .unwrap();
        state.mailer = crate::mail::in_force(state.pool.clone(), state.mail.clone());
        state
    }

    /// Stores settings with a login, as the command does.
    async fn store_mail(state: &AppState) {
        let change = crate::mail_settings::MailChange {
            host: "smtp.club.example".to_string(),
            port: None,
            tls: None,
            user: Some("panel".to_string()),
            password: Some(MAIL_PASSWORD.to_string()),
            from: "panel@club.example".to_string(),
            from_name: Some("Example Club".to_string()),
            test_inbox: true,
        };
        let ann = id_of(state, "ann@club.example").await;
        crate::mail_settings::set(&state.pool, &state.mail, ann, &change, None)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn the_admin_reads_the_stored_mail_settings_without_the_password() {
        let db = crate::testdb::TestDb::new().await;
        let state = mail_state(&db, &[("SKALI_SECRET_KEY", SECRET_KEY)]).await;
        store_mail(&state).await;
        let cookie = ann_cookie(&state).await;
        let mail = json_get(&state, "/api/admin/mail", &cookie).await;
        assert_eq!(
            mail,
            serde_json::json!({
                "source": "stored",
                "state": "test_inbox",
                "settings": {
                    "host": "smtp.club.example",
                    "port": 587,
                    "tls": "starttls",
                    "user": "panel",
                    "from": "panel@club.example",
                    "from_name": "Example Club",
                    "test_inbox": true,
                },
                "password_set": true,
                "problem": null,
                "key": true,
            })
        );
    }

    #[tokio::test]
    async fn with_nothing_stored_mail_has_no_source_and_is_not_configured() {
        let db = crate::testdb::TestDb::new().await;
        let state = mail_state(&db, &[]).await;
        let cookie = ann_cookie(&state).await;
        let mail = json_get(&state, "/api/admin/mail", &cookie).await;
        assert_eq!(
            mail,
            serde_json::json!({
                "source": "none",
                "state": "not_configured",
                "settings": null,
                "password_set": false,
                "problem": null,
                "key": false,
            })
        );
    }

    #[tokio::test]
    async fn a_password_stored_with_another_key_is_read_as_unreadable() {
        let db = crate::testdb::TestDb::new().await;
        let mut state = mail_state(&db, &[("SKALI_SECRET_KEY", SECRET_KEY)]).await;
        store_mail(&state).await;
        state.mail.key = None;
        let cookie = ann_cookie(&state).await;
        let mail = json_get(&state, "/api/admin/mail", &cookie).await;
        assert_eq!(
            (&mail["state"], &mail["problem"]),
            (
                &serde_json::json!("password_unreadable"),
                &serde_json::json!("password_unreadable")
            )
        );
    }

    async fn put_mail(
        state: &AppState,
        cookie: &str,
        body: serde_json::Value,
    ) -> (StatusCode, serde_json::Value) {
        send_json(state, "PUT", "/api/admin/mail", cookie, body).await
    }

    /// Settings with a login, as the page sends them.
    fn mail_change() -> serde_json::Value {
        serde_json::json!({
            "host": "smtp.club.example",
            "port": 587,
            "tls": "starttls",
            "user": "panel",
            "password": MAIL_PASSWORD,
            "from": "panel@club.example",
            "from_name": "Example Club",
            "test_inbox": false,
        })
    }

    #[tokio::test]
    async fn the_admin_stores_mail_settings_and_keeps_an_untouched_password() {
        let db = crate::testdb::TestDb::new().await;
        let state = mail_state(&db, &[("SKALI_SECRET_KEY", SECRET_KEY)]).await;
        let cookie = ann_cookie(&state).await;
        let stored = put_mail(&state, &cookie, mail_change()).await.0;
        let mut change = mail_change();
        change.as_object_mut().unwrap().remove("password");
        change["from_name"] = "The Club".into();
        let changed = put_mail(&state, &cookie, change).await.0;
        let mail = json_get(&state, "/api/admin/mail", &cookie).await;
        assert_eq!(
            (
                stored,
                changed,
                &mail["settings"]["from_name"],
                &mail["password_set"],
                &mail["state"]
            ),
            (
                StatusCode::NO_CONTENT,
                StatusCode::NO_CONTENT,
                &serde_json::json!("The Club"),
                &serde_json::json!(true),
                &serde_json::json!("configured")
            )
        );
    }

    #[tokio::test]
    async fn a_password_with_an_empty_user_signs_in_as_the_sender_address() {
        let db = crate::testdb::TestDb::new().await;
        let state = mail_state(&db, &[("SKALI_SECRET_KEY", SECRET_KEY)]).await;
        let cookie = ann_cookie(&state).await;
        let mut change = mail_change();
        change.as_object_mut().unwrap().remove("user");
        put_mail(&state, &cookie, change).await;
        let mail = json_get(&state, "/api/admin/mail", &cookie).await;
        assert_eq!(
            (&mail["settings"]["user"], &mail["state"]),
            (
                &serde_json::json!("panel@club.example"),
                &serde_json::json!("configured")
            )
        );
    }

    #[tokio::test]
    async fn storing_mail_settings_is_audited_without_the_password() {
        let db = crate::testdb::TestDb::new().await;
        let state = mail_state(&db, &[("SKALI_SECRET_KEY", SECRET_KEY)]).await;
        let cookie = ann_cookie(&state).await;
        put_mail(&state, &cookie, mail_change()).await;
        let ann = id_of(&state, "ann@club.example").await;
        let path = "/api/admin/audit?action=settings.mail_set";
        let log = json_get(&state, path, &cookie).await;
        let entry = &log["entries"][0];
        assert_eq!(
            (
                &entry["actor_user_id"],
                &entry["details"]["to"]["host"],
                &entry["details"]["password"],
                log.to_string().contains(MAIL_PASSWORD)
            ),
            (
                &serde_json::json!(ann),
                &serde_json::json!("smtp.club.example"),
                &serde_json::json!("set"),
                false
            )
        );
    }

    #[tokio::test]
    async fn the_next_send_goes_by_the_settings_the_admin_stored() {
        let db = crate::testdb::TestDb::new().await;
        let state = mail_state(&db, &[]).await;
        let cookie = ann_cookie(&state).await;
        let server = crate::fake_smtp::FakeSmtp::accepting().await;
        let change = serde_json::json!({
            "host": "127.0.0.1",
            "port": server.port,
            "tls": "none",
            "from": "panel@club.example",
        });
        put_mail(&state, &cookie, change).await;
        let mail = skali_module_api::Mail {
            to: vec!["bo@club.example".to_string()],
            subject: "News".to_string(),
            text: "Hello".to_string(),
            attachments: Vec::new(),
        };
        state.mailer.send(mail).await.unwrap();
        assert_eq!(server.mails().len(), 1);
    }

    #[tokio::test]
    async fn refused_mail_settings_say_why_and_store_nothing() {
        let db = crate::testdb::TestDb::new().await;
        let state = mail_state(&db, &[]).await;
        let cookie = ann_cookie(&state).await;
        let with = |name: &str, value: &str| {
            let mut change = mail_change();
            change[name] = value.into();
            change
        };
        let mut refused = Vec::new();
        for change in [
            with("host", ""),
            with("from", ""),
            with("from", "the club"),
            with("password", ""),
            with("tls", "none"),
            with("tls", "ssl"),
            // The deployment has no key
            mail_change(),
        ] {
            let (status, body) = put_mail(&state, &cookie, change).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
            refused.push(body["reason"].as_str().unwrap().to_string());
        }
        let mail = json_get(&state, "/api/admin/mail", &cookie).await;
        assert_eq!(
            (refused, &mail["source"]),
            (
                [
                    "mail_no_host",
                    "mail_no_sender",
                    "mail_bad_sender",
                    "mail_no_password",
                    "mail_unencrypted_login",
                    "mail_unknown_tls",
                    "mail_no_key",
                ]
                .map(str::to_string)
                .to_vec(),
                &serde_json::json!("none")
            )
        );
    }

    #[tokio::test]
    async fn only_an_admin_reads_or_changes_the_mail_settings() {
        let db = crate::testdb::TestDb::new().await;
        let state = mail_state(&db, &[]).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let path = "/api/admin/mail";
        let read = get_with_cookie(&state, path, Some(&bob)).await.0;
        let change = put_mail(&state, &bob, mail_change()).await.0;
        let anonymous = get_with_cookie(&state, path, None).await.0;
        let anonymous_change = put_mail(&state, "", mail_change()).await.0;
        assert_eq!(
            [read, change, anonymous, anonymous_change],
            [
                StatusCode::FORBIDDEN,
                StatusCode::FORBIDDEN,
                StatusCode::UNAUTHORIZED,
                StatusCode::UNAUTHORIZED
            ]
        );
    }

    #[tokio::test]
    async fn the_deployments_mail_settings_are_read_and_cannot_be_changed() {
        let db = crate::testdb::TestDb::new().await;
        let deployment = [
            ("SKALI_SMTP_HOST", "mail.club.example"),
            ("SKALI_SMTP_USER", "panel"),
            ("SKALI_SMTP_PASSWORD", MAIL_PASSWORD),
            ("SKALI_SMTP_FROM", "panel@club.example"),
        ];
        let state = mail_state(&db, &deployment).await;
        let cookie = ann_cookie(&state).await;
        let refused = put_mail(&state, &cookie, mail_change()).await;
        let mail = json_get(&state, "/api/admin/mail", &cookie).await;
        assert_eq!(
            (
                refused,
                &mail["source"],
                &mail["settings"]["host"],
                &mail["password_set"],
                mail.to_string().contains(MAIL_PASSWORD)
            ),
            (
                (
                    StatusCode::CONFLICT,
                    serde_json::json!({ "reason": "mail_set_by_deployment" })
                ),
                &serde_json::json!("deployment"),
                &serde_json::json!("mail.club.example"),
                &serde_json::json!(true),
                false
            )
        );
    }

    async fn state_with_admin(db: &crate::testdb::TestDb, password: &str) -> AppState {
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = db.pool().await;
        let state = test_state(pool);
        let link = crate::auth::admin::create(
            &state.pool,
            "ann@club.example",
            None,
            "http://localhost:8080",
            Utc::now(),
        )
        .await
        .unwrap();
        let secret = link.split_once('#').unwrap().1;
        let response = post_json(
            &state,
            "/api/auth/links/redeem",
            serde_json::json!({ "secret": secret, "password": password }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        state
    }

    #[tokio::test]
    async fn an_admin_logs_in_after_redeeming_the_setup_link() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let response = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "  ANN@Club.example ", "password": "correct horse" }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    async fn body_of(response: axum::response::Response) -> serde_json::Value {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
    }

    #[tokio::test]
    async fn a_weak_password_on_redeem_is_refused_and_leaves_the_link_usable() {
        let db = crate::testdb::TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let pool = db.pool().await;
        let state = test_state(pool);
        let link = crate::auth::admin::create(
            &state.pool,
            "ann@club.example",
            None,
            "http://localhost:8080",
            Utc::now(),
        )
        .await
        .unwrap();
        let secret = link.split_once('#').unwrap().1;
        let weak = post_json(
            &state,
            "/api/auth/links/redeem",
            serde_json::json!({ "secret": secret, "password": "short" }),
        )
        .await;
        assert_eq!(weak.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body_of(weak).await,
            serde_json::json!({ "reason": "weak_password", "weakness": "too_short" })
        );
        let login = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "ann@club.example", "password": "short" }),
        )
        .await;
        assert_eq!(login.status(), StatusCode::UNAUTHORIZED);
        let strong = post_json(
            &state,
            "/api/auth/links/redeem",
            serde_json::json!({ "secret": secret, "password": "a strong enough one" }),
        )
        .await;
        assert_eq!(strong.status(), StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn a_wrong_password_and_an_unknown_email_are_refused_alike() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let wrong = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "ann@club.example", "password": "wrong" }),
        )
        .await;
        let unknown = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "bob@club.example", "password": "correct horse" }),
        )
        .await;
        assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(unknown.status(), StatusCode::UNAUTHORIZED);
        let expected = serde_json::json!({ "reason": "invalid_credentials" });
        assert_eq!(body_of(wrong).await, expected);
        assert_eq!(body_of(unknown).await, expected);
    }

    fn session_cookie(response: &axum::response::Response) -> String {
        response
            .headers()
            .get(header::SET_COOKIE)
            .expect("a Set-Cookie header")
            .to_str()
            .unwrap()
            .to_string()
    }

    async fn login_as_ann(state: &AppState) -> axum::response::Response {
        post_json(
            state,
            "/api/auth/login",
            serde_json::json!({ "email": "ann@club.example", "password": "correct horse" }),
        )
        .await
    }

    #[tokio::test]
    async fn login_sets_a_new_session_cookie_each_time() {
        let db = crate::testdb::TestDb::new().await;
        let mut state = state_with_admin(&db, "correct horse").await;
        state.config.public_url = "https://club.example".to_string();
        let first = session_cookie(&login_as_ann(&state).await);
        let second = session_cookie(&login_as_ann(&state).await);
        for attribute in ["skali_session=", "HttpOnly", "Secure", "SameSite=Lax"] {
            assert!(first.contains(attribute), "{first}");
        }
        assert_ne!(first, second);
    }

    #[tokio::test]
    async fn the_secure_attribute_is_dropped_for_localhost() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        assert!(!cookie.contains("Secure"), "{cookie}");
    }

    #[tokio::test]
    async fn only_the_hash_of_the_session_id_is_stored() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let id = cookie
            .strip_prefix("skali_session=")
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        let stored: String = sqlx::query_scalar("SELECT id_hash FROM skali.sessions")
            .fetch_one(&state.pool)
            .await
            .unwrap();
        assert_ne!(stored, id);
    }

    #[tokio::test]
    async fn me_returns_the_logged_in_user() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let cookie = cookie.split(';').next().unwrap();
        let response = router(state.clone())
            .oneshot(
                Request::get("/api/me")
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_of(response).await;
        assert_eq!(json["email"], "ann@club.example");
        assert_eq!(json["display_name"], "ann");
        assert_eq!(json["is_admin"], true);
        assert!(json["id"].is_number());
    }

    #[tokio::test]
    async fn me_is_unauthorized_for_an_anonymous_visitor() {
        let (status, _) = get_json("/api/me").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    fn cookie_value(set_cookie: &str) -> String {
        set_cookie
            .strip_prefix("skali_session=")
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    async fn login_with(state: &AppState, stay_logged_in: bool) -> axum::response::Response {
        post_json(
            state,
            "/api/auth/login",
            serde_json::json!({
                "email": "ann@club.example",
                "password": "correct horse",
                "stay_logged_in": stay_logged_in,
            }),
        )
        .await
    }

    #[tokio::test]
    async fn staying_logged_in_gives_a_30_day_cookie_and_session() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_with(&state, true).await);
        assert!(cookie.contains("Max-Age=2592000"), "{cookie}");
        let id = cookie_value(&cookie);
        let now = Utc::now();
        let day = chrono::Duration::days(1);
        assert!(sessions::resolve(&state.pool, &id, now + day * 29)
            .await
            .unwrap()
            .is_some());
        assert!(sessions::resolve(&state.pool, &id, now + day * 31)
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn a_login_without_staying_gives_a_browser_session_cookie_ending_after_12_hours() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_with(&state, false).await);
        assert!(!cookie.contains("Max-Age"), "{cookie}");
        assert!(!cookie.contains("Expires"), "{cookie}");
        let id = cookie_value(&cookie);
        let now = Utc::now();
        let hour = chrono::Duration::hours(1);
        assert!(sessions::resolve(&state.pool, &id, now + hour * 11)
            .await
            .unwrap()
            .is_some());
        assert!(sessions::resolve(&state.pool, &id, now + hour * 13)
            .await
            .unwrap()
            .is_none());
    }

    async fn status_with_cookie(
        state: &AppState,
        request: axum::http::request::Builder,
        cookie: &str,
    ) -> axum::response::Response {
        router(state.clone())
            .oneshot(
                request
                    .header("origin", state.config.public_url.as_str())
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn after_logout_a_copy_of_the_old_cookie_answers_401() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let cookie = cookie.split(';').next().unwrap();
        let response = status_with_cookie(&state, Request::post("/api/auth/logout"), cookie).await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        let response = status_with_cookie(&state, Request::get("/api/me"), cookie).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn me_sessions_lists_the_active_sessions_and_marks_the_current_one() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let cookie = cookie.split(';').next().unwrap();
        let ann = store::find_by_email(&state.pool, "ann@club.example")
            .await
            .unwrap()
            .unwrap()
            .id;
        sessions::create(
            &state.pool,
            ann,
            true,
            Some("Phone"),
            Some("10.0.0.7"),
            Utc::now(),
        )
        .await
        .unwrap();
        let response = status_with_cookie(&state, Request::get("/api/me/sessions"), cookie).await;
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_of(response).await;
        let list = json.as_array().unwrap();
        assert_eq!(list.len(), 2);
        let current: Vec<_> = list.iter().filter(|s| s["current"] == true).collect();
        assert_eq!(current.len(), 1);
        let other = list.iter().find(|s| s["current"] == false).unwrap();
        assert_eq!(other["user_agent"], "Phone");
        assert_eq!(other["ip"], "10.0.0.7");
        assert!(other["id"].is_string());
        assert!(other["created_at"].is_string());
        assert!(other["last_used_at"].is_string());
    }

    #[tokio::test]
    async fn a_session_can_be_ended_by_its_owner_but_not_by_another_user() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let ann_cookie = session_cookie(&login_as_ann(&state).await);
        let ann_cookie = ann_cookie.split(';').next().unwrap();
        let ann = store::find_by_email(&state.pool, "ann@club.example")
            .await
            .unwrap()
            .unwrap()
            .id;
        let phone = sessions::create(&state.pool, ann, false, Some("Phone"), None, Utc::now())
            .await
            .unwrap();
        let phone_cookie = format!("{}={phone}", sessions::COOKIE);
        let listed =
            body_of(status_with_cookie(&state, Request::get("/api/me/sessions"), ann_cookie).await)
                .await;
        let phone_handle = listed
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["user_agent"] == "Phone")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let path = format!("/api/me/sessions/{phone_handle}");

        let bob = store::create_or_get_user(&state.pool, "bob@club.example", None)
            .await
            .unwrap();
        let bob_id = sessions::create(&state.pool, bob, false, None, None, Utc::now())
            .await
            .unwrap();
        let bob_cookie = format!("{}={bob_id}", sessions::COOKIE);
        let by_bob = status_with_cookie(&state, Request::delete(&path), &bob_cookie).await;
        assert_eq!(by_bob.status(), StatusCode::NOT_FOUND);
        let still = status_with_cookie(&state, Request::get("/api/me"), &phone_cookie).await;
        assert_eq!(still.status(), StatusCode::OK);

        let by_ann = status_with_cookie(&state, Request::delete(&path), ann_cookie).await;
        assert_eq!(by_ann.status(), StatusCode::NO_CONTENT);
        let gone = status_with_cookie(&state, Request::get("/api/me"), &phone_cookie).await;
        assert_eq!(gone.status(), StatusCode::UNAUTHORIZED);
    }

    async fn post_with_cookie(
        state: &AppState,
        path: &str,
        cookie: &str,
        body: serde_json::Value,
    ) -> axum::response::Response {
        router(state.clone())
            .oneshot(
                Request::post(path)
                    .header("origin", state.config.public_url.as_str())
                    .header("content-type", "application/json")
                    .header(header::COOKIE, cookie)
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    async fn login_status(state: &AppState, password: &str) -> StatusCode {
        post_json(
            state,
            "/api/auth/login",
            serde_json::json!({ "email": "ann@club.example", "password": password }),
        )
        .await
        .status()
    }

    #[tokio::test]
    async fn changing_the_password_with_the_right_current_one_lets_the_new_one_log_in() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let cookie = cookie.split(';').next().unwrap();
        let response = post_with_cookie(
            &state,
            "/api/me/password",
            cookie,
            serde_json::json!({ "current": "correct horse", "new": "purple tractor quietly" }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert_eq!(
            login_status(&state, "purple tractor quietly").await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn a_wrong_current_password_answers_403_and_changes_nothing() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let cookie = cookie.split(';').next().unwrap();
        let response = post_with_cookie(
            &state,
            "/api/me/password",
            cookie,
            serde_json::json!({ "current": "not the one", "new": "purple tractor quietly" }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(body_of(response).await["reason"], "invalid_credentials");
        assert_eq!(login_status(&state, "correct horse").await, StatusCode::OK);
        assert_eq!(
            login_status(&state, "purple tractor quietly").await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn a_weak_new_password_answers_422_with_the_weakness() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let cookie = cookie.split(';').next().unwrap();
        let response = post_with_cookie(
            &state,
            "/api/me/password",
            cookie,
            serde_json::json!({ "current": "correct horse", "new": "short" }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body_of(response).await["weakness"], "too_short");
        assert_eq!(login_status(&state, "correct horse").await, StatusCode::OK);
    }

    #[tokio::test]
    async fn after_a_change_other_sessions_answer_401_and_the_current_one_works() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = session_cookie(&login_as_ann(&state).await);
        let cookie = cookie.split(';').next().unwrap();
        let other = session_cookie(&login_as_ann(&state).await);
        let other = other.split(';').next().unwrap();
        let response = post_with_cookie(
            &state,
            "/api/me/password",
            cookie,
            serde_json::json!({ "current": "correct horse", "new": "purple tractor quietly" }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        let kept = status_with_cookie(&state, Request::get("/api/me"), cookie).await;
        assert_eq!(kept.status(), StatusCode::OK);
        let ended = status_with_cookie(&state, Request::get("/api/me"), other).await;
        assert_eq!(ended.status(), StatusCode::UNAUTHORIZED);
    }

    async fn login_from(
        state: &AppState,
        peer: &str,
        forwarded: Option<&str>,
        email: &str,
        password: &str,
    ) -> axum::response::Response {
        let mut request = Request::post("/api/auth/login")
            .header("origin", state.config.public_url.as_str())
            .header("content-type", "application/json");
        if let Some(forwarded) = forwarded {
            request = request.header("x-forwarded-for", forwarded);
        }
        let mut request = request
            .body(Body::from(
                serde_json::json!({ "email": email, "password": password }).to_string(),
            ))
            .unwrap();
        let peer: SocketAddr = format!("{peer}:4000").parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        router(state.clone()).oneshot(request).await.unwrap()
    }

    async fn session_ip_after_login(
        state: &AppState,
        peer: &str,
        forwarded: Option<&str>,
    ) -> serde_json::Value {
        let response =
            login_from(state, peer, forwarded, "ann@club.example", "correct horse").await;
        let cookie = session_cookie(&response);
        let cookie = cookie.split(';').next().unwrap();
        let response = status_with_cookie(state, Request::get("/api/me/sessions"), cookie).await;
        body_of(response).await[0]["ip"].clone()
    }

    #[tokio::test]
    async fn a_login_stores_the_client_address_on_the_session() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        assert_eq!(
            session_ip_after_login(&state, "203.0.113.5", None).await,
            "203.0.113.5"
        );
    }

    #[tokio::test]
    async fn the_stored_address_follows_the_configured_header_and_ignores_a_spoofed_one() {
        let db = crate::testdb::TestDb::new().await;
        let mut state = state_with_admin(&db, "correct horse").await;
        assert_eq!(
            session_ip_after_login(&state, "203.0.113.5", Some("198.51.100.9")).await,
            "203.0.113.5"
        );
        state.config.client_ip_header = Some("x-forwarded-for".parse().unwrap());
        assert_eq!(
            session_ip_after_login(&state, "203.0.113.5", Some("198.51.100.9")).await,
            "198.51.100.9"
        );
    }

    async fn fail_ann(state: &AppState, times: usize) {
        for _ in 0..times {
            throttle::record(
                &state.pool,
                "ann@club.example",
                "203.0.113.1".parse().unwrap(),
                false,
                Utc::now(),
            )
            .await
            .unwrap();
        }
    }

    #[tokio::test]
    async fn a_login_during_a_wait_answers_429_with_retry_after_in_seconds() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        fail_ann(&state, 6).await;
        let response = login_from(
            &state,
            "203.0.113.1",
            None,
            "ann@club.example",
            "correct horse",
        )
        .await;
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        let retry: u64 = response.headers()[header::RETRY_AFTER]
            .to_str()
            .unwrap()
            .parse()
            .unwrap();
        assert!((1..=4).contains(&retry));
    }

    #[tokio::test]
    async fn a_successful_login_clears_the_account_counter() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        fail_ann(&state, 3).await;
        let ok = login_from(
            &state,
            "203.0.113.1",
            None,
            "ann@club.example",
            "correct horse",
        )
        .await;
        assert_eq!(ok.status(), StatusCode::OK);
        // six failures in all would make a wait, had the counter not been cleared
        fail_ann(&state, 3).await;
        let next = login_from(
            &state,
            "203.0.113.1",
            None,
            "ann@club.example",
            "correct horse",
        )
        .await;
        assert_eq!(next.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn two_database_connections_see_the_same_counters() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        fail_ann(&state, 6).await;
        let other = AppState {
            pool: db.pool().await,
            ..state.clone()
        };
        let response = login_from(
            &other,
            "203.0.113.1",
            None,
            "ann@club.example",
            "correct horse",
        )
        .await;
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn without_a_client_ip_header_a_spoofed_forwarded_for_changes_nothing() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        for n in 0..11 {
            let spoofed = format!("198.51.100.{n}");
            let response = login_from(
                &state,
                "203.0.113.1",
                Some(&spoofed),
                &format!("user{n}@club.example"),
                "wrong",
            )
            .await;
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
        let response = login_from(
            &state,
            "203.0.113.1",
            Some("198.51.100.200"),
            "ann@club.example",
            "correct horse",
        )
        .await;
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn a_successful_and_a_failed_login_each_write_an_audit_entry() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        login_from(
            &state,
            "203.0.113.5",
            None,
            "Ann@Club.example",
            "correct horse",
        )
        .await;
        login_from(&state, "203.0.113.6", None, " Bob@Club.example ", "nope").await;
        let rows = sqlx::query(
            "SELECT action, actor_kind, actor_user_id, details->>'email' AS email,
                    host(ip) AS ip, at IS NOT NULL AS has_time
             FROM skali.audit_log WHERE action LIKE 'login.%' ORDER BY id",
        )
        .fetch_all(&state.pool)
        .await
        .unwrap();
        let seen: Vec<(String, String, bool, String, String, bool)> = rows
            .iter()
            .map(|r| {
                (
                    r.get("action"),
                    r.get("actor_kind"),
                    r.get::<Option<i64>, _>("actor_user_id").is_some(),
                    r.get("email"),
                    r.get("ip"),
                    r.get("has_time"),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                (
                    "login.succeeded".into(),
                    "user".into(),
                    true,
                    "ann@club.example".into(),
                    "203.0.113.5".into(),
                    true
                ),
                (
                    "login.failed".into(),
                    "anonymous".into(),
                    false,
                    "bob@club.example".into(),
                    "203.0.113.6".into(),
                    true
                ),
            ]
        );
    }

    async fn get_as_ann(state: &AppState, path: &str) -> (StatusCode, serde_json::Value) {
        let cookie = session_cookie(&login_as_ann(state).await);
        let cookie = cookie.split(';').next().unwrap().to_string();
        get_with_cookie(state, path, Some(&cookie)).await
    }

    async fn get_with_cookie(
        state: &AppState,
        path: &str,
        cookie: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        let mut request = Request::get(path);
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let response = router(state.clone())
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        (response.status(), body_of(response).await)
    }

    fn actions(json: &serde_json::Value) -> Vec<(String, String)> {
        json["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["action"].as_str().unwrap().starts_with("login."))
            .map(|e| {
                (
                    e["action"].as_str().unwrap().to_string(),
                    e["details"]["email"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    /// ann succeeds (when logging in to read), bob fails, ann fails.
    async fn state_with_some_logins() -> (crate::testdb::TestDb, AppState) {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        login_from(&state, "203.0.113.6", None, "bob@club.example", "nope").await;
        login_from(&state, "203.0.113.5", None, "ann@club.example", "wrong").await;
        (db, state)
    }

    #[tokio::test]
    async fn the_audit_route_lists_entries_newest_first() {
        let (_db, state) = state_with_some_logins().await;
        let (status, json) = get_as_ann(&state, "/api/admin/audit").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            actions(&json),
            [
                (
                    "login.succeeded".to_string(),
                    "ann@club.example".to_string()
                ),
                ("login.failed".to_string(), "ann@club.example".to_string()),
                ("login.failed".to_string(), "bob@club.example".to_string()),
            ]
        );
    }

    #[tokio::test]
    async fn the_audit_route_filters_by_user() {
        let (_db, state) = state_with_some_logins().await;
        let (_, json) = get_as_ann(&state, "/api/admin/audit?user=Bob@club.example").await;
        assert_eq!(
            actions(&json),
            [("login.failed".to_string(), "bob@club.example".to_string())]
        );
    }

    #[tokio::test]
    async fn the_audit_route_filters_by_action() {
        let (_db, state) = state_with_some_logins().await;
        let (_, json) = get_as_ann(&state, "/api/admin/audit?action=login.succeeded").await;
        assert_eq!(
            actions(&json),
            [(
                "login.succeeded".to_string(),
                "ann@club.example".to_string()
            )]
        );
    }

    #[tokio::test]
    async fn the_audit_route_filters_link_and_logout_actions() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        post_from(
            &state,
            "/api/auth/logout",
            "203.0.113.9",
            Some(&cookie),
            None,
        )
        .await;
        let ann = ann_cookie(&state).await;
        let (_, redeemed) =
            get_with_cookie(&state, "/api/admin/audit?action=link.redeemed", Some(&ann)).await;
        let (_, logged_out) = get_with_cookie(
            &state,
            "/api/admin/audit?action=session.logged_out",
            Some(&ann),
        )
        .await;
        assert_eq!(
            (
                redeemed["entries"].as_array().unwrap().len(),
                logged_out["entries"].as_array().unwrap().len(),
            ),
            (1, 1)
        );
    }

    #[tokio::test]
    async fn the_audit_route_pages_with_before_and_limit() {
        let (_db, state) = state_with_some_logins().await;
        let (_, first) = get_as_ann(&state, "/api/admin/audit?limit=2").await;
        assert_eq!(first["entries"].as_array().unwrap().len(), 2);
        let before = first["entries"][1]["id"].as_i64().unwrap();
        let (_, second) =
            get_as_ann(&state, &format!("/api/admin/audit?limit=2&before={before}")).await;
        assert_eq!(
            actions(&second),
            [("login.failed".to_string(), "bob@club.example".to_string())]
        );
    }

    #[tokio::test]
    async fn the_audit_route_answers_401_to_anonymous_and_403_to_a_non_admin() {
        let (_db, state) = state_with_some_logins().await;
        let user = store::create_or_get_user(&state.pool, "cy@club.example", None)
            .await
            .unwrap();
        let id = sessions::create(&state.pool, user, false, None, None, Utc::now())
            .await
            .unwrap();
        let cookie = format!("{}={id}", sessions::COOKIE);
        let anonymous = get_with_cookie(&state, "/api/admin/audit", None).await.0;
        let non_admin = get_with_cookie(&state, "/api/admin/audit", Some(&cookie))
            .await
            .0;
        assert_eq!(
            (anonymous, non_admin),
            (StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN)
        );
    }

    #[tokio::test]
    async fn the_audit_rows_hold_no_password_cookie_value_or_link_secret() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let link = crate::auth::admin::create(
            &state.pool,
            "dee@club.example",
            None,
            "http://localhost:8080",
            Utc::now(),
        )
        .await
        .unwrap();
        let secret = link.split_once('#').unwrap().1.to_string();
        let redeemed = post_json(
            &state,
            "/api/auth/links/redeem",
            serde_json::json!({ "secret": secret, "password": "dees own passphrase" }),
        )
        .await;
        assert_eq!(redeemed.status(), StatusCode::NO_CONTENT);
        let login = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "dee@club.example", "password": "dees own passphrase" }),
        )
        .await;
        let cookie = session_cookie(&login);
        let cookie = cookie.split(';').next().unwrap().to_string();
        let session_id = cookie_value(&cookie);
        let logout = router(state.clone())
            .oneshot(
                Request::post("/api/auth/logout")
                    .header("origin", state.config.public_url.as_str())
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(logout.status(), StatusCode::NO_CONTENT);
        login_from(
            &state,
            "203.0.113.5",
            None,
            "dee@club.example",
            "dees wrong passphrase",
        )
        .await;
        let rows: Vec<String> =
            sqlx::query_scalar("SELECT row_to_json(a)::text FROM skali.audit_log a")
                .fetch_all(&state.pool)
                .await
                .unwrap();
        let recorded: Vec<String> =
            sqlx::query_scalar("SELECT DISTINCT action FROM skali.audit_log")
                .fetch_all(&state.pool)
                .await
                .unwrap();
        for action in ["link.redeemed", "session.logged_out"] {
            assert!(recorded.iter().any(|a| a == action), "{action} missing");
        }
        let leaked: Vec<&str> = [
            "dees own passphrase",
            "dees wrong passphrase",
            "correct horse",
        ]
        .into_iter()
        .chain([session_id.as_str(), secret.as_str()])
        .filter(|needle| rows.iter().any(|row| row.contains(needle)))
        .collect();
        assert_eq!(leaked, Vec::<&str>::new());
    }

    async fn theme_as_visitor(state: &AppState) -> serde_json::Value {
        get_with_cookie(state, "/api/theme", None).await.1
    }

    #[tokio::test]
    async fn the_theme_answer_gives_the_panel_configs_language_else_english() {
        let db = crate::testdb::TestDb::new().await;
        let mut state = state_with_admin(&db, "correct horse").await;
        let without = theme_as_visitor(&state).await["language"].clone();
        state.layout = Arc::new(
            crate::panel_config::parse(br#"{"name": "Example Club", "language": "sv"}"#, &[])
                .expect("a valid config"),
        );
        let with = theme_as_visitor(&state).await["language"].clone();
        assert_eq!((without, with), (json!("en"), json!("sv")));
    }

    async fn put_language(
        state: &AppState,
        cookie: &str,
        code: &str,
    ) -> (StatusCode, serde_json::Value) {
        let body = serde_json::json!({ "language": code });
        send_json(state, "PUT", "/api/admin/settings", cookie, body).await
    }

    fn start_in_swedish(state: &mut AppState) {
        state.layout = Arc::new(
            crate::panel_config::parse(br#"{"name": "Example Club", "language": "sv"}"#, &[])
                .expect("a valid config"),
        );
    }

    #[tokio::test]
    async fn a_stored_language_wins_over_the_panel_configs_while_the_build_has_it() {
        let db = crate::testdb::TestDb::new().await;
        let mut state = state_with_admin(&db, "correct horse").await;
        start_in_swedish(&mut state);
        let cookie = ann_cookie(&state).await;
        let (status, _) = put_language(&state, &cookie, "en").await;
        let chosen = theme_as_visitor(&state).await["language"].clone();
        let read = json_get(&state, "/api/admin/settings", &cookie).await["language"].clone();
        // No interface stores such a code: it stands for one a later build has dropped
        sqlx::query("UPDATE skali.general_settings SET language = 'xx'")
            .execute(&state.pool)
            .await
            .unwrap();
        let dropped = theme_as_visitor(&state).await["language"].clone();
        assert_eq!(
            (status, chosen, read, dropped),
            (
                StatusCode::NO_CONTENT,
                json!("en"),
                json!("en"),
                json!("sv")
            )
        );
    }

    #[tokio::test]
    async fn only_an_admin_changes_the_language() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let member = put_language(&state, &bob, "sv").await.0;
        let visitor = put_language(&state, "", "sv").await.0;
        let language = theme_as_visitor(&state).await["language"].clone();
        assert_eq!(
            (member, visitor, language),
            (StatusCode::FORBIDDEN, StatusCode::UNAUTHORIZED, json!("en"))
        );
    }

    #[tokio::test]
    async fn an_unknown_language_is_refused_with_a_reason_and_nothing_is_stored() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        put_language(&state, &cookie, "sv").await;
        let body = json!({ "timezone": "Pacific/Auckland", "language": "xx" });
        let refused = send_json(&state, "PUT", "/api/admin/settings", &cookie, body).await;
        let settings = json_get(&state, "/api/admin/settings", &cookie).await;
        assert_eq!(
            (refused, settings),
            (
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    json!({ "reason": "language_unknown" })
                ),
                json!({ "timezone": "Europe/Stockholm", "language": "sv" })
            )
        );
    }

    #[tokio::test]
    async fn a_change_of_language_is_audited_and_saving_the_chosen_one_is_not() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        for code in ["sv", "sv", "en"] {
            put_language(&state, &cookie, code).await;
        }
        let path = "/api/admin/audit?action=settings.language_set";
        let log = json_get(&state, path, &cookie).await;
        // Newest first
        let entries: Vec<_> = log["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["details"].clone())
            .collect();
        assert_eq!(entries, [json!({ "to": "en" }), json!({ "to": "sv" })]);
    }

    #[tokio::test]
    async fn resetting_the_theme_leaves_the_language() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        put_language(&state, &cookie, "sv").await;
        let (status, _) = send_json(&state, "DELETE", "/api/admin/theme", &cookie, json!({})).await;
        let language = theme_as_visitor(&state).await["language"].clone();
        assert_eq!((status, language), (StatusCode::NO_CONTENT, json!("sv")));
    }

    #[tokio::test]
    async fn colours_an_admin_sets_are_served_to_a_visitor() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (status, _) = send_json(
            &state,
            "PATCH",
            "/api/admin/theme",
            &cookie,
            json!({ "hero": "#17402F", "accent": "#f5cf5b" }),
        )
        .await;
        assert_eq!(
            (status, theme_as_visitor(&state).await),
            (
                StatusCode::NO_CONTENT,
                json!({ "hero": "#17402f", "accent": "#f5cf5b", "primary": null, "secondary": null, "page": null, "logo": null, "background_image": null, "background": "plain", "language": "en" })
            )
        );
    }

    #[tokio::test]
    async fn an_invalid_colour_is_refused_with_a_reason_naming_it() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let answer = send_json(
            &state,
            "PATCH",
            "/api/admin/theme",
            &cookie,
            json!({ "hero": "#17402f", "accent": "red" }),
        )
        .await;
        assert_eq!(
            answer,
            (
                StatusCode::BAD_REQUEST,
                json!({ "reason": "invalid_colour_accent" })
            )
        );
    }

    #[tokio::test]
    async fn a_colour_whose_text_is_hard_to_read_is_refused_and_nothing_is_saved() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        // a grey that neither light nor dark text reaches 4.5:1 on
        let mut answers = Vec::new();
        for part in ["hero", "accent", "primary"] {
            let mut change = json!({ "hero": "#17402f", "accent": "#f5cf5b" });
            change[part] = json!("#777777");
            answers.push(send_json(&state, "PATCH", "/api/admin/theme", &cookie, change).await);
        }
        let refused = |reason: &str| {
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({ "reason": reason }),
            )
        };
        assert_eq!(
            (answers, theme_as_visitor(&state).await),
            (
                vec![
                    refused("low_contrast_hero"),
                    refused("low_contrast_accent"),
                    refused("low_contrast_primary")
                ],
                json!({ "hero": null, "accent": null, "primary": null, "secondary": null, "page": null, "logo": null, "background_image": null, "background": "plain", "language": "en" })
            )
        );
    }

    #[tokio::test]
    async fn an_accent_that_is_hard_to_read_on_the_hero_is_refused_and_nothing_is_saved() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let patch = |change| send_json(&state, "PATCH", "/api/admin/theme", &cookie, change);
        // each reads with its own button text, but orange on this wine is 4.4:1
        let pair = patch(json!({ "hero": "#6e1e2d", "accent": "#f2882b" })).await;
        // the other of the two is the one that is stored, or else skali's default
        let hero_alone = patch(json!({ "hero": "#f5cf5b" })).await;
        patch(json!({ "hero": "#17402f", "accent": "#f5cf5b" })).await;
        let accent_alone = patch(json!({ "accent": "#43204f" })).await;
        let refused = (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({ "reason": "low_contrast_accent_on_hero" }),
        );
        let stored = theme_as_visitor(&state).await;
        assert_eq!(
            (
                [pair, hero_alone, accent_alone],
                [&stored["hero"], &stored["accent"]]
            ),
            (
                [refused.clone(), refused.clone(), refused],
                [&json!("#17402f"), &json!("#f5cf5b")]
            )
        );
    }

    #[tokio::test]
    async fn secondary_and_page_colours_are_stored_audited_and_reset() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let change = json!({ "secondary": "#9b2d40", "page": "#f8f3ec" });
        send_json(&state, "PATCH", "/api/admin/theme", &cookie, change.clone()).await;
        let stored = theme_as_visitor(&state).await;
        let audited = audit_entries(&state, "theme.colours_set").await;
        delete_with_cookie(&state, "/api/admin/theme", &cookie).await;
        let after = theme_as_visitor(&state).await;
        assert_eq!(
            (
                [&stored["secondary"], &stored["page"]],
                audited
                    .iter()
                    .map(|e| [&e.details["secondary"], &e.details["page"]].map(Clone::clone))
                    .collect::<Vec<_>>(),
                [&after["secondary"], &after["page"]],
            ),
            (
                [&json!("#9b2d40"), &json!("#f8f3ec")],
                vec![[json!("#9b2d40"), json!("#f8f3ec")]],
                [&json!(null), &json!(null)],
            )
        );
    }

    #[tokio::test]
    async fn a_secondary_colour_whose_text_is_hard_to_read_is_refused_and_nothing_is_saved() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let change = json!({ "hero": "#17402f", "secondary": "#777777" });
        let answer = send_json(&state, "PATCH", "/api/admin/theme", &cookie, change).await;
        assert_eq!(
            (answer, theme_as_visitor(&state).await["hero"].clone()),
            (
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    json!({ "reason": "low_contrast_secondary" })
                ),
                json!(null)
            )
        );
    }

    #[tokio::test]
    async fn a_page_colour_too_close_to_the_text_is_refused_and_nothing_is_saved() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        // white text reads well on this blue, but the page's text is dark
        let change = json!({ "hero": "#17402f", "page": "#1f5f8b" });
        let answer = send_json(&state, "PATCH", "/api/admin/theme", &cookie, change).await;
        assert_eq!(
            (answer, theme_as_visitor(&state).await["hero"].clone()),
            (
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    json!({ "reason": "low_contrast_page" })
                ),
                json!(null)
            )
        );
    }

    #[tokio::test]
    async fn an_unknown_field_in_a_theme_change_is_refused() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let change = json!({ "hero": "#17402f", "surface": "#ffffff" });
        let (status, _) = send_json(&state, "PATCH", "/api/admin/theme", &cookie, change).await;
        assert_eq!(
            (status, theme_as_visitor(&state).await["hero"].clone()),
            (StatusCode::UNPROCESSABLE_ENTITY, json!(null))
        );
    }

    #[tokio::test]
    async fn resetting_the_theme_gives_the_defaults() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        send_json(
            &state,
            "PATCH",
            "/api/admin/theme",
            &cookie,
            json!({ "hero": "#17402f", "accent": "#f5cf5b" }),
        )
        .await;
        let status = delete_with_cookie(&state, "/api/admin/theme", &cookie).await;
        assert_eq!(
            (status, theme_as_visitor(&state).await),
            (
                StatusCode::NO_CONTENT,
                json!({ "hero": null, "accent": null, "primary": null, "secondary": null, "page": null, "logo": null, "background_image": null, "background": "plain", "language": "en" })
            )
        );
    }

    #[tokio::test]
    async fn only_an_admin_may_change_or_reset_the_theme() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, member) = dee_with_session(&state, &cookie).await;
        let mut answers = Vec::new();
        for method in ["PATCH", "DELETE"] {
            for cookie in ["", member.as_str()] {
                let body = json!({ "hero": "#17402f" });
                answers.push(
                    send_json(&state, method, "/api/admin/theme", cookie, body)
                        .await
                        .0,
                );
            }
        }
        let refused = [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN];
        assert_eq!(answers, [refused, refused].concat());
    }

    #[tokio::test]
    async fn the_audit_log_says_what_the_colours_were_before_a_change() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let change = json!({ "hero": "#17402f" });
        send_json(&state, "PATCH", "/api/admin/theme", &cookie, change).await;
        delete_with_cookie(&state, "/api/admin/theme", &cookie).await;
        undo_theme(&state, &cookie).await;
        let mut details = Vec::new();
        for action in ["theme.colours_set", "theme.reset", "theme.colours_restored"] {
            let entries = audit_entries(&state, action).await;
            details.push(entries.into_iter().map(|e| e.details).collect::<Vec<_>>());
        }
        let colours = |hero: Option<&str>| json!({ "hero": hero, "accent": null, "primary": null, "secondary": null, "page": null });
        assert_eq!(
            details,
            [
                vec![json!({ "hero": "#17402f", "before": colours(None) })],
                vec![json!({ "before": colours(Some("#17402f")) })],
                vec![json!({ "before": colours(None) })],
            ]
        );
    }

    #[tokio::test]
    async fn a_reset_saved_as_a_change_is_logged_as_a_reset() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let patch = |change| send_json(&state, "PATCH", "/api/admin/theme", &cookie, change);
        patch(json!({ "hero": "#17402f", "page": "#f8f3ec" })).await;
        // one colour back to the default is a change; the last one is a reset
        patch(json!({ "page": null })).await;
        patch(json!({ "hero": null })).await;
        let changes = audit_entries(&state, "theme.colours_set").await.len();
        let resets: Vec<_> = audit_entries(&state, "theme.reset")
            .await
            .into_iter()
            .map(|entry| entry.details)
            .collect();
        let before = json!({ "hero": "#17402f", "accent": null, "primary": null, "secondary": null, "page": null });
        assert_eq!((changes, resets), (2, vec![json!({ "before": before })]));
    }

    #[tokio::test]
    async fn the_colours_from_before_a_save_can_be_brought_back() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let patch = |change| send_json(&state, "PATCH", "/api/admin/theme", &cookie, change);
        patch(json!({ "hero": "#17402f", "accent": "#f5cf5b" })).await;
        patch(json!({ "hero": "#43204f", "accent": "#ffa3b5", "page": "#f8f6f9" })).await;
        let (status, _) = undo_theme(&state, &cookie).await;
        let theme = theme_as_visitor(&state).await;
        assert_eq!(
            (status, [&theme["hero"], &theme["accent"], &theme["page"]]),
            (
                StatusCode::NO_CONTENT,
                [&json!("#17402f"), &json!("#f5cf5b"), &json!(null)]
            )
        );
    }

    #[tokio::test]
    async fn a_reset_through_the_api_can_be_undone() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let change = json!({ "hero": "#17402f" });
        send_json(&state, "PATCH", "/api/admin/theme", &cookie, change).await;
        delete_with_cookie(&state, "/api/admin/theme", &cookie).await;
        undo_theme(&state, &cookie).await;
        assert_eq!(theme_as_visitor(&state).await["hero"], json!("#17402f"));
    }

    #[tokio::test]
    async fn what_changes_no_colour_leaves_what_can_be_brought_back() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let patch = |change| send_json(&state, "PATCH", "/api/admin/theme", &cookie, change);
        patch(json!({ "hero": "#17402f" })).await;
        patch(json!({ "hero": "#43204f" })).await;
        // the stored colour again, and the background alone
        patch(json!({ "hero": "#43204f" })).await;
        patch(json!({ "background": "plain" })).await;
        undo_theme(&state, &cookie).await;
        assert_eq!(theme_as_visitor(&state).await["hero"], json!("#17402f"));
    }

    #[tokio::test]
    async fn an_undo_can_be_undone() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let change = json!({ "hero": "#17402f" });
        send_json(&state, "PATCH", "/api/admin/theme", &cookie, change).await;
        undo_theme(&state, &cookie).await;
        let undone = theme_as_visitor(&state).await["hero"].clone();
        undo_theme(&state, &cookie).await;
        let redone = theme_as_visitor(&state).await["hero"].clone();
        assert_eq!((undone, redone), (json!(null), json!("#17402f")));
    }

    #[tokio::test]
    async fn a_colour_given_as_null_is_stored_as_skalis_default() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let patch = |change| send_json(&state, "PATCH", "/api/admin/theme", &cookie, change);
        patch(json!({ "hero": "#17402f", "accent": "#f5cf5b" })).await;
        let (status, _) = patch(json!({ "hero": null, "accent": null })).await;
        let theme = theme_as_visitor(&state).await;
        assert_eq!(
            (status, [&theme["hero"], &theme["accent"]]),
            (StatusCode::NO_CONTENT, [&json!(null), &json!(null)])
        );
    }

    #[tokio::test]
    async fn undo_brings_back_the_colours_from_before_they_were_given_as_null() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let patch = |change| send_json(&state, "PATCH", "/api/admin/theme", &cookie, change);
        patch(json!({ "hero": "#17402f", "accent": "#f5cf5b" })).await;
        patch(json!({ "hero": null, "accent": null })).await;
        undo_theme(&state, &cookie).await;
        let theme = theme_as_visitor(&state).await;
        assert_eq!(
            [&theme["hero"], &theme["accent"]],
            [&json!("#17402f"), &json!("#f5cf5b")]
        );
    }

    #[tokio::test]
    async fn a_default_accent_that_is_hard_to_read_on_the_stored_hero_is_refused() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let patch = |change| send_json(&state, "PATCH", "/api/admin/theme", &cookie, change);
        // skali's orange on this red is 4.4:1
        patch(json!({ "hero": "#862638", "accent": "#f5cf5b" })).await;
        let answer = patch(json!({ "accent": null })).await;
        assert_eq!(
            answer,
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({ "reason": "low_contrast_accent_on_hero" })
            )
        );
    }

    #[tokio::test]
    async fn there_is_nothing_to_undo_until_the_colours_have_changed() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let path = "/api/admin/theme/undo";
        let before = get_with_cookie(&state, path, Some(&cookie)).await.1;
        let refused = undo_theme(&state, &cookie).await;
        let change = json!({ "hero": "#17402f" });
        send_json(&state, "PATCH", "/api/admin/theme", &cookie, change).await;
        let after = get_with_cookie(&state, path, Some(&cookie)).await.1;
        assert_eq!(
            (before, refused, after),
            (
                json!({ "available": false }),
                (StatusCode::CONFLICT, json!({ "reason": "nothing_to_undo" })),
                json!({ "available": true })
            )
        );
    }

    #[tokio::test]
    async fn only_an_admin_may_undo_a_change_of_the_theme() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, member) = dee_with_session(&state, &cookie).await;
        let mut answers = Vec::new();
        for cookie in ["", member.as_str()] {
            answers.push(undo_theme(&state, cookie).await.0);
        }
        assert_eq!(answers, [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN]);
    }

    async fn undo_theme(state: &AppState, cookie: &str) -> (StatusCode, serde_json::Value) {
        send_json(state, "POST", "/api/admin/theme/undo", cookie, json!({})).await
    }

    /// The smallest content skali takes for a PNG: its magic bytes.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nlogo";

    async fn put_logo(
        state: &AppState,
        cookie: &str,
        bytes: impl Into<Body>,
    ) -> (StatusCode, serde_json::Value) {
        put_image(state, "/api/admin/theme/logo", cookie, bytes).await
    }

    async fn put_image(
        state: &AppState,
        path: &str,
        cookie: &str,
        bytes: impl Into<Body>,
    ) -> (StatusCode, serde_json::Value) {
        let request = Request::put(path);
        let response = router(state.clone())
            .oneshot(
                request
                    .header("origin", state.config.public_url.as_str())
                    .header(header::COOKIE, cookie)
                    .body(bytes.into())
                    .unwrap(),
            )
            .await
            .unwrap();
        (response.status(), body_of(response).await)
    }

    /// The logo as a visitor gets it: status, the headers that matter and
    /// the bytes.
    async fn logo_as_visitor(state: &AppState) -> (StatusCode, [String; 3], Vec<u8>) {
        let response = router(state.clone())
            .oneshot(
                Request::get("/api/images/logo")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let headers = [
            header::CONTENT_TYPE,
            header::CACHE_CONTROL,
            header::X_CONTENT_TYPE_OPTIONS,
        ]
        .map(|name| {
            let value = response.headers().get(name);
            value.map_or_else(String::new, |v| v.to_str().unwrap().to_string())
        });
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, headers, bytes.to_vec())
    }

    #[tokio::test]
    async fn a_logo_an_admin_uploads_is_served_to_a_visitor() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let formats: [(&[u8], &str); 3] = [
            (PNG, "image/png"),
            (b"RIFF\x04\0\0\0WEBPlogo", "image/webp"),
            (b"\xff\xd8\xfflogo", "image/jpeg"),
        ];
        for (bytes, content_type) in formats {
            let (status, _) = put_logo(&state, &cookie, bytes).await;
            let headers = [
                content_type,
                "public, max-age=31536000, immutable",
                "nosniff",
            ]
            .map(String::from);
            assert_eq!(
                (status, logo_as_visitor(&state).await),
                (
                    StatusCode::NO_CONTENT,
                    (StatusCode::OK, headers, bytes.to_vec())
                )
            );
        }
    }

    #[tokio::test]
    async fn a_file_that_is_no_png_webp_or_jpeg_by_content_is_refused() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let svg: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg"><script/></svg>"#;
        let renamed: &[u8] = b"#!/bin/sh\necho this is logo.png";
        let riff: &[u8] = b"RIFF\x04\0\0\0WAVEsound";
        let mut answers = Vec::new();
        for bytes in [svg, renamed, riff, b""] {
            answers.push(put_logo(&state, &cookie, bytes).await);
        }
        let refused = (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            json!({ "reason": "unsupported_image" }),
        );
        assert_eq!(
            (answers, logo_as_visitor(&state).await.0),
            (vec![refused; 4], StatusCode::NOT_FOUND)
        );
    }

    #[tokio::test]
    async fn a_logo_over_one_megabyte_is_refused() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let png_of = |size: usize| {
            let mut bytes = PNG.to_vec();
            bytes.resize(size, 0);
            bytes
        };
        let mut answers = Vec::new();
        // the largest allowed, one byte more, and more than any body may be
        for size in [1024 * 1024, 1024 * 1024 + 1, 3 * 1024 * 1024] {
            answers.push(put_logo(&state, &cookie, png_of(size)).await);
        }
        let refused = (
            StatusCode::PAYLOAD_TOO_LARGE,
            json!({ "reason": "image_too_large" }),
        );
        assert_eq!(
            answers,
            [
                (StatusCode::NO_CONTENT, serde_json::Value::Null),
                refused.clone(),
                refused
            ]
        );
    }

    #[tokio::test]
    async fn the_theme_names_the_logo_by_an_address_that_changes_with_it() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let mut addresses = Vec::new();
        for last in *b"12" {
            put_logo(&state, &cookie, [PNG, &[last]].concat()).await;
            addresses.push(theme_as_visitor(&state).await["logo"].clone());
        }
        let named = |address: &serde_json::Value| {
            let address = address.as_str().unwrap_or_default();
            address.starts_with("/api/images/logo?v=")
        };
        assert!(
            addresses.iter().all(named) && addresses[0] != addresses[1],
            "{addresses:?}"
        );
    }

    #[tokio::test]
    async fn removing_the_logo_gives_the_default_logo() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        put_logo(&state, &cookie, PNG).await;
        let status = delete_with_cookie(&state, "/api/admin/theme/logo", &cookie).await;
        let named = theme_as_visitor(&state).await["logo"].clone();
        assert_eq!(
            (status, named, logo_as_visitor(&state).await.0),
            (
                StatusCode::NO_CONTENT,
                serde_json::Value::Null,
                StatusCode::NOT_FOUND
            )
        );
    }

    #[tokio::test]
    async fn only_an_admin_may_upload_or_remove_the_logo() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, member) = dee_with_session(&state, &cookie).await;
        let mut answers = Vec::new();
        for cookie in ["", member.as_str()] {
            answers.push(put_logo(&state, cookie, PNG).await.0);
            answers.push(delete_with_cookie(&state, "/api/admin/theme/logo", cookie).await);
        }
        let [anonymous, forbidden] = [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN];
        assert_eq!(answers, [anonymous, anonymous, forbidden, forbidden]);
    }

    #[tokio::test]
    async fn every_logo_upload_and_removal_is_audited_without_the_bytes() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        put_logo(&state, &cookie, PNG).await;
        delete_with_cookie(&state, "/api/admin/theme/logo", &cookie).await;
        // there is nothing to remove, so nothing to tell
        delete_with_cookie(&state, "/api/admin/theme/logo", &cookie).await;
        put_logo(&state, &cookie, PNG).await;
        delete_with_cookie(&state, "/api/admin/theme/logo", &cookie).await;
        let mut details = Vec::new();
        for action in ["theme.logo_set", "theme.logo_removed"] {
            let entries = audit_entries(&state, action).await;
            details.push(entries.into_iter().map(|e| e.details).collect::<Vec<_>>());
        }
        let logo = json!({ "content_type": "image/png", "size": PNG.len() });
        assert_eq!(details, vec![vec![logo; 2]; 2]);
    }

    /// The background as a visitor gets it, at the address the theme names.
    async fn background_as_visitor(state: &AppState) -> (StatusCode, String, Vec<u8>) {
        let theme = theme_as_visitor(state).await;
        let address = theme["background_image"].as_str();
        let address = address.unwrap_or("/api/images/background");
        let response = router(state.clone())
            .oneshot(Request::get(address).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let cache = response.headers().get(header::CACHE_CONTROL);
        let cache = cache.map_or_else(String::new, |v| v.to_str().unwrap().to_string());
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, cache, bytes.to_vec())
    }

    async fn put_background(
        state: &AppState,
        cookie: &str,
        bytes: impl Into<Body>,
    ) -> (StatusCode, serde_json::Value) {
        put_image(state, "/api/admin/theme/background-image", cookie, bytes).await
    }

    #[tokio::test]
    async fn a_background_an_admin_uploads_is_served_to_a_visitor() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (status, _) = put_background(&state, &cookie, PNG).await;
        let cache = "public, max-age=31536000, immutable".to_string();
        assert_eq!(
            (status, background_as_visitor(&state).await),
            (
                StatusCode::NO_CONTENT,
                (StatusCode::OK, cache, PNG.to_vec())
            )
        );
    }

    #[tokio::test]
    async fn a_background_that_is_no_image_or_over_two_megabytes_is_refused() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let svg: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg"><script/></svg>"#;
        let png_of = |size: usize| {
            let mut bytes = PNG.to_vec();
            bytes.resize(size, 0);
            bytes
        };
        let mut answers = Vec::new();
        for bytes in [svg.to_vec(), b"a text".to_vec()] {
            answers.push(put_background(&state, &cookie, bytes).await);
        }
        // one byte more than allowed, then the largest allowed
        for size in [2 * 1024 * 1024 + 1, 2 * 1024 * 1024] {
            answers.push(put_background(&state, &cookie, png_of(size)).await);
        }
        let unsupported = (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            json!({ "reason": "unsupported_image" }),
        );
        let too_large = (
            StatusCode::PAYLOAD_TOO_LARGE,
            json!({ "reason": "image_too_large" }),
        );
        assert_eq!(
            answers,
            [
                unsupported.clone(),
                unsupported,
                too_large,
                (StatusCode::NO_CONTENT, serde_json::Value::Null),
            ]
        );
    }

    #[tokio::test]
    async fn an_image_background_is_refused_until_an_image_is_stored() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let choose = json!({ "background": "image", "hero": "#17402f" });
        let refused = send_json(&state, "PATCH", "/api/admin/theme", &cookie, choose.clone()).await;
        let unchanged = theme_as_visitor(&state).await;
        put_background(&state, &cookie, PNG).await;
        let (accepted, _) = send_json(&state, "PATCH", "/api/admin/theme", &cookie, choose).await;
        let chosen = theme_as_visitor(&state).await["background"].clone();
        let reason = json!({ "reason": "no_background_image" });
        assert_eq!(
            (refused, unchanged["hero"].clone(), accepted, chosen),
            (
                (StatusCode::CONFLICT, reason),
                serde_json::Value::Null,
                StatusCode::NO_CONTENT,
                json!("image")
            )
        );
    }

    #[tokio::test]
    async fn removing_the_background_gives_a_plain_one() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        put_background(&state, &cookie, PNG).await;
        let choose = json!({ "background": "image" });
        send_json(&state, "PATCH", "/api/admin/theme", &cookie, choose).await;
        let path = "/api/admin/theme/background-image";
        let status = delete_with_cookie(&state, path, &cookie).await;
        let theme = theme_as_visitor(&state).await;
        assert_eq!(
            (
                status,
                theme["background"].clone(),
                theme["background_image"].clone(),
                background_as_visitor(&state).await.0,
            ),
            (
                StatusCode::NO_CONTENT,
                json!("plain"),
                serde_json::Value::Null,
                StatusCode::NOT_FOUND,
            )
        );
    }

    #[tokio::test]
    async fn resetting_the_theme_leaves_the_logo_and_the_background_image() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        put_logo(&state, &cookie, PNG).await;
        put_background(&state, &cookie, PNG).await;
        let choose = json!({ "background": "image" });
        send_json(&state, "PATCH", "/api/admin/theme", &cookie, choose).await;
        let before = theme_as_visitor(&state).await;
        let status = delete_with_cookie(&state, "/api/admin/theme", &cookie).await;
        assert_eq!(
            (
                status,
                theme_as_visitor(&state).await,
                logo_as_visitor(&state).await.0,
                background_as_visitor(&state).await.0,
            ),
            (
                StatusCode::NO_CONTENT,
                before,
                StatusCode::OK,
                StatusCode::OK
            )
        );
    }

    #[tokio::test]
    async fn only_an_admin_may_upload_or_remove_the_background() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, member) = dee_with_session(&state, &cookie).await;
        let mut answers = Vec::new();
        for cookie in ["", member.as_str()] {
            answers.push(put_background(&state, cookie, PNG).await.0);
            let path = "/api/admin/theme/background-image";
            answers.push(delete_with_cookie(&state, path, cookie).await);
        }
        let [anonymous, forbidden] = [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN];
        assert_eq!(answers, [anonymous, anonymous, forbidden, forbidden]);
    }

    #[tokio::test]
    async fn every_background_upload_removal_and_change_of_kind_is_audited() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        put_background(&state, &cookie, PNG).await;
        // the second time it is an image already, so nothing changes
        for _ in 0..2 {
            let choose = json!({ "background": "image" });
            send_json(&state, "PATCH", "/api/admin/theme", &cookie, choose).await;
        }
        let path = "/api/admin/theme/background-image";
        delete_with_cookie(&state, path, &cookie).await;
        let mut details = Vec::new();
        for action in [
            "theme.background_set",
            "theme.background_kind_set",
            "theme.background_removed",
            "theme.colours_set",
        ] {
            let entries = audit_entries(&state, action).await;
            details.push(entries.into_iter().map(|e| e.details).collect::<Vec<_>>());
        }
        let image = json!({ "content_type": "image/png", "size": PNG.len() });
        let kind = |kind: &str| json!({ "background": kind });
        assert_eq!(
            details,
            [
                vec![image.clone()],
                vec![kind("plain"), kind("image")],
                vec![image],
                vec![]
            ]
        );
    }

    async fn ann_cookie(state: &AppState) -> String {
        let cookie = session_cookie(&login_as_ann(state).await);
        cookie.split(';').next().unwrap().to_string()
    }

    async fn invite(
        state: &AppState,
        cookie: &str,
        email: &str,
    ) -> (StatusCode, serde_json::Value) {
        let response = post_with_cookie(
            state,
            "/api/admin/users",
            cookie,
            serde_json::json!({ "email": email }),
        )
        .await;
        (response.status(), body_of(response).await)
    }

    #[tokio::test]
    async fn inviting_a_user_returns_the_user_and_a_link_and_the_status_is_invited() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (status, json) = invite(&state, &cookie, "Dee@Club.example").await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(
            (
                json["user"]["email"].as_str(),
                json["user"]["display_name"].as_str(),
                json["user"]["status"].as_str(),
                json["link"]
                    .as_str()
                    .map(|l| l.starts_with("http://localhost:8080/setup#")),
            ),
            (
                Some("dee@club.example"),
                Some("Dee"),
                Some("invited"),
                Some(true)
            )
        );
    }

    fn secret_of(invited: &serde_json::Value) -> String {
        invited["link"]
            .as_str()
            .unwrap()
            .split_once('#')
            .unwrap()
            .1
            .to_string()
    }

    async fn redeem(state: &AppState, secret: &str, password: &str) -> StatusCode {
        post_json(
            state,
            "/api/auth/links/redeem",
            serde_json::json!({ "secret": secret, "password": password }),
        )
        .await
        .status()
    }

    #[tokio::test]
    async fn redeeming_an_invitation_makes_the_user_active_and_able_to_log_in() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        assert_eq!(
            redeem(&state, &secret_of(&invited), "dees own passphrase").await,
            StatusCode::NO_CONTENT
        );
        let login = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "dee@club.example", "password": "dees own passphrase" }),
        )
        .await;
        assert_eq!(login.status(), StatusCode::OK);
        let status: String =
            sqlx::query_scalar("SELECT status FROM skali.users WHERE email = 'dee@club.example'")
                .fetch_one(&state.pool)
                .await
                .unwrap();
        assert_eq!(status, "active");
    }

    #[tokio::test]
    async fn an_invitation_cannot_be_redeemed_twice() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        let secret = secret_of(&invited);
        redeem(&state, &secret, "dees own passphrase").await;
        assert_eq!(
            redeem(&state, &secret, "another passphrase").await,
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn a_refused_link_answers_400_with_why() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let user = store::create_or_get_user(&state.pool, "dee@club.example", None)
            .await
            .unwrap();
        let mut answers = Vec::new();
        for purpose in [Purpose::Setup, Purpose::Invitation, Purpose::Password] {
            let long_ago = Utc::now() - purpose.lifetime() - chrono::Duration::minutes(1);
            let expired = links::issue(&state.pool, purpose, user, None, long_ago)
                .await
                .unwrap();
            answers.push(redeem_answer(&state, &expired).await);
            let used = links::issue(&state.pool, purpose, user, None, Utc::now())
                .await
                .unwrap();
            redeem(&state, &used, "dees own passphrase").await;
            answers.push(redeem_answer(&state, &used).await);
        }
        answers.push(redeem_answer(&state, "not-a-real-secret").await);
        let refused = |reason: &str| {
            (
                StatusCode::BAD_REQUEST,
                serde_json::json!({ "reason": reason }),
            )
        };
        let mut expected: Vec<_> = (0..3)
            .flat_map(|_| [refused("expired"), refused("used")])
            .collect();
        expected.push(refused("unknown"));
        assert_eq!(answers, expected);
    }

    async fn redeem_answer(state: &AppState, secret: &str) -> (StatusCode, serde_json::Value) {
        let response = post_json(
            state,
            "/api/auth/links/redeem",
            serde_json::json!({ "secret": secret, "password": "dees own passphrase" }),
        )
        .await;
        (response.status(), body_of(response).await)
    }

    #[tokio::test]
    async fn inviting_an_existing_email_answers_409_email_taken() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (status, json) = invite(&state, &cookie, " ANN@club.example").await;
        assert_eq!(
            (status, json["reason"].as_str()),
            (StatusCode::CONFLICT, Some("email_taken"))
        );
    }

    #[tokio::test]
    async fn the_users_route_lists_status_groups_roles_and_last_login() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        invite(&state, &cookie, "dee@club.example").await;
        let (status, json) = get_with_cookie(&state, "/api/admin/users", Some(&cookie)).await;
        assert_eq!(status, StatusCode::OK);
        let users = json["users"].as_array().unwrap();
        let ann = users.iter().find(|u| u["email"] == "ann@club.example");
        let dee = users.iter().find(|u| u["email"] == "dee@club.example");
        let (ann, dee) = (ann.unwrap(), dee.unwrap());
        assert_eq!(
            (
                ann["status"].as_str(),
                ann["last_login_at"].is_string(),
                dee["status"].as_str(),
                dee["last_login_at"].is_null(),
                dee["groups"].is_array(),
                dee["scoped_roles"].is_array(),
            ),
            (Some("active"), true, Some("invited"), true, true, true)
        );
    }

    #[tokio::test]
    async fn the_users_route_lists_each_users_groups_by_name_and_none_as_empty() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        invite(&state, &cookie, "dee@club.example").await;
        let dee = crate::auth::store::list_users(&state.pool)
            .await
            .unwrap()
            .into_iter()
            .find(|u| u.email.as_deref() == Some("dee@club.example"))
            .unwrap();
        for name in ["coaches", "board"] {
            crate::auth::store::create_group(&state.pool, name, name)
                .await
                .unwrap();
            crate::auth::store::add_member(&state.pool, name, dee.id)
                .await
                .unwrap();
        }
        let (_, json) = get_with_cookie(&state, "/api/admin/users", Some(&cookie)).await;
        let users = json["users"].as_array().unwrap();
        let groups_of =
            |email: &str| users.iter().find(|u| u["email"] == email).unwrap()["groups"].clone();
        assert_eq!(
            (groups_of("dee@club.example"), groups_of("ann@club.example")),
            (
                serde_json::json!(["board", "coaches"]),
                serde_json::json!([])
            )
        );
    }

    #[tokio::test]
    async fn the_users_routes_answer_401_to_anonymous_and_403_to_a_non_admin() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        redeem(&state, &secret_of(&invited), "dees own passphrase").await;
        let login = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "dee@club.example", "password": "dees own passphrase" }),
        )
        .await;
        let dee_cookie = session_cookie(&login);
        let dee_cookie = dee_cookie.split(';').next().unwrap().to_string();
        let get = |cookie: Option<String>| {
            let state = state.clone();
            async move {
                get_with_cookie(&state, "/api/admin/users", cookie.as_deref())
                    .await
                    .0
            }
        };
        let post = |cookie: Option<String>| {
            let state = state.clone();
            async move {
                let body = serde_json::json!({ "email": "eve@club.example" });
                match cookie {
                    Some(cookie) => post_with_cookie(&state, "/api/admin/users", &cookie, body)
                        .await
                        .status(),
                    None => post_json(&state, "/api/admin/users", body).await.status(),
                }
            }
        };
        assert_eq!(
            (
                get(None).await,
                get(Some(dee_cookie.clone())).await,
                post(None).await,
                post(Some(dee_cookie)).await
            ),
            (
                StatusCode::UNAUTHORIZED,
                StatusCode::FORBIDDEN,
                StatusCode::UNAUTHORIZED,
                StatusCode::FORBIDDEN
            )
        );
    }

    #[tokio::test]
    async fn a_log_capture_during_invitation_and_redemption_holds_no_link_secret() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let logs = crate::recording::record_logs();
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        let secret = secret_of(&invited);
        redeem(&state, &secret, "dees own passphrase").await;
        let logged = logs.text();
        assert!(!logged.contains(&secret), "{logged}");
    }

    async fn password_link(
        state: &AppState,
        cookie: &str,
        user: i64,
    ) -> (StatusCode, serde_json::Value) {
        let response = post_with_cookie(
            state,
            &format!("/api/admin/users/{user}/password-link"),
            cookie,
            serde_json::json!({}),
        )
        .await;
        (response.status(), body_of(response).await)
    }

    async fn post_from(
        state: &AppState,
        path: &str,
        peer: &str,
        cookie: Option<&str>,
        body: Option<serde_json::Value>,
    ) -> StatusCode {
        let mut request = Request::post(path)
            .header("origin", state.config.public_url.as_str())
            .header("content-type", "application/json");
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let body = body.map_or_else(Body::empty, |body| Body::from(body.to_string()));
        let mut request = request.body(body).unwrap();
        let peer: SocketAddr = format!("{peer}:4000").parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        router(state.clone())
            .oneshot(request)
            .await
            .unwrap()
            .status()
    }

    async fn audit_entries(state: &AppState, action: &str) -> Vec<crate::auth::audit::Entry> {
        crate::auth::audit::list(
            &state.pool,
            &crate::auth::audit::Filter {
                action: Some(action.to_string()),
                limit: 10,
                ..Default::default()
            },
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn redeeming_a_link_writes_an_entry_with_account_kind_and_address() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        let status = post_from(
            &state,
            "/api/auth/links/redeem",
            "203.0.113.9",
            None,
            Some(serde_json::json!({
                "secret": secret_of(&invited),
                "password": "dees own passphrase"
            })),
        )
        .await;
        let entries = audit_entries(&state, "link.redeemed").await;
        let seen: Vec<_> = entries
            .iter()
            .filter(|e| e.ip.as_deref() == Some("203.0.113.9"))
            .map(|e| {
                (
                    e.actor_kind.as_str(),
                    e.actor_user_id.is_some(),
                    e.details["purpose"].clone(),
                )
            })
            .collect();
        assert_eq!(
            (status, seen),
            (
                StatusCode::NO_CONTENT,
                vec![("user", true, serde_json::json!("invitation"))]
            )
        );
    }

    #[tokio::test]
    async fn a_refused_redemption_writes_an_entry_without_account_or_secret() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let status = post_from(
            &state,
            "/api/auth/links/redeem",
            "203.0.113.9",
            None,
            Some(serde_json::json!({
                "secret": "not-a-real-secret-0123",
                "password": "dees own passphrase"
            })),
        )
        .await;
        let entries = audit_entries(&state, "link.refused").await;
        let seen: Vec<_> = entries
            .iter()
            .map(|e| {
                (
                    e.actor_kind.as_str(),
                    e.actor_user_id.is_some(),
                    e.target_id.is_some(),
                    e.ip.as_deref(),
                    e.details.to_string().contains("not-a-real-secret-0123"),
                )
            })
            .collect();
        assert_eq!(
            (status, seen),
            (
                StatusCode::BAD_REQUEST,
                vec![("anonymous", false, false, Some("203.0.113.9"), false)]
            )
        );
    }

    #[tokio::test]
    async fn logging_out_writes_an_entry_with_account_and_address() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let status = post_from(
            &state,
            "/api/auth/logout",
            "203.0.113.9",
            Some(&cookie),
            None,
        )
        .await;
        let entries = audit_entries(&state, "session.logged_out").await;
        let seen: Vec<_> = entries
            .iter()
            .map(|e| {
                (
                    e.actor_kind.as_str(),
                    e.actor_user_id.is_some(),
                    e.ip.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            (status, seen),
            (
                StatusCode::NO_CONTENT,
                vec![("user", true, Some("203.0.113.9"))]
            )
        );
    }

    #[tokio::test]
    async fn a_password_link_is_returned_and_audited_without_its_secret() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        let id = invited["user"]["id"].as_i64().unwrap();
        let (status, json) = password_link(&state, &cookie, id).await;
        let secret = secret_of(&json);
        let entries = crate::auth::audit::list(
            &state.pool,
            &crate::auth::audit::Filter {
                action: Some("link.issued".to_string()),
                limit: 10,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let password_entries: Vec<_> = entries
            .iter()
            .filter(|e| e.details["purpose"] == "password")
            .collect();
        assert_eq!(
            (
                status,
                json["link"]
                    .as_str()
                    .map(|l| l.starts_with("http://localhost:8080/setup#")),
                password_entries.len(),
                password_entries
                    .iter()
                    .any(|e| e.details.to_string().contains(&secret)),
            ),
            (StatusCode::CREATED, Some(true), 1, false)
        );
    }

    #[tokio::test]
    async fn a_password_link_sets_a_new_password_once_and_ends_every_session() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        redeem(&state, &secret_of(&invited), "dees own passphrase").await;
        let dee = invited["user"]["id"].as_i64().unwrap();
        let dee_login = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "dee@club.example", "password": "dees own passphrase" }),
        )
        .await;
        let dee_cookie = session_cookie(&dee_login);
        let dee_cookie = dee_cookie.split(';').next().unwrap();
        let (_, json) = password_link(&state, &cookie, dee).await;
        let secret = secret_of(&json);
        let first = redeem(&state, &secret, "a fresh purple passphrase").await;
        let second = redeem(&state, &secret, "another purple passphrase").await;
        let old_session = status_with_cookie(&state, Request::get("/api/me"), dee_cookie).await;
        let relogin = post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "dee@club.example", "password": "a fresh purple passphrase" }),
        )
        .await;
        assert_eq!(
            (first, second, old_session.status(), relogin.status()),
            (
                StatusCode::NO_CONTENT,
                StatusCode::BAD_REQUEST,
                StatusCode::UNAUTHORIZED,
                StatusCode::OK
            )
        );
    }

    async fn admin_action(state: &AppState, cookie: &str, user: i64, action: &str) -> StatusCode {
        post_with_cookie(
            state,
            &format!("/api/admin/users/{user}/{action}"),
            cookie,
            serde_json::json!({}),
        )
        .await
        .status()
    }

    /// Dee, an active user with a live session cookie.
    async fn dee_with_session(state: &AppState, admin_cookie: &str) -> (i64, String) {
        let (_, invited) = invite(state, admin_cookie, "dee@club.example").await;
        redeem(state, &secret_of(&invited), "dees own passphrase").await;
        let login = post_json(
            state,
            "/api/auth/login",
            serde_json::json!({ "email": "dee@club.example", "password": "dees own passphrase" }),
        )
        .await;
        let cookie = session_cookie(&login);
        (
            invited["user"]["id"].as_i64().unwrap(),
            cookie.split(';').next().unwrap().to_string(),
        )
    }

    async fn dee_login(state: &AppState) -> axum::response::Response {
        post_json(
            state,
            "/api/auth/login",
            serde_json::json!({ "email": "dee@club.example", "password": "dees own passphrase" }),
        )
        .await
    }

    #[tokio::test]
    async fn a_disabled_user_has_no_session_and_cannot_log_in() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, dee_cookie) = dee_with_session(&state, &cookie).await;
        let done = admin_action(&state, &cookie, dee, "disable").await;
        let session = status_with_cookie(&state, Request::get("/api/me"), &dee_cookie).await;
        let login = dee_login(&state).await;
        let login_status = login.status();
        let code = body_of(login).await["reason"].clone();
        assert_eq!(
            (done, session.status(), login_status, code.as_str()),
            (
                StatusCode::NO_CONTENT,
                StatusCode::UNAUTHORIZED,
                StatusCode::UNAUTHORIZED,
                Some("invalid_credentials")
            )
        );
    }

    #[tokio::test]
    async fn an_enabled_user_can_log_in_again() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, _) = dee_with_session(&state, &cookie).await;
        admin_action(&state, &cookie, dee, "disable").await;
        let done = admin_action(&state, &cookie, dee, "enable").await;
        let login = dee_login(&state).await;
        assert_eq!(
            (done, login.status()),
            (StatusCode::NO_CONTENT, StatusCode::OK)
        );
    }

    async fn status_of_dee(state: &AppState) -> String {
        sqlx::query_scalar("SELECT status FROM skali.users WHERE email = 'dee@club.example'")
            .fetch_one(&state.pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn enabling_an_account_with_no_password_leaves_it_invited() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        let dee = invited["user"]["id"].as_i64().unwrap();
        admin_action(&state, &cookie, dee, "disable").await;
        let done = admin_action(&state, &cookie, dee, "enable").await;
        assert_eq!(
            (done, status_of_dee(&state).await.as_str()),
            (StatusCode::NO_CONTENT, "invited")
        );
    }

    #[tokio::test]
    async fn enabling_an_account_with_a_password_makes_it_active() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, _) = dee_with_session(&state, &cookie).await;
        admin_action(&state, &cookie, dee, "disable").await;
        admin_action(&state, &cookie, dee, "enable").await;
        assert_eq!(status_of_dee(&state).await, "active");
    }

    #[tokio::test]
    async fn an_invited_account_disabled_and_enabled_can_still_set_its_password() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        let dee = invited["user"]["id"].as_i64().unwrap();
        admin_action(&state, &cookie, dee, "disable").await;
        admin_action(&state, &cookie, dee, "enable").await;
        let redeemed = redeem(&state, &secret_of(&invited), "dees own passphrase").await;
        let login = dee_login(&state).await;
        assert_eq!(
            (
                redeemed,
                login.status(),
                status_of_dee(&state).await.as_str()
            ),
            (StatusCode::NO_CONTENT, StatusCode::OK, "active")
        );
    }

    #[tokio::test]
    async fn enabling_an_account_with_no_password_is_audited_as_user_enabled() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (_, invited) = invite(&state, &cookie, "dee@club.example").await;
        let dee = invited["user"]["id"].as_i64().unwrap();
        admin_action(&state, &cookie, dee, "disable").await;
        admin_action(&state, &cookie, dee, "enable").await;
        assert_eq!(audit_entries(&state, "user.enabled").await.len(), 1);
    }

    #[tokio::test]
    async fn logout_everywhere_ends_the_sessions_and_keeps_the_account_active() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, dee_cookie) = dee_with_session(&state, &cookie).await;
        let done = admin_action(&state, &cookie, dee, "logout-everywhere").await;
        let session = status_with_cookie(&state, Request::get("/api/me"), &dee_cookie).await;
        let login = dee_login(&state).await;
        assert_eq!(
            (done, session.status(), login.status()),
            (
                StatusCode::NO_CONTENT,
                StatusCode::UNAUTHORIZED,
                StatusCode::OK
            )
        );
    }

    #[tokio::test]
    async fn the_status_routes_are_403_for_non_admins_and_each_action_is_audited() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, dee_cookie) = dee_with_session(&state, &cookie).await;
        let mut refused = Vec::new();
        for action in ["disable", "enable", "logout-everywhere"] {
            refused.push(admin_action(&state, &dee_cookie, dee, action).await);
        }
        for action in ["disable", "enable", "logout-everywhere"] {
            admin_action(&state, &cookie, dee, action).await;
        }
        let actions: Vec<String> = crate::auth::audit::list(
            &state.pool,
            &crate::auth::audit::Filter {
                limit: 50,
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.action)
        .filter(|a| a.starts_with("user.") && a != "user.created")
        .collect();
        assert_eq!(
            (refused, actions.len()),
            (vec![StatusCode::FORBIDDEN; 3], 3)
        );
    }

    async fn delete_with_cookie(state: &AppState, path: &str, cookie: &str) -> StatusCode {
        status_with_cookie(state, Request::delete(path), cookie)
            .await
            .status()
    }

    #[tokio::test]
    async fn an_admin_can_make_a_user_admin_and_take_it_back() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, dee_cookie) = dee_with_session(&state, &cookie).await;
        let path = format!("/api/admin/users/{dee}/admin");
        let before = status_with_cookie(&state, Request::get("/api/admin/users"), &dee_cookie)
            .await
            .status();
        let made = admin_action(&state, &cookie, dee, "admin").await;
        let as_admin = status_with_cookie(&state, Request::get("/api/admin/users"), &dee_cookie)
            .await
            .status();
        let taken = delete_with_cookie(&state, &path, &cookie).await;
        let after = status_with_cookie(&state, Request::get("/api/admin/users"), &dee_cookie)
            .await
            .status();
        assert_eq!(
            (before, made, as_admin, taken, after),
            (
                StatusCode::FORBIDDEN,
                StatusCode::NO_CONTENT,
                StatusCode::OK,
                StatusCode::NO_CONTENT,
                StatusCode::FORBIDDEN
            )
        );
    }

    #[tokio::test]
    async fn the_only_active_admin_cannot_be_demoted_or_disabled() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let ann = store::find_user_id(&state.pool, "ann@club.example")
            .await
            .unwrap()
            .unwrap();
        let revoke =
            delete_with_cookie_body(&state, &format!("/api/admin/users/{ann}/admin"), &cookie)
                .await;
        let disable = post_with_cookie(
            &state,
            &format!("/api/admin/users/{ann}/disable"),
            &cookie,
            serde_json::json!({}),
        )
        .await;
        let disable_status = disable.status();
        let disable_body = body_of(disable).await;
        let still_admin = status_with_cookie(&state, Request::get("/api/admin/users"), &cookie)
            .await
            .status();
        assert_eq!(
            (revoke, disable_status, disable_body, still_admin),
            (
                (
                    StatusCode::CONFLICT,
                    serde_json::json!({ "reason": "last_admin" })
                ),
                StatusCode::CONFLICT,
                serde_json::json!({ "reason": "last_admin" }),
                StatusCode::OK
            )
        );
    }

    async fn redeem_link_for(state: &AppState, link: &str, password: &str) {
        let secret = link.split_once('#').unwrap().1;
        assert_eq!(
            redeem(state, secret, password).await,
            StatusCode::NO_CONTENT
        );
    }

    /// The whole log, oldest first, as JSON.
    async fn audit_log_of(state: &AppState) -> Vec<serde_json::Value> {
        let filter = crate::auth::audit::Filter {
            limit: 200,
            ..Default::default()
        };
        let mut entries = crate::auth::audit::list(&state.pool, &filter)
            .await
            .unwrap();
        entries.reverse();
        entries
            .iter()
            .map(|entry| serde_json::to_value(entry).unwrap())
            .collect()
    }

    #[tokio::test]
    async fn deleting_an_account_erases_the_person_and_keeps_who_did_what() {
        let db = crate::testdb::TestDb::new().await;
        crate::database::migrate_command(Some(&db.url()), &[])
            .await
            .unwrap();
        let state = test_state(db.pool().await);
        let url = "http://localhost:8080";

        // Bea is the bootstrapped admin, Ann a second one.
        let link = crate::auth::admin::bootstrap(&state.pool, "bea@club.example", url, Utc::now())
            .await
            .unwrap()
            .unwrap();
        redeem_link_for(&state, &link, "beas own passphrase").await;
        let link =
            crate::auth::admin::create(&state.pool, "ann@club.example", None, url, Utc::now())
                .await
                .unwrap();
        redeem_link_for(&state, &link, "correct horse").await;
        let ann_cookie = ann_cookie(&state).await;
        let ann = store::find_user_id(&state.pool, "ann@club.example")
            .await
            .unwrap()
            .unwrap();
        let bea = store::find_user_id(&state.pool, "bea@club.example")
            .await
            .unwrap()
            .unwrap();

        // Bea leaves traces: a session, a failed login and an invitation.
        let bea_login = serde_json::json!(
            { "email": "bea@club.example", "password": "beas own passphrase" }
        );
        let logged_in = post_json(&state, "/api/auth/login", bea_login.clone()).await;
        let bea_cookie = session_cookie(&logged_in);
        let bea_cookie = bea_cookie.split(';').next().unwrap().to_string();
        post_json(
            &state,
            "/api/auth/login",
            serde_json::json!({ "email": "bea@club.example", "password": "wrong" }),
        )
        .await;
        invite(&state, &bea_cookie, "cal@club.example").await;

        // Ann gives Bea a group, a scoped role and a password link.
        let group = serde_json::json!({ "name": "board" });
        send_json(&state, "POST", "/api/admin/groups", &ann_cookie, group).await;
        let member = format!("/api/admin/groups/board/members/{bea}");
        let none = serde_json::json!({});
        send_json(&state, "PUT", &member, &ann_cookie, none.clone()).await;
        let roles = format!("/api/admin/users/{bea}/scoped-roles");
        let role =
            serde_json::json!({ "role": "coach", "scope_type": "team", "scope_id": "u12-white" });
        send_json(&state, "POST", &roles, &ann_cookie, role.clone()).await;
        admin_action(&state, &ann_cookie, bea, "password-link").await;
        let (_, dee_cookie) = dee_with_session(&state, &ann_cookie).await;

        let traces = "SELECT concat_ws(' ',
                (SELECT count(*) FROM skali.password_credentials WHERE user_id = $1),
                (SELECT count(*) FROM skali.sessions WHERE user_id = $1),
                (SELECT count(*) FROM skali.one_time_links WHERE user_id = $1),
                (SELECT count(*) FROM skali.group_members WHERE user_id = $1),
                (SELECT count(*) FROM skali.scoped_roles WHERE user_id = $1),
                (SELECT count(*) FROM skali.login_throttle
                 WHERE kind = 'account' AND key = 'bea@club.example'))";
        let traces_of_bea = || async {
            sqlx::query_scalar::<_, String>(traces)
                .bind(bea)
                .fetch_one(&state.pool)
                .await
                .unwrap()
        };
        assert_eq!(traces_of_bea().await, "1 1 2 1 1 1");
        let before = audit_log_of(&state).await;

        let path = |id: i64| format!("/api/admin/users/{id}");
        let bare_404 = (StatusCode::NOT_FOUND, serde_json::Value::Null);
        assert_eq!(
            delete_with_cookie(&state, &path(bea), &dee_cookie).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            delete_with_cookie_body(&state, &path(ann), &ann_cookie).await,
            (
                StatusCode::CONFLICT,
                serde_json::json!({ "reason": "own_account" })
            )
        );
        assert_eq!(
            delete_with_cookie_body(&state, &path(999_999), &ann_cookie).await,
            bare_404
        );
        assert_eq!(
            delete_with_cookie(&state, &path(bea), &ann_cookie).await,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            delete_with_cookie_body(&state, &path(bea), &ann_cookie).await,
            bare_404
        );

        // Nothing personal is left, the row is.
        assert_eq!(traces_of_bea().await, "0 0 0 0 0 0");
        let row: (String, Option<String>, Option<String>, bool, bool, bool) = sqlx::query_as(
            "SELECT status, email, display_name, is_admin, deleted_at IS NOT NULL,
                    last_login_at IS NULL
             FROM skali.users WHERE id = $1",
        )
        .bind(bea)
        .fetch_one(&state.pool)
        .await
        .unwrap();
        assert_eq!(row, ("deleted".to_string(), None, None, false, true, true));

        // Older entries lose only Bea's email and name; the entries of
        // the people she invited stay as they were.
        let after = audit_log_of(&state).await;
        let mut expected = before.clone();
        for entry in &mut expected {
            let about_bea = entry["target_id"].as_str() == Some(&bea.to_string())
                || entry["details"]["email"] == "bea@club.example";
            if about_bea {
                let details = entry["details"].as_object_mut().unwrap();
                details.remove("email");
                details.remove("display_name");
            }
            if entry["action"] == "admin.bootstrapped" {
                entry["target_id"] = bea.to_string().into();
            }
        }
        assert_eq!(after[..before.len()], expected[..]);
        assert!(after.iter().any(|e| e["action"] == "user.created"
            && e["actor_user_id"] == bea
            && e["details"]
                == serde_json::json!({ "email": "cal@club.example", "display_name": "cal" })));
        let by_email = json_get(
            &state,
            "/api/admin/audit?user=bea@club.example",
            &ann_cookie,
        )
        .await;
        assert_eq!(by_email["entries"], serde_json::json!([]));
        let deletion = &after[before.len()..];
        assert_eq!(deletion.len(), 1);
        assert_eq!(
            (
                &deletion[0]["action"],
                &deletion[0]["actor_user_id"],
                &deletion[0]["target_kind"],
                &deletion[0]["target_id"],
                &deletion[0]["details"],
            ),
            (
                &serde_json::json!("user.deleted"),
                &serde_json::json!(ann),
                &serde_json::json!("user"),
                &serde_json::json!(bea.to_string()),
                &serde_json::json!({}),
            )
        );

        // The account is gone for its owner and for every admin action.
        let login = post_json(&state, "/api/auth/login", bea_login).await;
        assert_eq!(
            (login.status(), body_of(login).await),
            (
                StatusCode::UNAUTHORIZED,
                serde_json::json!({ "reason": "invalid_credentials" })
            )
        );
        let me = status_with_cookie(&state, Request::get("/api/me"), &bea_cookie).await;
        assert_eq!(me.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            json_get(&state, "/api/panel", &bea_cookie).await,
            get_with_cookie(&state, "/api/panel", None).await.1
        );
        let users = json_get(&state, "/api/admin/users", &ann_cookie).await;
        assert!(users["users"]
            .as_array()
            .unwrap()
            .iter()
            .all(|u| u["id"] != bea));
        for action in [
            "disable",
            "enable",
            "admin",
            "password-link",
            "logout-everywhere",
        ] {
            assert_eq!(
                admin_action(&state, &ann_cookie, bea, action).await,
                StatusCode::NOT_FOUND,
                "{action}"
            );
        }
        let unmake = format!("{}/admin", path(bea));
        assert_eq!(
            delete_with_cookie(&state, &unmake, &ann_cookie).await,
            StatusCode::NOT_FOUND
        );
        let added = send_json(&state, "PUT", &member, &ann_cookie, none).await;
        assert_eq!(added.0, StatusCode::NOT_FOUND);
        let given = send_json(&state, "POST", &roles, &ann_cookie, role).await;
        assert_eq!(given.0, StatusCode::NOT_FOUND);
        assert_eq!(traces_of_bea().await, "0 0 0 0 0 1");

        let (status, invited) = invite(&state, &ann_cookie, "bea@club.example").await;
        assert_eq!(status, StatusCode::CREATED);
        assert_ne!(invited["user"]["id"], bea);
    }

    async fn delete_with_cookie_body(
        state: &AppState,
        path: &str,
        cookie: &str,
    ) -> (StatusCode, serde_json::Value) {
        let response = status_with_cookie(state, Request::delete(path), cookie).await;
        (response.status(), body_of(response).await)
    }
    async fn send_json(
        state: &AppState,
        method: &str,
        path: &str,
        cookie: &str,
        body: serde_json::Value,
    ) -> (StatusCode, serde_json::Value) {
        let response = router(state.clone())
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .header("origin", state.config.public_url.as_str())
                    .header("content-type", "application/json")
                    .header(header::COOKIE, cookie)
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        (response.status(), body_of(response).await)
    }

    fn group_names(json: &serde_json::Value) -> Vec<String> {
        json["groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[tokio::test]
    async fn groups_can_be_created_renamed_and_removed() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let none = json_get(&state, "/api/admin/groups", &cookie).await;
        let created = send_json(
            &state,
            "POST",
            "/api/admin/groups",
            &cookie,
            serde_json::json!({ "name": "board", "title": "The board" }),
        )
        .await;
        let listed = json_get(&state, "/api/admin/groups", &cookie).await;
        let renamed = send_json(
            &state,
            "PATCH",
            "/api/admin/groups/board",
            &cookie,
            serde_json::json!({ "name": "committee" }),
        )
        .await;
        let renamed_list = json_get(&state, "/api/admin/groups", &cookie).await;
        let removed = delete_with_cookie(&state, "/api/admin/groups/committee", &cookie).await;
        let removed_list = json_get(&state, "/api/admin/groups", &cookie).await;
        assert_eq!(
            (
                group_names(&none),
                created.0,
                group_names(&listed),
                renamed.0,
                group_names(&renamed_list),
                removed,
                group_names(&removed_list),
            ),
            (
                vec![],
                StatusCode::CREATED,
                vec!["board".to_string()],
                StatusCode::NO_CONTENT,
                vec!["committee".to_string()],
                StatusCode::NO_CONTENT,
                vec![],
            )
        );
    }

    async fn json_get(state: &AppState, path: &str, cookie: &str) -> serde_json::Value {
        get_with_cookie(state, path, Some(cookie)).await.1
    }

    #[tokio::test]
    async fn group_names_must_be_lowercase_slugs() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let mut answers = Vec::new();
        for name in ["Board", "the board", ""] {
            answers.push(
                send_json(
                    &state,
                    "POST",
                    "/api/admin/groups",
                    &cookie,
                    serde_json::json!({ "name": name }),
                )
                .await,
            );
        }
        let invalid = (
            StatusCode::UNPROCESSABLE_ENTITY,
            serde_json::json!({ "reason": "invalid_name" }),
        );
        assert_eq!(answers, vec![invalid.clone(), invalid.clone(), invalid]);
    }
    #[tokio::test]
    async fn the_name_admin_is_reserved_for_a_new_and_a_renamed_group() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        send_json(
            &state,
            "POST",
            "/api/admin/groups",
            &cookie,
            serde_json::json!({ "name": "board" }),
        )
        .await;
        let created = send_json(
            &state,
            "POST",
            "/api/admin/groups",
            &cookie,
            serde_json::json!({ "name": "admin" }),
        )
        .await;
        let renamed = send_json(
            &state,
            "PATCH",
            "/api/admin/groups/board",
            &cookie,
            serde_json::json!({ "name": "admin" }),
        )
        .await;
        let reserved = (
            StatusCode::UNPROCESSABLE_ENTITY,
            serde_json::json!({ "reason": "reserved_name" }),
        );
        assert_eq!((created, renamed), (reserved.clone(), reserved));
    }
    #[tokio::test]
    async fn members_can_be_added_and_removed_and_me_lists_the_groups() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, dee_cookie) = dee_with_session(&state, &cookie).await;
        for name in ["board", "office"] {
            send_json(
                &state,
                "POST",
                "/api/admin/groups",
                &cookie,
                serde_json::json!({ "name": name }),
            )
            .await;
        }
        let member = format!("/api/admin/groups/board/members/{dee}");
        let before = json_get(&state, "/api/me", &dee_cookie).await;
        let added = send_json(&state, "PUT", &member, &cookie, serde_json::json!({})).await;
        send_json(
            &state,
            "PUT",
            &format!("/api/admin/groups/office/members/{dee}"),
            &cookie,
            serde_json::json!({}),
        )
        .await;
        let after_add = json_get(&state, "/api/me", &dee_cookie).await;
        let listed = json_get(&state, "/api/admin/groups", &cookie).await;
        let removed = delete_with_cookie(&state, &member, &cookie).await;
        let after_remove = json_get(&state, "/api/me", &dee_cookie).await;
        assert_eq!(
            (
                before["groups"].clone(),
                added.0,
                after_add["groups"].clone(),
                listed["groups"][0]["members"].clone(),
                removed,
                after_remove["groups"].clone()
            ),
            (
                serde_json::json!([]),
                StatusCode::NO_CONTENT,
                serde_json::json!(["board", "office"]),
                serde_json::json!([dee]),
                StatusCode::NO_CONTENT,
                serde_json::json!(["office"])
            )
        );
    }
    #[tokio::test]
    async fn the_group_routes_are_403_for_non_admins_and_each_action_is_audited() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, dee_cookie) = dee_with_session(&state, &cookie).await;
        let member = format!("/api/admin/groups/board/members/{dee}");
        let calls = [
            ("GET", "/api/admin/groups".to_string()),
            ("POST", "/api/admin/groups".to_string()),
            ("PATCH", "/api/admin/groups/board".to_string()),
            ("DELETE", "/api/admin/groups/board".to_string()),
            ("PUT", member.clone()),
            ("DELETE", member.clone()),
        ];
        let mut refused = Vec::new();
        for (method, path) in &calls {
            let body = serde_json::json!({ "name": "other" });
            refused.push(send_json(&state, method, path, &dee_cookie, body).await.0);
        }
        let none = json_get(&state, "/api/admin/audit?action=group.created", &cookie).await;
        let body = serde_json::json!({ "name": "board" });
        send_json(&state, "POST", "/api/admin/groups", &cookie, body).await;
        let body = serde_json::json!({ "name": "committee" });
        send_json(&state, "PATCH", "/api/admin/groups/board", &cookie, body).await;
        let committee = format!("/api/admin/groups/committee/members/{dee}");
        send_json(&state, "PUT", &committee, &cookie, serde_json::json!({})).await;
        send_json(&state, "DELETE", &committee, &cookie, serde_json::json!({})).await;
        send_json(
            &state,
            "DELETE",
            "/api/admin/groups/committee",
            &cookie,
            serde_json::json!({}),
        )
        .await;
        let log = json_get(&state, "/api/admin/audit?limit=5", &cookie).await;
        let mut logged: Vec<(String, String, String)> = log["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["action"].as_str().unwrap().to_string(),
                    e["target_id"].as_str().unwrap().to_string(),
                    e["ip"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        logged.reverse();
        let ip = logged[0].2.clone();
        assert_eq!(
            (refused, none["entries"].as_array().unwrap().len(), logged),
            (
                vec![StatusCode::FORBIDDEN; 6],
                0,
                [
                    ("group.created", "board"),
                    ("group.renamed", "committee"),
                    ("group.member_added", "committee"),
                    ("group.member_removed", "committee"),
                    ("group.removed", "committee"),
                ]
                .map(|(a, t)| (a.to_string(), t.to_string(), ip.clone()))
                .to_vec()
            )
        );
    }

    #[tokio::test]
    async fn the_panel_answers_a_non_admin_with_sections_and_their_tiles() {
        let db = crate::testdb::TestDb::new().await;
        // Office holds only a switched-off tile, so bob sees nothing under it
        let layout = serde_json::from_value(serde_json::json!({
            "name": "Example Club",
            "sections": [
                { "title": "Games", "tiles": [{ "id": "board" }] },
                { "title": "Office", "tiles": [{ "id": "hello" }] }
            ]
        }))
        .unwrap();
        let state = AppState {
            layout: Arc::new(layout),
            ..state_with_admin(&db, "correct horse").await
        };
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let off = serde_json::json!({ "enabled": false });
        send_json(&state, "PATCH", "/api/admin/tiles/hello", &cookie, off).await;
        let panel = json_get(&state, "/api/panel", &bob).await;
        assert_eq!(
            panel,
            serde_json::json!({ "admin": false, "name": "Example Club", "label": null,
            "heading": null, "description": null, "show_welcome": false, "sections": [
                { "id": null, "title": "Games", "tiles": [
                    { "id": "board", "module": "board", "title": "Board", "description": "",
                      "icon": null, "route": "/board", "state": "not_permitted",
                      "enabled": true, "section": null, "note": null }
                ] }
            ] })
        );
    }

    async fn board_ids_for(state: &AppState, cookie: &str) -> Vec<String> {
        panel_states(state, Some(cookie))
            .await
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    #[tokio::test]
    async fn patching_a_tile_turns_it_off_and_on_is_audited_and_takes_no_other_field() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let cookie = ann_cookie(&state).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let patch = |body: serde_json::Value| {
            let (state, cookie) = (state.clone(), cookie.clone());
            async move { send_json(&state, "PATCH", "/api/admin/tiles/board", &cookie, body).await }
        };
        let refused = send_json(
            &state,
            "PATCH",
            "/api/admin/tiles/board",
            &bob,
            serde_json::json!({ "enabled": false }),
        )
        .await
        .0;
        let off = patch(serde_json::json!({ "enabled": false })).await.0;
        let bob_off = board_ids_for(&state, &bob).await;
        let admin_off = json_get(&state, "/api/panel", &cookie).await;
        let on = patch(serde_json::json!({ "enabled": true })).await.0;
        let bob_on = board_ids_for(&state, &bob).await;
        let other_field = patch(serde_json::json!({ "visibility": "hidden" })).await.0;
        let unknown = send_json(
            &state,
            "PATCH",
            "/api/admin/tiles/nope",
            &cookie,
            serde_json::json!({ "enabled": false }),
        )
        .await
        .0;
        let mut gone = Vec::new();
        for (method, path) in [
            ("PATCH", "/api/admin/panel"),
            ("GET", "/api/admin/sections"),
            ("POST", "/api/admin/sections"),
            ("PATCH", "/api/admin/sections/1"),
            ("DELETE", "/api/admin/sections/1"),
        ] {
            let body = serde_json::json!({});
            gone.push(send_json(&state, method, path, &cookie, body).await.0);
        }
        let log = json_get(&state, "/api/admin/audit?limit=2", &cookie).await;
        let mut actions: Vec<&str> = log["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["action"].as_str().unwrap())
            .collect();
        actions.reverse();
        let admin_board_enabled = panel_tiles(&admin_off)
            .find(|t| t["id"] == "board")
            .map(|t| t["enabled"].clone());
        assert_eq!(
            (
                refused,
                [off, on, other_field, unknown],
                gone,
                bob_off,
                admin_board_enabled,
                bob_on.contains(&"board".to_string()),
                actions,
            ),
            (
                StatusCode::FORBIDDEN,
                [
                    StatusCode::NO_CONTENT,
                    StatusCode::NO_CONTENT,
                    StatusCode::UNPROCESSABLE_ENTITY,
                    StatusCode::NOT_FOUND
                ],
                vec![StatusCode::NOT_FOUND; 5],
                vec!["hello".to_string()],
                Some(serde_json::json!(false)),
                true,
                vec!["tile.disabled", "tile.enabled"],
            )
        );
    }

    #[tokio::test]
    async fn the_roles_route_lists_per_module_the_declared_scope_types_and_roles() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let listed = json_get(&state, "/api/admin/roles", &cookie).await;
        assert_eq!(
            listed,
            serde_json::json!({ "modules": [{
                "module": "board",
                "scope_types": [{ "id": "team", "title": "Team" }],
                "roles": ["board", "coach"]
            }] })
        );
    }

    fn coach_of_u12_white() -> serde_json::Value {
        serde_json::json!({ "role": "coach", "scope_type": "team", "scope_id": "u12-white" })
    }

    #[tokio::test]
    async fn an_assigned_scoped_role_shows_in_me_and_in_the_admin_user_list() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, dee_cookie) = dee_with_session(&state, &cookie).await;
        let before = json_get(&state, "/api/me", &dee_cookie).await;
        let assigned = send_json(
            &state,
            "POST",
            &format!("/api/admin/users/{dee}/scoped-roles"),
            &cookie,
            coach_of_u12_white(),
        )
        .await;
        let me = json_get(&state, "/api/me", &dee_cookie).await;
        let users = json_get(&state, "/api/admin/users", &cookie).await;
        let listed = users["users"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["id"] == dee)
            .unwrap()["scoped_roles"]
            .clone();
        assert_eq!(
            (
                before["scoped_roles"].clone(),
                assigned.0,
                me["scoped_roles"].clone(),
                listed
            ),
            (
                serde_json::json!([]),
                StatusCode::NO_CONTENT,
                serde_json::json!([coach_of_u12_white()]),
                serde_json::json!([coach_of_u12_white()])
            )
        );
    }

    #[tokio::test]
    async fn assigning_a_role_or_scope_type_no_module_declares_answers_422() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, dee_cookie) = dee_with_session(&state, &cookie).await;
        let path = format!("/api/admin/users/{dee}/scoped-roles");
        let mut unknown_role = coach_of_u12_white();
        unknown_role["role"] = "pilot".into();
        let mut unknown_scope = coach_of_u12_white();
        unknown_scope["scope_type"] = "league".into();
        let role = send_json(&state, "POST", &path, &cookie, unknown_role).await;
        let scope = send_json(&state, "POST", &path, &cookie, unknown_scope).await;
        let me = json_get(&state, "/api/me", &dee_cookie).await;
        assert_eq!(
            (
                role.0,
                role.1["reason"].clone(),
                scope.0,
                scope.1["reason"].clone(),
                me["scoped_roles"].clone()
            ),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                serde_json::json!("unknown_role"),
                StatusCode::UNPROCESSABLE_ENTITY,
                serde_json::json!("unknown_scope_type"),
                serde_json::json!([])
            )
        );
    }

    #[tokio::test]
    async fn the_same_assignment_twice_is_stored_once_and_removing_it_takes_it_away() {
        let db = crate::testdb::TestDb::new().await;
        let state = state_with_admin(&db, "correct horse").await;
        let cookie = ann_cookie(&state).await;
        let (dee, dee_cookie) = dee_with_session(&state, &cookie).await;
        let path = format!("/api/admin/users/{dee}/scoped-roles");
        for _ in 0..2 {
            send_json(&state, "POST", &path, &cookie, coach_of_u12_white()).await;
        }
        let twice = json_get(&state, "/api/me", &dee_cookie).await;
        let removed = send_json(&state, "DELETE", &path, &cookie, coach_of_u12_white()).await;
        let after = json_get(&state, "/api/me", &dee_cookie).await;
        let again = send_json(&state, "DELETE", &path, &cookie, coach_of_u12_white()).await;
        assert_eq!(
            (
                twice["scoped_roles"].clone(),
                removed.0,
                after["scoped_roles"].clone(),
                again.0
            ),
            (
                serde_json::json!([coach_of_u12_white()]),
                StatusCode::NO_CONTENT,
                serde_json::json!([]),
                StatusCode::NOT_FOUND
            )
        );
    }

    async fn notes_list() -> Json<serde_json::Value> {
        Json(serde_json::json!({ "notes": [] }))
    }

    async fn notes_add() -> StatusCode {
        StatusCode::NO_CONTENT
    }

    /// A module with routes: reading is public by rule, adding needs login.
    fn notes() -> Module {
        Module::new("notes")
            .tile(Tile::new("notes").available_with("notes.read"))
            .permissions([
                Permission::new("read", Rule::Public),
                Permission::new("add", Rule::LoggedIn),
            ])
            .routes([
                Route::get("/list", "read", notes_list),
                Route::post("/list", "add", notes_add),
            ])
    }

    /// A migrated database with the admin ann and the `notes` module.
    async fn notes_state(db: &crate::testdb::TestDb) -> AppState {
        let state = AppState {
            modules: Arc::new(vec![notes()]),
            ..state_with_admin(db, "correct horse").await
        };
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        state
    }

    async fn grant_notes(state: &AppState, grant: crate::auth::access::Grant) {
        store::add_grant(&state.pool, "notes", &grant)
            .await
            .unwrap();
    }

    async fn add_note(state: &AppState, cookie: Option<&str>) -> (StatusCode, serde_json::Value) {
        let mut request = Request::post("/api/modules/notes/list")
            .header("origin", state.config.public_url.as_str());
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let response = router(state.clone())
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        (response.status(), body_of(response).await)
    }

    const NOTES: &str = "/api/modules/notes/list";

    /// A route that puts an entry under the name it is given on record.
    async fn audit_as(
        ctx: skali_module_api::Ctx,
        Json(action): Json<String>,
    ) -> Json<Option<&'static str>> {
        let target = Some(("note", "7"));
        let refused = ctx
            .audit(&action, target, serde_json::json!({ "words": 3 }))
            .await
            .err()
            .map(|_| "refused");
        Json(refused)
    }

    #[tokio::test]
    async fn a_modules_audit_entry_gets_the_actor_and_the_address_from_skali() {
        let db = crate::testdb::TestDb::new().await;
        let mut state = notes_state(&db).await;
        state.modules = Arc::new(vec![
            notes().routes([Route::post("/audit", "add", audit_as)])
        ]);
        let ann = ann_cookie(&state).await;
        send_from(&state, "203.0.113.7", Some(&ann), "notes.note.added").await;
        let entries = audit::list(&state.pool, &newest_entries()).await.unwrap();
        let entry = &entries[0];
        assert_eq!(
            (
                entry.action.as_str(),
                entry.actor_kind.as_str(),
                entry.actor_user_id.is_some(),
                entry.target_id.as_deref(),
                &entry.details,
                entry.ip.as_deref()
            ),
            (
                "notes.note.added",
                "user",
                true,
                Some("7"),
                &serde_json::json!({ "words": 3 }),
                Some("203.0.113.7")
            )
        );
    }

    #[tokio::test]
    async fn a_module_may_only_write_actions_that_start_with_its_id() {
        let db = crate::testdb::TestDb::new().await;
        let mut state = notes_state(&db).await;
        state.modules = Arc::new(vec![
            notes().routes([Route::post("/audit", "add", audit_as)])
        ]);
        let ann = ann_cookie(&state).await;
        let before = audit::list(&state.pool, &newest_entries()).await.unwrap();
        let mut answers = Vec::new();
        for action in ["user.deleted", "notesx.added", "notes", "notes."] {
            answers.push(send_from(&state, "203.0.113.7", Some(&ann), action).await);
        }
        let after = audit::list(&state.pool, &newest_entries()).await.unwrap();
        assert_eq!(
            (answers, after.len()),
            (vec![serde_json::json!("refused"); 4], before.len())
        );
    }

    fn newest_entries() -> audit::Filter {
        audit::Filter {
            limit: 100,
            ..audit::Filter::default()
        }
    }

    async fn send_from(
        state: &AppState,
        peer: &str,
        cookie: Option<&str>,
        action: &str,
    ) -> serde_json::Value {
        let mut request = Request::post("/api/modules/notes/audit")
            .header("origin", state.config.public_url.as_str())
            .header("content-type", "application/json");
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let body = Body::from(serde_json::json!(action).to_string());
        let mut request = request.body(body).unwrap();
        let peer: SocketAddr = format!("{peer}:4000").parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = router(state.clone()).oneshot(request).await.unwrap();
        body_of(response).await
    }

    #[tokio::test]
    async fn a_module_route_is_served_under_the_modules_prefix() {
        let db = crate::testdb::TestDb::new().await;
        let state = notes_state(&db).await;
        let ann = ann_cookie(&state).await;
        let answer = get_with_cookie(&state, NOTES, Some(&ann)).await;
        assert_eq!(answer, (StatusCode::OK, serde_json::json!({ "notes": [] })));
    }

    #[tokio::test]
    async fn a_module_route_that_needs_login_answers_401_to_an_anonymous_request() {
        let db = crate::testdb::TestDb::new().await;
        let state = notes_state(&db).await;
        let answer = add_note(&state, None).await;
        assert_eq!(
            answer,
            (
                StatusCode::UNAUTHORIZED,
                serde_json::json!({ "reason": "login_required" })
            )
        );
    }

    #[tokio::test]
    async fn a_module_route_answers_403_without_the_tile_even_when_its_rule_is_logged_in() {
        let db = crate::testdb::TestDb::new().await;
        let state = notes_state(&db).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let answer = add_note(&state, Some(&bob)).await;
        assert_eq!(
            answer,
            (
                StatusCode::FORBIDDEN,
                serde_json::json!({ "reason": "forbidden" })
            )
        );
    }

    #[tokio::test]
    async fn a_module_route_answers_a_user_who_was_granted_the_tile() {
        let db = crate::testdb::TestDb::new().await;
        let state = notes_state(&db).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        grant_notes(&state, crate::auth::access::Grant::LoggedIn).await;
        let read = get_with_cookie(&state, NOTES, Some(&bob)).await.0;
        let added = add_note(&state, Some(&bob)).await.0;
        assert_eq!((read, added), (StatusCode::OK, StatusCode::NO_CONTENT));
    }

    #[tokio::test]
    async fn a_module_route_answers_an_admin_without_any_grant() {
        let db = crate::testdb::TestDb::new().await;
        let state = notes_state(&db).await;
        let ann = ann_cookie(&state).await;
        let added = add_note(&state, Some(&ann)).await.0;
        assert_eq!(added, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn a_public_module_route_of_a_public_tile_answers_an_anonymous_request() {
        let db = crate::testdb::TestDb::new().await;
        let state = notes_state(&db).await;
        grant_notes(&state, crate::auth::access::Grant::Public).await;
        let read = get_with_cookie(&state, NOTES, None).await.0;
        let added = add_note(&state, None).await.0;
        assert_eq!((read, added), (StatusCode::OK, StatusCode::UNAUTHORIZED));
    }

    #[tokio::test]
    async fn the_routes_of_a_turned_off_tile_answer_404_to_non_admins_only() {
        let db = crate::testdb::TestDb::new().await;
        let state = notes_state(&db).await;
        let ann = ann_cookie(&state).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        grant_notes(&state, crate::auth::access::Grant::LoggedIn).await;
        let off = send_json(
            &state,
            "PATCH",
            "/api/admin/tiles/notes",
            &ann,
            serde_json::json!({ "enabled": false }),
        )
        .await
        .0;
        let as_bob = get_with_cookie(&state, NOTES, Some(&bob)).await;
        let as_visitor = get_with_cookie(&state, NOTES, None).await.0;
        let as_ann = get_with_cookie(&state, NOTES, Some(&ann)).await.0;
        assert_eq!(
            (off, as_bob, as_visitor, as_ann),
            (
                StatusCode::NO_CONTENT,
                (
                    StatusCode::NOT_FOUND,
                    serde_json::json!({ "reason": "not_found" })
                ),
                StatusCode::NOT_FOUND,
                StatusCode::OK
            )
        );
    }

    #[tokio::test]
    async fn a_module_route_refuses_a_post_from_another_site() {
        let state = AppState {
            modules: Arc::new(vec![notes()]),
            ..offline_state()
        };
        let response = router(state)
            .oneshot(
                Request::post(NOTES)
                    .header("origin", "https://evil.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            body_of(response).await,
            serde_json::json!({ "reason": "cross_site" })
        );
    }

    #[tokio::test]
    async fn a_module_path_that_no_module_declares_is_not_found() {
        let state = AppState {
            modules: Arc::new(vec![notes()]),
            ..offline_state()
        };
        let response = router(state)
            .oneshot(
                Request::get("/api/modules/notes/other")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    async fn games_schedule() -> StatusCode {
        StatusCode::NO_CONTENT
    }

    /// One module, two tiles: `games` for users, `games-admin` for the
    /// admin's configuration. Both actions are open to any logged-in
    /// user by rule, so only the grants tell them apart.
    fn games() -> Module {
        Module::new("games")
            .tile(
                Tile::new("games")
                    .available_with("games.read")
                    .route("/games"),
            )
            .tile(
                Tile::new("games-admin")
                    .available_with("games.configure")
                    .visibility(Visibility::Hidden)
                    .route("/games/admin"),
            )
            .permissions([
                Permission::new("read", Rule::LoggedIn).tile("games"),
                Permission::new("configure", Rule::LoggedIn).tile("games-admin"),
            ])
            .routes([
                Route::get("/list", "read", notes_list),
                Route::put("/schedule", "configure", games_schedule),
            ])
    }

    /// A migrated database with the admin ann, the `games` module, and
    /// bob holding the `games` tile only.
    async fn games_state(db: &crate::testdb::TestDb) -> (AppState, String) {
        let state = AppState {
            modules: Arc::new(vec![games()]),
            layout: Arc::new(PanelLayout::of_all(&[games()])),
            ..state_with_admin(db, "correct horse").await
        };
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        let bob = cookie_of(&state, "bob@club.example").await;
        make_group_with(&state, "coaches", "bob@club.example").await;
        store::add_grant(
            &state.pool,
            "games",
            &crate::auth::access::Grant::Group("coaches".to_string()),
        )
        .await
        .unwrap();
        (state, bob)
    }

    const GAMES: &str = "/api/modules/games/list";
    const SCHEDULE: &str = "/api/modules/games/schedule";

    async fn put_schedule(state: &AppState, cookie: &str) -> StatusCode {
        send_json(state, "PUT", SCHEDULE, cookie, serde_json::json!({}))
            .await
            .0
    }

    #[tokio::test]
    async fn the_grant_of_one_tile_does_not_open_the_actions_of_another_tile_of_the_module() {
        let db = crate::testdb::TestDb::new().await;
        let (state, bob) = games_state(&db).await;
        let own_tile = get_with_cookie(&state, GAMES, Some(&bob)).await.0;
        let other_tile = send_json(&state, "PUT", SCHEDULE, &bob, serde_json::json!({})).await;
        assert_eq!(
            (own_tile, other_tile),
            (
                StatusCode::OK,
                (
                    StatusCode::FORBIDDEN,
                    serde_json::json!({ "reason": "forbidden" })
                )
            )
        );
    }

    #[tokio::test]
    async fn an_admin_is_answered_on_the_routes_of_every_tile_of_a_module() {
        let db = crate::testdb::TestDb::new().await;
        let (state, _) = games_state(&db).await;
        let ann = ann_cookie(&state).await;
        let read = get_with_cookie(&state, GAMES, Some(&ann)).await.0;
        let configured = put_schedule(&state, &ann).await;
        assert_eq!((read, configured), (StatusCode::OK, StatusCode::NO_CONTENT));
    }

    #[tokio::test]
    async fn turning_off_one_tile_gives_404_on_that_tiles_routes_only() {
        let db = crate::testdb::TestDb::new().await;
        let (state, bob) = games_state(&db).await;
        let ann = ann_cookie(&state).await;
        send_json(
            &state,
            "PATCH",
            "/api/admin/tiles/games-admin",
            &ann,
            serde_json::json!({ "enabled": false }),
        )
        .await;
        let off_tile = put_schedule(&state, &bob).await;
        let on_tile = get_with_cookie(&state, GAMES, Some(&bob)).await.0;
        let as_admin = put_schedule(&state, &ann).await;
        assert_eq!(
            (off_tile, on_tile, as_admin),
            (
                StatusCode::NOT_FOUND,
                StatusCode::OK,
                StatusCode::NO_CONTENT
            )
        );
    }

    #[tokio::test]
    async fn the_panel_shows_each_tile_of_a_module_by_its_own_grants() {
        let db = crate::testdb::TestDb::new().await;
        let (state, bob) = games_state(&db).await;
        let ann = ann_cookie(&state).await;
        let as_bob = panel_states(&state, Some(&bob)).await;
        let as_ann = panel_states(&state, Some(&ann)).await;
        let available = |id: &str| (id.to_string(), "available".to_string());
        assert_eq!(
            (as_bob, as_ann),
            (
                vec![available("games")],
                vec![available("games"), available("games-admin")]
            )
        );
    }

    async fn desk_whoami(ctx: Ctx) -> Json<serde_json::Value> {
        Json(match ctx.actor().user() {
            None => serde_json::json!({ "user": null }),
            Some(user) => serde_json::json!({
                "user": { "id": user.id, "email": user.email, "groups": user.groups }
            }),
        })
    }

    /// Allowed by the route for whoever has the `desk` tile, then asks
    /// for a second action, which belongs to the `desk-admin` tile.
    async fn desk_manage(ctx: Ctx) -> Result<StatusCode, Refused> {
        ctx.authorize("manage", None).await?;
        Ok(StatusCode::NO_CONTENT)
    }

    async fn desk_count(ctx: Ctx) -> Json<serde_json::Value> {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM desk.memo")
            .fetch_one(ctx.db())
            .await
            .unwrap();
        Json(serde_json::json!({ "memos": count }))
    }

    /// The names of the users with the ids in `?ids=1,2`.
    async fn desk_names(ctx: Ctx, RawQuery(ids): RawQuery) -> Json<serde_json::Value> {
        let ids: Vec<i64> = ids
            .unwrap_or_default()
            .trim_start_matches("ids=")
            .split(',')
            .map(|id| id.parse().unwrap())
            .collect();
        Json(serde_json::json!(ctx.display_names(&ids).await.unwrap()))
    }

    fn desk() -> Module {
        Module::new("desk")
            .tile(Tile::new("desk").available_with("desk.read"))
            .tile(Tile::new("desk-admin").available_with("desk.manage"))
            .permissions([
                Permission::new("read", Rule::Public).tile("desk"),
                Permission::new("manage", Rule::LoggedIn).tile("desk-admin"),
            ])
            .migrations([Migration::new(
                1,
                "create memo",
                "CREATE TABLE memo (id serial PRIMARY KEY, text text NOT NULL);
                 INSERT INTO memo (text) VALUES ('one'), ('two');",
            )])
            .routes([
                Route::get("/whoami", "read", desk_whoami),
                Route::get("/manage", "read", desk_manage),
                Route::get("/count", "read", desk_count),
                Route::get("/names", "read", desk_names),
            ])
    }

    /// A migrated database with the admin ann and the `desk` module; the
    /// `desk` tile is granted to the public.
    async fn desk_state(db: &crate::testdb::TestDb) -> AppState {
        let state = AppState {
            modules: Arc::new(vec![desk()]),
            ..state_with_admin(db, "correct horse").await
        };
        crate::database::migrate_command(Some(&db.url()), &state.modules)
            .await
            .unwrap();
        store::record_tiles_seen(&state.pool, &state.modules)
            .await
            .unwrap();
        store::add_grant(&state.pool, "desk", &crate::auth::access::Grant::Public)
            .await
            .unwrap();
        state
    }

    #[tokio::test]
    async fn a_module_handler_reads_who_is_acting_from_its_context() {
        let db = crate::testdb::TestDb::new().await;
        let state = desk_state(&db).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        make_group_with(&state, "coaches", "bob@club.example").await;
        let bob_id = store::find_user_id(&state.pool, "bob@club.example")
            .await
            .unwrap()
            .unwrap();
        let path = "/api/modules/desk/whoami";
        let as_visitor = get_with_cookie(&state, path, None).await.1;
        let as_bob = get_with_cookie(&state, path, Some(&bob)).await.1;
        assert_eq!(
            (as_visitor, as_bob),
            (
                serde_json::json!({ "user": null }),
                serde_json::json!({
                    "user": { "id": bob_id, "email": "bob@club.example", "groups": ["coaches"] }
                })
            )
        );
    }

    #[tokio::test]
    async fn a_check_from_inside_a_handler_gives_the_refusals_the_guard_gives() {
        let db = crate::testdb::TestDb::new().await;
        let state = desk_state(&db).await;
        let ann = ann_cookie(&state).await;
        let bob = cookie_of(&state, "bob@club.example").await;
        let path = "/api/modules/desk/manage";
        let as_visitor = get_with_cookie(&state, path, None).await;
        let as_bob = get_with_cookie(&state, path, Some(&bob)).await;
        let as_ann = get_with_cookie(&state, path, Some(&ann)).await.0;
        send_json(
            &state,
            "PATCH",
            "/api/admin/tiles/desk-admin",
            &ann,
            serde_json::json!({ "enabled": false }),
        )
        .await;
        let turned_off = get_with_cookie(&state, path, Some(&bob)).await;
        let reason = |reason: &str| serde_json::json!({ "reason": reason });
        assert_eq!(
            (as_visitor, as_bob, as_ann, turned_off),
            (
                (StatusCode::UNAUTHORIZED, reason("login_required")),
                (StatusCode::FORBIDDEN, reason("forbidden")),
                StatusCode::NO_CONTENT,
                (StatusCode::NOT_FOUND, reason("not_found"))
            )
        );
    }

    #[tokio::test]
    async fn a_module_handler_gets_the_display_names_of_users_by_their_ids() {
        let db = crate::testdb::TestDb::new().await;
        let state = desk_state(&db).await;
        let bob = store::create_or_get_user(&state.pool, "bob@club.example", Some("Bob Berg"))
            .await
            .unwrap();
        let eve = store::create_or_get_user(&state.pool, "eve@club.example", Some("Eve Ek"))
            .await
            .unwrap();
        let path = format!("/api/modules/desk/names?ids={bob},{eve}");
        let answer = get_with_cookie(&state, &path, None).await.1;
        assert_eq!(
            answer,
            serde_json::json!({ bob.to_string(): "Bob Berg", eve.to_string(): "Eve Ek" })
        );
    }

    #[tokio::test]
    async fn a_deleted_account_has_a_neutral_label_in_place_of_its_name() {
        let db = crate::testdb::TestDb::new().await;
        let state = desk_state(&db).await;
        let ann = ann_cookie(&state).await;
        let bob = store::create_or_get_user(&state.pool, "bob@club.example", Some("Bob Berg"))
            .await
            .unwrap();
        delete_with_cookie(&state, &format!("/api/admin/users/{bob}"), &ann).await;
        // Nor does an id that no account ever had give an error
        let path = format!("/api/modules/desk/names?ids={bob},999");
        let answer = get_with_cookie(&state, &path, None).await;
        assert_eq!(
            answer,
            (
                StatusCode::OK,
                serde_json::json!({
                    bob.to_string(): "a deleted account",
                    "999": "a deleted account"
                })
            )
        );
    }

    #[tokio::test]
    async fn a_deleted_accounts_label_is_swedish_when_swedish_is_in_force() {
        let db = crate::testdb::TestDb::new().await;
        let state = desk_state(&db).await;
        let ann = ann_cookie(&state).await;
        put_language(&state, &ann, "sv").await;
        let path = "/api/modules/desk/names?ids=999";
        let answer = get_with_cookie(&state, path, None).await.1;
        assert_eq!(answer, serde_json::json!({ "999": "ett raderat konto" }));
    }

    #[tokio::test]
    async fn a_user_with_an_account_keeps_their_name_in_swedish() {
        let db = crate::testdb::TestDb::new().await;
        let state = desk_state(&db).await;
        let ann = ann_cookie(&state).await;
        put_language(&state, &ann, "sv").await;
        let bob = store::create_or_get_user(&state.pool, "bob@club.example", Some("Bob Berg"))
            .await
            .unwrap();
        let path = format!("/api/modules/desk/names?ids={bob}");
        let answer = get_with_cookie(&state, &path, None).await.1;
        assert_eq!(answer, serde_json::json!({ bob.to_string(): "Bob Berg" }));
    }

    #[tokio::test]
    async fn a_module_handler_reads_its_own_table_through_its_context() {
        let db = crate::testdb::TestDb::new().await;
        let state = desk_state(&db).await;
        let answer = get_with_cookie(&state, "/api/modules/desk/count", None).await;
        assert_eq!(answer, (StatusCode::OK, serde_json::json!({ "memos": 2 })));
    }
}
