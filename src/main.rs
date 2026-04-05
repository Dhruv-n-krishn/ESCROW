use axum::{
    routing::{get, post},
    Router,
};
use std::net::SocketAddr;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

mod models;
mod db;
mod routes;

use db::Db;
use routes::{lockbox::create_lockbox, buyer::buyer_sign, seller::seller_sign};

async fn root() -> &'static str {
    "Lockbox API Running 🔐"
}

#[tokio::main]
async fn main() {
    let db: Db = Arc::new(Mutex::new(HashMap::new()));

    let app = Router::new()
        .route("/", get(root))
        .route("/lockbox", post(create_lockbox))
        .route("/lockbox/:id/buyer-sign", post(buyer_sign))
        .route("/lockbox/:id/seller-sign", post(seller_sign))
        .with_state(db);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("Server running on {}", addr);

    axum::serve(tokio::net::TcpListener::bind(addr).await.unwrap(), app)
        .await
        .unwrap();
}