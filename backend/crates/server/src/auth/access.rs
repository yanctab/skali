//! Whether a principal may use something.

use skali_module_api::Rule;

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

/// Who an admin let use a tile.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grant {
    /// The members of the named group.
    Group(String),
    /// Everyone who is logged in.
    LoggedIn,
    /// Anyone, logged in or not. Only a tile whose rule is Public may have it.
    Public,
}

/// Whether `principal` may use a tile whose availability rule is `rule`
/// and which carries `grants`. Admins may use every tile.
pub fn decide_tile(principal: &Principal, rule: Option<&Rule>, grants: &[Grant]) -> Decision {
    let public = grants.contains(&Grant::Public) && matches!(rule, Some(Rule::Public));
    let logged_in = grants.contains(&Grant::LoggedIn);
    match principal {
        Principal::User(user) if user.is_admin => Decision::Allow,
        _ if public => Decision::Allow,
        Principal::User(_) if logged_in => Decision::Allow,
        Principal::User(user)
            if grants
                .iter()
                .any(|grant| matches!(grant, Grant::Group(name) if user.groups.contains(name))) =>
        {
            Decision::Allow
        }
        Principal::User(_) => Decision::Forbidden,
        Principal::Anonymous => Decision::LoginRequired,
    }
}
