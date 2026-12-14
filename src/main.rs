mod db;
mod models;
mod routes;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::var("ESCROW_DB").unwrap_or_else(|_| "escrow.sqlite3".into());
    let port = std::env::var("ESCROW_PORT")
        .unwrap_or_else(|_| "3000".into())
        .parse::<u16>()?;
    db::init(&path)?;
    let socket = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    println!("Listening on http://{}", socket.local_addr()?);
    axum::serve(socket, routes::app(path)).await?;
    Ok(())
}
