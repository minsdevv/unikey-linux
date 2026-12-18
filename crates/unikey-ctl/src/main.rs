use anyhow::{Context, Result, anyhow};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;
use unikey_core::ipc::{IpcRequest, IpcResponse, socket_path};
use unikey_core::{Charset, InputMethod};

fn send_request(req: &IpcRequest) -> Result<IpcResponse> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path).with_context(|| {
        format!(
            "Không kết nối được tới unikey-linux tại {} (daemon đã chạy chưa?)",
            path.display()
        )
    })?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;

    let payload = serde_json::to_string(req)?;
    writeln!(stream, "{payload}")?;
    stream.flush()?;

    let mut line = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut line)?;
    let resp: IpcResponse =
        serde_json::from_str(line.trim()).context("Phản hồi không hợp lệ từ unikey-linux")?;
    Ok(resp)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_help();
        return Ok(());
    }

    match args[0].as_str() {
        "status" => match send_request(&IpcRequest::Status)? {
            IpcResponse::Status { status } => {
                let mode = if status.enabled { "V" } else { "E" };
                println!(
                    "{mode} [{}] (window={}, modern_tone={}, backspace_restore={})",
                    status.input_method.display_name(),
                    if status.active_window.is_empty() {
                        "-"
                    } else {
                        &status.active_window
                    },
                    status.modern_tone_style,
                    status.backspace_restore
                );
            }
            IpcResponse::Error { error } => return Err(anyhow!(error)),
            other => println!("{other:?}"),
        },
        "waybar" => match send_request(&IpcRequest::Status) {
            Ok(IpcResponse::Status { status }) => {
                let (text, class, label) = if status.enabled {
                    (
                        "V",
                        "vi",
                        format!("Tiếng Việt ({})", status.input_method.display_name()),
                    )
                } else {
                    ("E", "en", "Tiếng Anh".into())
                };
                let obj = serde_json::json!({
                    "text": text,
                    "alt": class,
                    "class": class,
                    "tooltip": format!("Unikey Linux — {label}")
                });
                println!("{obj}");
            }
            _ => {
                let obj = serde_json::json!({
                    "text": "×",
                    "alt": "off",
                    "class": "off",
                    "tooltip": "Unikey Linux chưa chạy"
                });
                println!("{obj}");
            }
        },
        "toggle" => print_status_resp(send_request(&IpcRequest::Toggle)?),
        "on" => print_status_resp(send_request(&IpcRequest::SetEnabled { enabled: true })?),
        "off" => print_status_resp(send_request(&IpcRequest::SetEnabled { enabled: false })?),
        "method" => {
            let arg = args.get(1).ok_or_else(|| {
                anyhow!("Thiếu kiểu gõ: dùng `vni`, `telex`, `simple-telex`, hoặc `hybrid`")
            })?;
            let method = InputMethod::from_str_loose(arg).ok_or_else(|| {
                anyhow!("Kiểu gõ không hợp lệ: {arg} (hỗ trợ: vni, telex, simple-telex, hybrid)")
            })?;
            print_status_resp(send_request(&IpcRequest::SetMethod { method })?);
        }
        "reload" => print_status_resp(send_request(&IpcRequest::ReloadConfig)?),
        "convert" => {
            let mut from = Charset::Tcvn3;
            let mut to = Charset::Unicode;
            let mut strip_tone = false;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--from" | "-f" => {
                        i += 1;
                        let val = args
                            .get(i)
                            .ok_or_else(|| anyhow!("Thiếu giá trị cho --from"))?;
                        from = Charset::from_str_loose(val)
                            .ok_or_else(|| anyhow!("Bảng mã nguồn không hợp lệ: {val}"))?;
                    }
                    "--to" | "-t" => {
                        i += 1;
                        let val = args
                            .get(i)
                            .ok_or_else(|| anyhow!("Thiếu giá trị cho --to"))?;
                        to = Charset::from_str_loose(val)
                            .ok_or_else(|| anyhow!("Bảng mã đích không hợp lệ: {val}"))?;
                    }
                    "--strip-tone" | "-s" => strip_tone = true,
                    other => return Err(anyhow!("Tham số không hợp lệ: {other}")),
                }
                i += 1;
            }
            match send_request(&IpcRequest::ConvertClipboard {
                from,
                to,
                strip_tone,
            })? {
                IpcResponse::Message { message } => println!("{message}"),
                IpcResponse::Error { error } => return Err(anyhow!(error)),
                other => println!("{other:?}"),
            }
        }
        "quit" | "stop" => match send_request(&IpcRequest::Quit)? {
            IpcResponse::Message { message } => println!("{message}"),
            IpcResponse::Error { error } => return Err(anyhow!(error)),
            other => println!("{other:?}"),
        },
        cmd => {
            return Err(anyhow!(
                "Lệnh không hợp lệ: {cmd}. Chạy `unikey-ctl --help`."
            ));
        }
    }

    Ok(())
}

fn print_status_resp(resp: IpcResponse) {
    match resp {
        IpcResponse::Status { status } => {
            println!(
                "{} ({})",
                if status.enabled {
                    "V - Tiếng Việt"
                } else {
                    "E - Tiếng Anh"
                },
                status.input_method.display_name()
            );
        }
        IpcResponse::Error { error } => eprintln!("Lỗi: {error}"),
        IpcResponse::Message { message } => println!("{message}"),
        IpcResponse::Config { config } => println!("{config:#?}"),
    }
}

fn print_help() {
    println!(
        "unikey-ctl — Điều khiển unikey-linux từ terminal / Waybar / keybind\n\n\
         COMMANDS:\n\
           status                         Xem trạng thái hiện tại\n\
           waybar                         Xuất JSON cho Waybar custom module\n\
           toggle                         Chuyển đổi Tiếng Việt (V) ↔ Tiếng Anh (E)\n\
           on | off                       Bật hoặc tắt gõ Tiếng Việt\n\
           method <vni|telex|simple-telex|hybrid> Đổi kiểu gõ\n\
           convert [--from <c>] [--to <c>] [--strip-tone]\n\
                                          Chuyển mã clipboard (unicode, tcvn3, vni)\n\
           reload                         Tải lại ~/.config/unikey-linux/config.toml\n\
           quit                           Tắt daemon unikey-linux"
    );
}
