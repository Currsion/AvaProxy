use avataria_proxy::{ProxyConfig, ProxyServer};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(fmt::layer().without_time())
        .with(EnvFilter::from_default_env().add_directive(tracing::Level::INFO.into()))
        .init();

    let config = ProxyConfig {
        listen_addr: "0.0.0.0:8123".to_string(),
        remote_addr: "game-server-01.prod.ava.101xp.com:8123".to_string(),
        log_client_packets: true,
        log_server_packets: true,
    };

    let proxy = ProxyServer::new(config);
    proxy.run().await?;

    Ok(())
}
