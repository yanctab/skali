//! The users of skali, as a tile may see and add them (ADR 0037 §4). A tile
//! asks through [`Ctx::users`](crate::Ctx::users).

use std::fmt;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use crate::{Directory, UserId};

/// Where an account stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UserStatus {
    /// A name and no address: cannot log in and gets no mail.
    Registered,
    /// Has an address and no password yet.
    Invited,
    Active,
    Disabled,
}

/// One account in the list of users: no address, group, role or login time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListedUser {
    pub id: UserId,
    /// The display name. Show it, never store it (ADR 0016).
    pub name: String,
    pub status: UserStatus,
}

/// Why the users were not listed, or none was registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsersError {
    /// An MCP tool asked.
    NotAvailableToTools,
    /// Only an admin registers a user.
    NotAdmin,
    /// The name is blank.
    NameRequired,
    /// skali could not do its part; it has logged why.
    Failed,
}

impl UsersError {
    /// The status and `reason` of the response.
    fn answer(self) -> (StatusCode, &'static str) {
        match self {
            UsersError::NotAvailableToTools | UsersError::NotAdmin => {
                (StatusCode::FORBIDDEN, "forbidden")
            }
            UsersError::NameRequired => (StatusCode::BAD_REQUEST, "name_required"),
            UsersError::Failed => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        }
    }
}

impl fmt::Display for UsersError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            UsersError::NotAvailableToTools => "the users are not available to MCP tools",
            UsersError::NotAdmin => "only an admin registers a user",
            UsersError::NameRequired => "a user needs a name",
            UsersError::Failed => "the users could not be read or written",
        })
    }
}

impl std::error::Error for UsersError {}

impl IntoResponse for UsersError {
    fn into_response(self) -> Response {
        let (status, reason) = self.answer();
        (status, Json(serde_json::json!({ "reason": reason }))).into_response()
    }
}

/// The users of skali: `ctx.users().list(..)`.
pub struct Users<'a> {
    pub(crate) directory: &'a dyn Directory,
}

impl Users<'_> {
    /// Every account that is not deleted. Those whose name has `like` in it,
    /// ignoring case and extra spaces, come first; each part is by name. It
    /// checks no permission: a route or command that uses it checks the
    /// actor's permission itself, before it shows any of the list. A tile
    /// stores the id only, and takes an id that is not in the list for no
    /// user.
    pub async fn list(&self, like: Option<&str>) -> Result<Vec<ListedUser>, UsersError> {
        self.directory.list_users(like).await
    }

    /// Makes a registered user for a name a person typed, and gives its id.
    /// Refused unless the one acting is an admin, so also to the tick. It is
    /// done on its own, not inside a transaction of the module.
    pub async fn register(&self, name: &str) -> Result<UserId, UsersError> {
        self.directory.register_user(name).await
    }
}
