//! Whether a principal may use something.

use skali_module_api::Rule;

use super::{store::UserId, Principal};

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
    /// The one user with this id.
    User(UserId),
    /// Everyone who is logged in.
    LoggedIn,
    /// Anyone, logged in or not. Only a tile whose rule is Public may have it.
    Public,
}

/// Why a user has a tile. Serialised as `"direct"`, `{"group": name}`,
/// `"logged_in"` or `"public"`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// Granted to the user themselves.
    Direct,
    /// Granted to the named group, which the user is in.
    Group(String),
    LoggedIn,
    Public,
}

/// A public grant counts only for a tile whose rule is Public.
fn open_to_public(rule: Option<&Rule>, grants: &[Grant]) -> bool {
    grants.contains(&Grant::Public) && matches!(rule, Some(Rule::Public))
}

/// Every grant that gives the user a tile whose availability rule is `rule`
/// and which carries `grants`, the admin flag aside.
pub fn tile_reasons(
    user_id: UserId,
    groups: &[String],
    rule: Option<&Rule>,
    grants: &[Grant],
) -> Vec<Reason> {
    grants
        .iter()
        .filter_map(|grant| match grant {
            Grant::User(id) => (*id == user_id).then_some(Reason::Direct),
            Grant::Group(name) => groups.contains(name).then(|| Reason::Group(name.clone())),
            Grant::LoggedIn => Some(Reason::LoggedIn),
            Grant::Public => open_to_public(rule, grants).then_some(Reason::Public),
        })
        .collect()
}

/// Whether `principal` may use a tile whose availability rule is `rule`
/// and which carries `grants`. Admins may use every tile.
pub fn decide_tile(principal: &Principal, rule: Option<&Rule>, grants: &[Grant]) -> Decision {
    match principal {
        Principal::User(user) if user.is_admin => Decision::Allow,
        Principal::User(user) if !tile_reasons(user.id, &user.groups, rule, grants).is_empty() => {
            Decision::Allow
        }
        Principal::User(_) => Decision::Forbidden,
        Principal::Anonymous if open_to_public(rule, grants) => Decision::Allow,
        Principal::Anonymous => Decision::LoginRequired,
    }
}

/// One thing an action is done on, such as the team `u12-white`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeRef {
    pub scope_type: String,
    pub scope_id: String,
}

/// Whether `principal` may do an action declared with `rule` in a tile
/// whose availability rule is `tile_rule` and which carries `grants`.
/// The tile has to be granted first; then the action's own rule must hold.
/// Admins may do everything.
pub fn decide_action(
    principal: &Principal,
    rule: &Rule,
    tile_rule: Option<&Rule>,
    grants: &[Grant],
    scope: Option<&ScopeRef>,
) -> Decision {
    match decide_tile(principal, tile_rule, grants) {
        Decision::Allow => {}
        refused => return refused,
    }
    let user = match principal {
        Principal::User(user) if user.is_admin => return Decision::Allow,
        Principal::User(user) => Some(user),
        Principal::Anonymous => None,
    };
    let holds = |check: &dyn Fn(&super::UserPrincipal) -> bool| match user {
        None => Decision::LoginRequired,
        Some(user) if check(user) => Decision::Allow,
        Some(_) => Decision::Forbidden,
    };
    match rule {
        Rule::Public => Decision::Allow,
        Rule::LoggedIn => holds(&|_| true),
        Rule::Role { role } => holds(&|user| user.groups.contains(role)),
        Rule::Scoped { role, scope_type } => holds(&|user| {
            scope.is_some_and(|scope| {
                scope.scope_type == *scope_type
                    && user.scoped_roles.iter().any(|held| {
                        held.role == *role
                            && held.scope_type == scope.scope_type
                            && held.scope_id == scope.scope_id
                    })
            })
        }),
    }
}

#[cfg(test)]
mod action_tests {
    use super::*;
    use crate::auth::{ScopedRole, UserPrincipal};

    fn user(is_admin: bool, groups: &[&str], coach_of: Option<&str>) -> Principal {
        Principal::User(UserPrincipal {
            id: 1,
            email: "bob@club.example".to_string(),
            display_name: "bob".to_string(),
            is_admin,
            groups: groups.iter().map(|g| g.to_string()).collect(),
            scoped_roles: coach_of
                .map(|team| ScopedRole {
                    role: "coach".to_string(),
                    scope_type: "team".to_string(),
                    scope_id: team.to_string(),
                })
                .into_iter()
                .collect(),
        })
    }

    fn team(id: &str) -> ScopeRef {
        ScopeRef {
            scope_type: "team".to_string(),
            scope_id: id.to_string(),
        }
    }

    #[test]
    fn every_rule_against_every_kind_of_visitor_with_and_without_a_grant() {
        use Decision::{Allow as A, Forbidden as F, LoginRequired as L};
        let public = Rule::Public;
        let logged_in = Rule::LoggedIn;
        let office = Rule::role("office");
        let coach = Rule::scoped("coach", "team");
        let on_u12 = team("u12-white");
        let on_u14 = team("u14-red");

        let visitors: Vec<(&str, Principal)> = vec![
            ("anonymous", Principal::Anonymous),
            ("no groups", user(false, &[], None)),
            ("office member", user(false, &["office"], None)),
            ("coach of u12-white", user(false, &[], Some("u12-white"))),
            ("admin", user(true, &[], None)),
        ];
        // For each rule (and scope): the decision per visitor, with the
        // tile granted to the public and to everyone logged in, and with no grant.
        let granted = [Grant::Public, Grant::LoggedIn];
        type Case<'a> = (
            &'a str,
            &'a Rule,
            Option<&'a ScopeRef>,
            [Decision; 5],
            [Decision; 5],
        );
        let cases: Vec<Case> = vec![
            ("public", &public, None, [A, A, A, A, A], [L, F, F, F, A]),
            (
                "logged_in",
                &logged_in,
                None,
                [L, A, A, A, A],
                [L, F, F, F, A],
            ),
            (
                "role office",
                &office,
                None,
                [L, F, A, F, A],
                [L, F, F, F, A],
            ),
            (
                "coach on u12",
                &coach,
                Some(&on_u12),
                [L, F, F, A, A],
                [L, F, F, F, A],
            ),
            (
                "coach on u14",
                &coach,
                Some(&on_u14),
                [L, F, F, F, A],
                [L, F, F, F, A],
            ),
        ];
        // Every visitor has the id 1 but the last, the member with the id 2.
        let own_grant = [Grant::User(1)];
        let others_grant = [Grant::User(2)];
        let other_member = match user(false, &["office"], None) {
            Principal::User(user) => Principal::User(UserPrincipal { id: 2, ..user }),
            anonymous => anonymous,
        };
        for (who, principal, rule, grants, expected) in [
            ("its holder", &visitors[1].1, &public, &own_grant, A),
            ("another user", &other_member, &public, &own_grant, F),
            ("anonymous", &visitors[0].1, &public, &own_grant, L),
            ("admin", &visitors[4].1, &public, &others_grant, A),
            ("not the holder", &visitors[1].1, &public, &others_grant, F),
            (
                "holder lacking the role",
                &visitors[1].1,
                &office,
                &own_grant,
                F,
            ),
            (
                "holder with the role",
                &visitors[2].1,
                &office,
                &own_grant,
                A,
            ),
        ] {
            assert_eq!(
                decide_action(principal, rule, Some(&Rule::Public), grants, None),
                expected,
                "user grant / {who}"
            );
        }
        for (name, rule, scope, with_grant, without_grant) in cases {
            for (i, (who, principal)) in visitors.iter().enumerate() {
                assert_eq!(
                    decide_action(principal, rule, Some(&Rule::Public), &granted, scope),
                    with_grant[i],
                    "{name} / {who} / granted"
                );
                assert_eq!(
                    decide_action(principal, rule, Some(&Rule::Public), &[], scope),
                    without_grant[i],
                    "{name} / {who} / not granted"
                );
            }
        }
    }
}
