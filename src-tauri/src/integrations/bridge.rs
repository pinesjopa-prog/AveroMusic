use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    pub liked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeState {
    pub playing: bool,
    pub paused_by_browser: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub track: Option<BridgeTrack>,
}

impl Default for BridgeState {
    fn default() -> Self {
        Self {
            playing: false,
            paused_by_browser: false,
            position_ms: 0,
            duration_ms: 0,
            volume: 0.72,
            track: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BridgeInfo {
    pub version: String,
    pub port: u16,
    pub token: String,
    pub pid: u32,
}

#[derive(Debug, Deserialize)]
struct ControlPayload {
    action: String,
}

#[derive(Debug, Deserialize)]
struct SmartPausePayload {
    active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeekPayload {
    position_ms: u64,
}

pub struct MusicBridgeManager {
    state: Arc<Mutex<BridgeState>>,
    info: Option<BridgeInfo>,
}

fn generate_token(port: u16) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let mut hasher = Sha256::new();
    hasher.update(now.to_le_bytes());
    hasher.update(pid.to_le_bytes());
    hasher.update(port.to_le_bytes());
    hasher.update(b"avero-music-bridge-v1");
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn discovery_path() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(local_app_data).join("Avero").join("music-bridge.json"))
}

fn write_discovery_file(info: &BridgeInfo) {
    let Some(path) = discovery_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(info) {
        let _ = std::fs::write(path, json);
    }
}

fn write_json_response(stream: &mut TcpStream, status: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn parse_http_request(stream: &mut TcpStream) -> Option<(String, String, Option<String>, String)> {
    let mut buf = [0u8; 8192];
    let mut data = Vec::new();
    let mut header_end = None;

    loop {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if header_end.is_none() {
            if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
            }
        }
        if let Some(end) = header_end {
            let headers_str = String::from_utf8_lossy(&data[..end]);
            let content_length = headers_str
                .lines()
                .find_map(|line| {
                    let (k, v) = line.split_once(':')?;
                    if k.trim().eq_ignore_ascii_case("content-length") {
                        v.trim().parse::<usize>().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            if data.len() >= end + content_length {
                break;
            }
        }
        if data.len() > 65_536 {
            return None;
        }
    }

    let end = header_end?;
    let headers_str = String::from_utf8_lossy(&data[..end]);
    let mut lines = headers_str.lines();
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.split('?').next()?.to_string();

    let token = lines.find_map(|line| {
        let (k, v) = line.split_once(':')?;
        if k.trim().eq_ignore_ascii_case("x-avero-token") {
            Some(v.trim().to_string())
        } else {
            None
        }
    });

    let body = String::from_utf8_lossy(&data[end..]).to_string();
    Some((method, path, token, body))
}

fn handle_client(
    mut stream: TcpStream,
    expected_token: &str,
    state: &Arc<Mutex<BridgeState>>,
    app: &AppHandle,
) {
    let Some((method, path, token, body)) = parse_http_request(&mut stream) else {
        write_json_response(&mut stream, "400 Bad Request", r#"{"ok":false,"error":"bad request"}"#);
        return;
    };

    if token.as_deref() != Some(expected_token) {
        write_json_response(&mut stream, "401 Unauthorized", r#"{"ok":false,"error":"unauthorized"}"#);
        return;
    }

    match (method.as_str(), path.as_str()) {
        ("GET", "/v1/ping") => {
            let body = serde_json::json!({
                "ok": true,
                "app": "Avero Music",
                "version": env!("CARGO_PKG_VERSION"),
            })
            .to_string();
            write_json_response(&mut stream, "200 OK", &body);
        }
        ("GET", "/v1/state") => {
            let snapshot = state.lock().map(|s| s.clone()).unwrap_or_default();
            let body = serde_json::to_string(&snapshot).unwrap_or_else(|_| "{}".to_string());
            write_json_response(&mut stream, "200 OK", &body);
        }
        ("POST", "/v1/control") => {
            let Ok(payload) = serde_json::from_str::<ControlPayload>(&body) else {
                write_json_response(&mut stream, "400 Bad Request", r#"{"ok":false,"error":"invalid payload"}"#);
                return;
            };
            match payload.action.as_str() {
                "play" | "pause" | "toggle" => {
                    if let Ok(mut s) = state.lock() {
                        s.paused_by_browser = false;
                    }
                    let _ = app.emit("media-control", payload.action.as_str());
                    write_json_response(&mut stream, "200 OK", r#"{"ok":true}"#);
                }
                "next" | "prev" | "like" => {
                    let _ = app.emit("media-control", payload.action.as_str());
                    write_json_response(&mut stream, "200 OK", r#"{"ok":true}"#);
                }
                "focus" => {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.show();
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                    write_json_response(&mut stream, "200 OK", r#"{"ok":true}"#);
                }
                _ => {
                    write_json_response(&mut stream, "400 Bad Request", r#"{"ok":false,"error":"unknown action"}"#);
                }
            }
        }
        ("POST", "/v1/smart-pause") => {
            let Ok(payload) = serde_json::from_str::<SmartPausePayload>(&body) else {
                write_json_response(&mut stream, "400 Bad Request", r#"{"ok":false,"error":"invalid payload"}"#);
                return;
            };
            let emit_action = if let Ok(mut s) = state.lock() {
                if payload.active {
                    if s.playing {
                        s.paused_by_browser = true;
                        Some("pause")
                    } else {
                        None
                    }
                } else if s.paused_by_browser {
                    s.paused_by_browser = false;
                    Some("play")
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(action) = emit_action {
                let _ = app.emit("media-control", action);
            }
            write_json_response(&mut stream, "200 OK", r#"{"ok":true}"#);
        }
        ("POST", "/v1/seek") => {
            let Ok(payload) = serde_json::from_str::<SeekPayload>(&body) else {
                write_json_response(&mut stream, "400 Bad Request", r#"{"ok":false,"error":"invalid payload"}"#);
                return;
            };
            let _ = app.emit("media-seek", payload.position_ms);
            write_json_response(&mut stream, "200 OK", r#"{"ok":true}"#);
        }
        _ => {
            write_json_response(&mut stream, "404 Not Found", r#"{"ok":false,"error":"not found"}"#);
        }
    }
}

impl MusicBridgeManager {
    pub fn start(app: AppHandle) -> Self {
        let state = Arc::new(Mutex::new(BridgeState::default()));
        let listener = match TcpListener::bind("127.0.0.1:0") {
            Ok(l) => l,
            Err(_) => {
                return Self { state, info: None };
            }
        };
        let port = match listener.local_addr() {
            Ok(addr) => addr.port(),
            Err(_) => {
                return Self { state, info: None };
            }
        };
        let token = generate_token(port);
        let info = BridgeInfo {
            version: "1".to_string(),
            port,
            token: token.clone(),
            pid: std::process::id(),
        };
        write_discovery_file(&info);

        let state_clone = state.clone();
        thread::spawn(move || {
            for incoming in listener.incoming() {
                if let Ok(stream) = incoming {
                    handle_client(stream, &token, &state_clone, &app);
                }
            }
        });

        Self {
            state,
            info: Some(info),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_state(
        &self,
        track_id: String,
        title: String,
        artist: String,
        album: Option<String>,
        cover_url: Option<String>,
        liked: bool,
        duration_ms: u64,
        position_ms: u64,
        volume: f32,
        playing: bool,
    ) {
        if let Ok(mut s) = self.state.lock() {
            s.playing = playing;
            s.duration_ms = duration_ms;
            s.position_ms = position_ms;
            s.volume = volume;
            if playing {
                s.paused_by_browser = false;
            }
            s.track = Some(BridgeTrack {
                id: track_id,
                title,
                artist,
                album,
                cover_url,
                liked,
            });
        }
    }

    pub fn clear(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.playing = false;
            s.paused_by_browser = false;
            s.position_ms = 0;
            s.duration_ms = 0;
            s.track = None;
        }
    }

    pub fn info(&self) -> Option<BridgeInfo> {
        self.info.clone()
    }
}
