use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

fn hypr_socket_path(filename: &str) -> Option<PathBuf> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let path = PathBuf::from(runtime).join("hypr").join(sig).join(filename);
    if path.exists() { Some(path) } else { None }
}

/// Query the current active window class from Hyprland's command socket (`.socket.sock`).
pub fn query_active_window_class() -> Option<String> {
    let path = hypr_socket_path(".socket.sock")?;
    let mut stream = UnixStream::connect(path).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_millis(250)))
        .ok();
    stream.write_all(b"activewindow").ok()?;
    let mut out = String::new();
    stream.read_to_string(&mut out).ok()?;
    for line in out.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("class:") {
            return Some(rest.trim().to_string());
        }
    }
    None
}

/// Spawn a background thread listening to Hyprland's event socket (`.socket2.sock`).
/// Calls `on_window_change(class)` whenever active window focus changes.
pub fn spawn_hyprland_listener<F>(running: Arc<AtomicBool>, on_window_change: F)
where
    F: Fn(String) + Send + 'static,
{
    thread::Builder::new()
        .name("hyprland-ipc".into())
        .spawn(move || {
            // Query initial active window once on startup
            if let Some(cls) = query_active_window_class() {
                tracing::info!("Initial Hyprland active window class: {cls:?}");
                on_window_change(cls);
            }

            while running.load(Ordering::Relaxed) {
                let Some(path) = hypr_socket_path(".socket2.sock") else {
                    tracing::debug!("Hyprland IPC socket2 not found; retrying in 2s");
                    thread::sleep(Duration::from_secs(2));
                    continue;
                };

                match UnixStream::connect(&path) {
                    Ok(stream) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                        tracing::info!("Connected to Hyprland IPC: {}", path.display());
                        let mut reader = BufReader::new(stream);
                        let mut line = String::new();

                        while running.load(Ordering::Relaxed) {
                            line.clear();
                            match reader.read_line(&mut line) {
                                Ok(0) => {
                                    tracing::warn!("Hyprland IPC closed; reconnecting...");
                                    break;
                                }
                                Ok(_) => {
                                    if let Some(rest) = line.trim().strip_prefix("activewindow>>") {
                                        let class = rest.split(',').next().unwrap_or("").trim();
                                        on_window_change(class.to_string());
                                    }
                                }
                                Err(e)
                                    if e.kind() == std::io::ErrorKind::WouldBlock
                                        || e.kind() == std::io::ErrorKind::TimedOut =>
                                {
                                    continue;
                                }
                                Err(e) => {
                                    tracing::warn!("Hyprland IPC read error: {e}");
                                    break;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        tracing::debug!("Could not connect to Hyprland IPC: {e}");
                    }
                }
                thread::sleep(Duration::from_secs(1));
            }
        })
        .ok();
}
