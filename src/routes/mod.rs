use crate::{
    db::{self, Action, Error},
    models::CreateLockbox,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use uuid::Uuid;

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, message) = self.response();
        (status, Json(json!({"error":message}))).into_response()
    }
}

type Reply = Result<Json<Value>, Error>;
async fn create(
    State(path): State<String>,
    Json(data): Json<CreateLockbox>,
) -> Result<(StatusCode, Json<Value>), Error> {
    let result = tokio::task::spawn_blocking(move || db::create(&path, data))
        .await
        .map_err(|_| Error::Internal)??;
    Ok((StatusCode::CREATED, Json(result)))
}

async fn request(
    State(path): State<String>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    action: Action,
) -> Reply {
    let token = headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .ok_or(Error::Forbidden)?
        .to_owned();
    let result = tokio::task::spawn_blocking(move || db::access(&path, id, token, action))
        .await
        .map_err(|_| Error::Internal)??;
    Ok(Json(result))
}

pub fn app(path: String) -> Router {
    Router::new()
        .route("/", get(|| async { "Lockbox API Running 🔐" }))
        .route("/lockbox", post(create))
        .route(
            "/lockbox/:id",
            get(|s, p, h| request(s, p, h, Action::Read)),
        )
        .route(
            "/lockbox/:id/history",
            get(|s, p, h| request(s, p, h, Action::History)),
        )
        .route(
            "/lockbox/:id/buyer-sign",
            post(|s, p, h| request(s, p, h, Action::Buyer)),
        )
        .route(
            "/lockbox/:id/seller-sign",
            post(|s, p, h| request(s, p, h, Action::Seller)),
        )
        .layer(axum::middleware::map_response(
            |mut res: Response| async move {
                res.headers_mut()
                    .insert("cache-control", "no-store".parse().unwrap());
                res
            },
        ))
        .with_state(path)
}
