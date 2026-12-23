//! Cross-site request check: a request that changes something must come
//! from the deployment's own address.

use axum::extract::{Request, State};
use axum::http::{header, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::config::Config;
use crate::http::ApiError;

/// Refuses POST, PUT, PATCH and DELETE whose Origin (or, without one, the
/// origin of its Referer) is not the scheme, host and port of the public URL.
pub async fn same_origin(State(config): State<Config>, request: Request, next: Next) -> Response {
    if !changes_something(request.method()) {
        return next.run(request).await;
    }
    let headers = request.headers();
    let claimed = match headers.get(header::ORIGIN) {
        Some(origin) => origin.to_str().ok(),
        None => headers
            .get(header::REFERER)
            .and_then(|referer| referer.to_str().ok())
            .map(origin_of),
    };
    if claimed == Some(origin_of(&config.public_url)) {
        next.run(request).await
    } else {
        ApiError::cross_site().into_response()
    }
}

fn changes_something(method: &Method) -> bool {
    [Method::POST, Method::PUT, Method::PATCH, Method::DELETE].contains(method)
}

/// The scheme, host and port of an address.
pub(crate) fn origin_of(url: &str) -> &str {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            &url[..scheme.len() + 3 + end]
        }
        None => url,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::StatusCode;
    use axum::middleware::from_fn_with_state;
    use axum::routing::any;
    use axum::Router;
    use tower::ServiceExt;

    fn app() -> Router {
        let config = Config {
            public_url: "https://club.example".to_string(),
            environment: crate::config::Environment::Production,
            client_ip_header: None,
        };
        Router::new()
            .route("/x", any(|| async { "ok" }))
            .layer(from_fn_with_state(config, same_origin))
    }

    async fn send(request: axum::http::request::Builder) -> (StatusCode, serde_json::Value) {
        let response = app()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    #[tokio::test]
    async fn a_post_with_a_foreign_origin_answers_403_cross_site() {
        let (status, body) =
            send(Request::post("/x").header("origin", "https://evil.example")).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body, serde_json::json!({ "reason": "cross_site" }));
    }

    #[tokio::test]
    async fn a_post_with_neither_origin_nor_referer_answers_403() {
        let (status, _) = send(Request::post("/x")).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn a_post_with_the_deployments_own_origin_goes_through() {
        let (status, _) = send(Request::post("/x").header("origin", "https://club.example")).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn a_post_without_origin_but_with_a_same_origin_referer_goes_through() {
        let (status, _) =
            send(Request::post("/x").header("referer", "https://club.example/settings?tab=1"))
                .await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn a_get_is_not_checked() {
        let (status, _) = send(Request::get("/x").header("origin", "https://evil.example")).await;
        assert_eq!(status, StatusCode::OK);
    }
}
