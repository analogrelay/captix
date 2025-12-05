# Captix Test Macros

Procedural macros for writing Captix tests more ergonomically.

## `#[server_test]`

The `server_test` attribute macro simplifies writing tests that need a `TestServer` instance. It automatically:

1. Sets up the test with `#[tokio::test]`
2. Creates a `TestServer` instance
3. Passes it to your test function
4. Ensures graceful shutdown even if the test fails

### Usage

Instead of writing:

```rust
#[tokio::test]
async fn my_test() -> TestResult {
    TestServer::run(|server| {
        Box::pin(async move {
            let client = server.client().await?;
            // ... test code ...
            Ok(())
        })
    }).await
}
```

You can write:

```rust
#[server_test]
async fn my_test(server: &TestServer) -> TestResult {
    let client = server.client().await?;
    // ... test code ...
    Ok(())
}
```

### Benefits

- **Less boilerplate**: No need to manually call `TestServer::run` or wrap your code in `Box::pin`
- **Automatic cleanup**: Server is gracefully shut down even if the test panics or returns an error
- **Cleaner syntax**: The test body looks like normal async code

### Example

```rust
use captix_test_macros::server_test;
use crate::framework::{TestResult, TestServer};

#[server_test]
async fn test_health_endpoint(server: &TestServer) -> TestResult {
    let client = server.client().await?;
    let response = client
        .get(&format!("{}/health", server.base_url()))?
        .send()
        .await?;
    
    assert_eq!(response.status(), 200);
    Ok(())
}
```

## Implementation Details

The macro transforms your function by:

1. Removing the `server` parameter from the function signature
2. Wrapping the function body in `TestServer::run(|server| Box::pin(async move { ... }))`
3. Adding `#[tokio::test]` to make it a Tokio async test

This ensures that:
- The test server is created automatically
- The server is available throughout your test
- The server is properly cleaned up after the test completes
