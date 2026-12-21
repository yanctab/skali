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
}
