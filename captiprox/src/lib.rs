pub mod worker;

use worker::Worker;

/// Represents a bound address for the proxy
#[derive(Debug, Clone)]
pub enum BoundAddress {
    /// TCP address (actual socket address)
    Tcp(std::net::SocketAddr),
    /// Unix socket path
    #[cfg(unix)]
    UnixSocket(std::path::PathBuf),
}

/// Metadata about a running proxy
#[derive(Debug, Clone)]
pub struct ProxyMetadata {
    /// The addresses the proxy is bound to
    pub bound_addresses: Vec<BoundAddress>,
}

/// A running TCP proxy instance
pub struct Proxy {
    worker: Worker<ProxyMetadata>,
}

impl Proxy {
    /// Start a new proxy with the given bind addresses
    ///
    /// Returns when the proxy is listening, with the actual bound addresses
    pub async fn start(bind_addresses: Vec<String>) -> anyhow::Result<Self> {
        let worker = Worker::spawn(|ctx| run_proxy(bind_addresses, ctx)).await?;

        Ok(Self { worker })
    }

    /// Gets the bound addresses of the proxy
    pub fn bound_addresses(&self) -> &[BoundAddress] {
        &self.worker.metadata().bound_addresses
    }

    /// Initiates shutdown of the proxy, but does not wait for it to complete.
    /// Call [`stop`](Self::stop) to wait for shutdown to finish, or call this and then [`wait`](Self::wait) to wait for shutdown.
    pub fn shutdown(&mut self) -> anyhow::Result<()> {
        self.worker.shutdown()
    }

    /// Stop the proxy gracefully and wait for it to complete
    pub async fn stop(self) -> anyhow::Result<()> {
        self.worker.stop().await
    }

    /// Wait for the proxy to complete (typically runs forever unless some other thread initiates shutdown)
    pub async fn wait(self) -> anyhow::Result<()> {
        self.worker.wait().await
    }

    /// Gets a boolean indicating if the proxy is still running
    pub fn running(&self) -> bool {
        self.worker.running()
    }
}

async fn run_proxy(
    bind_addresses: Vec<String>,
    ctx: worker::WorkerContext<ProxyMetadata>,
) -> anyhow::Result<()> {
    tracing::info!("starting proxy worker");

    let mut listeners = Vec::new();
    let mut bound_addresses = Vec::new();

    // Bind to all addresses
    for addr_str in &bind_addresses {
        // Try to parse as a socket address for TCP
        if let Ok(addr) = addr_str.parse::<std::net::SocketAddr>() {
            let listener = tokio::net::TcpListener::bind(addr).await?;
            let bound_addr = listener.local_addr()?;
            tracing::info!(addr = %bound_addr, "bound to TCP address");
            bound_addresses.push(BoundAddress::Tcp(bound_addr));
            listeners.push(Listener::Tcp(listener));
        } else if addr_str.contains(':') {
            // It looks like a host:port pair, try to resolve and bind
            let listener = tokio::net::TcpListener::bind(addr_str.as_str()).await?;
            let bound_addr = listener.local_addr()?;
            tracing::info!(addr = %bound_addr, "bound to TCP address");
            bound_addresses.push(BoundAddress::Tcp(bound_addr));
            listeners.push(Listener::Tcp(listener));
        } else {
            #[cfg(unix)]
            {
                // Assume it's a Unix socket path
                use tokio::net::UnixListener;
                let path = std::path::PathBuf::from(addr_str);

                // Create parent directory if needed
                if let Some(parent) = path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }

                // Remove existing socket file if it exists
                if path.exists() {
                    tokio::fs::remove_file(&path).await?;
                }

                let listener = UnixListener::bind(&path)?;
                tracing::info!(path = %path.display(), "bound to Unix socket");
                bound_addresses.push(BoundAddress::UnixSocket(path));
                listeners.push(Listener::Unix(listener));
            }
            #[cfg(not(unix))]
            {
                return Err(anyhow::anyhow!(
                    "Unix sockets not supported on this platform"
                ));
            }
        }
    }

    let metadata = ProxyMetadata { bound_addresses };

    // Signal that we're started and get the handle for shutdown
    let mut handle = ctx.signal_started(metadata);

    tracing::info!("proxy listening on {} address(es)", listeners.len());

    // Accept connections until shutdown
    loop {
        tokio::select! {
            _ = handle.wait_for_shutdown() => {
                tracing::info!("shutdown signal received");
                break;
            }
            result = accept_connection(&mut listeners) => {
                match result {
                    Ok((stream, peer_addr)) => {
                        tracing::info!(peer = %peer_addr, "accepted connection");
                        tokio::spawn(handle_connection(stream, peer_addr));
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "failed to accept connection");
                    }
                }
            }
        }
    }

    tracing::info!("proxy worker stopping");
    Ok(())
}

enum Listener {
    Tcp(tokio::net::TcpListener),
    #[cfg(unix)]
    Unix(tokio::net::UnixListener),
}

enum Stream {
    Tcp(tokio::net::TcpStream),
    #[cfg(unix)]
    Unix(tokio::net::UnixStream),
}

#[derive(Debug, Clone)]
enum PeerAddr {
    Tcp(std::net::SocketAddr),
    #[cfg(unix)]
    Unix(String),
}

impl std::fmt::Display for PeerAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PeerAddr::Tcp(addr) => write!(f, "{}", addr),
            #[cfg(unix)]
            PeerAddr::Unix(path) => write!(f, "unix:{}", path),
        }
    }
}

async fn accept_connection(listeners: &mut [Listener]) -> anyhow::Result<(Stream, PeerAddr)> {
    // Accept from any listener - just iterate and use the first one that accepts
    // In a real implementation, we'd use select! with all listeners, but for simplicity
    // we'll just accept from whichever one has a connection ready first
    loop {
        for listener in listeners.iter_mut() {
            match listener {
                Listener::Tcp(listener) => {
                    // Use a zero timeout to make this non-blocking
                    tokio::select! {
                        result = listener.accept() => {
                            let (stream, addr) = result?;
                            return Ok((Stream::Tcp(stream), PeerAddr::Tcp(addr)));
                        }
                        _ = tokio::time::sleep(tokio::time::Duration::from_millis(1)) => {
                            // Continue to next listener
                        }
                    }
                }
                #[cfg(unix)]
                Listener::Unix(listener) => {
                    tokio::select! {
                        result = listener.accept() => {
                            let (stream, _addr) = result?;
                            return Ok((Stream::Unix(stream), PeerAddr::Unix("<unix>".to_string())));
                        }
                        _ = tokio::time::sleep(tokio::time::Duration::from_millis(1)) => {
                            // Continue to next listener
                        }
                    }
                }
            }
        }
    }
}

async fn handle_connection(mut stream: Stream, peer_addr: PeerAddr) {
    use tokio::io::AsyncReadExt;

    let mut buffer = vec![0u8; 8192];
    let mut total_bytes = 0u64;

    loop {
        let n = match &mut stream {
            Stream::Tcp(s) => s.read(&mut buffer).await,
            #[cfg(unix)]
            Stream::Unix(s) => s.read(&mut buffer).await,
        };

        match n {
            Ok(0) => {
                // Connection closed
                tracing::info!(
                    peer = %peer_addr,
                    total_bytes = %total_bytes,
                    "connection closed"
                );
                break;
            }
            Ok(n) => {
                total_bytes += n as u64;
                tracing::debug!(
                    peer = %peer_addr,
                    bytes = %n,
                    total_bytes = %total_bytes,
                    "received bytes"
                );
                // Blackhole: just discard the data
            }
            Err(e) => {
                tracing::error!(
                    peer = %peer_addr,
                    error = %e,
                    total_bytes = %total_bytes,
                    "connection error"
                );
                break;
            }
        }
    }
}
