use clap::Parser;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

use vmix_tournament_software_bridge::build_router;
use vmix_tournament_software_bridge::config::{AppConfig, CliArgs};
use vmix_tournament_software_bridge::poller::{create_state_channels, run_poller};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

    let args = CliArgs::parse();
    let cfg = AppConfig::load(args.config.as_deref())?;

    let (state, handles) = create_state_channels(cfg.scoreboard.poll_interval_ms);
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let poller_cfg = cfg.scoreboard.clone();
    let poller_task = tokio::spawn(async move {
        run_poller(poller_cfg, handles, shutdown_rx).await;
    });

    let bind_addr = format!("{}:{}", cfg.http.host, cfg.http.port);
    let listener = TcpListener::bind(&bind_addr).await?;

    info!(
        http_addr = %bind_addr,
        scoreboard_host = %cfg.scoreboard.host,
        scoreboard_port = cfg.scoreboard.port,
        poll_interval_ms = cfg.scoreboard.poll_interval_ms,
        "vMix Bridge listening"
    );

    let app = build_router(state);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(shutdown_tx))
        .await?;

    if let Err(err) = poller_task.await {
        error!(error = %err, "Poller task exited unexpectedly");
    }

    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,tower_http=warn"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn shutdown_signal(shutdown_tx: watch::Sender<bool>) {
    let _ = tokio::signal::ctrl_c().await;
    info!("Shutdown signal received");
    let _ = shutdown_tx.send(true);
}
