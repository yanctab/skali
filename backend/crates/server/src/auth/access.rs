//! Whether a principal may use something.

use super::Principal;

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    LoginRequired,
    Forbidden,
}

/// Admins may do everything. Nobody else holds a grant yet, so an
/// anonymous visitor has to log in and anyone logged in is not permitted.
pub fn decide(principal: &Principal) -> Decision {
    match principal {
        Principal::User(user) if user.is_admin => Decision::Allow,
        Principal::User(_) => Decision::Forbidden,
        Principal::Anonymous => Decision::LoginRequired,
    }
}
