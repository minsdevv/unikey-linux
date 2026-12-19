use anyhow::{Context, Result};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use unikey_core::ipc::{IpcRequest, IpcResponse, socket_path};
use unikey_core::{Charset, ConvertOptions, convert_text};

/// Fail fast if another live `unikey-linux` daemon is already listening on the IPC socket.
/// Prevents duplicate launches (e.g. running manually + systemd service) from breaking the live daemon.
pub fn ensure_single_instance() -> Result<()> {
    let path = socket_path();
    if path.exists() && UnixStream::connect(&path).is_ok() {
        anyhow::bail!(
            "unikey-linux đang chạy sẵn trên {}. Hãy tắt tiến trình cũ bằng `unikey-ctl quit` trước khi khởi chạy lại.",
            path.display()
        );
    }
    Ok(())
}

pub fn spawn_ipc_server<F>(running: Arc<AtomicBool>, handler: F) -> Result<()>
where
    F: Fn(IpcRequest) -> IpcResponse + Send + Sync + 'static,
{
    ensure_single_instance()?;
    let path = socket_path();
    if path.exists() {
        let _ = fs::remove_file(&path);
    }

    let listener = UnixListener::bind(&path)
        .with_context(|| format!("Failed to bind IPC socket {}", path.display()))?;
    listener
        .set_nonblocking(true)
        .context("Failed to set IPC listener non-blocking")?;

    tracing::info!("Control IPC listening on {}", path.display());

    thread::Builder::new()
        .name("unikey-ipc".into())
        .spawn(move || {
            while running.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                        let mut line = String::new();
                        let read_ok = {
                            let mut reader = BufReader::new(&stream);
                            reader.read_line(&mut line).is_ok()
                        };
                        if read_ok && !line.trim().is_empty() {
                            let resp = match serde_json::from_str::<IpcRequest>(line.trim()) {
                                Ok(req) => handler(req),
                                Err(e) => IpcResponse::Error {
                                    error: format!("Invalid IPC request: {e}"),
                                },
                            };
                            if let Ok(json) = serde_json::to_string(&resp) {
                                let _ = writeln!(stream, "{json}");
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(40));
                    }
                    Err(e) => {
                        tracing::warn!("IPC accept error: {e}");
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            }
            let _ = fs::remove_file(&path);
        })?;

    Ok(())
}

/// Convert clipboard content using `wl-paste`/`wl-copy` on Wayland or `xclip`/`xsel` on Xorg.
pub fn convert_clipboard(from: Charset, to: Charset, strip_tone: bool) -> Result<usize> {
    let original = read_clipboard_text()?;
    let converted = convert_text(
        &original,
        from,
        to,
        ConvertOptions {
            strip_tone,
            ..Default::default()
        },
    );
    write_clipboard_text(&converted)?;
    Ok(converted.chars().count())
}

fn is_wayland_session() -> bool {
    std::env::var("WAYLAND_DISPLAY")
        .ok()
        .is_some_and(|v| !v.is_empty())
}

fn read_clipboard_text() -> Result<String> {
    if is_wayland_session() {
        let paste = Command::new("wl-paste")
            .arg("--no-newline")
            .output()
            .context("Không chạy được wl-paste (hãy cài gói wl-clipboard)")?;
        if !paste.status.success() {
            anyhow::bail!(
                "wl-paste lỗi: {}",
                String::from_utf8_lossy(&paste.stderr).trim()
            );
        }
        return Ok(String::from_utf8_lossy(&paste.stdout).into_owned());
    }

    if let Ok(out) = Command::new("xclip")
        .args(["-o", "-selection", "clipboard"])
        .output()
        && out.status.success()
    {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    if let Ok(out) = Command::new("xsel").args(["-ob"]).output()
        && out.status.success()
    {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    anyhow::bail!("Không đọc được clipboard X11 (hãy cài `xclip` hoặc `xsel`)")
}

fn write_clipboard_text(text: &str) -> Result<()> {
    if is_wayland_session() {
        let mut copy = Command::new("wl-copy")
            .stdin(Stdio::piped())
            .spawn()
            .context("Không chạy được wl-copy (hãy cài gói wl-clipboard)")?;
        if let Some(mut stdin) = copy.stdin.take() {
            stdin.write_all(text.as_bytes())?;
        }
        let status = copy.wait()?;
        if !status.success() {
            anyhow::bail!("wl-copy thoát với mã lỗi {status}");
        }
        return Ok(());
    }

    for (bin, args) in [
        ("xclip", &["-i", "-selection", "clipboard"][..]),
        ("xsel", &["-ib"][..]),
    ] {
        if let Ok(mut child) = Command::new(bin).args(args).stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(text.as_bytes())?;
            }
            if child.wait().is_ok_and(|s| s.success()) {
                return Ok(());
            }
        }
    }
    anyhow::bail!("Không ghi được clipboard X11 (hãy cài `xclip` hoặc `xsel`)")
}
