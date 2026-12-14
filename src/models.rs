use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateLockbox {
    pub buyer_id: Uuid,
    pub seller_id: Uuid,
    pub amount: i64,
    #[serde(default)]
    pub deadline: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
pub struct Lockbox {
    pub id: Uuid,
    pub buyer_id: Uuid,
    pub seller_id: Uuid,
    pub amount: i64,
    pub deadline: DateTime<Utc>,
    pub status: &'static str,
    pub buyer_signed: bool,
    pub seller_signed: bool,
}

#[derive(Serialize)]
pub struct Event {
    pub sequence: i64,
    pub action: String,
    pub at: String,
}
