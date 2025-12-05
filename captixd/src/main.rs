use captixd::{Configuration, ListenAddress};
use clap::Parser;
use std::path::PathBuf;
use tracing::error;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

/// Captix daemon - A development-time TCP proxy with traffic capture and replay
#[derive(Parser, Debug)]
#[command(name = "captixd")]
#[command(about = "Captix API server for managing TCP proxies", long_about = None)]
struct Args {
    /// Listen address: /path for Unix socket, or host:port for TCP
    #[arg(short, long)]
    listen: Option<String>,

    /// Enable verbose logging (debug level)
    #[arg(short, long)]
    verbose: bool,
}

fn parse_listen_address(listen: Option<String>) -> ListenAddress {
    match listen {
        Some(addr) => {
            // Check if it looks like a file path (contains '/' or starts with '~')
            // or if it's explicitly a Unix socket path
            if addr.contains('/') || addr.starts_with('~') {
                #[cfg(unix)]
                {
                    let expanded = shellexpand::tilde(&addr);
                    ListenAddress::UnixSocket(PathBuf::from(expanded.as_ref()))
                }

                #[cfg(not(unix))]
                {
                    tracing::warn!(
                        "Unix socket paths are not supported on this platform. Using TCP instead"
                    );
                    ListenAddress::Tcp(addr)
                }
            } else {
                // Assume it's a TCP address
                ListenAddress::Tcp(addr)
            }
        }
        None => ListenAddress::default(),
    }
}

fn init_tracing(verbose: bool) {
    // Determine if this is a debug build
    let is_debug_build = cfg!(debug_assertions);

    // Set default level based on verbose flag or debug build
    let default_level = if verbose || is_debug_build {
        "debug"
    } else {
        "info"
    };

    // Create the EnvFilter with CAPTIX_LOG environment variable support
    let env_filter =
        EnvFilter::try_from_env("CAPTIX_LOG").unwrap_or_else(|_| EnvFilter::new(default_level));

    // Configure the fmt layer
    let fmt_layer = fmt::layer()
        .with_target(verbose || is_debug_build) // Show target only in verbose or debug builds
        .without_time(); // No timestamp

    // Initialize the subscriber
    tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt_layer)
        .init();
}

#[tokio::main]
async fn main() {
    let args = Args::parse();

    // Initialize tracing before any logging occurs
    init_tracing(args.verbose);

    let listen_address = parse_listen_address(args.listen);
    let config = Configuration::new(listen_address);

    let server = match captixd::start_server(config).await {
        Ok(server) => server,
        Err(e) => {
            error!("Error starting server: {}", e);
            std::process::exit(1);
        }
    };

    // Wait for the server to complete (runs forever unless interrupted)
    if let Err(e) = server.wait().await {
        error!("Server error: {}", e);
        std::process::exit(1);
    }
}
