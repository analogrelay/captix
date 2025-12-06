mod framework;

use captix_test_macros::server_test;
use captixd::models::{CreateProxyResponse, ErrorResponse, ProxyInfo};
use serde_json::json;

use crate::framework::{TestResult, TestServer};

#[server_test]
async fn test_list_proxies_empty(server: &TestServer) -> TestResult {
    let client = server.client().await?;
    let response = client
        .get(&format!("{}/proxies", server.base_url()))?
        .send()
        .await?;

    assert_eq!(response.status(), 200);

    let proxies: Vec<ProxyInfo> = response.json().await?;
    let expected: Vec<ProxyInfo> = vec![];
    assert_eq!(proxies, expected);

    Ok(())
}

#[server_test]
async fn test_create_proxy(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    let create_request = json!({
        "name": "test-proxy",
        "bind": ["127.0.0.1:9000"]
    });

    let response = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request)
        .send()
        .await?;

    assert_eq!(response.status(), 201);

    let body: CreateProxyResponse = response.json().await?;
    let expected = CreateProxyResponse {
        proxy: ProxyInfo {
            id: body.proxy.id.clone(),
            name: "test-proxy".to_string(),
            bind: vec!["127.0.0.1:9000".to_string()],
            listening: false,
        },
    };
    assert_eq!(body, expected);

    Ok(())
}

#[server_test]
async fn test_get_proxy(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    // Create a proxy first
    let create_request = json!({
        "name": "get-test-proxy",
        "bind": ["127.0.0.1:9001"]
    });

    let create_response = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request)
        .send()
        .await?;

    let create_body: CreateProxyResponse = create_response.json().await?;
    let created_proxy = create_body.proxy.clone();

    // Get the proxy by ID
    let response = client
        .get(&format!(
            "{}/proxies/{}",
            server.base_url(),
            created_proxy.id
        ))?
        .send()
        .await?;

    assert_eq!(response.status(), 200);

    let proxy: ProxyInfo = response.json().await?;
    assert_eq!(proxy, created_proxy);

    Ok(())
}

#[server_test]
async fn test_get_nonexistent_proxy(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    let response = client
        .get(&format!("{}/proxies/nonexistent-id", server.base_url()))?
        .send()
        .await?;

    assert_eq!(response.status(), 404);

    let body: ErrorResponse = response.json().await?;
    let expected = ErrorResponse {
        error: "Proxy with id 'nonexistent-id' not found".to_string(),
    };
    assert_eq!(body, expected);

    Ok(())
}

#[server_test]
async fn test_delete_proxy(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    // Create a proxy
    let create_request = json!({
        "name": "delete-test-proxy",
        "bind": ["127.0.0.1:9002"]
    });

    let create_response = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request)
        .send()
        .await?;

    let create_body: CreateProxyResponse = create_response.json().await?;
    let proxy_id = create_body.proxy.id;

    // Delete the proxy
    let response = client
        .delete(&format!("{}/proxies/{}", server.base_url(), proxy_id))?
        .send()
        .await?;

    assert_eq!(response.status(), 204);

    // Verify it's gone
    let get_response = client
        .get(&format!("{}/proxies/{}", server.base_url(), proxy_id))?
        .send()
        .await?;

    assert_eq!(get_response.status(), 404);

    Ok(())
}

#[server_test]
async fn test_delete_nonexistent_proxy(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    let response = client
        .delete(&format!("{}/proxies/nonexistent-id", server.base_url()))?
        .send()
        .await?;

    assert_eq!(response.status(), 404);

    let body: ErrorResponse = response.json().await?;
    let expected = ErrorResponse {
        error: "Proxy with id 'nonexistent-id' not found".to_string(),
    };
    assert_eq!(body, expected);

    Ok(())
}

#[server_test]
async fn test_create_multiple_proxies(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    // Create first proxy
    let create_request1 = json!({
        "name": "multi-test-proxy-1",
        "bind": ["127.0.0.1:9003"]
    });

    let response1 = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request1)
        .send()
        .await?;
    let body1: CreateProxyResponse = response1.json().await?;
    let proxy1 = body1.proxy;

    // Create second proxy
    let create_request2 = json!({
        "name": "multi-test-proxy-2",
        "bind": ["127.0.0.1:9004"]
    });

    let response2 = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request2)
        .send()
        .await?;
    let body2: CreateProxyResponse = response2.json().await?;
    let proxy2 = body2.proxy;

    // List all proxies
    let response = client
        .get(&format!("{}/proxies", server.base_url()))?
        .send()
        .await?;

    assert_eq!(response.status(), 200);

    let proxies: Vec<ProxyInfo> = response.json().await?;
    assert_eq!(proxies, vec![proxy1, proxy2]);

    Ok(())
}

#[server_test]
async fn test_create_duplicate_name(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    let create_request = json!({
        "name": "duplicate-test",
        "bind": ["127.0.0.1:9005"]
    });

    // Create first proxy
    let response = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request)
        .send()
        .await?;

    assert_eq!(response.status(), 201);

    // Try to create another proxy with the same name
    let response = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request)
        .send()
        .await?;

    assert_eq!(response.status(), 409);

    let body: ErrorResponse = response.json().await?;
    let expected = ErrorResponse {
        error: "Proxy with name 'duplicate-test' already exists".to_string(),
    };
    assert_eq!(body, expected);

    Ok(())
}
