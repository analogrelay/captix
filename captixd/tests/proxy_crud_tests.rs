mod framework;

use captix_test_macros::server_test;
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

    let body: serde_json::Value = response.json().await?;
    assert!(body.is_array());
    assert_eq!(body.as_array().unwrap().len(), 0);

    Ok(())
}

#[server_test]
async fn test_create_proxy(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    let create_request = json!({
        "listen_addr": "127.0.0.1:9000",
        "target_addr": "example.com:80"
    });

    let response = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request)
        .send()
        .await?;

    assert_eq!(response.status(), 201);

    let body: serde_json::Value = response.json().await?;
    assert!(body["proxy"]["id"].is_string());
    assert_eq!(body["proxy"]["listen_addr"], "127.0.0.1:9000");
    assert_eq!(body["proxy"]["target_addr"], "example.com:80");
    assert_eq!(body["proxy"]["active"], false);

    Ok(())
}

#[server_test]
async fn test_get_proxy(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    // Create a proxy first
    let create_request = json!({
        "listen_addr": "127.0.0.1:9001",
        "target_addr": "example.com:443"
    });

    let create_response = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request)
        .send()
        .await?;

    let create_body: serde_json::Value = create_response.json().await?;
    let proxy_id = create_body["proxy"]["id"].as_str().unwrap();

    // Get the proxy by ID
    let response = client
        .get(&format!("{}/proxies/{}", server.base_url(), proxy_id))?
        .send()
        .await?;

    assert_eq!(response.status(), 200);

    let body: serde_json::Value = response.json().await?;
    assert_eq!(body["id"], proxy_id);
    assert_eq!(body["listen_addr"], "127.0.0.1:9001");
    assert_eq!(body["target_addr"], "example.com:443");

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

    let body: serde_json::Value = response.json().await?;
    assert!(body["error"].as_str().unwrap().contains("not found"));

    Ok(())
}

#[server_test]
async fn test_delete_proxy(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    // Create a proxy
    let create_request = json!({
        "listen_addr": "127.0.0.1:9002",
        "target_addr": "example.com:80"
    });

    let create_response = client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request)
        .send()
        .await?;

    let create_body: serde_json::Value = create_response.json().await?;
    let proxy_id = create_body["proxy"]["id"].as_str().unwrap();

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

    let body: serde_json::Value = response.json().await?;
    assert!(body["error"].as_str().unwrap().contains("not found"));

    Ok(())
}

#[server_test]
async fn test_create_multiple_proxies(server: &TestServer) -> TestResult {
    let client = server.client().await?;

    // Create first proxy
    let create_request1 = json!({
        "listen_addr": "127.0.0.1:9003",
        "target_addr": "example.com:80"
    });

    client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request1)
        .send()
        .await?;

    // Create second proxy
    let create_request2 = json!({
        "listen_addr": "127.0.0.1:9004",
        "target_addr": "example.org:443"
    });

    client
        .post(&format!("{}/proxies", server.base_url()))?
        .json(&create_request2)
        .send()
        .await?;

    // List all proxies
    let response = client
        .get(&format!("{}/proxies", server.base_url()))?
        .send()
        .await?;

    assert_eq!(response.status(), 200);

    let body: serde_json::Value = response.json().await?;
    assert!(body.is_array());
    assert_eq!(body.as_array().unwrap().len(), 2);

    Ok(())
}
