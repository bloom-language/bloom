//! One snapshot exposes the logical bud order and the full syntax graph.
use crate::{catalog::Catalog, guest};
use axum::{Json, http::StatusCode};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Deserialize)]
pub struct Request {
    pub kind: String,
    pub source: String,
}

#[derive(Default, Serialize)]
pub struct Parse {
    pub valid: bool,
    pub diagnostics: Vec<Diagnostic>,
    /// Preorder of logical buds. A syntax-only item lives in records.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub declarations: Vec<Arc<Record>>,
    pub records: Vec<Arc<Record>>,
}

#[derive(Serialize, Clone)]
pub struct Diagnostic {
    pub start: usize,
    pub end: usize,
    pub message: String,
    pub level: &'static str,
    pub candidates: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generated: Option<u32>,
}

#[derive(Serialize)]
pub struct Record {
    pub identity: u32,
    pub kind: String,
    pub parent: Option<u32>,
    pub name: Option<String>,
    pub context: Option<String>,
    pub contents: String,
    pub properties: serde_json::Value,
    pub partial: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub syntax: Vec<Element>,
    pub buds: Vec<u32>,
    pub alternatives: Vec<u32>,
    pub generated: Option<Generated>,
    pub start: usize,
    pub end: usize,
}
#[derive(Serialize)]
pub struct Generated {
    pub source_id: u32,
    pub source: String,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Element {
    Token {
        start: usize,
        end: usize,
        capture: String,
    },
    Embedded {
        start: usize,
        end: usize,
        embedded: u32,
    },
}

pub async fn parse(
    catalog: Arc<Catalog>,
    runtime: Arc<guest::Runtime>,
    outlines: Arc<guest::outlines::Index>,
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
    outlines: &guest::outlines::Index,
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
        Some(&request.kind),
        0,
        outlines,
    )
    .map(|(_, result)| result)
    .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, format!("{e:#}")))
}
