//! Errors the API answers with: a status and a short machine-readable
//! reason, so the frontend can show the right page.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

use crate::auth::password_rules::Weakness;

#[derive(Debug, PartialEq, Eq)]
pub struct ApiError {
    status: StatusCode,
    reason: &'static str,
    weakness: Option<&'static str>,
}

impl ApiError {
    /// The same refusal as a module sees it. Anything that is not about
    /// logging in or a missing thing counts as not permitted.
    pub fn refused(&self) -> skali_module_api::Refused {
        match self.status {
            StatusCode::UNAUTHORIZED => skali_module_api::Refused::LoginRequired,
            StatusCode::NOT_FOUND => skali_module_api::Refused::NotFound,
            _ => skali_module_api::Refused::Forbidden,
        }
    }

    /// 500: skali could not do its part.
    pub fn internal() -> Self {
        ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            reason: "internal",
            weakness: None,
        }
    }

    /// 400: the one-time link no longer works: expired, used or unknown.
    pub fn link_refused(reason: &'static str) -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            reason,
            weakness: None,
        }
    }

    /// 400: a theme colour is not `#rrggbb`; the reason names the colour.
    pub fn invalid_colour(reason: &'static str) -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            reason,
            weakness: None,
        }
    }

    /// 400: the MCP rate limit is outside what it may be.
    pub fn invalid_requests_per_minute() -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            reason: "invalid_requests_per_minute",
            weakness: None,
        }
    }

    /// 400: the timezone is not a name in the tz database.
    pub fn timezone_unknown() -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            reason: "timezone_unknown",
            weakness: None,
        }
    }

    /// 400: the mail settings break a rule; the reason names it.
    pub fn mail_refused(reason: &'static str) -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            reason,
            weakness: None,
        }
    }

    /// 409: the mail settings are the deployment's, and changed there.
    pub fn mail_set_by_deployment() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "mail_set_by_deployment",
            weakness: None,
        }
    }

    /// 422: skali has no language with that code.
    pub fn language_unknown() -> Self {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            reason: "language_unknown",
            weakness: None,
        }
    }

    /// 409: an image background was chosen while no image is stored.
    pub fn no_background_image() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "no_background_image",
            weakness: None,
        }
    }

    /// 409: there are no earlier colours of the theme to bring back.
    pub fn nothing_to_undo() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "nothing_to_undo",
            weakness: None,
        }
    }

    /// 401: the visitor has to log in.
    pub fn login_required() -> Self {
        ApiError {
            status: StatusCode::UNAUTHORIZED,
            reason: "login_required",
            weakness: None,
        }
    }

    /// 404: there is nothing here for this visitor.
    pub fn not_found() -> Self {
        ApiError {
            status: StatusCode::NOT_FOUND,
            reason: "not_found",
            weakness: None,
        }
    }

    /// 403: logged in, but not permitted.
    pub fn forbidden() -> Self {
        ApiError {
            status: StatusCode::FORBIDDEN,
            reason: "forbidden",
            weakness: None,
        }
    }

    /// 403: a request that changes something came from another site.
    pub fn cross_site() -> Self {
        ApiError {
            status: StatusCode::FORBIDDEN,
            reason: "cross_site",
            weakness: None,
        }
    }

    /// 403: the password given does not match.
    pub fn invalid_credentials() -> Self {
        ApiError {
            status: StatusCode::FORBIDDEN,
            reason: "invalid_credentials",
            weakness: None,
        }
    }

    /// 409: the email already belongs to an account.
    pub fn email_taken() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "email_taken",
            weakness: None,
        }
    }

    /// 400: a registered user has to have a name.
    pub fn name_required() -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            reason: "name_required",
            weakness: None,
        }
    }

    /// 409: the user is registered, without an address, and cannot be this.
    pub fn registered() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "registered",
            weakness: None,
        }
    }

    /// 400: the address is not well formed.
    pub fn invalid_email() -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            reason: "invalid_email",
            weakness: None,
        }
    }

    /// 409: only a registered or invited user's address can be changed.
    pub fn address_fixed() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "address_fixed",
            weakness: None,
        }
    }

    /// 409: an admin cannot be left without an address.
    pub fn admin_needs_address() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "admin_needs_address",
            weakness: None,
        }
    }

    /// 409: the change would leave no active admin.
    pub fn last_admin() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "last_admin",
            weakness: None,
        }
    }

    /// 409: an admin cannot delete their own account.
    pub fn own_account() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "own_account",
            weakness: None,
        }
    }

    /// 409: another group already has the name.
    pub fn name_taken() -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            reason: "name_taken",
            weakness: None,
        }
    }

    /// 413: an uploaded image is over its size limit.
    pub fn image_too_large() -> Self {
        ApiError {
            status: StatusCode::PAYLOAD_TOO_LARGE,
            reason: "image_too_large",
            weakness: None,
        }
    }

    /// 415: the file's content is not a PNG, WebP or JPEG.
    pub fn unsupported_image() -> Self {
        ApiError {
            status: StatusCode::UNSUPPORTED_MEDIA_TYPE,
            reason: "unsupported_image",
            weakness: None,
        }
    }

    /// 422: the text on a theme colour would be hard to read; the reason
    /// names the colour.
    pub fn low_contrast(reason: &'static str) -> Self {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            reason,
            weakness: None,
        }
    }

    /// 422: the name is kept for the admin role.
    pub fn reserved_name() -> Self {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            reason: "reserved_name",
            weakness: None,
        }
    }

    /// 422: only a tile whose rule is Public may be granted to the public.
    pub fn tile_not_public() -> Self {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            reason: "tile_not_public",
            weakness: None,
        }
    }

    /// 422: no module of the build declares the role.
    pub fn unknown_role() -> Self {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            reason: "unknown_role",
            weakness: None,
        }
    }

    /// 422: no module of the build declares the scope type.
    pub fn unknown_scope_type() -> Self {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            reason: "unknown_scope_type",
            weakness: None,
        }
    }

    /// 422: a group name must be a lowercase slug.
    pub fn invalid_name() -> Self {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            reason: "invalid_name",
            weakness: None,
        }
    }

    /// 422: the password is refused, and why.
    pub fn weak_password(weakness: Weakness) -> Self {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            reason: "weak_password",
            weakness: Some(match weakness {
                Weakness::TooShort { .. } => "too_short",
                Weakness::Common => "common",
                Weakness::ContainsEmail => "contains_email",
            }),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = serde_json::json!({ "reason": self.reason });
        if let Some(weakness) = self.weakness {
            body["weakness"] = weakness.into();
        }
        (self.status, Json(body)).into_response()
    }
}
