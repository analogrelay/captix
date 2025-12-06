pub mod proxy;

use axum::Json;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::models::{HealthResponse, ProxyInfo};

/// Application state shared across handlers
#[derive(Clone)]
pub struct AppState {
    pub proxies: Arc<RwLock<Vec<ProxyInfo>>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            proxies: Arc::new(RwLock::new(Vec::new())),
        }
    }
}

/// Health check endpoint
///
/// Returns the health status of the service
#[utoipa::path(
    get,
    path = "/health",
    responses(
        (status = 200, description = "Service is healthy", body = HealthResponse)
    ),
    tag = "health"
)]
pub async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}
