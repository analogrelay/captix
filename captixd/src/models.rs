use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// A health check response
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct HealthResponse {
    /// Status of the service
    #[schema(example = "ok")]
    pub status: String,
    /// Version of the service
    #[schema(example = "0.1.0")]
    pub version: String,
}

/// Information about a proxy configuration
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProxyInfo {
    /// Unique identifier for the proxy
    #[schema(example = "proxy-123")]
    pub id: String,
    /// The address the proxy is listening on
    #[schema(example = "127.0.0.1:8080")]
    pub listen_addr: String,
    /// The target address to proxy to
    #[schema(example = "example.com:80")]
    pub target_addr: String,
    /// Whether the proxy is currently active
    pub active: bool,
}

/// Request to create a new proxy
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateProxyRequest {
    /// The address the proxy should listen on
    #[schema(example = "127.0.0.1:8080")]
    pub listen_addr: String,
    /// The target address to proxy to
    #[schema(example = "example.com:80")]
    pub target_addr: String,
}

/// Response when creating a proxy
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateProxyResponse {
    /// The created proxy information
    pub proxy: ProxyInfo,
}

/// Error response
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ErrorResponse {
    /// Error message
    #[schema(example = "An error occurred")]
    pub error: String,
}
