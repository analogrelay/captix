# Captixd REST API

A REST API server for Captix with OpenAPI documentation and Swagger UI support.

## Running the Server

```bash
cargo run -p captixd
```

The server will start with OS-specific defaults:
- **Unix/Linux/macOS**: `~/.captix/captix.socket` (Unix socket)
- **Windows**: `localhost:6565` (TCP)

### Command Line Options

```bash
# Use default listen address
cargo run -p captixd

# Listen on a specific TCP address
cargo run -p captixd -- --listen localhost:8080

# Listen on a Unix socket (Unix systems only)
cargo run -p captixd -- --listen /tmp/captix.socket
cargo run -p captixd -- --listen ~/my-socket.sock

# Listen on a file descriptor (Unix systems only)
# Useful for systemd socket activation or testing
cargo run -p captixd -- --listen fd:3
```

## Listen Address Formats

The `--listen` option accepts three formats:

1. **TCP Address**: `host:port` (e.g., `localhost:8080`, `0.0.0.0:3000`)
2. **Unix Socket**: Any path containing `/` or starting with `~` (e.g., `/tmp/captix.sock`, `~/.captix/socket`)
3. **File Descriptor**: `fd:<number>` (e.g., `fd:3` for systemd socket activation)

## Systemd Socket Activation

Captixd supports systemd socket activation, allowing systemd to manage the socket lifecycle. This enables on-demand starting of the service.

### Setup

1. Copy the example service files:
```bash
mkdir -p ~/.config/systemd/user
cp examples/captixd.socket ~/.config/systemd/user/
cp examples/captixd.service ~/.config/systemd/user/
```

2. Update the `ExecStart` path in `captixd.service` to point to your captixd binary.

3. Enable and start the socket:
```bash
systemctl --user enable captixd.socket
systemctl --user start captixd.socket
```

4. The service will automatically start when a client connects to the socket.

See `examples/captixd.service` and `examples/captixd.socket` for complete configuration.

## API Documentation

- **Swagger UI**: Available at `/swagger-ui/`
- **OpenAPI Spec**: Available at `/api-docs/openapi.json`

When using TCP: `http://localhost:8080/swagger-ui/`
When using Unix sockets: Use curl or a client that supports Unix sockets

## API Endpoints

### Health Check

```bash
# TCP
GET /health

# Unix Socket
curl --unix-socket /path/to/socket http://localhost/health
```

Example response:
```json
{
  "status": "ok",
  "version": "0.1.0"
}
```

### Proxy Management

```bash
# List all proxies
GET /proxies

# Get a specific proxy by ID
GET /proxies/{id}

# Create a new proxy
POST /proxies
Content-Type: application/json

{
  "listen_addr": "127.0.0.1:8080",
  "target_addr": "example.com:80"
}

# Delete a proxy
DELETE /proxies/{id}
```

## Example Usage

### TCP Connection

```bash
# Start server on TCP
cargo run -p captixd -- --listen localhost:8080

# Check health
curl http://localhost:8080/health

# Create a proxy
curl -X POST http://localhost:8080/proxies \
  -H "Content-Type: application/json" \
  -d '{
    "listen_addr": "127.0.0.1:9000",
    "target_addr": "example.com:80"
  }'

# List all proxies
curl http://localhost:8080/proxies
```

### Unix Socket Connection

```bash
# Start server on Unix socket
cargo run -p captixd -- --listen /tmp/captix.socket

# Check health
curl --unix-socket /tmp/captix.socket http://localhost/health

# Create a proxy
curl --unix-socket /tmp/captix.socket \
  -X POST http://localhost/proxies \
  -H "Content-Type: application/json" \
  -d '{
    "listen_addr": "127.0.0.1:9000",
    "target_addr": "example.com:80"
  }'
```

## Architecture

The API is built with:

- **Axum**: Web framework for Rust
- **Tokio**: Async runtime
- **utoipa**: OpenAPI documentation generation
- **utoipa-swagger-ui**: Swagger UI integration
- **Serde**: JSON serialization/deserialization
- **Clap**: Command-line argument parsing

### Code Structure

- `src/lib.rs`: Library with server configuration and startup logic
- `src/main.rs`: Binary entry point with CLI argument parsing
- `src/handlers.rs`: API endpoint handlers with OpenAPI path documentation
- `src/models.rs`: Data models with schema definitions for OpenAPI
- `examples/`: Systemd service and socket unit files

## Features

- ✅ RESTful API with proper HTTP methods
- ✅ OpenAPI 3.1 specification
- ✅ Interactive Swagger UI documentation
- ✅ Type-safe request/response handling
- ✅ Async/await support with Tokio
- ✅ Thread-safe shared state management
- ✅ Unix socket support (Unix systems)
- ✅ TCP socket support (all platforms)
- ✅ File descriptor support (Unix systems)
- ✅ Systemd socket activation support
- ✅ Library and binary targets for embedding

## Library Usage

Captixd can also be used as a library in your own Rust applications:

```rust
use captixd::{Configuration, ListenAddress, start_server};

#[tokio::main]
async fn main() {
    let config = Configuration::new(
        ListenAddress::Tcp("127.0.0.1:3000".to_string())
    );
    
    start_server(config).await.expect("Failed to start server");
}
```
