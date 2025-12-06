use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use rand::Rng;

use super::AppState;
use crate::models::{CreateProxyRequest, CreateProxyResponse, ErrorResponse, ProxyInfo};

/// Generate a random alphanumeric ID for a proxy
fn generate_proxy_id() -> String {
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    const ID_LENGTH: usize = 8;
    let mut rng = rand::rng();

    (0..ID_LENGTH)
        .map(|_| {
            let idx = rng.random_range(0..CHARSET.len());
            CHARSET[idx] as char
        })
        .collect()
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
        (status = 400, description = "Invalid request", body = ErrorResponse),
        (status = 409, description = "Proxy with this name already exists", body = ErrorResponse)
    ),
    tag = "proxies"
)]
pub async fn create_proxy(
    State(state): State<AppState>,
    Json(request): Json<CreateProxyRequest>,
) -> Result<(StatusCode, Json<CreateProxyResponse>), (StatusCode, Json<ErrorResponse>)> {
    let mut proxies = state.proxies.write().await;

    // Check if a proxy with this name already exists
    if proxies.iter().any(|p| p.name == request.name) {
        return Err((
            StatusCode::CONFLICT,
            Json(ErrorResponse {
                error: format!("Proxy with name '{}' already exists", request.name),
            }),
        ));
    }

    // Generate a unique ID
    let id = generate_proxy_id();

    let proxy = ProxyInfo {
        id: id.clone(),
        name: request.name,
        bind: request.bind,
        listening: false,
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
