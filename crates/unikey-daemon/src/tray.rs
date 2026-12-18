use ksni::blocking::TrayMethods;
use ksni::{Icon, MenuItem, Tray};
use std::process::Command;
use std::sync::{Arc, Mutex};
use unikey_core::InputMethod;

#[derive(Debug, Clone)]
pub enum TrayAction {
    ToggleEnabled,
    SetMethod(InputMethod),
    ToggleModernStyle,
    ToggleBackspaceRestore,
    ToggleProcessWAtBegin,
    ToggleTelexWHorn,
    ReloadConfig,
    Quit,
}

#[derive(Debug, Clone)]
pub struct TrayViewState {
    pub enabled: bool,
    pub input_method: InputMethod,
    pub modern_tone_style: bool,
    pub backspace_restore: bool,
    pub process_w_at_begin: bool,
    pub telex_w_horn: bool,
}

pub struct UnikeyTray {
    state: Arc<Mutex<TrayViewState>>,
    on_action: Arc<dyn Fn(TrayAction) + Send + Sync>,
    icon_v: Icon,
    icon_e: Icon,
}

impl UnikeyTray {
    fn new(
        state: Arc<Mutex<TrayViewState>>,
        on_action: Arc<dyn Fn(TrayAction) + Send + Sync>,
    ) -> Self {
        Self {
            state,
            on_action,
            icon_v: render_badge_icon('V', (214, 48, 49)), // Classic Unikey crimson red
            icon_e: render_badge_icon('E', (41, 128, 185)), // Classic Unikey blue
        }
    }
}

impl Tray for UnikeyTray {
    fn id(&self) -> String {
        "unikey-linux".into()
    }

    fn title(&self) -> String {
        let s = self.state.lock().unwrap();
        if s.enabled {
            format!("Unikey Linux [V - {}]", s.input_method.display_name())
        } else {
            "Unikey Linux [E - English]".into()
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let s = self.state.lock().unwrap();
        vec![if s.enabled {
            self.icon_v.clone()
        } else {
            self.icon_e.clone()
        }]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        let s = self.state.lock().unwrap().clone();
        let title = if s.enabled {
            format!("Unikey Linux [V - {}]", s.input_method.display_name())
        } else {
            "Unikey Linux [E - English]".into()
        };
        ksni::ToolTip {
            title,
            description: if s.enabled {
                "Nhấn chuột trái để chuyển sang Tiếng Anh (E)".into()
            } else {
                "Nhấn chuột trái để bật gõ Tiếng Việt (V)".into()
            },
            icon_name: String::new(),
            icon_pixmap: vec![],
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        (self.on_action)(TrayAction::ToggleEnabled);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        use ksni::menu::*;
        let s = self.state.lock().unwrap().clone();
        let method_idx = match s.input_method {
            InputMethod::Vni => 0,
            InputMethod::Telex => 1,
            InputMethod::SimpleTelex => 2,
            InputMethod::Hybrid => 3,
        };

        vec![
            CheckmarkItem {
                label: if s.enabled {
                    "Tiếng Việt (V) — Đang bật".into()
                } else {
                    "Tiếng Anh (E) — Đang tắt tiếng Việt".into()
                },
                checked: s.enabled,
                activate: Box::new(|this: &mut Self| {
                    (this.on_action)(TrayAction::ToggleEnabled);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            RadioGroup {
                selected: method_idx,
                select: Box::new(|this: &mut Self, idx| {
                    let m = match idx {
                        0 => InputMethod::Vni,
                        1 => InputMethod::Telex,
                        2 => InputMethod::SimpleTelex,
                        _ => InputMethod::Hybrid,
                    };
                    (this.on_action)(TrayAction::SetMethod(m));
                }),
                options: vec![
                    RadioItem {
                        label: "Kiểu gõ: VNI".into(),
                        ..Default::default()
                    },
                    RadioItem {
                        label: "Kiểu gõ: Telex".into(),
                        ..Default::default()
                    },
                    RadioItem {
                        label: "Kiểu gõ: Simple Telex".into(),
                        ..Default::default()
                    },
                    RadioItem {
                        label: "Kiểu gõ: Hybrid (VNI + Telex)".into(),
                        ..Default::default()
                    },
                ],
            }
            .into(),
            MenuItem::Separator,
            CheckmarkItem {
                label: "Đặt dấu kiểu mới (oà, uý)".into(),
                checked: s.modern_tone_style,
                activate: Box::new(|this: &mut Self| {
                    (this.on_action)(TrayAction::ToggleModernStyle);
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Khôi phục từ khi xóa qua dấu cách".into(),
                checked: s.backspace_restore,
                activate: Box::new(|this: &mut Self| {
                    (this.on_action)(TrayAction::ToggleBackspaceRestore);
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Telex: Gõ w đầu từ ra ư".into(),
                checked: s.process_w_at_begin,
                activate: Box::new(|this: &mut Self| {
                    (this.on_action)(TrayAction::ToggleProcessWAtBegin);
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Telex: Dùng w cho ă, ơ, ư".into(),
                checked: s.telex_w_horn,
                activate: Box::new(|this: &mut Self| {
                    (this.on_action)(TrayAction::ToggleTelexWHorn);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Bảng điều khiển Unikey (GUI)...".into(),
                activate: Box::new(|_this: &mut Self| {
                    spawn_gui();
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Tải lại cấu hình".into(),
                activate: Box::new(|this: &mut Self| {
                    (this.on_action)(TrayAction::ReloadConfig);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Kết thúc (Thoát)".into(),
                activate: Box::new(|this: &mut Self| {
                    (this.on_action)(TrayAction::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub struct TrayHandle {
    state: Arc<Mutex<TrayViewState>>,
    notify_tx: std::sync::mpsc::SyncSender<TraySignal>,
}

enum TraySignal {
    Refresh,
    Shutdown,
}

impl TrayHandle {
    /// Non-blocking tray startup & updater: all D-Bus StatusNotifierItem calls run on a
    /// dedicated background thread so D-Bus I/O never blocks keyboard input or deadlocks callbacks.
    pub fn spawn<F>(initial: TrayViewState, on_action: F) -> Self
    where
        F: Fn(TrayAction) + Send + Sync + 'static,
    {
        let state = Arc::new(Mutex::new(initial));
        let (notify_tx, notify_rx) = std::sync::mpsc::sync_channel::<TraySignal>(4);

        let st_bg = Arc::clone(&state);
        let cb = Arc::new(on_action);

        let _ = std::thread::Builder::new()
            .name("unikey-tray".into())
            .spawn(move || {
                let tray = UnikeyTray::new(st_bg, cb);
                let handle = match tray.assume_sni_available(true).spawn() {
                    Ok(h) => {
                        tracing::info!("System tray icon (StatusNotifierItem) active");
                        h
                    }
                    Err(e) => {
                        tracing::warn!(
                            "Could not start system tray icon (D-Bus tray unavailable): {e}"
                        );
                        return;
                    }
                };

                while let Ok(sig) = notify_rx.recv() {
                    match sig {
                        TraySignal::Refresh => {
                            handle.update(|_| {});
                        }
                        TraySignal::Shutdown => {
                            handle.shutdown();
                            break;
                        }
                    }
                }
            });

        Self { state, notify_tx }
    }

    pub fn update(&self, next: TrayViewState) {
        if let Ok(mut s) = self.state.lock() {
            *s = next;
        }
        let _ = self.notify_tx.try_send(TraySignal::Refresh);
    }

    pub fn shutdown(&self) {
        let _ = self.notify_tx.try_send(TraySignal::Shutdown);
    }
}

pub fn spawn_gui() {
    // Try sibling binary `unikey-gui` first, fallback to PATH
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("unikey-gui")));
    let cmd = sibling
        .filter(|p| p.exists())
        .unwrap_or_else(|| std::path::PathBuf::from("unikey-gui"));
    if let Err(e) = Command::new(&cmd).spawn() {
        tracing::warn!("Failed to launch {}: {e}", cmd.display());
    }
}

/// Render a crisp 24x24 ARGB32 rounded badge icon with a bold white 'V' or 'E'.
fn render_badge_icon(letter: char, bg_rgb: (u8, u8, u8)) -> Icon {
    const SIZE: i32 = 24;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];

    // 7x9 crisp bitmap glyph for 'V' and 'E'
    let glyph: &[&str] = match letter {
        'V' => &[
            "##...##", "##...##", "##...##", ".##.##.", ".##.##.", ".##.##.", "..###..", "..###..",
            "...#...",
        ],
        _ => &[
            "#######", "#######", "##.....", "######.", "######.", "##.....", "##.....", "#######",
            "#######",
        ],
    };

    for y in 0..SIZE {
        for x in 0..SIZE {
            // Rounded square mask (radius 4px, 1px margin)
            let inside = is_in_rounded_rect(x, y, 1, 1, SIZE - 2, SIZE - 2, 4);
            let idx = ((y * SIZE + x) * 4) as usize;
            if !inside {
                // Transparent ARGB
                data[idx] = 0;
                data[idx + 1] = 0;
                data[idx + 2] = 0;
                data[idx + 3] = 0;
                continue;
            }

            // Check 2x-scaled centered glyph (14x18 centered inside 24x24 -> x: 5..19, y: 3..21)
            let mut is_fg = false;
            if (5..19).contains(&x) && (3..21).contains(&y) {
                let gx = ((x - 5) / 2) as usize;
                let gy = ((y - 3) / 2) as usize;
                if let Some(row) = glyph.get(gy)
                    && row.as_bytes().get(gx) == Some(&b'#')
                {
                    is_fg = true;
                }
            }

            // ksni expects network byte order ARGB32
            if is_fg {
                data[idx] = 255;
                data[idx + 1] = 255;
                data[idx + 2] = 255;
                data[idx + 3] = 255;
            } else {
                data[idx] = 255;
                data[idx + 1] = bg_rgb.0;
                data[idx + 2] = bg_rgb.1;
                data[idx + 3] = bg_rgb.2;
            }
        }
    }

    Icon {
        width: SIZE,
        height: SIZE,
        data,
    }
}

fn is_in_rounded_rect(
    x: i32,
    y: i32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    r: i32,
) -> bool {
    if x < left || x > right || y < top || y > bottom {
        return false;
    }
    let dx = if x < left + r {
        (left + r) - x
    } else if x > right - r {
        x - (right - r)
    } else {
        0
    };
    let dy = if y < top + r {
        (top + r) - y
    } else if y > bottom - r {
        y - (bottom - r)
    } else {
        0
    };
    dx * dx + dy * dy <= r * r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_methods_never_self_deadlock() {
        let st = Arc::new(Mutex::new(TrayViewState {
            enabled: true,
            input_method: InputMethod::Vni,
            modern_tone_style: false,
            backspace_restore: true,
            process_w_at_begin: false,
            telex_w_horn: true,
        }));
        let tray = UnikeyTray::new(st, Arc::new(|_| {}));
        assert!(tray.title().contains("V - VNI"));
        let tip = tray.tool_tip();
        assert!(tip.title.contains("V - VNI"));
        assert_eq!(tray.icon_pixmap().len(), 1);
        assert!(!tray.menu().is_empty());
    }
}
