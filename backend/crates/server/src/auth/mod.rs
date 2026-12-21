//! Who the visitor is and what they may do.

pub mod access;
pub mod admin;
pub mod audit;
pub mod csrf;
pub mod extractor;
pub mod hashing;
pub mod links;
pub mod panel;
pub mod password_rules;
pub mod seed;
pub mod sessions;
pub mod store;
pub mod throttle;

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
    pub groups: Vec<String>,
    pub scoped_roles: Vec<ScopedRole>,
}

/// A role held on one thing, such as coach of the team `u12-white`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct ScopedRole {
    pub role: String,
    pub scope_type: String,
    pub scope_id: String,
}
