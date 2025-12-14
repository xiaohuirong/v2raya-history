# v2raya-history

A real-time log viewer for v2raya, built with Rust (Backend) and Vue 3 (Frontend).

## Features

- **Real-time Updates:** Watch log files and push updates to the browser immediately via WebSocket.
- **Log Parsing:** structured parsing of v2raya logs (Time, Level, Source, Message).
- **Interactive UI:**
  - **Live Filter:** Filter logs by message or source content.
  - **Pause/Resume:** Stop the live stream to inspect specific logs.
  - **Clear:** Clear the current view.
  - **Max Lines Control:** Limit the number of displayed log entries to prevent browser lag.
  - **Newest First:** Logs are displayed with the most recent entries at the top.
- **Configurable:** Customize port, bind address, and log file path via `config.toml`.

## Configuration

The application reads from `config.toml` in the working directory. If not found, it uses default values.

**Default `config.toml`:**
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
    cargo run --release
    ```
    Or run in the background:
    ```bash
    nohup cargo run --release > server.log 2>&1 &
    ```
3.  Open your browser and navigate to `http://localhost:3005`.

## Development

- **Backend:** `src/main.rs` (Axum, Tokio, Linemux)
- **Frontend:** `index.html` (Embedded Vue 3)

### Project Structure
```
.
├── Cargo.toml      # Rust dependencies
├── config.toml     # Configuration file
├── index.html      # Frontend entry point
├── src/
│   └── main.rs     # Backend logic
└── v2raya.log      # Example log file
```
