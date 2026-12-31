use adgod_home::config::models::{APP_NAME, APP_VERSION};
use adgod_home::config::ConfigStore;
use adgod_home::{create_app_state, spawn_background_tasks};
use clap::Parser;
use std::fs;
use std::path::PathBuf;
use tokio_util::sync::CancellationToken;

#[derive(Parser, Debug)]
#[command(
    name = "adgod-home",
    version = APP_VERSION,
    about = "AdGod Home — DNS ad blocker & privacy server for NAS, Docker, and OpenWrt"
)]
struct Cli {
    /// Path to AdGodHome.yaml configuration file
    #[arg(short, long, default_value = "AdGodHome.yaml")]
    config: PathBuf,

    /// Path to working data directory (stats.db, querylog.jsonl, filters/)
    #[arg(short, long, default_value = "work")]
    work_dir: PathBuf,

    /// Override HTTP web console bind address (e.g. 0.0.0.0:3000)
    #[arg(long)]
    web_addr: Option<String>,

    /// Optional PID file path (used by OpenWrt procd / init scripts)
    #[arg(long)]
    pidfile: Option<PathBuf>,
}

#[tokio::main]
async fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    tracing::info!("Starting {APP_NAME} v{APP_VERSION}");

    if let Some(ref pid_path) = cli.pidfile {
        if let Some(parent) = pid_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(pid_path, std::process::id().to_string());
    }

    let config = match ConfigStore::load_or_default(cli.config.clone()) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("Configuration error: {e}");
            std::process::exit(1);
        }
    };

    if let Some(ref web_addr) = cli.web_addr {
        let mut cfg = config.get();
        cfg.http.address = web_addr.trim().to_string();
        let _ = config.replace(cfg).await;
    }

    let state = match create_app_state(config.clone(), &cli.work_dir) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("Startup error: {e}");
            std::process::exit(1);
        }
    };

    if state.config.snapshot().initialized {
        if let Err(e) = state.dns_server.restart().await {
            tracing::error!("Initial DNS bind failed: {e}");
        }
    } else {
        tracing::info!(
            "First run detected — open http://{} to complete setup wizard",
            state.config.snapshot().http.address
        );
    }

    let cancel = CancellationToken::new();
    spawn_background_tasks(state.clone(), cancel.clone());

    let web_state = state.clone();
    let web_cancel = cancel.clone();
    let web_task = tokio::spawn(async move {
        adgod_home::web::run_web_servers_until_cancelled(web_state, web_cancel).await;
    });

    wait_for_shutdown_signal().await;
    tracing::info!("Shutting down {APP_NAME}...");
    cancel.cancel();
    state.dns_server.stop().await;
    state.pipeline.stats_db.flush();
    state.pipeline.querylog.flush();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(3), web_task).await;

    if let Some(ref pid_path) = cli.pidfile {
        let _ = fs::remove_file(pid_path);
    }
    tracing::info!("{APP_NAME} stopped cleanly.");
}

async fn wait_for_shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = signal(SignalKind::terminate()).expect("SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
