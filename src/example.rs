//! One snapshot exposes the logical bud order and the full syntax graph.
use crate::guest;
use axum::{Json, http::StatusCode};
use bloom_cli_sdk::Catalog;
pub use bloom_cli_sdk::{Diagnostic, Element, Generated, Parse, Record, Request};
use std::sync::Arc;

pub async fn parse(
    catalog: Arc<Catalog>,
    runtime: Arc<guest::Runtime>,
    outlines: Arc<guest::outlines::Workspace>,
    Json(request): Json<Request>,
) -> Result<Json<Parse>, (StatusCode, String)> {
    tokio::task::spawn_blocking(move || inspect(catalog, runtime, request, &outlines).map(Json))
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Parser task failed".into(),
            )
        })?
}

pub fn inspect(
    catalog: Arc<Catalog>,
    runtime: Arc<guest::Runtime>,
    request: Request,
    outlines: &Arc<guest::outlines::Workspace>,
) -> Result<Parse, (StatusCode, String)> {
    if request.source.len() > 32768 {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            "Examples are limited to 32 KiB".into(),
        ));
    }
    if !catalog.kinds.contains_key(&request.kind) {
        return Err((StatusCode::NOT_FOUND, "Unknown declaration kind".into()));
    }
    guest::analyze(
        catalog,
        runtime,
        guest::View::new(&request.source),
        guest::Target::Exact(&request.kind),
        0,
        outlines,
    )
    .map(|(_, result)| result)
    .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, format!("{e:#}")))
}
