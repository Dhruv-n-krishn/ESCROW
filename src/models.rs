use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Serialize, Deserialize, Clone)]
pub struct Lockbox {
    pub id: Uuid,
    pub buyer_id: Uuid,
    pub seller_id: Uuid,
    pub amount: i64,
    pub status: String,
    pub buyer_signed: bool,
    pub seller_signed: bool,
    pub deadline: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct CreateLockbox {
    pub buyer_id: Uuid,
    pub seller_id: Uuid,
    pub amount: i64,
}