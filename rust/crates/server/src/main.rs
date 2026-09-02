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
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info"))
        )
        .init();

    health::init_start_time();

    let cfg = config::Config::load("configs/vaults3.yaml")?;
    info!("VaultS3 (Rust) starting — {}:{}", cfg.server.address, cfg.server.port);

    let app = router::build(cfg.clone()).await?;

    let addr = format!("{}:{}", cfg.server.address, cfg.server.port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    info!("Listening on http://{addr}");

    let shutdown = async {
        tokio::signal::ctrl_c().await.ok();
        info!("Shutting down");
    };

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await?;
    Ok(())
}
