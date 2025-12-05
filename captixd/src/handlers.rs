use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::models::{
    CreateProxyRequest, CreateProxyResponse, ErrorResponse, HealthResponse, ProxyInfo,
};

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

/// List all proxies
///
/// Returns a list of all configured proxies
#[utoipa::path(
    get,
    path = "/proxies",
    responses(
        (status = 200, description = "List of proxies", body = Vec<ProxyInfo>)
    ),
    tag = "proxies"
)]
pub async fn list_proxies(State(state): State<AppState>) -> Json<Vec<ProxyInfo>> {
    let proxies = state.proxies.read().await;
    Json(proxies.clone())
}

/// Get a specific proxy
///
/// Returns information about a specific proxy by ID
#[utoipa::path(
    get,
    path = "/proxies/{id}",
    responses(
        (status = 200, description = "Proxy found", body = ProxyInfo),
        (status = 404, description = "Proxy not found", body = ErrorResponse)
    ),
    params(
        ("id" = String, Path, description = "Proxy ID")
    ),
    tag = "proxies"
)]
pub async fn get_proxy(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ProxyInfo>, (StatusCode, Json<ErrorResponse>)> {
    let proxies = state.proxies.read().await;
    proxies
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .map(Json)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse {
                    error: format!("Proxy with id '{}' not found", id),
                }),
            )
        })
}

/// Create a new proxy
///
/// Creates a new proxy configuration
#[utoipa::path(
    post,
    path = "/proxies",
    request_body = CreateProxyRequest,
    responses(
        (status = 201, description = "Proxy created successfully", body = CreateProxyResponse),
        (status = 400, description = "Invalid request", body = ErrorResponse)
    ),
    tag = "proxies"
)]
pub async fn create_proxy(
    State(state): State<AppState>,
    Json(request): Json<CreateProxyRequest>,
) -> Result<(StatusCode, Json<CreateProxyResponse>), (StatusCode, Json<ErrorResponse>)> {
    let mut proxies = state.proxies.write().await;

    // Generate a simple ID (in a real app, use UUID or similar)
    let id = format!("proxy-{}", proxies.len() + 1);

    let proxy = ProxyInfo {
        id: id.clone(),
        listen_addr: request.listen_addr,
        target_addr: request.target_addr,
        active: false,
    };

    proxies.push(proxy.clone());

    Ok((StatusCode::CREATED, Json(CreateProxyResponse { proxy })))
}

/// Delete a proxy
///
/// Deletes a proxy configuration by ID
#[utoipa::path(
    delete,
    path = "/proxies/{id}",
    responses(
        (status = 204, description = "Proxy deleted successfully"),
        (status = 404, description = "Proxy not found", body = ErrorResponse)
    ),
    params(
        ("id" = String, Path, description = "Proxy ID")
    ),
    tag = "proxies"
)]
pub async fn delete_proxy(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let mut proxies = state.proxies.write().await;

    let initial_len = proxies.len();
    proxies.retain(|p| p.id != id);

    if proxies.len() == initial_len {
        Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: format!("Proxy with id '{}' not found", id),
            }),
        ))
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}
