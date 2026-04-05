use axum::{Json, extract::State};
use uuid::Uuid;
use chrono::Utc;

use crate::{models::{Lockbox, CreateLockbox}, db::Db};

pub async fn create_lockbox(
    State(db): State<Db>,
    Json(payload): Json<CreateLockbox>,
) -> Json<Lockbox> {

    let lockbox = Lockbox {
        id: Uuid::new_v4(),
        buyer_id: payload.buyer_id,
        seller_id: payload.seller_id,
        amount: payload.amount,
        status: "LOCKED".to_string(),
        buyer_signed: false,
        seller_signed: false,
        deadline: Utc::now() + chrono::Duration::days(7),
    };

    db.lock().unwrap().insert(lockbox.id, lockbox.clone());

    Json(lockbox)
}