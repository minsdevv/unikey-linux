use anyhow::{Result, anyhow};

use crate::wayland::WaylandInjector;
use crate::x11::X11Injector;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendChoice {
    Auto,
    Wayland,
    X11,
}

impl BackendChoice {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "wayland" | "wl" => Some(Self::Wayland),
            "x11" | "xorg" => Some(Self::X11),
            _ => None,
        }
    }
}

/// Unified text injection interface implemented by both Wayland (`zwp_virtual_keyboard_v1`)
/// and Xorg (`XTest` + Unicode keysym mapping).
pub trait TextInjector {
    fn backend_name(&self) -> &'static str;
    fn set_shift(&mut self, depressed: bool);
    fn inject_char(&mut self, ch: char, restore_shift: bool) -> Result<()>;
    fn inject_backspace(&mut self, restore_shift: bool) -> Result<()>;
    fn inject_enter(&mut self, restore_shift: bool) -> Result<()>;
    fn sync(&mut self) -> Result<()>;
    fn inject_replace(
        &mut self,
        backspaces: usize,
        text: &str,
        omnibox_dummy: Option<char>,
        key_delay_us: u64,
        min_replace_gap_ms: u64,
        restore_shift: bool,
    ) -> Result<()>;
}

pub fn connect_injector(choice: BackendChoice) -> Result<Box<dyn TextInjector>> {
    let has_wayland = std::env::var("WAYLAND_DISPLAY")
        .ok()
        .is_some_and(|v| !v.is_empty());
    let has_x11 = std::env::var("DISPLAY").ok().is_some_and(|v| !v.is_empty());

    match choice {
        BackendChoice::Wayland => Ok(Box::new(WaylandInjector::connect()?)),
        BackendChoice::X11 => Ok(Box::new(X11Injector::connect()?)),
        BackendChoice::Auto => {
            if has_wayland {
                match WaylandInjector::connect() {
                    Ok(wl) => Ok(Box::new(wl)),
                    Err(e) => Err(anyhow!(
                        "{e:#}\n\n\
                         Gợi ý:\n\
                         - Nếu bạn đang dùng GNOME/KDE Wayland, compositor chưa hỗ trợ giao thức \
                           `zwp_virtual_keyboard_manager_v1` (chỉ Hyprland, Sway, River, Niri, Wayfire, LabWC hỗ trợ).\n\
                         - Nếu bạn đang ở phiên Xorg/X11, hãy kiểm tra biến môi trường DISPLAY hoặc chạy với `--backend x11`."
                    )),
                }
            } else if has_x11 {
                Ok(Box::new(X11Injector::connect()?))
            } else {
                Err(anyhow!(
                    "Không tìm thấy WAYLAND_DISPLAY lẫn DISPLAY. Hãy chạy unikey-linux trong phiên đồ họa Wayland hoặc Xorg."
                ))
            }
        }
    }
}
