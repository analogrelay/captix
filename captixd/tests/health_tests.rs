mod framework;

use std::any;

use framework::{TestResult, TestServer};

#[tokio::test]
async fn test_tcp_health_check() -> TestResult {
    let server = TestServer::tcp().await.expect("Failed to start TCP server");

    let client = server.client().await.expect("Failed to create client");
    let response = client
        .get(&format!("{}/health", server.base_url()))?
        .send()
        .await?;

    assert_eq!(response.status(), 200);

    let body: serde_json::Value = response.json().await.expect("Failed to parse JSON");
    assert_eq!(body["status"], "ok");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));

    server.shutdown().await?;
    Ok(())
}

#[tokio::test]
#[cfg(unix)]
async fn test_unix_socket_health_check() -> TestResult {
    use std::path::PathBuf;

    let socket_path = PathBuf::from(format!("/tmp/captix-test-{}.sock", uuid::Uuid::new_v4()));

    let server = TestServer::unix_socket(socket_path.clone()).await?;

    let client = server.client().await?;

    let response = client
        .get(&format!("{}/health", server.base_url()))?
        .send()
        .await?;

    assert_eq!(response.status(), 200);

    let body: serde_json::Value = response.json().await.expect("Failed to parse JSON");
    assert_eq!(body["status"], "ok");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));

    server.shutdown().await?;
    Ok(())
}
