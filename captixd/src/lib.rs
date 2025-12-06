pub mod models;
pub mod routes;

use routes::AppState;
use std::path::PathBuf;
use tokio::sync::oneshot::{Receiver, Sender};
use utoipa::OpenApi;
use utoipa_axum::{router::OpenApiRouter, routes};
use utoipa_swagger_ui::SwaggerUi;

/// Configuration for the Captix server
#[derive(Debug, Clone)]
pub struct Configuration {
    /// The address to listen on (either a Unix socket path or a TCP host:port)
    pub listen_address: ListenAddress,
}

/// Represents the different types of addresses the server can listen on
#[derive(Debug, Clone)]
pub enum ListenAddress {
    /// A Unix socket path
    #[cfg(unix)]
    UnixSocket(PathBuf),
    /// A TCP address (host:port)
    Tcp(String),
}

impl Configuration {
    /// Create a new configuration with the specified listen address
    pub fn new(listen_address: ListenAddress) -> Self {
        Self { listen_address }
    }

    /// Create a configuration with OS-specific defaults
    pub fn default_config() -> Self {
        Self {
            listen_address: ListenAddress::default(),
        }
    }
}

impl Default for ListenAddress {
    fn default() -> Self {
        #[cfg(unix)]
        {
            // On Unix systems, default to ~/.captix/captix.socket
            let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
            let socket_path = home.join(".captix").join("captix.socket");
            ListenAddress::UnixSocket(socket_path)
        }

        #[cfg(not(unix))]
        {
            // On Windows and other systems, default to localhost:6565
            ListenAddress::Tcp("localhost:6565".to_string())
        }
    }
}

/// OpenAPI documentation structure
/// Note: Paths are automatically derived from utoipa::path attributes via OpenApiRouter
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Captix API",
        version = "0.1.0",
        description = "REST API for Captix - A development-time TCP proxy with traffic capture, replay, and fault injection capabilities",
        contact(
            name = "Captix",
            url = "https://github.com/analogrelay/captix"
        )
    ),
    components(
        schemas(
            models::HealthResponse,
            models::ProxyInfo,
            models::CreateProxyRequest,
            models::CreateProxyResponse,
            models::ErrorResponse,
        )
    ),
    tags(
        (name = "health", description = "Health check endpoints"),
        (name = "proxies", description = "Proxy management endpoints")
    )
)]
struct ApiDoc;

/// Represents the actual address the server bound to
#[derive(Debug, Clone)]
pub enum BoundAddress {
    /// TCP address (actual socket address)
    Tcp(std::net::SocketAddr),
    /// Unix socket path
    #[cfg(unix)]
    UnixSocket(PathBuf),
}

/// A running Captix server instance
pub struct CaptixServer {
    /// The address the server is bound to
    bound_address: BoundAddress,
    /// Handle to the server task
    handle: tokio::task::JoinHandle<anyhow::Result<()>>,
    /// Channel to signal graceful shutdown
    shutdown_tx: Option<Sender<()>>,
}

impl CaptixServer {
    /// Gets the bound address of the server
    pub fn bound_address(&self) -> &BoundAddress {
        &self.bound_address
    }

    /// Initiates shutdown of the server, but does not wait for it to complete.
    /// Call [`stop`](Self::stop) to wait for shutdown to finish, or call this and then [`wait`](Self::wait) to wait for shutdown.
    pub fn shutdown(&mut self) -> anyhow::Result<()> {
        let Some(tx) = self.shutdown_tx.take() else {
            // Shutdown already initiated
            return Ok(());
        };
        tx.send(())
            .map_err(|_| anyhow::anyhow!("failed to send shutdown signal"))?;
        Ok(())
    }

    /// Stop the server gracefully and wait for it to complete
    pub async fn stop(mut self) -> anyhow::Result<()> {
        // Send shutdown signal
        self.shutdown()?;

        // Wait for the server to shut down
        self.handle
            .await
            .map_err(|e| anyhow::anyhow!("server task join error: {}", e))??;

        // If it's a Unix socket, remove the socket file
        #[cfg(unix)]
        if let BoundAddress::UnixSocket(path) = &self.bound_address {
            if path.exists() {
                tokio::fs::remove_file(path).await?;
            }
        }

        Ok(())
    }

    /// Wait for the server to complete (typically runs forever unless some other thread initiates shutdown)
    pub async fn wait(self) -> anyhow::Result<()> {
        self.handle
            .await
            .map_err(|e| anyhow::anyhow!("server task join error: {}", e))??;
        Ok(())
    }

    /// Gets a boolean indicating if the server is still running
    /// This does not guarantee that the server is running because it may be shutting down right now.
    /// But if it returns false, the server is definitely not running.
    pub fn running(&self) -> bool {
        !self.handle.is_finished()
    }
}

/// Start the Captix server with the given configuration
/// Returns a CaptixServer instance with the bound address and server handle
pub async fn start_server(config: Configuration) -> anyhow::Result<CaptixServer> {
    // Create a channel to receive the bound address from the server task
    let (bound_tx, bound_rx) = tokio::sync::oneshot::channel();

    // Create a channel for graceful shutdown signaling
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();

    // Spawn the server in a background task
    let handle = tokio::spawn(run_server(config, shutdown_rx, bound_tx));

    // Wait for the server to bind and get the bound address
    let bound_address = bound_rx
        .await
        .map_err(|_| anyhow::anyhow!("failed to receive bound address from server task"))?;

    Ok(CaptixServer {
        bound_address,
        handle,
        shutdown_tx: Some(shutdown_tx),
    })
}

async fn run_server(
    config: Configuration,
    shutdown_rx: Receiver<()>,
    bound_tx: Sender<BoundAddress>,
) -> anyhow::Result<()> {
    // Initialize application state
    let state = AppState::new();

    // Build the router with API routes using OpenApiRouter
    // This automatically reads routes from utoipa::path attributes
    let (app, api) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(crate::routes::health_check))
        .routes(routes!(crate::routes::proxy::list_proxies))
        .routes(routes!(crate::routes::proxy::get_proxy))
        .routes(routes!(crate::routes::proxy::create_proxy))
        .routes(routes!(crate::routes::proxy::delete_proxy))
        .split_for_parts();

    let app = app
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", api))
        .with_state(state);

    match config.listen_address {
        #[cfg(unix)]
        ListenAddress::UnixSocket(path) => {
            use tokio::net::UnixListener;

            // Create parent directory if it doesn't exist
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }

            // Remove existing socket file if it exists
            if path.exists() {
                tokio::fs::remove_file(&path).await?;
            }

            let listener = UnixListener::bind(&path)?;
            let bound_address = BoundAddress::UnixSocket(path);

            tracing::info!(
                "🚀 Captix API server listening on unix://{}",
                match &bound_address {
                    BoundAddress::UnixSocket(p) => p.display().to_string(),
                    _ => unreachable!(),
                }
            );
            tracing::info!("📚 Swagger UI available at /swagger-ui/");
            tracing::info!("📖 OpenAPI spec available at /api-docs/openapi.json");

            // Send the bound address back to the caller
            let _ = bound_tx.send(bound_address);

            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    shutdown_rx.await.ok();
                })
                .await?;
        }
        ListenAddress::Tcp(addr) => {
            let listener = tokio::net::TcpListener::bind(&addr).await?;
            let bound_addr = listener.local_addr()?;
            let bound_address = BoundAddress::Tcp(bound_addr);

            tracing::info!("🚀 Captix API server listening on http://{}", bound_addr);
            tracing::info!(
                "📚 Swagger UI available at http://{}/swagger-ui/",
                bound_addr
            );
            tracing::info!(
                "📖 OpenAPI spec available at http://{}/api-docs/openapi.json",
                bound_addr
            );

            // Send the bound address back to the caller
            let _ = bound_tx.send(bound_address);

            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    shutdown_rx.await.ok();
                })
                .await?;
        }
    }

    Ok(())
}
