use crate::config::{
    Config, DockPosition, LiquidGlassParams, LowRamOptions, ThemePreset, VisibilityMode,
    WindowGroupingMode,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case")]
pub enum IpcCommand {
    SetTheme { theme: ThemePreset },
    SetTransparent { border: bool },
    SetPosition { position: DockPosition },
    SetVisibility { mode: VisibilityMode },
    SetGrouping { mode: WindowGroupingMode },
    SetBadgeColor { color: String },
    SetIconSize { size: f32 },
    SetMagnification { enabled: bool, scale: Option<f32> },
    SetBounce { enabled: bool },
    SetAnimationSpeed { speed: f32 },
    SetLiquidGlass { bar_index: usize, params: LiquidGlassParams },
    SetLowRam { enabled: bool, options: LowRamOptions },
    Pin { app_id: String },
    Unpin { app_id: String },
    Reload,
    Status,
    Quit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcResponse {
    pub ok: bool,
    pub message: String,
    pub config: Option<Config>,
}

pub fn socket_path() -> PathBuf {
    let runtime_dir = dirs::runtime_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    runtime_dir.join("drizzle.sock")
}

pub fn send_command(cmd: &IpcCommand) -> Result<IpcResponse, String> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path)
        .map_err(|e| format!("drizzle daemon is not running ({}): {e}", path.display()))?;
    let payload =
        serde_json::to_string(cmd).map_err(|e| format!("failed to serialize command: {e}"))?;
    stream
        .write_all(payload.as_bytes())
        .and_then(|_| stream.write_all(b"\n"))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("failed to send command: {e}"))?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|e| format!("failed to read daemon response: {e}"))?;
    serde_json::from_str::<IpcResponse>(line.trim())
        .map_err(|e| format!("invalid daemon response: {e}"))
}

pub fn start_ipc_server(tx: mpsc::Sender<(IpcCommand, UnixStream)>) -> Result<(), String> {
    let path = socket_path();
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    let listener = UnixListener::bind(&path)
        .map_err(|e| format!("failed to bind IPC socket {}: {e}", path.display()))?;

    thread::Builder::new()
        .name("drizzle-ipc".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let mut reader = match stream.try_clone() {
                    Ok(s) => BufReader::new(s),
                    Err(_) => continue,
                };
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                match serde_json::from_str::<IpcCommand>(line.trim()) {
                    Ok(cmd) => {
                        if tx.send((cmd, stream)).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let resp = IpcResponse {
                            ok: false,
                            message: format!("invalid command: {e}"),
                            config: None,
                        };
                        let mut s = stream;
                        if let Ok(json) = serde_json::to_string(&resp) {
                            let _ = writeln!(s, "{json}");
                        }
                    }
                }
            }
        })
        .map_err(|e| format!("failed to spawn IPC thread: {e}"))?;

    Ok(())
}

pub fn write_response(mut stream: UnixStream, resp: &IpcResponse) {
    if let Ok(json) = serde_json::to_string(resp) {
        let _ = writeln!(stream, "{json}");
        let _ = stream.flush();
    }
}
