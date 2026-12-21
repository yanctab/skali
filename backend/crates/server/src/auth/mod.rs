//! Who the visitor is and what they may do.

pub mod admin;
pub mod extractor;
pub mod hashing;
pub mod links;
pub mod sessions;
pub mod store;

use serde::Serialize;

/// Who is making a request.
#[derive(Debug, Clone)]
pub enum Principal {
    Anonymous,
    User(UserPrincipal),
}

#[derive(Debug, Clone, Serialize)]
pub struct UserPrincipal {
    pub id: store::UserId,
    pub email: String,
    pub display_name: String,
    pub is_admin: bool,
    /// The groups the user is in (none until groups exist).
    #[serde(skip)]
    pub groups: Vec<String>,
}
