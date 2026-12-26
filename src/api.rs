//! Two thin transports. They share the same bounded view and guarded mutation.
use crate::{Entry, Ledger, Problem, Statement, data::entry_route};
use async_graphql::{Context, EmptySubscription, ErrorExtensions, Object, Schema};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Request, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;
use tower_http::services::ServeDir;

impl Problem {
    pub(crate) fn message(self) -> (&'static str, &'static str, StatusCode) {
        match self {
            Self::Invalid => (
                "INVALID",
                "Check the request fields.",
                StatusCode::BAD_REQUEST,
            ),
            Self::NotFound => ("NOT_FOUND", "Record unavailable.", StatusCode::NOT_FOUND),
            Self::Conflict => (
                "CONFLICT",
                "The entry changed. Reload the statement.",
                StatusCode::CONFLICT,
            ),
            Self::TooLarge => (
                "TOO_LARGE",
                "The example supports up to 50 entries and 50 merchants.",
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            Self::Busy => (
                "BUSY",
                "Try again shortly.",
                StatusCode::SERVICE_UNAVAILABLE,
            ),
            Self::Storage => (
                "STORAGE",
                "Ledger unavailable.",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        }
    }
    fn graph(self) -> async_graphql::Error {
        let (code, message, _) = self.message();
        async_graphql::Error::new(message).extend_with(|_, fields| fields.set("code", code))
    }
}
impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let (code, message, status) = self.message();
        (status, Json(json!({"code":code,"message":message}))).into_response()
    }
}

struct Query;
#[Object]
impl Query {
    /// The account is checked against the server-owned demo principal.
    #[graphql(complexity = "60 + child_complexity")]
    async fn statement(
        &self,
        ctx: &Context<'_>,
        account: String,
        month: String,
    ) -> async_graphql::Result<Statement> {
        ctx.data::<Ledger>()?
            .statement(&account, &month)
            .await
            .map_err(Problem::graph)
    }
}

struct Mutation;
#[Object]
impl Mutation {
    /// Accept only a category and a revision. The server reads the complete Item.
    #[graphql(complexity = "80 + child_complexity")]
    async fn recategorize(
        &self,
        ctx: &Context<'_>,
        account: String,
        month: String,
        number: i32,
        category: String,
        expected_revision: i32,
    ) -> async_graphql::Result<Entry> {
        ctx.data::<Ledger>()?
            .recategorize(&account, &month, number, category, expected_revision)
            .await
            .map_err(Problem::graph)
    }
}

type GraphSchema = Schema<Query, Mutation, EmptySubscription>;
fn schema() -> GraphSchema {
    Schema::build(Query, Mutation, EmptySubscription)
        .limit_complexity(140)
        .limit_depth(8)
        .limit_recursive_depth(32)
        .limit_directives(8)
        .finish()
}
pub fn schema_sdl() -> String {
    schema().sdl()
}

#[derive(Clone)]
struct AppState {
    ledger: Ledger,
    graph: GraphSchema,
}

async fn statement(
    State(state): State<AppState>,
    Path((account, month)): Path<(String, String)>,
) -> Result<Json<Statement>, Problem> {
    state.ledger.statement(&account, &month).await.map(Json)
}

fn number(account: &str, month: &str, value: &str) -> Result<i32, Problem> {
    let route = entry_route()?;
    let key = route
        .parse(&format!(
            "/accounts/{account}/statements/{month}/entries/{value}"
        ))
        .map_err(|_| Problem::Invalid)?;
    match key.pk() {
        fjell_types::Id::Number(id) if *id >= 0 => i32::try_from(*id).map_err(|_| Problem::Invalid),
        _ => Err(Problem::Invalid),
    }
}
async fn entry(
    State(state): State<AppState>,
    Path((account, month, id)): Path<(String, String, String)>,
) -> Result<Json<Entry>, Problem> {
    let number = number(&account, &month, &id)?;
    state
        .ledger
        .statement(&account, &month)
        .await?
        .entries
        .into_iter()
        .find(|row| row.key.pk == number)
        .map(Json)
        .ok_or(Problem::NotFound)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Change {
    category: String,
    expected_revision: i32,
}

async fn edit(
    State(state): State<AppState>,
    Path((account, month, id)): Path<(String, String, String)>,
    input: Result<Json<Change>, JsonRejection>,
) -> Result<Json<Entry>, Problem> {
    let Json(body) = input.map_err(|_| Problem::Invalid)?;
    let number = number(&account, &month, &id)?;
    state
        .ledger
        .recategorize(
            &account,
            &month,
            number,
            body.category,
            body.expected_revision,
        )
        .await
        .map(Json)
}
async fn graphql(
    State(state): State<AppState>,
    input: Result<Json<async_graphql::Request>, JsonRejection>,
) -> Result<Json<async_graphql::Response>, Problem> {
    let Json(request) = input.map_err(|_| Problem::Invalid)?;
    let response = state.graph.execute(request.data(state.ledger)).await;
    Ok(Json(sanitize(response)))
}

pub(crate) fn sanitize(mut response: async_graphql::Response) -> async_graphql::Response {
    // Validation messages can contain strings submitted by the caller.
    for error in &mut response.errors {
        if error
            .extensions
            .as_ref()
            .and_then(|e| e.get("code"))
            .is_none()
        {
            error.message = "Invalid GraphQL operation.".into();
        }
    }
    response
}

fn local_request(headers: &HeaderMap) -> bool {
    let Some(host) = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.parse::<axum::http::uri::Authority>().ok())
    else {
        return false;
    };
    matches!(host.host(), "localhost" | "127.0.0.1" | "[::1]")
        && headers
            .get("sec-fetch-site")
            .is_none_or(|site| site == "same-origin" || site == "none")
}

async fn boundary(request: Request, next: Next) -> Response {
    local_boundary(request, next, "ledger").await
}

pub(crate) async fn local_boundary(request: Request, next: Next, label: &'static str) -> Response {
    if !local_request(request.headers()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let is_api = request.uri().path().starts_with("/api/");
    let mut response = if is_api
        && request
            .headers()
            .get("x-fjell-demo")
            .is_none_or(|v| v != label)
    {
        StatusCode::FORBIDDEN.into_response()
    } else {
        next.run(request).await
    };
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; base-uri 'none'; object-src 'none'; frame-ancestors 'none'; \
             form-action 'self'; img-src 'self' data:; connect-src 'self'",
        ),
    );
    response
}

pub fn app(ledger: Ledger, assets: PathBuf) -> Router {
    let state = AppState {
        ledger,
        graph: schema(),
    };
    Router::new()
        .route("/api/accounts/{account}/statements/{month}", get(statement))
        .route(
            "/api/accounts/{account}/statements/{month}/entries/{number}",
            patch(edit).get(entry),
        )
        .route("/api/graphql", post(graphql))
        .route("/schema.graphql", get(|| async { schema_sdl() }))
        .fallback_service(ServeDir::new(assets))
        .layer(DefaultBodyLimit::max(16_384))
        .layer(middleware::from_fn(boundary))
        .with_state(state)
}
