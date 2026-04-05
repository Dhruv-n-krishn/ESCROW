use axum::{Json, extract::{State, Path}, http::StatusCode};
use uuid::Uuid;

use crate::{models::Lockbox, db::Db};

pub async fn seller_sign(
    State(db): State<Db>,
    Path(id): Path<Uuid>,
) -> Result<Json<Lockbox>, (StatusCode, String)> {

    let mut db = db.lock().map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "DB error".to_string()))?;

    if let Some(lockbox) = db.get_mut(&id) {

        if lockbox.seller_signed {
            return Err((StatusCode::BAD_REQUEST, "Seller already signed".to_string()));
        }

        lockbox.seller_signed = true;

        if lockbox.buyer_signed && lockbox.seller_signed {
            lockbox.status = "UNLOCKED".to_string();
        }

        Ok(Json(lockbox.clone()))
    } else {
        Err((StatusCode::NOT_FOUND, "Lockbox not found".to_string()))
    }
}