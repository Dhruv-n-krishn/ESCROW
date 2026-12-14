use crate::models::*;
use axum::http::StatusCode;
use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub enum Error {
    Invalid(&'static str),
    Forbidden,
    Missing,
    Duplicate,
    Expired,
    Internal,
}
impl Error {
    pub fn response(&self) -> (StatusCode, &'static str) {
        match self {
            Self::Invalid(s) => (StatusCode::BAD_REQUEST, s),
            Self::Forbidden => (StatusCode::FORBIDDEN, "Invalid or missing role token"),
            Self::Missing => (StatusCode::NOT_FOUND, "Lockbox not found"),
            Self::Duplicate => (StatusCode::CONFLICT, "Already approved"),
            Self::Expired => (StatusCode::GONE, "Deadline passed"),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "Storage error"),
        }
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        eprintln!("SQLite: {e}");
        Self::Internal
    }
}

pub fn init(path: &str) -> rusqlite::Result<()> {
    Connection::open(path)?.execute_batch(
        "
 CREATE TABLE IF NOT EXISTS lockboxes(
 id TEXT PRIMARY KEY, payload TEXT NOT NULL,
 buyer_hash BLOB NOT NULL, seller_hash BLOB NOT NULL);
 CREATE TABLE IF NOT EXISTS events(
 id TEXT NOT NULL REFERENCES lockboxes(id),
 sequence INTEGER NOT NULL, action TEXT NOT NULL, at TEXT NOT NULL,
 PRIMARY KEY(id,sequence), UNIQUE(id,action));",
    )
}

pub enum Action {
    Read,
    History,
    Buyer,
    Seller,
}
fn hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn record(tx: &Transaction, id: &str, sequence: i64, action: &str) -> Result<(), Error> {
    tx.execute(
        "INSERT INTO events VALUES (?1,?2,?3,?4)",
        params![id, sequence, action, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

pub fn create(path: &str, mut data: CreateLockbox) -> Result<Value, Error> {
    if data.amount <= 0 {
        return Err(Error::Invalid("Amount must be positive"));
    }
    if data.buyer_id == data.seller_id || data.buyer_id.is_nil() || data.seller_id.is_nil() {
        return Err(Error::Invalid("Provide distinct nonzero participant IDs"));
    }
    let mut conn = Connection::open(path)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = Utc::now();
    let deadline = *data.deadline.get_or_insert(now + chrono::Duration::days(7));
    if deadline <= now {
        return Err(Error::Invalid("Deadline must be in the future"));
    }
    let id = Uuid::new_v4();
    let buyer = Uuid::new_v4().to_string();
    let seller = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO lockboxes VALUES (?1,?2,?3,?4)",
        params![
            id.to_string(),
            serde_json::to_string(&data).map_err(|_| Error::Internal)?,
            hash(&buyer),
            hash(&seller)
        ],
    )?;
    record(&tx, &id.to_string(), 1, "CREATED")?;
    tx.commit()?;
    let mut result = json!(Lockbox {
        id,
        buyer_id: data.buyer_id,
        seller_id: data.seller_id,
        amount: data.amount,
        deadline,
        status: "LOCKED",
        buyer_signed: false,
        seller_signed: false
    });
    result["buyer_token"] = json!(buyer);
    result["seller_token"] = json!(seller);
    Ok(result)
}

pub fn access(path: &str, id: Uuid, token: String, action: Action) -> Result<Value, Error> {
    let mut conn = Connection::open(path)?;
    // Serialize approvals before reading the event stream, including across processes.
    let behavior = match action {
        Action::Read | Action::History => TransactionBehavior::Deferred,
        _ => TransactionBehavior::Immediate,
    };
    let tx = conn.transaction_with_behavior(behavior)?;
    let key = id.to_string();
    let (payload, buyer, seller): (String, bool, bool) = tx
        .query_row(
            "SELECT payload,buyer_hash=?2,seller_hash=?2 FROM lockboxes WHERE id=?1",
            params![key, hash(&token)],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Error::Missing)?;
    if !match action {
        Action::Buyer => buyer,
        Action::Seller => seller,
        _ => buyer || seller,
    } {
        return Err(Error::Forbidden);
    }
    let data: CreateLockbox = serde_json::from_str(&payload).map_err(|_| Error::Internal)?;
    let deadline = data.deadline.ok_or(Error::Internal)?;
    let events = tx
        .prepare("SELECT sequence,action,at FROM events WHERE id=?1 ORDER BY sequence")?
        .query_map([&key], |r| {
            Ok(Event {
                sequence: r.get(0)?,
                action: r.get(1)?,
                at: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if matches!(action, Action::History) {
        return Ok(json!(events));
    }
    let mut buyer_signed = events.iter().any(|e| e.action == "BUYER_APPROVED");
    let mut seller_signed = events.iter().any(|e| e.action == "SELLER_APPROVED");
    let expired = Utc::now() >= deadline;
    if matches!(action, Action::Buyer | Action::Seller) {
        let (flag, label) = if buyer {
            (&mut buyer_signed, "BUYER_APPROVED")
        } else {
            (&mut seller_signed, "SELLER_APPROVED")
        };
        if *flag {
            return Err(Error::Duplicate);
        }
        if expired {
            return Err(Error::Expired);
        }
        record(&tx, &key, events.len() as i64 + 1, label)?;
        *flag = true;
    }
    tx.commit()?;
    let status = if buyer_signed && seller_signed {
        "UNLOCKED"
    } else if expired {
        "EXPIRED"
    } else {
        "LOCKED"
    };
    Ok(json!(Lockbox {
        id,
        buyer_id: data.buyer_id,
        seller_id: data.seller_id,
        amount: data.amount,
        deadline,
        status,
        buyer_signed,
        seller_signed
    }))
}
