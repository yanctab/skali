//! The routes of the `context` module, served under `/api/modules/context`.

use std::sync::Arc;

use chrono::Utc;
use skali_module_api::axum::body::Bytes;
use skali_module_api::axum::extract::rejection::BytesRejection;
use skali_module_api::axum::extract::rejection::JsonRejection;
use skali_module_api::axum::extract::{Path, Query};
use skali_module_api::axum::http::StatusCode;
use skali_module_api::axum::response::{IntoResponse, Response};
use skali_module_api::axum::{Extension, Json};
use skali_module_api::serde::Deserialize;
use skali_module_api::serde_json::json;
use skali_module_api::{sqlx, Ctx};

use crate::convert::{Converter, Refusal};
use crate::crawl::{self, NotStarted, Options};
use crate::documents::{self, Upload};
use crate::source::{self, Invalid, Source};
use crate::{convert, library, repo, run, search};

/// `GET /admin/source`: the source, and the pages of the library that go
/// if it is deleted.
pub async fn get_source(ctx: Ctx) -> Response {
    let (Ok(source), Ok(page_count)) = (repo::load(ctx.db()).await, library::count(ctx.db()).await)
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    Json(json!({ "source": source, "page_count": page_count })).into_response()
}

/// `PUT /admin/source`: sets up the source or changes it.
pub async fn put_source(ctx: Ctx, source: Result<Json<Source>, JsonRejection>) -> Response {
    let Ok(Json(source)) = source else {
        return refused(StatusCode::BAD_REQUEST, "source_invalid");
    };
    let source = match source.checked() {
        Ok(source) => source.named(),
        Err(invalid) => return refused(StatusCode::BAD_REQUEST, reason(invalid)),
    };
    let names: Vec<&str> = source.sections.iter().map(|s| s.name.as_str()).collect();
    match documents::in_any_of(ctx.db(), &names).await {
        Ok(false) => {}
        Ok(true) => return refused(StatusCode::BAD_REQUEST, "section_name_of_documents"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
    if repo::save(ctx.db(), &source).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if ctx
        .audit("context.source.updated", None, json!({}))
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    Json(source).into_response()
}

/// `DELETE /admin/source`: deletes the source and everything fetched from
/// it. Refused while a run is going, which would store pages of it.
pub async fn delete_source(ctx: Ctx) -> Response {
    delete(&ctx)
        .await
        .unwrap_or_else(|()| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn delete(ctx: &Ctx) -> Result<Response, ()> {
    let failed = |_| ();
    let mut transaction = ctx.db().begin().await.map_err(failed)?;
    if !run::hold_back(&mut transaction).await.map_err(failed)? {
        return Ok(refused(StatusCode::CONFLICT, "crawl_running"));
    }
    let pages = library::count(&mut *transaction).await.map_err(failed)?;
    if !repo::delete(&mut transaction).await.map_err(failed)? {
        return Ok(refused(StatusCode::BAD_REQUEST, "no_source"));
    }
    // Before the delete takes hold: one that cannot be audited does not
    ctx.audit("context.source.deleted", None, json!({ "pages": pages }))
        .await
        .map_err(|_| ())?;
    transaction.commit().await.map_err(failed)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `GET /admin/source/defaults`: what setting up a source starts from.
pub async fn defaults(ctx: Ctx) -> Json<Source> {
    Json(source::defaults(ctx.language()))
}

/// The body of Crawl now.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct CrawlNow {
    /// Fetch every page, whether its interval has run out or not.
    pub all: bool,
}

/// `POST /admin/crawl`: starts a run that goes on after the answer.
pub async fn crawl_now(ctx: Ctx, Json(asked): Json<CrawlNow>) -> Response {
    match repo::load(ctx.db()).await {
        Ok(Some(_)) => {}
        Ok(None) => return refused(StatusCode::BAD_REQUEST, "no_source"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
    let by = ctx.actor().user().map(|user| user.id);
    let options = Options {
        pages: Vec::new(),
        all: asked.all,
        max: None,
        section: None,
        dry_run: false,
    };
    let started = match crawl::start(ctx.db(), by, &options).await {
        Ok(started) => started,
        Err(NotStarted::AlreadyRunning) => return refused(StatusCode::CONFLICT, "crawl_running"),
        Err(NotStarted::Refused(_)) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let id = started.run_id();
    // Before the run sets out: one that cannot be audited does not
    let target = id.map(|id| id.to_string());
    if ctx
        .audit(
            "context.crawl.started",
            target.as_deref().map(|id| ("run", id)),
            json!({ "run": id, "all": asked.all }),
        )
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    // A task of its own, which outlives the request. How it ends is on the
    // run's record
    tokio::spawn(async move {
        let _ = started.go(ctx.db(), &options, |_| {}).await;
    });
    (StatusCode::ACCEPTED, Json(json!({ "run": id }))).into_response()
}

/// `GET /admin/runs`: the runs that are kept, the latest first, and the time
/// by the server's clock, which a run's elapsed time is counted to.
pub async fn runs(ctx: Ctx) -> Response {
    let named = async {
        let mut runs = run::history(ctx.db()).await?;
        run::name_starters(&ctx, &mut runs).await?;
        Ok::<_, sqlx::Error>(runs)
    };
    match named.await {
        Ok(runs) => Json(json!({ "now": Utc::now(), "runs": runs })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /admin/pages`: every page of the library, without its text.
pub async fn pages(ctx: Ctx) -> Response {
    match library::listed(ctx.db()).await {
        Ok(pages) => Json(json!({ "pages": pages })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /admin/pages/{id}` and `GET /pages/{id}`: one page with its text.
pub async fn page(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match library::page(ctx.db(), id).await {
        Ok(Some(page)) => Json(page).into_response(),
        Ok(None) => refused(StatusCode::NOT_FOUND, "no_page"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The name of the file that is sent.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct FileName {
    name: String,
}

/// `POST /admin/documents/convert?name=`: the title and text of the file
/// that is the body. Nothing is stored.
pub async fn convert_document(
    _ctx: Ctx,
    Extension(converter): Extension<Arc<Converter>>,
    Query(file): Query<FileName>,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    let body = match body {
        Ok(body) => body,
        Err(rejection) if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return refused(StatusCode::PAYLOAD_TOO_LARGE, "file_too_large");
        }
        Err(rejection) => return rejection.into_response(),
    };
    match convert::convert(&converter, &file.name, &body).await {
        Ok(converted) => Json(converted).into_response(),
        Err(refusal @ Refusal::TextTooLarge) => {
            refused(StatusCode::PAYLOAD_TOO_LARGE, refusal.reason())
        }
        Err(refusal @ Refusal::Busy) => refused(StatusCode::TOO_MANY_REQUESTS, refusal.reason()),
        Err(refusal @ Refusal::NoConverter) => {
            refused(StatusCode::UNSUPPORTED_MEDIA_TYPE, refusal.reason())
        }
        Err(refusal) => refused(StatusCode::BAD_REQUEST, refusal.reason()),
    }
}

/// The largest body of an add or an edit: JSON writes a byte of text as up to six, and
/// the title and the rest come on top.
pub const MOST_ADD_BYTES: usize = 6 * convert::MOST_TEXT_BYTES + 64 * 1024;

/// `GET /admin/documents`: the uploaded documents, without their text.
pub async fn documents(ctx: Ctx) -> Response {
    match documents::listed(ctx.db()).await {
        Ok(documents) => Json(json!({ "documents": documents })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /admin/documents/{id}`: one document, to be edited.
pub async fn document(ctx: Ctx, Path(id): Path<i64>) -> Response {
    match documents::get(ctx.db(), id).await {
        Ok(Some(document)) => Json(document).into_response(),
        Ok(None) => refused(StatusCode::NOT_FOUND, "no_document"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// How a document is saved.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Saving {
    /// The text is of a new file, which takes the place of the old one.
    #[serde(default)]
    replace: bool,
}

/// `PUT /admin/documents/{id}?replace=`: changes a document, or replaces its
/// file.
pub async fn put_document(
    ctx: Ctx,
    Path(id): Path<i64>,
    Query(saving): Query<Saving>,
    document: Result<Json<Upload>, JsonRejection>,
) -> Response {
    let document = match checked(&ctx, document).await {
        Ok(document) => document,
        Err(refusal) => return *refusal,
    };
    update(&ctx, id, &document, saving.replace)
        .await
        .unwrap_or_else(|()| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn update(ctx: &Ctx, id: i64, document: &Upload, replacing: bool) -> Result<Response, ()> {
    let failed = |_| ();
    let mut transaction = ctx.db().begin().await.map_err(failed)?;
    if !documents::update(&mut transaction, id, document, replacing)
        .await
        .map_err(failed)?
    {
        return Ok(refused(StatusCode::NOT_FOUND, "no_document"));
    }
    let action = if replacing {
        "context.document.replaced"
    } else {
        "context.document.updated"
    };
    audit(ctx, action, id, &document.title).await?;
    transaction.commit().await.map_err(failed)?;
    Ok(Json(json!({ "id": id })).into_response())
}

/// `POST /admin/documents`: adds a document to the library.
pub async fn add_document(ctx: Ctx, document: Result<Json<Upload>, JsonRejection>) -> Response {
    let document = match checked(&ctx, document).await {
        Ok(document) => document,
        Err(refusal) => return *refusal,
    };
    add(&ctx, &document)
        .await
        .unwrap_or_else(|()| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// The document that is sent, tidied, if it is as an added or changed one has
/// to be; else the answer that refuses it.
async fn checked(
    ctx: &Ctx,
    document: Result<Json<Upload>, JsonRejection>,
) -> Result<Upload, Box<Response>> {
    let too_large = || {
        Box::new(refused(
            StatusCode::PAYLOAD_TOO_LARGE,
            Refusal::TextTooLarge.reason(),
        ))
    };
    let document = match document {
        Ok(Json(document)) => document,
        Err(rejection) if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return Err(too_large());
        }
        Err(rejection) => return Err(Box::new(rejection.into_response())),
    };
    if document.markdown.len() > convert::MOST_TEXT_BYTES {
        return Err(too_large());
    }
    let refusal = |reason| Box::new(refused(StatusCode::BAD_REQUEST, reason));
    let document = document.checked().map_err(|invalid| {
        refusal(match invalid {
            documents::Invalid::Title => "title_missing",
            documents::Invalid::Section => "section_missing",
            documents::Invalid::Url => "url_invalid",
        })
    })?;
    match documents::name_of_the_crawler(ctx.db(), &document.section).await {
        Ok(false) => Ok(document),
        Ok(true) => Err(refusal("section_name_taken")),
        Err(_) => Err(Box::new(StatusCode::INTERNAL_SERVER_ERROR.into_response())),
    }
}

async fn add(ctx: &Ctx, document: &Upload) -> Result<Response, ()> {
    let failed = |_| ();
    let mut transaction = ctx.db().begin().await.map_err(failed)?;
    let id = documents::add(&mut transaction, document)
        .await
        .map_err(failed)?;
    // Before the add takes hold: one that cannot be audited does not
    audit(ctx, "context.document.added", id, &document.title).await?;
    transaction.commit().await.map_err(failed)?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))).into_response())
}

/// `DELETE /admin/documents/{id}`: deletes a document.
pub async fn delete_document(ctx: Ctx, Path(id): Path<i64>) -> Response {
    remove(&ctx, id)
        .await
        .unwrap_or_else(|()| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn remove(ctx: &Ctx, id: i64) -> Result<Response, ()> {
    let failed = |_| ();
    let mut transaction = ctx.db().begin().await.map_err(failed)?;
    let Some(title) = documents::delete(&mut transaction, id)
        .await
        .map_err(failed)?
    else {
        return Ok(refused(StatusCode::NOT_FOUND, "no_document"));
    };
    audit(ctx, "context.document.deleted", id, &title).await?;
    transaction.commit().await.map_err(failed)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Notes in the audit log what was done to a document: its id and title, never
/// the text.
async fn audit(ctx: &Ctx, action: &str, id: i64, title: &str) -> Result<(), ()> {
    ctx.audit(
        action,
        Some(("document", &id.to_string())),
        json!({ "id": id, "title": title }),
    )
    .await
    .map_err(|_| ())
}

/// What the search page asks for.
#[derive(Debug, Deserialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Asked {
    #[serde(default)]
    q: String,
}

/// `GET /search?q=`: the matching pages, each once with its best chunk, as
/// many as a search gives at most. Its extracts are plain text.
pub async fn search_pages(ctx: Ctx, Query(asked): Query<Asked>) -> Response {
    match search::readable_pages(ctx.db(), &asked.q, Some(search::MOST_HITS)).await {
        Ok(hits) => Json(json!({ "hits": hits })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn reason(invalid: Invalid) -> &'static str {
    match invalid {
        Invalid::StartUrl => "start_url_invalid",
        Invalid::OtherUrl => "other_url_invalid",
        Invalid::Pattern => "pattern_invalid",
        Invalid::Interval => "interval_unknown",
        Invalid::SectionNameEmpty => "section_name_empty",
        Invalid::SectionNameTwice => "section_name_twice",
    }
}

fn refused(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({ "reason": reason }))).into_response()
}
