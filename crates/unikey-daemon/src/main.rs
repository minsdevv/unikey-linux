mod hyprland;
mod injector;
mod input;
mod ipc_server;
mod tray;
mod wayland;
mod x11;

use anyhow::{Result, anyhow};
use injector::{BackendChoice, connect_injector};
use std::collections::HashMap;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tray::{TrayAction, TrayHandle, TrayViewState};
use unikey_core::ipc::{IpcRequest, IpcResponse, StatusInfo};
use unikey_core::{Config, Engine};

pub struct DaemonState {
    pub engine: Engine,
    pub active_window_class: String,
    pub per_app_enabled: HashMap<String, bool>,
    pub tray: Option<Arc<TrayHandle>>,
}

impl DaemonState {
    pub fn new(config: Config) -> Self {
        Self {
            engine: Engine::new(config),
            active_window_class: String::new(),
            per_app_enabled: HashMap::new(),
            tray: None,
        }
    }

    pub fn tray_view(&self) -> TrayViewState {
        let cfg = self.engine.config();
        TrayViewState {
            enabled: cfg.enabled,
            input_method: cfg.input_method,
            modern_tone_style: cfg.modern_tone_style,
            backspace_restore: cfg.backspace_restore,
            process_w_at_begin: cfg.process_w_at_begin,
            telex_w_horn: cfg.telex_w_horn,
        }
    }

    pub fn sync_tray(&self) {
        if let Some(tray) = &self.tray {
            tray.update(self.tray_view());
        }
    }

    pub fn status_info(&self) -> StatusInfo {
        let cfg = self.engine.config();
        StatusInfo {
            enabled: cfg.enabled,
            input_method: cfg.input_method,
            active_window: self.active_window_class.clone(),
            modern_tone_style: cfg.modern_tone_style,
            backspace_restore: cfg.backspace_restore,
            macro_enabled: cfg.macro_enabled,
        }
    }

    pub fn toggle_enabled_for_active_window(&mut self) -> bool {
        let next = self.engine.toggle_enabled();
        if self.engine.config().smart_switch && !self.active_window_class.is_empty() {
            self.per_app_enabled
                .insert(self.active_window_class.clone(), next);
        }
        self.sync_tray();
        next
    }

    pub fn set_enabled_for_active_window(&mut self, enabled: bool) {
        self.engine.set_enabled(enabled);
        if self.engine.config().smart_switch && !self.active_window_class.is_empty() {
            self.per_app_enabled
                .insert(self.active_window_class.clone(), enabled);
        }
        self.sync_tray();
    }

    pub fn on_active_window_changed(&mut self, new_class: String) {
        if new_class == self.active_window_class {
            return;
        }
        self.engine.reset_all();

        let smart = self.engine.config().smart_switch;
        if smart && !self.active_window_class.is_empty() {
            self.per_app_enabled
                .insert(self.active_window_class.clone(), self.engine.is_enabled());
        }

        self.active_window_class = new_class.clone();

        if smart && !new_class.is_empty() {
            if let Some(&saved) = self.per_app_enabled.get(&new_class) {
                self.engine.set_enabled(saved);
            } else if self.engine.config().is_default_english_app(&new_class) {
                self.engine.set_enabled(false);
            }
            self.sync_tray();
        }
    }
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return Ok(());
    }
    if args.iter().any(|a| a == "--dump-keymap") {
        let (keymap, _) = wayland::build_vietnamese_xkb_keymap();
        print!("{keymap}");
        return Ok(());
    }

    let mut backend_choice = BackendChoice::Auto;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--backend" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| anyhow!("Thiếu giá trị cho --backend (auto|wayland|x11)"))?;
            backend_choice = BackendChoice::from_str_loose(val).ok_or_else(|| {
                anyhow!("Backend không hợp lệ: {val} (hỗ trợ: auto, wayland, x11)")
            })?;
            i += 2;
            continue;
        }
        if let Some(val) = args[i].strip_prefix("--backend=") {
            backend_choice = BackendChoice::from_str_loose(val).ok_or_else(|| {
                anyhow!("Backend không hợp lệ: {val} (hỗ trợ: auto, wayland, x11)")
            })?;
        }
        i += 1;
    }

    if args.iter().any(|a| a == "--check") {
        return run_preflight_check(backend_choice);
    }

    ipc_server::ensure_single_instance()?;
    warn_if_conflicting_ime_running();

    let config = Config::load();
    // Persist default config on first run so the user can edit ~/.config/unikey-linux/config.toml
    if !Config::config_path().exists()
        && let Ok(path) = config.save()
    {
        tracing::info!("Created default config at {}", path.display());
    }

    tracing::info!(
        "Starting unikey-linux v{} (method={}, enabled={}, backspace_restore={})",
        env!("CARGO_PKG_VERSION"),
        config.input_method.display_name(),
        config.enabled,
        config.backspace_restore
    );

    let injector = connect_injector(backend_choice)?;
    let backend_name = injector.backend_name();
    tracing::info!("Active text injection backend: {backend_name}");

    let running = Arc::new(AtomicBool::new(true));
    {
        let r = Arc::clone(&running);
        ctrlc::set_handler(move || {
            tracing::info!("Received shutdown signal — releasing keyboards...");
            r.store(false, Ordering::Relaxed);
        })?;
    }

    let state = Arc::new(Mutex::new(DaemonState::new(config)));

    // 1. System tray icon (V / E)
    {
        let initial_view = state.lock().unwrap().tray_view();
        let st_cb = Arc::clone(&state);
        let run_cb = Arc::clone(&running);
        let tray = Arc::new(TrayHandle::spawn(initial_view, move |action| {
            let mut st = st_cb.lock().unwrap();
            match action {
                TrayAction::ToggleEnabled => {
                    st.toggle_enabled_for_active_window();
                }
                TrayAction::SetMethod(m) => {
                    st.engine.set_input_method(m);
                    let _ = st.engine.config().save();
                    st.sync_tray();
                }
                TrayAction::ToggleModernStyle => {
                    st.engine.config_mut().modern_tone_style =
                        !st.engine.config().modern_tone_style;
                    let _ = st.engine.config().save();
                    st.sync_tray();
                }
                TrayAction::ToggleBackspaceRestore => {
                    st.engine.config_mut().backspace_restore =
                        !st.engine.config().backspace_restore;
                    let _ = st.engine.config().save();
                    st.sync_tray();
                }
                TrayAction::ToggleProcessWAtBegin => {
                    st.engine.config_mut().process_w_at_begin =
                        !st.engine.config().process_w_at_begin;
                    let _ = st.engine.config().save();
                    st.sync_tray();
                }
                TrayAction::ToggleTelexWHorn => {
                    st.engine.config_mut().telex_w_horn = !st.engine.config().telex_w_horn;
                    let _ = st.engine.config().save();
                    st.sync_tray();
                }
                TrayAction::ReloadConfig => {
                    let reloaded = Config::load();
                    st.engine.set_config(reloaded);
                    st.sync_tray();
                }
                TrayAction::Quit => {
                    run_cb.store(false, Ordering::Relaxed);
                }
            }
        }));
        state.lock().unwrap().tray = Some(tray);
    }

    // 2. Active-window listener (Hyprland IPC on Hyprland, or _NET_ACTIVE_WINDOW on Xorg/X11)
    {
        let st_win = Arc::clone(&state);
        if std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
            .ok()
            .is_some_and(|v| !v.is_empty())
        {
            hyprland::spawn_hyprland_listener(Arc::clone(&running), move |class| {
                if let Ok(mut st) = st_win.lock() {
                    st.on_active_window_changed(class);
                }
            });
        } else if backend_name.starts_with("X11") {
            x11::spawn_x11_window_listener(Arc::clone(&running), move |class| {
                if let Ok(mut st) = st_win.lock() {
                    st.on_active_window_changed(class);
                }
            });
        } else {
            tracing::info!(
                "Window focus watcher: chạy ngoài Hyprland/X11 — Smart Switch tạm nghỉ, \
                 click chuột & phím điều hướng vẫn tự reset bình thường."
            );
        }
    }

    // 3. Control Unix socket server (for unikey-ctl & unikey-gui)
    {
        let st_ipc = Arc::clone(&state);
        let run_ipc = Arc::clone(&running);
        ipc_server::spawn_ipc_server(Arc::clone(&running), move |req| {
            handle_ipc_request(req, &st_ipc, &run_ipc)
        })?;
    }

    // 4. Main evdev + uinput + Wayland/X11 text injector input loop
    let result = input::run_input_loop(Arc::clone(&state), Arc::clone(&running), injector);

    if let Ok(st) = state.lock()
        && let Some(tray) = &st.tray
    {
        tray.shutdown();
    }

    result
}

fn handle_ipc_request(
    req: IpcRequest,
    state: &Arc<Mutex<DaemonState>>,
    running: &Arc<AtomicBool>,
) -> IpcResponse {
    match req {
        IpcRequest::Status => {
            let st = state.lock().unwrap();
            IpcResponse::Status {
                status: st.status_info(),
            }
        }
        IpcRequest::Toggle => {
            let mut st = state.lock().unwrap();
            st.toggle_enabled_for_active_window();
            IpcResponse::Status {
                status: st.status_info(),
            }
        }
        IpcRequest::SetEnabled { enabled } => {
            let mut st = state.lock().unwrap();
            st.set_enabled_for_active_window(enabled);
            IpcResponse::Status {
                status: st.status_info(),
            }
        }
        IpcRequest::SetMethod { method } => {
            let mut st = state.lock().unwrap();
            st.engine.set_input_method(method);
            let _ = st.engine.config().save();
            st.sync_tray();
            IpcResponse::Status {
                status: st.status_info(),
            }
        }
        IpcRequest::GetConfig => {
            let st = state.lock().unwrap();
            IpcResponse::Config {
                config: st.engine.config().clone(),
            }
        }
        IpcRequest::UpdateConfig { config } => {
            let mut st = state.lock().unwrap();
            let _ = config.save();
            st.engine.set_config(config);
            st.sync_tray();
            IpcResponse::Status {
                status: st.status_info(),
            }
        }
        IpcRequest::ReloadConfig => {
            let mut st = state.lock().unwrap();
            let cfg = Config::load();
            st.engine.set_config(cfg);
            st.sync_tray();
            IpcResponse::Status {
                status: st.status_info(),
            }
        }
        IpcRequest::ConvertClipboard {
            from,
            to,
            strip_tone,
        } => match ipc_server::convert_clipboard(from, to, strip_tone) {
            Ok(n) => IpcResponse::Message {
                message: format!(
                    "Đã chuyển mã clipboard ({} → {}, {} ký tự)",
                    from.display_name(),
                    to.display_name(),
                    n
                ),
            },
            Err(e) => IpcResponse::Error {
                error: e.to_string(),
            },
        },
        IpcRequest::Quit => {
            running.store(false, Ordering::Relaxed);
            IpcResponse::Message {
                message: "Đang tắt unikey-linux...".into(),
            }
        }
    }
}

fn warn_if_conflicting_ime_running() {
    for proc_name in ["fcitx5", "ibus-daemon"] {
        if let Ok(out) = Command::new("pgrep").args(["-x", proc_name]).output()
            && out.status.success()
        {
            tracing::warn!(
                "{proc_name} đang chạy! Hãy chuyển {proc_name} sang Keyboard US hoặc tắt \
                 (chạy `scripts/switch-to-unikey.sh`) để tránh gõ trùng dấu và gạch chân pre-edit."
            );
        }
    }
}

/// Safe non-intrusive preflight check: verifies /dev/uinput, evdev devices, Wayland or X11
/// backend connectivity, window watcher, and IME conflicts WITHOUT grabbing any keyboard
/// or emitting any keystrokes!
fn run_preflight_check(backend_choice: BackendChoice) -> Result<()> {
    println!("=== Unikey Linux Preflight Check ===");
    println!(
        "[INFO] Session: XDG_SESSION_TYPE={:?} WAYLAND_DISPLAY={:?} DISPLAY={:?}",
        std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
        std::env::var("WAYLAND_DISPLAY").unwrap_or_default(),
        std::env::var("DISPLAY").unwrap_or_default()
    );

    // 1. Check /dev/uinput access
    match std::fs::OpenOptions::new().write(true).open("/dev/uinput") {
        Ok(_) => println!("[OK] /dev/uinput writable"),
        Err(e) => println!(
            "[FAIL] /dev/uinput not writable: {e} (xem udev/99-unikey-uinput.rules và nhóm 'input')"
        ),
    }

    // 2. Discover evdev keyboards & pointers (read-only, NO grab)
    let devices = input::discover_devices();
    let kbds: Vec<_> = devices.iter().filter(|d| d.is_keyboard).collect();
    let ptrs: Vec<_> = devices
        .iter()
        .filter(|d| d.is_pointer && !d.is_keyboard)
        .collect();
    println!(
        "[{}] Discovered {} keyboard(s), {} pointer(s):",
        if kbds.is_empty() { "FAIL" } else { "OK" },
        kbds.len(),
        ptrs.len()
    );
    for d in &kbds {
        println!("     - KBD: {} ({})", d.name, d.path.display());
    }
    for d in &ptrs {
        println!("     - PTR: {} ({})", d.name, d.path.display());
    }

    // 3. Verify text injection backend (Wayland zwp_virtual_keyboard_v1 or X11 XTest)
    match connect_injector(backend_choice) {
        Ok(inj) => println!("[OK] Text injection backend ready: {}", inj.backend_name()),
        Err(e) => println!("[FAIL] Text injection backend: {e:#}"),
    }

    // 4. Verify active-window watcher (Hyprland IPC or X11 _NET_ACTIVE_WINDOW)
    if let Some(cls) = hyprland::query_active_window_class() {
        println!("[OK] Hyprland IPC active (current window class: {cls:?})");
    } else if let Some(cls) = x11::query_x11_active_window_class() {
        println!("[OK] X11 _NET_ACTIVE_WINDOW active (current window class: {cls:?})");
    } else {
        println!(
            "[WARN] No Hyprland/X11 active-window watcher detected (Smart Switch disabled; typing still works)"
        );
    }

    // 5. Check conflicting IME daemons
    let mut found_ime = false;
    for proc_name in ["fcitx5", "ibus-daemon"] {
        if let Ok(out) = Command::new("pgrep").args(["-x", proc_name]).output()
            && out.status.success()
        {
            println!(
                "[WARN] {proc_name} is currently running (stop or switch it to English US before running unikey-linux)"
            );
            found_ime = true;
        }
    }
    if !found_ime {
        println!("[OK] No conflicting fcitx5/ibus-daemon process detected");
    }

    println!("[INFO] Config path: {}", Config::config_path().display());
    Ok(())
}

fn print_help() {
    println!(
        "unikey-linux v{} — Windows Unikey-style Vietnamese input engine for Wayland & Xorg\n\n\
         USAGE:\n\
           unikey-linux [--backend auto|wayland|x11]\n\
                                     Run the background input daemon (with system tray)\n\
           unikey-linux --check [--backend auto|wayland|x11]\n\
                                     Verify /dev/uinput, evdev devices, and Wayland/X11 backend\n\
           unikey-linux --dump-keymap Print the generated static Vietnamese XKB keymap\n\
           unikey-linux --help       Show this help\n\n\
         HOTKEYS (default):\n\
           Ctrl+Shift / Alt+Z        Toggle Vietnamese (V) / English (E)\n\
           Ctrl+Shift+F6             Open Unikey Settings & Toolkit GUI",
        env!("CARGO_PKG_VERSION")
    );
}
