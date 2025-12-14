use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::{Html, IntoResponse},
    routing::get,
    Router,
};
use linemux::MuxedLines;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    env,
    fs::File,
    io::{BufRead, BufReader, Seek, SeekFrom},
    sync::Arc,
};
use tokio::sync::{broadcast, RwLock};

const HISTORY_SIZE: usize = 1000;
const INITIAL_READ_BYTES: i64 = 100 * 1024; // Read last 100KB for history

#[derive(Clone, Serialize, Debug)]
struct LogEntry {
    time: String,
    level: String, // Keep for potential future use or debugging, but not displayed by default
    source_file: String, // Keep for potential future use or debugging, but not displayed by default
    from_addr: Option<String>,
    dest_addr: Option<String>,
    protocol: Option<String>, // New field for protocol
    proxy_method: Option<String>,
    raw_message: String, // Original full message
}

#[derive(Clone, Deserialize, Debug)]
struct Config {
    #[serde(default = "default_port")]
    port: u16,
    #[serde(default = "default_host")]
    host: String,
    #[serde(default = "default_log_file")]
    log_file: String,
}

fn default_port() -> u16 {
    3005
}

fn default_host() -> String {
    "0.0.0.0".to_string()
}

fn default_log_file() -> String {
    "v2raya.log".to_string()
}

impl Config {
    fn load(path: &str) -> Self {
        if let Ok(content) = std::fs::read_to_string(path) {
            toml::from_str(&content).unwrap_or_else(|e| {
                eprintln!("Failed to parse config file {}: {}, using defaults", path, e);
                Config {
                    port: default_port(),
                    host: default_host(),
                    log_file: default_log_file(),
                }
            })
        } else {
            println!("Config file {} not found, using defaults", path);
            Config {
                port: default_port(),
                host: default_host(),
                log_file: default_log_file(),
            }
        }
    }
}

#[derive(Clone)]
struct AppState {
    history: Arc<RwLock<VecDeque<LogEntry>>>,
    tx: broadcast::Sender<LogEntry>,
}

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::fmt::init();

    let args: Vec<String> = env::args().collect();
    let mut config_path = "config.toml".to_string();

    if args.len() > 1 {
        if args[1] == "-h" || args[1] == "--help" {
            println!("Usage: {} [config_file_path]", args[0]);
            return;
        }
        config_path = args[1].clone();
    }

    let config = Config::load(&config_path);
    println!("Configuration loaded from {}: {:?}", config_path, config);
    let log_file_path = config.log_file.clone();

    // Setup state
    let (tx, _rx) = broadcast::channel(100);
    let history = Arc::new(RwLock::new(VecDeque::with_capacity(HISTORY_SIZE)));
    let state = AppState {
        history: history.clone(),
        tx: tx.clone(),
    };

    // Parse Regexes
    let main_re = Arc::new(
        Regex::new(r"^(\d{4}/\d{2}/\d{2} \d{2}:\d{2}:\d{2}\.\d{3})\s+\[([A-Z])\]\s+\[(.*?)\]\s+(.*)$")
            .expect("Invalid main regex"),
    );
    // New regex to capture from_addr, protocol, dest_addr, proxy_method
    // Example: "from 10.69.59.57:45308 accepted tcp:142.250.73.138:80 [transparent -> proxy]"
    // Groups: 1:from_addr, 2:protocol (optional), 3:dest_addr, 4:proxy_method
    let msg_re = Arc::new(
        Regex::new(r"from (\S+?) accepted (?:(\S+?):)?(\S+?) \[(.*?)]$")
            .expect("Invalid message regex"),
    );


    // Initial Load
    {
        if let Ok(file) = File::open(&log_file_path) {
            let mut reader = BufReader::new(file);
            let file_len = reader.seek(SeekFrom::End(0)).unwrap_or(0);
            
            let seek_start = if file_len > INITIAL_READ_BYTES as u64 {
                -(INITIAL_READ_BYTES)
            } else {
                -(file_len as i64)
            };
            
            if reader.seek(SeekFrom::End(seek_start)).is_ok() {
                // Discard first partial line if we seeked to middle
                let mut lines = reader.lines();
                if seek_start != -(file_len as i64) {
                    let _ = lines.next();
                }

                let mut temp_history = history.write().await;
                for line in lines.filter_map(Result::ok) {
                    if let Some(entry) = parse_line(&line, &main_re, &msg_re) {
                        temp_history.push_back(entry);
                        if temp_history.len() > HISTORY_SIZE {
                            temp_history.pop_front();
                        }
                    }
                }
                println!("Loaded {} initial log lines.", temp_history.len());
            }
        } else {
            println!("Log file {} not found, waiting for creation...", log_file_path);
        }
    }

    // Spawn Watcher Task
    let state_clone = state.clone();
    let main_re_clone = main_re.clone();
    let msg_re_clone = msg_re.clone();
    let log_file_path_clone = log_file_path.clone();
    tokio::spawn(async move {
        let mut lines = MuxedLines::new().expect("Failed to create MuxedLines");
        lines.add_file(&log_file_path_clone).await.expect("Failed to watch file");
        
        println!("Watching {}", log_file_path_clone);

        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(entry) = parse_line(line.line(), &main_re_clone, &msg_re_clone) {
                // Update history
                {
                    let mut h = state_clone.history.write().await;
                    h.push_back(entry.clone());
                    if h.len() > HISTORY_SIZE {
                        h.pop_front();
                    }
                }
                // Broadcast
                let _ = state_clone.tx.send(entry);
            }
        }
    });

    // Setup Router
    let app = Router::new()
        .route("/", get(index_handler))
        .route("/ws", get(ws_handler))
        .with_state(state);

    let addr = format!("{}:{}", config.host, config.port);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    println!("Listening on http://{}", addr);
    axum::serve(listener, app).await.unwrap();
}

fn parse_line(line: &str, main_re: &Regex, msg_re: &Regex) -> Option<LogEntry> {
    main_re.captures(line).map(|caps| {
        let raw_message = caps.get(4).map_or("", |m| m.as_str()).to_string();
        let mut from_addr = None;
        let mut dest_addr = None;
        let mut protocol = None;
        let mut proxy_method = None;

        if let Some(msg_caps) = msg_re.captures(&raw_message) {
            from_addr = msg_caps.get(1).map(|m| m.as_str().to_string());
            protocol = msg_caps.get(2).map(|m| m.as_str().to_string());
            dest_addr = msg_caps.get(3).map(|m| m.as_str().to_string());
            proxy_method = msg_caps.get(4).map(|m| m.as_str().to_string());
        }

        LogEntry {
            time: caps.get(1).map_or("", |m| m.as_str()).to_string(),
            level: caps.get(2).map_or("", |m| m.as_str()).to_string(),
            source_file: caps.get(3).map_or("", |m| m.as_str()).to_string(),
            from_addr,
            dest_addr,
            protocol,
            proxy_method,
            raw_message,
        }
    })
}

async fn index_handler() -> Html<String> {
    match std::fs::read_to_string("index.html") {
        Ok(content) => Html(content),
        Err(_) => Html("<h1>Error loading index.html</h1>".to_string()),
    }
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: AppState) {
    // Send history first
    let history_json = {
        let h = state.history.read().await;
        // The frontend expects an array, even if it's a single LogEntry, for initial load.
        // We're sending VecDeque<LogEntry>, which serializes to JSON array.
        serde_json::to_string(&*h).unwrap_or_default()
    };
    
    if socket.send(Message::Text(history_json)).await.is_err() {
        return;
    }

    // Subscribe to updates
    let mut rx = state.tx.subscribe();

    while let Ok(entry) = rx.recv().await {
        let entry_json = serde_json::to_string(&entry).unwrap_or_default();
        if socket.send(Message::Text(entry_json)).await.is_err() {
            break;
        }
    }
}