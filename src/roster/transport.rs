use super::*;
use crate::api::{local_boundary, sanitize};
use async_graphql::{Context, EmptySubscription, ErrorExtensions, Object, Schema};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Request, State, rejection::JsonRejection},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use std::path::PathBuf;
use tower_http::services::{ServeDir, ServeFile};

#[derive(SimpleObject, Serialize)]
struct Receipt {
    accepted: bool,
    revision: i32,
}

impl From<View> for Receipt {
    fn from(view: View) -> Self {
        Self {
            accepted: true,
            revision: view.revision,
        }
    }
}

struct Failure(Problem);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (code, _, status) = self.0.message();
        (status, Json(json!({"code":code}))).into_response()
    }
}

fn failed(problem: Problem) -> async_graphql::Error {
    let (code, _, _) = problem.message();
    async_graphql::Error::new("Roster operation failed.")
        .extend_with(|_, fields| fields.set("code", code))
}

struct Query;

#[Object]
impl Query {
    /// Only eligible player identities are visible to this coach.
    #[graphql(complexity = "80 + child_complexity")]
    async fn roster(
        &self,
        ctx: &Context<'_>,
        tenant: String,
        team: String,
        season: String,
    ) -> async_graphql::Result<View> {
        ctx.data::<Roster>()?
            .roster(&tenant, &team, &season, None)
            .await
            .map_err(failed)
    }
}

struct Mutation;

#[Object]
impl Mutation {
    /// The authority recomputes eligibility and checks every identity on each call.
    #[graphql(complexity = "80 + child_complexity")]
    async fn submit(
        &self,
        ctx: &Context<'_>,
        tenant: String,
        team: String,
        season: String,
        lineup: Lineup,
    ) -> async_graphql::Result<Receipt> {
        ctx.data::<Roster>()?
            .roster(&tenant, &team, &season, Some(lineup))
            .await
            .map(Into::into)
            .map_err(failed)
    }
}

type Graph = Schema<Query, Mutation, EmptySubscription>;

fn schema() -> Graph {
    Schema::build(Query, Mutation, EmptySubscription)
        .limit_complexity(140)
        .limit_depth(8)
        .limit_recursive_depth(32)
        .limit_directives(8)
        .finish()
}

#[derive(Clone)]
struct App {
    roster: Roster,
    graph: Graph,
}

type Scope = Path<(String, String, String)>;

async fn read(
    State(app): State<App>,
    Path((tenant, team, season)): Scope,
) -> Result<Json<View>, Failure> {
    app.roster
        .roster(&tenant, &team, &season, None)
        .await
        .map(Json)
        .map_err(Failure)
}

async fn submit(
    State(app): State<App>,
    Path((tenant, team, season)): Scope,
    input: Result<Json<Lineup>, JsonRejection>,
) -> Result<Json<Receipt>, Failure> {
    let Json(lineup) = input.map_err(|_| Failure(Problem::Invalid))?;
    app.roster
        .roster(&tenant, &team, &season, Some(lineup))
        .await
        .map(|view| Json(view.into()))
        .map_err(Failure)
}

async fn graphql(
    State(app): State<App>,
    input: Result<Json<async_graphql::Request>, JsonRejection>,
) -> Result<Json<async_graphql::Response>, Failure> {
    let Json(request) = input.map_err(|_| Failure(Problem::Invalid))?;
    Ok(Json(sanitize(
        app.graph.execute(request.data(app.roster)).await,
    )))
}

async fn boundary(request: Request, next: Next) -> Response {
    local_boundary(request, next, "roster").await
}

impl Roster {
    pub fn app(self, assets: PathBuf) -> Router {
        let graph = schema();
        let router = Router::new();
        // The React client has a fixed north coach scope. South is API-only.
        let router = if self.tenant == TENANT {
            router
                .route_service("/", ServeFile::new(assets.join("roster.html")))
                .fallback_service(ServeDir::new(assets))
        } else {
            router
        };
        router
            .route(
                "/api/tenants/{tenant}/teams/{team}/seasons/{season}/roster",
                get(read).post(submit),
            )
            .route("/api/graphql", post(graphql))
            .route("/schema.graphql", get(|| async { schema().sdl() }))
            .layer(DefaultBodyLimit::max(16_384))
            .layer(middleware::from_fn(boundary))
            .with_state(App {
                roster: self,
                graph,
            })
    }
}
