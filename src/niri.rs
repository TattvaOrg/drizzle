use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::env;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NiriWindowLayout {
    pub pos_in_scrolling_layout: Option<[usize; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NiriWindow {
    pub id: u64,
    pub title: Option<String>,
    pub app_id: Option<String>,
    pub workspace_id: Option<u64>,
    pub is_focused: bool,
    pub is_floating: bool,
    #[serde(default)]
    pub layout: NiriWindowLayout,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NiriWorkspace {
    pub id: u64,
    pub idx: u8,
    pub output: Option<String>,
    pub is_active: bool,
    pub is_focused: bool,
    pub active_window_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub enum NiriEvent {
    WindowsChanged(Vec<NiriWindow>),
    WindowOpenedOrChanged(NiriWindow),
    WindowClosed(u64),
    WindowFocusChanged(Option<u64>),
    WorkspacesChanged(Vec<NiriWorkspace>),
    WorkspaceActivated { id: u64, focused: bool },
}

fn socket_path() -> Option<String> {
    env::var("NIRI_SOCKET").ok().filter(|s| !s.is_empty())
}

fn send_request(req: &Value) -> Result<Value, String> {
    let path = socket_path().ok_or_else(|| "NIRI_SOCKET is not set".to_string())?;
    let mut stream =
        UnixStream::connect(&path).map_err(|e| format!("failed to connect to niri socket: {e}"))?;
    let payload = serde_json::to_string(req).map_err(|e| e.to_string())?;
    stream
        .write_all(payload.as_bytes())
        .and_then(|_| stream.write_all(b"\n"))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("failed to write to niri socket: {e}"))?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| format!("failed to read from niri socket: {e}"))?;
    serde_json::from_str::<Value>(line.trim())
        .map_err(|e| format!("invalid json from niri: {e}"))
}

pub fn query_windows() -> Vec<NiriWindow> {
    let Ok(val) = send_request(&Value::String("Windows".to_string())) else {
        return Vec::new();
    };
    val.get("Ok")
        .and_then(|ok| ok.get("Windows"))
        .and_then(|w| serde_json::from_value::<Vec<NiriWindow>>(w.clone()).ok())
        .unwrap_or_default()
}

pub fn query_workspaces() -> Vec<NiriWorkspace> {
    let Ok(val) = send_request(&Value::String("Workspaces".to_string())) else {
        return Vec::new();
    };
    val.get("Ok")
        .and_then(|ok| ok.get("Workspaces"))
        .and_then(|w| serde_json::from_value::<Vec<NiriWorkspace>>(w.clone()).ok())
        .unwrap_or_default()
}

pub fn focus_window(id: u64) {
    let req = serde_json::json!({
        "Action": {
            "FocusWindow": { "id": id }
        }
    });
    let _ = send_request(&req);
}

pub fn close_window(id: u64) {
    let req = serde_json::json!({
        "Action": {
            "CloseWindow": { "id": id }
        }
    });
    let _ = send_request(&req);
}

pub fn spawn_command(command: Vec<String>) {
    if command.is_empty() {
        return;
    }
    if socket_path().is_some() {
        let req = serde_json::json!({
            "Action": {
                "Spawn": { "command": command }
            }
        });
        if send_request(&req).is_ok() {
            return;
        }
    }
    let mut cmd = std::process::Command::new(&command[0]);
    if command.len() > 1 {
        cmd.args(&command[1..]);
    }
    let _ = cmd.spawn();
}

pub fn start_event_stream(tx: mpsc::Sender<NiriEvent>) {
    thread::Builder::new()
        .name("niri-events".into())
        .spawn(move || loop {
            let Some(path) = socket_path() else {
                thread::sleep(Duration::from_secs(2));
                continue;
            };
            let Ok(mut stream) = UnixStream::connect(&path) else {
                thread::sleep(Duration::from_secs(1));
                continue;
            };
            if stream
                .write_all(b"\"EventStream\"\n")
                .and_then(|_| stream.flush())
                .is_err()
            {
                thread::sleep(Duration::from_secs(1));
                continue;
            }

            let reader = BufReader::new(stream);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };
                if let Some(ev) = parse_event(&val) {
                    if tx.send(ev).is_err() {
                        return;
                    }
                }
            }
            thread::sleep(Duration::from_millis(500));
        })
        .ok();
}

#[derive(Deserialize, Serialize)]
struct WorkspaceActivatedPayload {
    id: u64,
    focused: bool,
}

fn parse_event(val: &Value) -> Option<NiriEvent> {
    let obj = val.as_object()?;
    if let Some(inner) = obj.get("WindowsChanged") {
        let windows = inner
            .get("windows")
            .and_then(|w| serde_json::from_value::<Vec<NiriWindow>>(w.clone()).ok())?;
        return Some(NiriEvent::WindowsChanged(windows));
    }
    if let Some(inner) = obj.get("WindowOpenedOrChanged") {
        let window = inner
            .get("window")
            .and_then(|w| serde_json::from_value::<NiriWindow>(w.clone()).ok())?;
        return Some(NiriEvent::WindowOpenedOrChanged(window));
    }
    if let Some(inner) = obj.get("WindowClosed") {
        let id = inner.get("id")?.as_u64()?;
        return Some(NiriEvent::WindowClosed(id));
    }
    if let Some(inner) = obj.get("WindowFocusChanged") {
        let id = inner.get("id").and_then(|v| v.as_u64());
        return Some(NiriEvent::WindowFocusChanged(id));
    }
    if let Some(inner) = obj.get("WorkspacesChanged") {
        let workspaces = inner
            .get("workspaces")
            .and_then(|w| serde_json::from_value::<Vec<NiriWorkspace>>(w.clone()).ok())?;
        return Some(NiriEvent::WorkspacesChanged(workspaces));
    }
    if let Some(inner) = obj.get("WorkspaceActivated") {
        let payload = serde_json::from_value::<WorkspaceActivatedPayload>(inner.clone()).ok()?;
        return Some(NiriEvent::WorkspaceActivated {
            id: payload.id,
            focused: payload.focused,
        });
    }
    None
}
