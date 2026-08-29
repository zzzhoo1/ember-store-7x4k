use anyhow::Result;
use tracing::info;
use tracing_subscriber::EnvFilter;

mod config;
mod router;
mod middleware;
mod health;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let cfg = config::Config::load("configs/vaults3.yaml")?;
    info!("VaultS3 starting on {}:{}", cfg.server.address, cfg.server.port);

    let app = router::build(cfg.clone()).await?;

    let addr = format!("{}:{}", cfg.server.address, cfg.server.port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    info!("Listening on {addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
