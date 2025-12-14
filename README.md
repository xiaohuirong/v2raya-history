# v2raya-history

A real-time log viewer for v2raya, built with Rust (Backend) and Vue 3 (Frontend).

## Features

- **Real-time Updates:** Watch log files and push updates to the browser immediately via WebSocket.
- **Log Parsing:** Structured parsing of v2raya logs:
  - Time
  - Source IP/Port
  - Destination IP/Port
  - Protocol
  - Proxy Method
- **Interactive UI:**
  - **Live Filter:** Filter logs by message, source, destination, protocol, etc.
  - **Pause/Resume:** Stop the live stream to inspect specific logs.
  - **Clear:** Clear the current view.
  - **Max Lines Control:** Limit the number of displayed log entries.
  - **Newest First:** Logs are displayed with the most recent entries at the top.
- **Configurable:** Customize port, bind address, and log file path via a TOML configuration file.

## Configuration

The application reads from a configuration file (default: `config.toml` in the working directory).

**Example `config.toml`:**
```toml
# Port to listen on (Default: 3005)
port = 3005

# Interface to bind to (Default: 0.0.0.0)
host = "0.0.0.0"

# Path to the log file to watch (Default: v2raya.log)
log_file = "v2raya.log"
```

## Building and Running

### Prerequisites
- Rust (cargo) installed.

### Run

1.  Ensure your `v2raya.log` (or configured log file) is accessible.
2.  Start the server:
    ```bash
    # Run with default config (config.toml)
    cargo run --release

    # Run with a specific config file
    cargo run --release -- /path/to/my_config.toml
    ```
    Or run in the background:
    ```bash
    nohup cargo run --release > server.log 2>&1 &
    ```
3.  Open your browser and navigate to `http://localhost:3005` (or configured port).

### Command Line Arguments

- `[config_file_path]`: Optional. Path to the configuration file. Defaults to `config.toml`.
- `-h`, `--help`: Show usage information.

## Development

- **Backend:** `src/main.rs` (Axum, Tokio, Linemux)
- **Frontend:** `index.html` (Embedded Vue 3, Tailwind CSS)

### Project Structure
```
.
├── Cargo.toml      # Rust dependencies
├── config.toml     # Default configuration file
├── index.html      # Frontend entry point
├── src/
│   └── main.rs     # Backend logic
└── v2raya.log      # Example log file
```