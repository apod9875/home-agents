use std::{env, error::Error, fs, net::SocketAddr, path::PathBuf};

use ha_server::Config;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let address: SocketAddr = env::var("HA_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".into()).parse()?;
    let database = PathBuf::from(env::var("HA_DB").unwrap_or_else(|_| "data/home-agents.sqlite".into()));
    match env::args().nth(1).as_deref() {
        None => {}
        Some("reports") => {
            for report in ha_server::read_reports(&database).await? {
                println!("{report}");
            }
            return Ok(());
        }
        Some(other) => return Err(format!("unknown command: {other}. Use no command, or: reports").into()),
    }
    if let Some(folder) = database.parent() {
        fs::create_dir_all(folder)?;
    }

    let listener = tokio::net::TcpListener::bind(address).await?;
    let bound = listener.local_addr()?;
    let public_url = env::var("HA_PUBLIC_URL").unwrap_or_else(|_| format!("http://{bound}"));
    let mut config = Config::new(database, public_url.clone());
    if let Some(files) = env::var_os("HA_FILES") {
        config.files = files.into();
    }
    config.allow_private_webhooks = env::var("HA_ALLOW_PRIVATE_WEBHOOKS").is_ok_and(|value| value == "1");
    if let Ok(limit) = env::var("HA_ACCOUNTS_PER_HOUR") {
        config.accounts_per_hour = limit.parse().map_err(|_| "HA_ACCOUNTS_PER_HOUR must be a whole number")?;
    }
    let app = ha_server::build(config).await?;

    tracing::info!(%bound, %public_url, "listening");
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            // If the signal can't be watched, keep serving rather than stopping at once.
            if tokio::signal::ctrl_c().await.is_err() {
                std::future::pending::<()>().await;
            }
        })
        .await?;
    Ok(())
}
