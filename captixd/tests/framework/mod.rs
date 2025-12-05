use captixd::{BoundAddress, Configuration, ListenAddress};
use std::{future::Future, mem::ManuallyDrop, path::PathBuf};
use tokio::runtime::Handle;

pub type TestResult = std::result::Result<(), Box<dyn std::error::Error + Send + Sync>>;

/// Configuration for a test server instance
pub struct TestServer {
    unix_socket_path: Option<PathBuf>,
    server: Option<captixd::CaptixServer>,
    base_url: String,
}

/// A wrapper around reqwest::Client that rewrites URLs to match the server type
pub struct TestClient {
    client: reqwest::Client,
    base_url: String,
}

impl TestClient {
    /// Create a new TestClient for the given server type
    fn new(client: reqwest::Client, base_url: String) -> Self {
        Self { client, base_url }
    }

    /// Make a GET request, rewriting the URL authority as needed
    pub fn get(&self, url: &str) -> anyhow::Result<reqwest::RequestBuilder> {
        let rewritten_url = self.rewrite_url(url)?;
        Ok(self.client.get(rewritten_url))
    }

    /// Make a POST request, rewriting the URL authority as needed
    /// Returns a RequestBuilder so you can add body, headers, etc.
    pub fn post(&self, url: &str) -> anyhow::Result<reqwest::RequestBuilder> {
        let rewritten_url = self.rewrite_url(url)?;
        Ok(self.client.post(rewritten_url))
    }

    /// Make a DELETE request, rewriting the URL authority as needed
    /// Returns a RequestBuilder so you can add headers, etc.
    pub fn delete(&self, url: &str) -> anyhow::Result<reqwest::RequestBuilder> {
        let rewritten_url = self.rewrite_url(url)?;
        Ok(self.client.delete(rewritten_url))
    }

    /// Rewrite a URL to match the server's actual address
    fn rewrite_url(&self, url: &str) -> anyhow::Result<String> {
        // If the incoming URL is relative, just prepend the base URL. Otherwise, replace the authority with the base URL.
        let parsed_url = url::Url::parse(url).or_else(|_| {
            // Treat as relative URL
            let base = url::Url::parse(&self.base_url)?;
            base.join(url)
        })?;

        Ok(parsed_url.to_string())
    }
}

impl TestServer {
    /// Run a test with a test server, ensuring cleanup happens even on failure
    ///
    /// This creates a test server, runs the provided function with it, and ensures
    /// the server is shut down gracefully even if the test fails.
    ///
    /// # Example
    /// ```no_run
    /// TestServer::run(|server| Box::pin(async move {
    ///     let client = server.client().await?;
    ///     let response = client.get(&format!("{}/health", server.base_url()))?.send().await?;
    ///     assert_eq!(response.status(), 200);
    ///     Ok(())
    /// })).await
    /// ```
    pub async fn run<'a, F>(f: F) -> TestResult
    where
        F: for<'b> FnOnce(
            &'b TestServer,
        ) -> std::pin::Pin<Box<dyn Future<Output = TestResult> + 'b>>,
    {
        let server = Self::new().await?;
        let result = f(&server).await;

        // Shutdown the server even if the test failed
        let shutdown_result = server.shutdown().await;

        // Return the original result if the test failed, otherwise return shutdown result
        result?;
        shutdown_result?;
        Ok(())
    }

    /// Create a new test server with OS-specific defaults
    /// On Unix, uses a temporary Unix socket. On other platforms, uses TCP on a random port.
    pub async fn new() -> anyhow::Result<Self> {
        #[cfg(unix)]
        {
            let socket_path =
                PathBuf::from(format!("/tmp/captix-test-{}.sock", uuid::Uuid::new_v4()));
            Self::unix_socket(socket_path).await
        }

        #[cfg(not(unix))]
        {
            Self::tcp().await
        }
    }

    /// Start a test server on a TCP address (use "127.0.0.1:0" to let OS pick a port)
    pub async fn tcp() -> anyhow::Result<Self> {
        let config = Configuration::new(ListenAddress::Tcp("127.0.0.1:0".to_string()));

        let captix_server = captixd::start_server(config)
            .await
            .map_err(|e| anyhow::anyhow!("{}", e))?;

        let addr = match captix_server.bound_address() {
            BoundAddress::Tcp(addr) => addr,
            #[cfg(unix)]
            BoundAddress::UnixSocket(_) => {
                return Err(anyhow::anyhow!("Expected TCP address, got Unix socket"));
            }
        };

        let base_url = format!("http://{}", addr);

        Ok(Self {
            unix_socket_path: None,
            server: Some(captix_server),
            base_url,
        })
    }

    /// Start a test server on a Unix socket
    #[cfg(unix)]
    pub async fn unix_socket(socket_path: PathBuf) -> anyhow::Result<Self> {
        let config = Configuration::new(ListenAddress::UnixSocket(socket_path.clone()));

        let captix_server = captixd::start_server(config)
            .await
            .map_err(|e| anyhow::anyhow!("{}", e))?;

        let addr = match captix_server.bound_address() {
            BoundAddress::UnixSocket(path) => path.clone(),
            BoundAddress::Tcp(_) => {
                return Err(anyhow::anyhow!("Expected Unix socket, got TCP address"));
            }
        };

        let base_url = "http://localhost".to_string();

        Ok(Self {
            unix_socket_path: Some(addr),
            server: Some(captix_server),
            base_url,
        })
    }

    /// Get a configured TestClient for this server
    /// This method waits for the server to be ready before returning
    pub async fn client(&self) -> anyhow::Result<TestClient> {
        // Wait for server to be ready
        self.wait_ready().await?;

        // Build appropriate client based on server type
        let client = match &self.unix_socket_path {
            Some(path) => reqwest::Client::builder()
                .unix_socket(path.clone())
                .build()?,
            None => reqwest::Client::new(),
        };

        Ok(TestClient::new(client, self.base_url.clone()))
    }

    /// Get the base URL for this server
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Wait for the server to be ready by polling the health endpoint
    async fn wait_ready(&self) -> anyhow::Result<()> {
        let client = match &self.unix_socket_path {
            Some(path) => reqwest::Client::builder()
                .unix_socket(path.clone())
                .build()?,
            None => reqwest::Client::new(),
        };

        let health_url = format!("{}/health", self.base_url());

        for _ in 0..50 {
            if let Ok(response) = client.get(&health_url).send().await {
                if response.status().is_success() {
                    return Ok(());
                }
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        }

        Err(anyhow::anyhow!("Server failed to become ready"))
    }

    /// Shutdown the test server gracefully
    pub async fn shutdown(mut self) -> anyhow::Result<()> {
        let server = self.server.take();
        if let Some(server) = server {
            server.stop().await
        } else {
            Ok(())
        }
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        if let Some(server) = self.server.take()
            && server.running()
        {
            eprintln!("Warning: TestServer dropped without shutdown; shutting down now.");
            let handle = Handle::current();
            let _ = handle.block_on(async move {
                let _ = server.stop().await;
            });
        }
    }
}
