use anyhow::Result;
use clap::Parser;

/// Captix TCP Proxy - A development-time TCP proxy for traffic capture, replay, and fault injection
#[derive(Debug, Parser)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Address(es) to bind to. May be Unix socket paths or host:port pairs.
    /// Supports 0.0.0.0 for all interfaces and :0 for OS-assigned ports.
    #[arg(short, long = "bind", value_name = "ADDR", required = true)]
    bind: Vec<String>,

    /// Unique identifier for this proxy (provided by captixd)
    #[arg(long = "id", value_name = "ID")]
    id: Option<String>,

    /// Enable verbose logging
    #[arg(short, long)]
    verbose: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    // Configure tracing to route ALL logs to stderr, keeping stdout reserved for control protocol
    let log_level = if args.verbose {
        "captiprox=trace".to_string()
    } else {
        std::env::var("CAPTIPROX_LOG").unwrap_or_else(|_| "captiprox=info".to_string())
    };

    tracing_subscriber::fmt()
        .with_env_filter(log_level)
        .with_writer(std::io::stderr) // Route all logs to stderr
        .init();

    tracing::info!("starting captiprox");
    if let Some(ref id) = args.id {
        tracing::info!(id = %id, "proxy id provided");
    }

    for addr in &args.bind {
        tracing::info!(addr = %addr, "configured bind address");
    }

    // Create and start the proxy
    let proxy = captiprox::Proxy::start(args.bind).await?;

    // Log the bound addresses
    for bound_addr in proxy.bound_addresses() {
        tracing::info!(addr = ?bound_addr, "proxy bound to address");
    }

    tracing::info!("proxy started, waiting for ctrl+c to shutdown");

    // Wait for ctrl+c signal
    tokio::signal::ctrl_c().await?;
    tracing::info!("ctrl+c received, shutting down proxy");

    // Stop the proxy gracefully
    proxy.stop().await?;

    tracing::info!("proxy stopped");
    Ok(())
}
