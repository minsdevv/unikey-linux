use gtk4::gdk::{Display, Key};
use gtk4::glib::Propagation;
use gtk4::prelude::*;
use gtk4::{
    Adjustment, Align, Application, ApplicationWindow, Box as GtkBox, Button, CheckButton,
    CssProvider, DropDown, EventControllerKey, Label, Orientation, ScrolledWindow, Separator,
    SpinButton, Stack, StackSidebar, StackTransitionType, StringList, Switch, TextView,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::Duration;
use unikey_core::config::{Config, HotkeySpec, InputMethod, OmniboxFix};
use unikey_core::ipc::{IpcRequest, IpcResponse, socket_path};
use unikey_core::{Charset, ConvertOptions, convert_text};

/// KDE Plasma Breeze-inspired popup styling (crisp 5px radii, Breeze Plasma Blue #3daee9,
/// subtle 1px hairlines, compact KCM sidebar & KKeySequenceWidget recorder pills).
const KDE_BREEZE_CSS: &str = r#"
window.kde-popup {
    background-color: @window_bg_color;
    color: @window_fg_color;
}
.kde-header {
    background-color: alpha(@window_fg_color, 0.045);
    border-bottom: 1px solid alpha(@window_fg_color, 0.14);
    padding: 8px 14px;
}
.kde-sidebar {
    background-color: alpha(@window_fg_color, 0.03);
    border-right: 1px solid alpha(@window_fg_color, 0.13);
}
.kde-sidebar list {
    background: transparent;
    padding: 6px 4px;
}
.kde-sidebar row {
    border-radius: 4px;
    padding: 7px 10px;
    margin: 1px 4px;
    font-size: 13px;
}
.kde-sidebar row:selected {
    background-color: alpha(#3daee9, 0.22);
    border-left: 3px solid #3daee9;
    font-weight: 600;
}
.badge-vi {
    background-color: #da4453;
    color: #ffffff;
    font-weight: 800;
    font-size: 14px;
    border-radius: 4px;
    padding: 2px 9px;
}
.badge-en {
    background-color: #3daee9;
    color: #ffffff;
    font-weight: 800;
    font-size: 14px;
    border-radius: 4px;
    padding: 2px 9px;
}
.kde-page-title {
    font-size: 15.5px;
    font-weight: 700;
}
.kde-section-title {
    font-size: 11.5px;
    font-weight: 700;
    color: #3daee9;
    letter-spacing: 0.4px;
}
.kde-group {
    background-color: alpha(@window_fg_color, 0.03);
    border: 1px solid alpha(@window_fg_color, 0.13);
    border-radius: 5px;
    padding: 9px 12px;
}
.kde-row-title {
    font-weight: 600;
    font-size: 13px;
}
.kde-row-sub {
    font-size: 11.5px;
    opacity: 0.72;
}
.kde-keyseq-btn {
    border-radius: 4px;
    border: 1px solid alpha(@window_fg_color, 0.24);
    background-color: alpha(@window_fg_color, 0.055);
    padding: 4px 12px;
    min-width: 146px;
    font-family: monospace;
    font-weight: 600;
    font-size: 12.5px;
}
.kde-keyseq-btn:hover {
    border-color: #3daee9;
}
.kde-keyseq-recording {
    border: 1px solid #3daee9;
    background-color: alpha(#3daee9, 0.22);
    color: #3daee9;
}
.kde-preset-chip {
    border-radius: 4px;
    padding: 2px 8px;
    font-family: monospace;
    font-size: 11.5px;
    border: 1px solid alpha(@window_fg_color, 0.18);
    background-color: alpha(@window_fg_color, 0.04);
}
.kde-preset-chip:hover {
    border-color: #3daee9;
    background-color: alpha(#3daee9, 0.14);
}
.kde-clear-btn {
    border-radius: 4px;
    padding: 3px 8px;
    min-width: 28px;
}
.kde-apply-btn {
    background-color: #3daee9;
    color: #ffffff;
    font-weight: 600;
    border-radius: 4px;
    padding: 4px 14px;
}
.kde-apply-btn:hover {
    background-color: #54b9ed;
}
.kde-btn {
    border-radius: 4px;
    padding: 4px 12px;
}
.kde-footer {
    background-color: alpha(@window_fg_color, 0.035);
    border-top: 1px solid alpha(@window_fg_color, 0.14);
    padding: 8px 12px;
}
"#;

fn send_ipc(req: &IpcRequest) -> Result<IpcResponse, String> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path).map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let json = serde_json::to_string(req).map_err(|e| e.to_string())?;
    writeln!(stream, "{json}").map_err(|e| e.to_string())?;
    let _ = stream.flush();

    let mut line = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut line).map_err(|e| e.to_string())?;
    serde_json::from_str(line.trim()).map_err(|e| e.to_string())
}

fn load_current_config() -> (Config, bool) {
    if let Ok(IpcResponse::Config { config }) = send_ipc(&IpcRequest::GetConfig) {
        return (config, true);
    }
    (Config::load(), false)
}

fn main() {
    let app = Application::builder()
        .application_id("dev.minsdev.UnikeyLinux")
        .build();

    app.connect_activate(|app| {
        // Single-instance popup: if already open, just present/focus it!
        if let Some(existing) = app.active_window() {
            existing.present();
            return;
        }
        install_css();
        build_popup(app);
    });
    app.run();
}

fn install_css() {
    let provider = CssProvider::new();
    provider.load_from_data(KDE_BREEZE_CSS);
    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Interactive KDE KKeySequenceWidget-style shortcut recorder supporting BOTH:
/// - Modifier-only chords (e.g. `Ctrl + Alt`, `Ctrl + Shift`, `Alt + Shift`) recorded on release
/// - Key combinations (e.g. `Alt + Z`, `Ctrl + Space`, `Super + Space`, `F9`) recorded on press
#[derive(Clone)]
struct ShortcutRecorder {
    container: GtkBox,
    button: Button,
    value: Rc<RefCell<Option<String>>>,
    recording: Rc<RefCell<bool>>,
    mod_state: Rc<RefCell<ModRecordState>>,
}

#[derive(Default)]
struct ModRecordState {
    ctrl: bool,
    shift: bool,
    alt: bool,
    super_key: bool,
    peak_ctrl: bool,
    peak_shift: bool,
    peak_alt: bool,
    peak_super: bool,
}

impl ModRecordState {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn update_peaks(&mut self) {
        self.peak_ctrl |= self.ctrl;
        self.peak_shift |= self.shift;
        self.peak_alt |= self.alt;
        self.peak_super |= self.super_key;
    }

    fn peak_count(&self) -> usize {
        usize::from(self.peak_ctrl)
            + usize::from(self.peak_shift)
            + usize::from(self.peak_alt)
            + usize::from(self.peak_super)
    }

    fn preview_label(&self) -> String {
        let mut parts = Vec::new();
        if self.peak_ctrl {
            parts.push("Ctrl");
        }
        if self.peak_shift {
            parts.push("Shift");
        }
        if self.peak_alt {
            parts.push("Alt");
        }
        if self.peak_super {
            parts.push("Super");
        }
        if parts.is_empty() {
            "Nhấn phím...".into()
        } else {
            format!("{} + ...", parts.join(" + "))
        }
    }
}

impl ShortcutRecorder {
    fn new(initial: Option<String>, allow_clear: bool) -> Self {
        let container = GtkBox::new(Orientation::Horizontal, 4);
        container.set_valign(Align::Center);

        let normalized = initial
            .as_deref()
            .and_then(HotkeySpec::parse)
            .map(|s| s.to_config_string());

        let button = Button::with_label(&format_shortcut_label(normalized.as_deref()));
        button.add_css_class("kde-keyseq-btn");
        button.set_tooltip_text(Some(
            "Nhấn vào đây rồi bấm tổ hợp phím bất kỳ (VD: Ctrl+Alt, Ctrl+Shift, Alt+Z, Ctrl+Space). Nhấn Esc để hủy.",
        ));

        let value = Rc::new(RefCell::new(normalized));
        let recording = Rc::new(RefCell::new(false));
        let mod_state = Rc::new(RefCell::new(ModRecordState::default()));

        {
            let btn = button.clone();
            let rec = Rc::clone(&recording);
            let val = Rc::clone(&value);
            let ms = Rc::clone(&mod_state);
            button.connect_clicked(move |_| {
                let mut is_rec = rec.borrow_mut();
                if *is_rec {
                    *is_rec = false;
                    ms.borrow_mut().reset();
                    btn.remove_css_class("kde-keyseq-recording");
                    btn.set_label(&format_shortcut_label(val.borrow().as_deref()));
                } else {
                    *is_rec = true;
                    ms.borrow_mut().reset();
                    btn.add_css_class("kde-keyseq-recording");
                    btn.set_label("Nhấn tổ hợp phím...");
                }
            });
        }

        container.append(&button);

        if allow_clear {
            let btn_clear = Button::with_label("✕");
            btn_clear.add_css_class("kde-clear-btn");
            btn_clear.set_tooltip_text(Some("Xóa phím tắt này"));
            let val = Rc::clone(&value);
            let rec = Rc::clone(&recording);
            let ms = Rc::clone(&mod_state);
            let btn = button.clone();
            btn_clear.connect_clicked(move |_| {
                *rec.borrow_mut() = false;
                ms.borrow_mut().reset();
                *val.borrow_mut() = None;
                btn.remove_css_class("kde-keyseq-recording");
                btn.set_label(&format_shortcut_label(None));
            });
            container.append(&btn_clear);
        }

        Self {
            container,
            button,
            value,
            recording,
            mod_state,
        }
    }

    fn set_value(&self, raw: Option<&str>) {
        let normalized = raw
            .and_then(HotkeySpec::parse)
            .map(|s| s.to_config_string());
        *self.recording.borrow_mut() = false;
        self.mod_state.borrow_mut().reset();
        *self.value.borrow_mut() = normalized.clone();
        self.button.remove_css_class("kde-keyseq-recording");
        self.button
            .set_label(&format_shortcut_label(normalized.as_deref()));
    }

    fn get_value(&self) -> Option<String> {
        self.value.borrow().clone()
    }

    fn is_recording(&self) -> bool {
        *self.recording.borrow()
    }

    fn cancel_recording(&self) {
        *self.recording.borrow_mut() = false;
        self.mod_state.borrow_mut().reset();
        self.button.remove_css_class("kde-keyseq-recording");
        self.button
            .set_label(&format_shortcut_label(self.value.borrow().as_deref()));
    }

    fn on_key_pressed(&self, key: Key) -> Propagation {
        if !self.is_recording() {
            return Propagation::Proceed;
        }

        // Bare Esc cancels recording
        if key == Key::Escape {
            self.cancel_recording();
            return Propagation::Stop;
        }

        // Check if this is a modifier key
        if let Some(mod_kind) = gdk_key_to_modifier(key) {
            let mut ms = self.mod_state.borrow_mut();
            match mod_kind {
                ModKind::Ctrl => ms.ctrl = true,
                ModKind::Shift => ms.shift = true,
                ModKind::Alt => ms.alt = true,
                ModKind::Super => ms.super_key = true,
            }
            ms.update_peaks();
            self.button.set_label(&ms.preview_label());
            return Propagation::Stop;
        }

        // Non-modifier key pressed -> finalize key combination!
        if let Some(key_name) = gdk_key_to_hotkey_name(key) {
            let ms = self.mod_state.borrow();
            let spec = HotkeySpec {
                ctrl: ms.ctrl || ms.peak_ctrl,
                shift: ms.shift || ms.peak_shift,
                alt: ms.alt || ms.peak_alt,
                super_key: ms.super_key || ms.peak_super,
                key: Some(key_name.to_string()),
            };
            drop(ms);

            if spec.is_valid() {
                let cfg_str = spec.to_config_string();
                self.set_value(Some(&cfg_str));
            } else {
                self.button.set_label("Cần kèm Ctrl/Alt/Shift...");
            }
        }
        Propagation::Stop
    }

    fn on_key_released(&self, key: Key) -> Propagation {
        if !self.is_recording() {
            return Propagation::Proceed;
        }

        if let Some(mod_kind) = gdk_key_to_modifier(key) {
            let mut ms = self.mod_state.borrow_mut();
            let peak_count = ms.peak_count();
            let spec = HotkeySpec {
                ctrl: ms.peak_ctrl,
                shift: ms.peak_shift,
                alt: ms.peak_alt,
                super_key: ms.peak_super,
                key: None,
            };
            match mod_kind {
                ModKind::Ctrl => ms.ctrl = false,
                ModKind::Shift => ms.shift = false,
                ModKind::Alt => ms.alt = false,
                ModKind::Super => ms.super_key = false,
            }
            drop(ms);

            // Modifier-only chord (e.g. Ctrl+Alt, Ctrl+Shift, Alt+Shift) completes on release!
            if peak_count >= 2 && spec.is_valid() {
                let cfg_str = spec.to_config_string();
                self.set_value(Some(&cfg_str));
            } else {
                self.button.set_label("Nhấn tổ hợp phím...");
            }
            return Propagation::Stop;
        }

        Propagation::Proceed
    }
}

#[derive(Clone, Copy)]
enum ModKind {
    Ctrl,
    Shift,
    Alt,
    Super,
}

fn gdk_key_to_modifier(key: Key) -> Option<ModKind> {
    match key {
        Key::Control_L | Key::Control_R => Some(ModKind::Ctrl),
        Key::Shift_L | Key::Shift_R => Some(ModKind::Shift),
        Key::Alt_L | Key::Alt_R | Key::Meta_L | Key::Meta_R | Key::ISO_Level3_Shift => {
            Some(ModKind::Alt)
        }
        Key::Super_L | Key::Super_R => Some(ModKind::Super),
        _ => None,
    }
}

fn gdk_key_to_hotkey_name(key: Key) -> Option<&'static str> {
    if let Some(ch) = key.to_unicode() {
        return match ch {
            'a' | 'A' => Some("A"),
            'b' | 'B' => Some("B"),
            'c' | 'C' => Some("C"),
            'd' | 'D' => Some("D"),
            'e' | 'E' => Some("E"),
            'f' | 'F' => Some("F"),
            'g' | 'G' => Some("G"),
            'h' | 'H' => Some("H"),
            'i' | 'I' => Some("I"),
            'j' | 'J' => Some("J"),
            'k' | 'K' => Some("K"),
            'l' | 'L' => Some("L"),
            'm' | 'M' => Some("M"),
            'n' | 'N' => Some("N"),
            'o' | 'O' => Some("O"),
            'p' | 'P' => Some("P"),
            'q' | 'Q' => Some("Q"),
            'r' | 'R' => Some("R"),
            's' | 'S' => Some("S"),
            't' | 'T' => Some("T"),
            'u' | 'U' => Some("U"),
            'v' | 'V' => Some("V"),
            'w' | 'W' => Some("W"),
            'x' | 'X' => Some("X"),
            'y' | 'Y' => Some("Y"),
            'z' | 'Z' => Some("Z"),
            '0' | ')' => Some("0"),
            '1' | '!' => Some("1"),
            '2' | '@' => Some("2"),
            '3' | '#' => Some("3"),
            '4' | '$' => Some("4"),
            '5' | '%' => Some("5"),
            '6' | '^' => Some("6"),
            '7' | '&' => Some("7"),
            '8' | '*' => Some("8"),
            '9' | '(' => Some("9"),
            '`' | '~' => Some("Grave"),
            '-' | '_' => Some("Minus"),
            '=' | '+' => Some("Equal"),
            '[' | '{' => Some("LeftBracket"),
            ']' | '}' => Some("RightBracket"),
            '\\' | '|' => Some("Backslash"),
            ';' | ':' => Some("Semicolon"),
            '\'' | '"' => Some("Apostrophe"),
            ',' | '<' => Some("Comma"),
            '.' | '>' => Some("Period"),
            '/' | '?' => Some("Slash"),
            ' ' => Some("Space"),
            _ => None,
        };
    }

    match key {
        Key::space => Some("Space"),
        Key::Tab | Key::ISO_Left_Tab => Some("Tab"),
        Key::Return | Key::KP_Enter => Some("Enter"),
        Key::BackSpace => Some("Backspace"),
        Key::Insert => Some("Insert"),
        Key::Delete => Some("Delete"),
        Key::Home => Some("Home"),
        Key::End => Some("End"),
        Key::Page_Up => Some("PageUp"),
        Key::Page_Down => Some("PageDown"),
        Key::Pause => Some("Pause"),
        Key::F1 => Some("F1"),
        Key::F2 => Some("F2"),
        Key::F3 => Some("F3"),
        Key::F4 => Some("F4"),
        Key::F5 => Some("F5"),
        Key::F6 => Some("F6"),
        Key::F7 => Some("F7"),
        Key::F8 => Some("F8"),
        Key::F9 => Some("F9"),
        Key::F10 => Some("F10"),
        Key::F11 => Some("F11"),
        Key::F12 => Some("F12"),
        _ => None,
    }
}

fn format_shortcut_label(raw: Option<&str>) -> String {
    match raw.and_then(HotkeySpec::parse) {
        Some(spec) => spec.to_pretty_string(),
        None => "Chưa gán".into(),
    }
}

fn make_switch_row(title: &str, subtitle: &str, active: bool) -> (GtkBox, Switch) {
    let row = GtkBox::new(Orientation::Horizontal, 12);
    row.set_valign(Align::Center);

    let text_col = GtkBox::new(Orientation::Vertical, 1);
    text_col.set_hexpand(true);

    let lbl_title = Label::new(Some(title));
    lbl_title.set_halign(Align::Start);
    lbl_title.set_wrap(true);
    lbl_title.set_xalign(0.0);
    lbl_title.add_css_class("kde-row-title");

    let lbl_sub = Label::new(Some(subtitle));
    lbl_sub.set_halign(Align::Start);
    lbl_sub.set_wrap(true);
    lbl_sub.set_xalign(0.0);
    lbl_sub.add_css_class("kde-row-sub");

    text_col.append(&lbl_title);
    text_col.append(&lbl_sub);

    let sw = Switch::new();
    sw.set_active(active);
    sw.set_valign(Align::Center);

    row.append(&text_col);
    row.append(&sw);
    (row, sw)
}

fn make_widget_row<W: IsA<gtk4::Widget>>(title: &str, subtitle: &str, widget: &W) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 12);
    row.set_valign(Align::Center);

    let text_col = GtkBox::new(Orientation::Vertical, 1);
    text_col.set_hexpand(true);

    let lbl_title = Label::new(Some(title));
    lbl_title.set_halign(Align::Start);
    lbl_title.set_wrap(true);
    lbl_title.set_xalign(0.0);
    lbl_title.add_css_class("kde-row-title");

    let lbl_sub = Label::new(Some(subtitle));
    lbl_sub.set_halign(Align::Start);
    lbl_sub.set_wrap(true);
    lbl_sub.set_xalign(0.0);
    lbl_sub.add_css_class("kde-row-sub");

    text_col.append(&lbl_title);
    text_col.append(&lbl_sub);

    widget.set_valign(Align::Center);
    row.append(&text_col);
    row.append(widget);
    row
}

fn make_group() -> GtkBox {
    let g = GtkBox::new(Orientation::Vertical, 8);
    g.add_css_class("kde-group");
    g
}

fn make_page(title: &str, subtitle: &str) -> (ScrolledWindow, GtkBox) {
    let outer = GtkBox::new(Orientation::Vertical, 10);
    outer.set_margin_top(12);
    outer.set_margin_bottom(14);
    outer.set_margin_start(14);
    outer.set_margin_end(14);

    let hdr = GtkBox::new(Orientation::Vertical, 2);
    let lbl_t = Label::new(Some(title));
    lbl_t.set_halign(Align::Start);
    lbl_t.add_css_class("kde-page-title");
    let lbl_s = Label::new(Some(subtitle));
    lbl_s.set_halign(Align::Start);
    lbl_s.set_wrap(true);
    lbl_s.set_xalign(0.0);
    lbl_s.add_css_class("kde-row-sub");
    hdr.append(&lbl_t);
    hdr.append(&lbl_s);
    outer.append(&hdr);

    let scroll = ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .child(&outer)
        .build();
    (scroll, outer)
}

fn build_popup(app: &Application) {
    let (initial_cfg, daemon_online) = load_current_config();

    // Fixed compact popup dimensions (`resizable(false)` causes Hyprland, Sway, i3, and KWin
    // to automatically float & center it as a crisp KDE-style popup dialog!).
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Unikey Linux")
        .default_width(670)
        .default_height(500)
        .resizable(false)
        .build();
    window.add_css_class("kde-popup");

    let root = GtkBox::new(Orientation::Vertical, 0);

    // =========================================================================
    // TOP COMPACT KDE BREEZE HEADER STRIP
    // =========================================================================
    let header = GtkBox::new(Orientation::Horizontal, 10);
    header.add_css_class("kde-header");

    let badge = Label::new(Some(if initial_cfg.enabled { "V" } else { "E" }));
    badge.add_css_class(if initial_cfg.enabled {
        "badge-vi"
    } else {
        "badge-en"
    });

    let title_col = GtkBox::new(Orientation::Vertical, 1);
    title_col.set_hexpand(true);
    let lbl_app = Label::new(Some("Unikey Linux — Cài đặt bộ gõ"));
    lbl_app.set_halign(Align::Start);
    lbl_app.add_css_class("kde-row-title");
    let lbl_sub = Label::new(Some(if daemon_online {
        "● Daemon đang chạy • Nhấn Esc để đóng nhanh"
    } else {
        "○ Daemon chưa chạy • Thay đổi sẽ lưu vào config.toml"
    }));
    lbl_sub.set_halign(Align::Start);
    lbl_sub.add_css_class("kde-row-sub");
    title_col.append(&lbl_app);
    title_col.append(&lbl_sub);

    let lbl_mode = Label::new(Some(if initial_cfg.enabled {
        "Tiếng Việt"
    } else {
        "Tiếng Anh"
    }));
    lbl_mode.add_css_class("kde-row-sub");

    let sw_enabled = Switch::new();
    sw_enabled.set_active(initial_cfg.enabled);
    sw_enabled.set_valign(Align::Center);

    {
        let badge = badge.clone();
        let lbl_mode = lbl_mode.clone();
        sw_enabled.connect_state_set(move |_, active| {
            badge.remove_css_class("badge-vi");
            badge.remove_css_class("badge-en");
            if active {
                badge.set_text("V");
                badge.add_css_class("badge-vi");
                lbl_mode.set_text("Tiếng Việt");
            } else {
                badge.set_text("E");
                badge.add_css_class("badge-en");
                lbl_mode.set_text("Tiếng Anh");
            }
            Propagation::Proceed
        });
    }

    header.append(&badge);
    header.append(&title_col);
    header.append(&lbl_mode);
    header.append(&sw_enabled);
    root.append(&header);

    // =========================================================================
    // BODY: KDE KCM SIDEBAR + STACK
    // =========================================================================
    let body = GtkBox::new(Orientation::Horizontal, 0);
    body.set_vexpand(true);

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::Crossfade);
    stack.set_transition_duration(90);
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let sidebar = StackSidebar::new();
    sidebar.set_stack(&stack);
    sidebar.set_width_request(168);
    sidebar.add_css_class("kde-sidebar");

    body.append(&sidebar);
    body.append(&stack);

    // =========================================================================
    // PAGE 1: Kiểu gõ
    // =========================================================================
    let (scroll_im, page_im) = make_page(
        "Kiểu gõ tiếng Việt",
        "Chọn chuẩn gõ chính. Mọi chế độ đều chạy không gạch chân pre-edit.",
    );

    let grp_im = make_group();
    let rb_vni = CheckButton::with_label(
        "VNI — Phím số 1–9, 0 (1: sắc, 2: huyền, 3: hỏi, 4: ngã, 5: nặng, 6: ^, 7: ơ/ư, 8: ă, 9: đ)",
    );
    let rb_telex =
        CheckButton::with_label("Telex — Phím chữ (s/f/r/x/j, aa/ee/oo/dd/w, z xóa dấu)");
    rb_telex.set_group(Some(&rb_vni));
    let rb_simple =
        CheckButton::with_label("Simple Telex — Telex nhưng luôn tắt gõ w đầu từ thành ư");
    rb_simple.set_group(Some(&rb_vni));
    let rb_hybrid = CheckButton::with_label(
        "Hybrid (VNI + Telex) — Dùng song song cả số VNI lẫn chữ Telex (VD: tie6ngs, dduoc75)",
    );
    rb_hybrid.set_group(Some(&rb_vni));

    for rb in [&rb_vni, &rb_telex, &rb_simple, &rb_hybrid] {
        grp_im.append(rb);
    }
    match initial_cfg.input_method {
        InputMethod::Vni => rb_vni.set_active(true),
        InputMethod::Telex => rb_telex.set_active(true),
        InputMethod::SimpleTelex => rb_simple.set_active(true),
        InputMethod::Hybrid => rb_hybrid.set_active(true),
    }
    page_im.append(&grp_im);

    let grp_quick_w = make_group();
    let lbl_w_sec = Label::new(Some("PHÍM W (TELEX / HYBRID)"));
    lbl_w_sec.set_halign(Align::Start);
    lbl_w_sec.add_css_class("kde-section-title");
    grp_quick_w.append(&lbl_w_sec);

    let (row_w_begin, sw_w_begin) = make_switch_row(
        "Gõ w đầu từ / đứng riêng thành ư",
        "Tắt để gõ w, web, win, tw giữ nguyên chữ w.",
        initial_cfg.process_w_at_begin,
    );
    let (row_w_horn, sw_w_horn) = make_switch_row(
        "Dùng phím w bỏ dấu móc / trăng (aw→ă, ow→ơ, uw→ư)",
        "Tắt để giữ w thuần 100% (rất hợp khi dùng Hybrid + số 7/8).",
        initial_cfg.telex_w_horn,
    );
    grp_quick_w.append(&row_w_begin);
    grp_quick_w.append(&Separator::new(Orientation::Horizontal));
    grp_quick_w.append(&row_w_horn);
    page_im.append(&grp_quick_w);

    stack.add_titled(&scroll_im, Some("method"), "Kiểu gõ");

    // =========================================================================
    // PAGE 2: Phím tắt tùy chỉnh (KDE KKeySequenceWidget Style!)
    // =========================================================================
    let (scroll_sc, page_sc) = make_page(
        "Phím tắt tùy chỉnh",
        "Nhấn vào ô phím tắt rồi gõ bất kỳ tổ hợp nào (VD: Ctrl+Alt, Ctrl+Shift, Alt+Z, Ctrl+Space).",
    );

    let primary_init = initial_cfg.toggle_shortcuts.first().cloned();
    let secondary_init = initial_cfg.toggle_shortcuts.get(1).cloned();
    let gui_init = Some(initial_cfg.gui_shortcut.clone());

    let rec_primary = ShortcutRecorder::new(primary_init, true);
    let rec_secondary = ShortcutRecorder::new(secondary_init, true);
    let rec_gui = ShortcutRecorder::new(gui_init, true);

    // Ensure clicking one shortcut recorder cancels any other active recorder
    for (me, others) in [
        (&rec_primary, [&rec_secondary, &rec_gui]),
        (&rec_secondary, [&rec_primary, &rec_gui]),
        (&rec_gui, [&rec_primary, &rec_secondary]),
    ] {
        let o0 = others[0].clone();
        let o1 = others[1].clone();
        let me_rec = me.clone();
        me.button.connect_clicked(move |_| {
            if me_rec.is_recording() {
                if o0.is_recording() {
                    o0.cancel_recording();
                }
                if o1.is_recording() {
                    o1.cancel_recording();
                }
            }
        });
    }

    let grp_sc = make_group();
    let lbl_sc_sec = Label::new(Some("CHUYỂN TIẾNG VIỆT (V) ↔ TIẾNG ANH (E)"));
    lbl_sc_sec.set_halign(Align::Start);
    lbl_sc_sec.add_css_class("kde-section-title");
    grp_sc.append(&lbl_sc_sec);

    grp_sc.append(&make_widget_row(
        "Phím tắt chính",
        "Hỗ trợ cả tổ hợp chỉ gồm phím bổ trợ (như Ctrl+Alt) lẫn phím có ký tự (như Ctrl+Space).",
        &rec_primary.container,
    ));
    grp_sc.append(&Separator::new(Orientation::Horizontal));
    grp_sc.append(&make_widget_row(
        "Phím tắt phụ (tùy chọn)",
        "Có thể gán thêm phím thứ 2 hoặc bấm ✕ để chỉ dùng 1 phím tắt duy nhất.",
        &rec_secondary.container,
    ));
    grp_sc.append(&Separator::new(Orientation::Horizontal));

    // Quick preset chips in 2 clean rows (fits comfortably inside 670px popup width)
    let preset_wrap = GtkBox::new(Orientation::Vertical, 5);
    let lbl_pre = Label::new(Some("Gán nhanh phím chuyển chính:"));
    lbl_pre.set_halign(Align::Start);
    lbl_pre.add_css_class("kde-row-sub");
    preset_wrap.append(&lbl_pre);

    for row_presets in [
        ["Ctrl+Alt", "Ctrl+Shift", "Alt+Shift"],
        ["Alt+Z", "Ctrl+Space", "Super+Space"],
    ] {
        let preset_row = GtkBox::new(Orientation::Horizontal, 6);
        for preset in row_presets {
            let chip = Button::with_label(preset);
            chip.add_css_class("kde-preset-chip");
            let rec = rec_primary.clone();
            chip.connect_clicked(move |_| {
                rec.set_value(Some(preset));
            });
            preset_row.append(&chip);
        }
        preset_wrap.append(&preset_row);
    }
    grp_sc.append(&preset_wrap);
    page_sc.append(&grp_sc);

    let grp_sc_gui = make_group();
    let lbl_gui_sec = Label::new(Some("CỬA SỔ POPUP & CÔNG CỤ"));
    lbl_gui_sec.set_halign(Align::Start);
    lbl_gui_sec.add_css_class("kde-section-title");
    grp_sc_gui.append(&lbl_gui_sec);

    grp_sc_gui.append(&make_widget_row(
        "Mở bảng cài đặt Popup Unikey",
        "Gọi nhanh cửa sổ popup này từ bất kỳ ứng dụng nào (mặc định: Ctrl + Shift + F6).",
        &rec_gui.container,
    ));
    page_sc.append(&grp_sc_gui);

    let lbl_sc_tip = Label::new(Some(
        "Mẹo KDE: Tổ hợp chỉ gồm phím bổ trợ (Ctrl+Alt, Ctrl+Shift, Alt+Shift) chỉ kích hoạt khi bạn nhả ra mà không bấm phím thứ 3 — nên Ctrl+Alt+T hay Ctrl+Shift+C vẫn hoạt động bình thường.",
    ));
    lbl_sc_tip.set_wrap(true);
    lbl_sc_tip.set_xalign(0.0);
    lbl_sc_tip.add_css_class("kde-row-sub");
    page_sc.append(&lbl_sc_tip);

    stack.add_titled(&scroll_sc, Some("shortcuts"), "Phím tắt");

    // =========================================================================
    // PAGE 3: Tùy chọn gõ
    // =========================================================================
    let (scroll_opts, page_opts) = make_page(
        "Tùy chọn bộ gõ",
        "Tinh chỉnh bỏ dấu, chính tả, viết tắt với đ và khôi phục từ sau dấu cách.",
    );

    let grp_o1 = make_group();
    let (row_modern, sw_modern) = make_switch_row(
        "Đặt dấu kiểu mới (oà, uý)",
        "Tắt để dùng kiểu cũ (òa, úy).",
        initial_cfg.modern_tone_style,
    );
    let (row_free, sw_free) = make_switch_row(
        "Cho phép gõ tự do",
        "Đặt dấu ở bất kỳ vị trí nào trong âm tiết (VD: tieng61 → tiếng).",
        initial_cfg.free_marking,
    );
    let (row_bs_restore, sw_bs_restore) = make_switch_row(
        "Khôi phục từ khi nhấn Backspace qua dấu cách",
        "Xóa dấu cách quay lại từ trước vẫn bỏ/đổi dấu được mà không cần xóa cả từ.",
        initial_cfg.backspace_restore,
    );
    let (row_dd_abbrev, sw_dd_abbrev) = make_switch_row(
        "Hỗ trợ viết tắt với chữ đ (đc, đk, đt...)",
        "Telex: ddc → đc (dddc → ddc). VNI: d9c hoặc dc9 → đc (d99c → d9c).",
        initial_cfg.allow_dd_abbrev,
    );
    grp_o1.append(&row_modern);
    grp_o1.append(&Separator::new(Orientation::Horizontal));
    grp_o1.append(&row_free);
    grp_o1.append(&Separator::new(Orientation::Horizontal));
    grp_o1.append(&row_bs_restore);
    grp_o1.append(&Separator::new(Orientation::Horizontal));
    grp_o1.append(&row_dd_abbrev);
    page_opts.append(&grp_o1);

    let grp_o2 = make_group();
    let (row_spell, sw_spell) = make_switch_row(
        "Bật kiểm tra chính tả tiếng Việt",
        "Chặn bỏ dấu nhầm vào từ sai cấu trúc (pass123, user1, browser).",
        initial_cfg.spell_check,
    );
    let (row_restore, sw_restore) = make_switch_row(
        "Tự khôi phục phím với từ sai / tiếng Anh",
        "Hoàn tác phím gốc khi phát hiện từ tiếng Anh (window, software, config).",
        initial_cfg.auto_non_vn_restore,
    );
    let (row_macro, sw_macro) = make_switch_row(
        "Cho phép gõ tắt (Macro)",
        "Tự bung từ viết tắt trong mục Gõ tắt & Chuyển mã khi nhấn Space.",
        initial_cfg.macro_enabled,
    );
    grp_o2.append(&row_spell);
    grp_o2.append(&Separator::new(Orientation::Horizontal));
    grp_o2.append(&row_restore);
    grp_o2.append(&Separator::new(Orientation::Horizontal));
    grp_o2.append(&row_macro);
    page_opts.append(&grp_o2);

    stack.add_titled(&scroll_opts, Some("options"), "Tùy chọn gõ");

    // =========================================================================
    // PAGE 4: Ứng dụng & Độ trễ
    // =========================================================================
    let (scroll_apps, page_apps) = make_page(
        "Ứng dụng & Độ trễ",
        "Smart Switch nhớ V/E theo cửa sổ, sửa thanh địa chỉ trình duyệt và tinh chỉnh tốc độ.",
    );

    let grp_apps = make_group();
    let (row_smart, sw_smart) = make_switch_row(
        "Nhớ trạng thái V/E theo cửa sổ (Smart Switch)",
        "Hỗ trợ Hyprland IPC và Xorg _NET_ACTIVE_WINDOW.",
        initial_cfg.smart_switch,
    );
    let dd_omni = DropDown::new(
        Some(StringList::new(&[
            "Tắt (Mượt nhất cho web app)",
            "Tự động (chỉ trình duyệt)",
            "Luôn bật (dấu chấm)",
            "Luôn bật (dấu cách)",
        ])),
        None::<gtk4::Expression>,
    );
    dd_omni.set_selected(match initial_cfg.omnibox_fix {
        OmniboxFix::Off => 0,
        OmniboxFix::Auto => 1,
        OmniboxFix::Dot => 2,
        OmniboxFix::Space => 3,
    });
    grp_apps.append(&row_smart);
    grp_apps.append(&Separator::new(Orientation::Horizontal));
    grp_apps.append(&make_widget_row(
        "Sửa thanh địa chỉ trình duyệt",
        "Tránh thanh URL Chrome/Firefox ăn mất Backspace đầu khi có gợi ý autocomplete.",
        &dd_omni,
    ));
    page_apps.append(&grp_apps);

    let grp_en = make_group();
    let lbl_en = Label::new(Some(
        "Ứng dụng mặc định Tiếng Anh (mỗi dòng 1 window class, VD: kitty, code):",
    ));
    lbl_en.set_halign(Align::Start);
    lbl_en.add_css_class("kde-row-title");
    let en_apps_view = TextView::new();
    en_apps_view.set_monospace(true);
    en_apps_view
        .buffer()
        .set_text(&initial_cfg.english_apps.join("\n"));
    let sc_en = ScrolledWindow::builder()
        .min_content_height(64)
        .child(&en_apps_view)
        .build();
    grp_en.append(&lbl_en);
    grp_en.append(&sc_en);
    page_apps.append(&grp_en);

    let grp_time = make_group();
    let spin_gap = SpinButton::new(
        Some(&Adjustment::new(
            initial_cfg.min_replace_gap_ms as f64,
            0.0,
            200.0,
            5.0,
            10.0,
            0.0,
        )),
        1.0,
        0,
    );
    let spin_key_delay = SpinButton::new(
        Some(&Adjustment::new(
            initial_cfg.key_delay_us as f64,
            0.0,
            5000.0,
            50.0,
            250.0,
            0.0,
        )),
        1.0,
        0,
    );
    grp_time.append(&make_widget_row(
        "Giãn cách giữa 2 lần đổi dấu liên tiếp (ms)",
        "Chống rớt ký tự khi gõ nhanh 2 dấu liền (VD: 'tiếng'). Mặc định: 50 ms.",
        &spin_gap,
    ));
    grp_time.append(&Separator::new(Orientation::Horizontal));
    grp_time.append(&make_widget_row(
        "Độ trễ giữa từng phím tổng hợp (µs)",
        "Tăng nhẹ (500 µs) nếu app Electron/XWayland bị mất phím. Mặc định: 250 µs.",
        &spin_key_delay,
    ));
    page_apps.append(&grp_time);

    stack.add_titled(&scroll_apps, Some("apps"), "Ứng dụng & Độ trễ");

    // =========================================================================
    // PAGE 5: Gõ tắt & Chuyển mã
    // =========================================================================
    let (scroll_tools, page_tools) = make_page(
        "Gõ tắt & Chuyển mã",
        "Chỉnh bảng gõ tắt (từ_tắt = nội dung) và chuyển mã Clipboard Unicode ↔ TCVN3 ↔ VNI.",
    );

    let grp_macro = make_group();
    let lbl_m = Label::new(Some("BẢNG GÕ TẮT (VD: vn = việt nam)"));
    lbl_m.set_halign(Align::Start);
    lbl_m.add_css_class("kde-section-title");
    let macro_view = TextView::new();
    macro_view.set_monospace(true);
    let initial_macro_text: String = initial_cfg
        .macros
        .iter()
        .map(|(k, v)| format!("{k} = {v}"))
        .collect::<Vec<_>>()
        .join("\n");
    macro_view.buffer().set_text(&initial_macro_text);
    let sc_macro = ScrolledWindow::builder()
        .min_content_height(105)
        .child(&macro_view)
        .build();
    grp_macro.append(&lbl_m);
    grp_macro.append(&sc_macro);
    page_tools.append(&grp_macro);

    let grp_conv = make_group();
    let lbl_c = Label::new(Some("CHUYỂN MÃ CLIPBOARD (WAYLAND / XORG)"));
    lbl_c.set_halign(Align::Start);
    lbl_c.add_css_class("kde-section-title");
    grp_conv.append(&lbl_c);

    let conv_row = GtkBox::new(Orientation::Horizontal, 8);
    let dd_from = DropDown::new(
        Some(StringList::new(&["TCVN3 (ABC)", "VNI Windows", "Unicode"])),
        None::<gtk4::Expression>,
    );
    dd_from.set_selected(0);
    dd_from.set_hexpand(true);
    let lbl_arrow = Label::new(Some("→"));
    let dd_to = DropDown::new(
        Some(StringList::new(&["Unicode", "TCVN3 (ABC)", "VNI Windows"])),
        None::<gtk4::Expression>,
    );
    dd_to.set_selected(0);
    dd_to.set_hexpand(true);
    conv_row.append(&dd_from);
    conv_row.append(&lbl_arrow);
    conv_row.append(&dd_to);
    grp_conv.append(&conv_row);

    let (row_strip, sw_strip_tone) = make_switch_row(
        "Loại bỏ dấu tiếng Việt",
        "Chuyển 'Tiếng Việt' → 'Tieng Viet'.",
        false,
    );
    grp_conv.append(&row_strip);

    let btn_convert_clip = Button::with_label("Chuyển mã Clipboard ngay");
    btn_convert_clip.add_css_class("kde-apply-btn");
    let lbl_tool_status = Label::new(Some(""));
    lbl_tool_status.set_halign(Align::Start);
    lbl_tool_status.add_css_class("kde-row-sub");

    {
        let dd_from = dd_from.clone();
        let dd_to = dd_to.clone();
        let sw_strip = sw_strip_tone.clone();
        let lbl_st = lbl_tool_status.clone();
        btn_convert_clip.connect_clicked(move |_| {
            let from = dropdown_to_charset(dd_from.selected(), true);
            let to = dropdown_to_charset(dd_to.selected(), false);
            match convert_clipboard_local(from, to, sw_strip.is_active()) {
                Ok(n) => lbl_st.set_text(&format!(
                    "Đã chuyển clipboard: {} → {} ({n} ký tự)",
                    from.display_name(),
                    to.display_name()
                )),
                Err(e) => lbl_st.set_text(&format!("Lỗi: {e}")),
            }
        });
    }
    grp_conv.append(&btn_convert_clip);
    grp_conv.append(&lbl_tool_status);
    page_tools.append(&grp_conv);

    stack.add_titled(&scroll_tools, Some("tools"), "Gõ tắt & Chuyển mã");

    // =========================================================================
    // WINDOW-LEVEL KEY CONTROLLER (Shortcut Recorder Capture + Esc to close Popup!)
    // =========================================================================
    let key_ctrl = EventControllerKey::new();
    key_ctrl.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let recorders = [rec_primary.clone(), rec_secondary.clone(), rec_gui.clone()];
        let win = window.clone();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            for r in &recorders {
                if r.is_recording() {
                    return r.on_key_pressed(key);
                }
            }
            if key == Key::Escape {
                win.close();
                return Propagation::Stop;
            }
            Propagation::Proceed
        });
    }
    {
        let recorders = [rec_primary.clone(), rec_secondary.clone(), rec_gui.clone()];
        key_ctrl.connect_key_released(move |_, key, _, _| {
            for r in &recorders {
                if r.is_recording() {
                    let _ = r.on_key_released(key);
                    return;
                }
            }
        });
    }
    window.add_controller(key_ctrl);

    // =========================================================================
    // BOTTOM KDE DIALOG BUTTON BOX (Mặc định | Áp dụng | OK | Hủy)
    // =========================================================================
    let footer = GtkBox::new(Orientation::Horizontal, 6);
    footer.add_css_class("kde-footer");

    let btn_defaults = Button::with_label("Mặc định");
    btn_defaults.add_css_class("kde-btn");

    let lbl_feedback = Label::new(Some(""));
    lbl_feedback.set_hexpand(true);
    lbl_feedback.set_halign(Align::Start);
    lbl_feedback.set_margin_start(6);
    lbl_feedback.add_css_class("kde-row-sub");

    let btn_apply = Button::with_label("Áp dụng");
    btn_apply.add_css_class("kde-apply-btn");
    let btn_ok = Button::with_label("OK");
    btn_ok.add_css_class("kde-btn");
    let btn_cancel = Button::with_label("Hủy");
    btn_cancel.add_css_class("kde-btn");

    let collect_and_apply = {
        let base_cfg = initial_cfg.clone();
        let sw_enabled = sw_enabled.clone();
        let rb_vni = rb_vni.clone();
        let rb_telex = rb_telex.clone();
        let rb_simple = rb_simple.clone();
        let rec_primary = rec_primary.clone();
        let rec_secondary = rec_secondary.clone();
        let rec_gui = rec_gui.clone();
        let dd_omni = dd_omni.clone();
        let sw_modern = sw_modern.clone();
        let sw_free = sw_free.clone();
        let sw_spell = sw_spell.clone();
        let sw_restore = sw_restore.clone();
        let sw_bs_restore = sw_bs_restore.clone();
        let sw_dd_abbrev = sw_dd_abbrev.clone();
        let sw_w_begin = sw_w_begin.clone();
        let sw_w_horn = sw_w_horn.clone();
        let sw_macro = sw_macro.clone();
        let sw_smart = sw_smart.clone();
        let en_apps_view = en_apps_view.clone();
        let spin_gap = spin_gap.clone();
        let spin_key_delay = spin_key_delay.clone();
        let macro_view = macro_view.clone();
        let lbl_feedback = lbl_feedback.clone();

        move || -> bool {
            let mut cfg = base_cfg.clone();
            cfg.enabled = sw_enabled.is_active();
            cfg.input_method = if rb_vni.is_active() {
                InputMethod::Vni
            } else if rb_telex.is_active() {
                InputMethod::Telex
            } else if rb_simple.is_active() {
                InputMethod::SimpleTelex
            } else {
                InputMethod::Hybrid
            };

            let mut shortcuts = Vec::new();
            if let Some(p) = rec_primary.get_value() {
                shortcuts.push(p);
            }
            if let Some(s) = rec_secondary.get_value()
                && !shortcuts.contains(&s)
            {
                shortcuts.push(s);
            }
            cfg.toggle_shortcuts = shortcuts;
            cfg.gui_shortcut = rec_gui.get_value().unwrap_or_default();

            cfg.omnibox_fix = match dd_omni.selected() {
                0 => OmniboxFix::Off,
                1 => OmniboxFix::Auto,
                2 => OmniboxFix::Dot,
                _ => OmniboxFix::Space,
            };
            cfg.modern_tone_style = sw_modern.is_active();
            cfg.free_marking = sw_free.is_active();
            cfg.spell_check = sw_spell.is_active();
            cfg.auto_non_vn_restore = sw_restore.is_active();
            cfg.backspace_restore = sw_bs_restore.is_active();
            cfg.allow_dd_abbrev = sw_dd_abbrev.is_active();
            cfg.process_w_at_begin = sw_w_begin.is_active();
            cfg.telex_w_horn = sw_w_horn.is_active();
            cfg.macro_enabled = sw_macro.is_active();
            cfg.smart_switch = sw_smart.is_active();
            cfg.min_replace_gap_ms = spin_gap.value() as u64;
            cfg.key_delay_us = spin_key_delay.value() as u64;

            let en_buf = en_apps_view.buffer();
            let en_raw = en_buf.text(&en_buf.start_iter(), &en_buf.end_iter(), false);
            cfg.english_apps = en_raw
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(ToString::to_string)
                .collect();

            let m_buf = macro_view.buffer();
            let m_raw = m_buf.text(&m_buf.start_iter(), &m_buf.end_iter(), false);
            let mut macros = BTreeMap::new();
            for line in m_raw.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = line.split_once('=') {
                    let key = k.trim();
                    let val = v.trim();
                    if !key.is_empty() && !val.is_empty() {
                        macros.insert(key.to_string(), val.to_string());
                    }
                }
            }
            cfg.macros = macros;

            let saved = cfg.save();
            match send_ipc(&IpcRequest::UpdateConfig { config: cfg }) {
                Ok(_) => {
                    lbl_feedback.set_text("Đã áp dụng ngay lên daemon!");
                    true
                }
                Err(_) => match saved {
                    Ok(_) => {
                        lbl_feedback.set_text("Đã lưu config.toml (daemon chưa chạy)");
                        true
                    }
                    Err(e) => {
                        lbl_feedback.set_text(&format!("Lỗi lưu: {e}"));
                        false
                    }
                },
            }
        }
    };

    {
        let apply = collect_and_apply.clone();
        btn_apply.connect_clicked(move |_| {
            apply();
        });
    }

    {
        let apply = collect_and_apply.clone();
        let win = window.clone();
        btn_ok.connect_clicked(move |_| {
            if apply() {
                win.close();
            }
        });
    }

    {
        let lbl_fb = lbl_feedback.clone();
        let rec_primary = rec_primary.clone();
        let rec_secondary = rec_secondary.clone();
        let rec_gui = rec_gui.clone();
        btn_defaults.connect_clicked(move |_| {
            let def = Config::default();
            sw_enabled.set_active(def.enabled);
            rb_vni.set_active(true);
            rec_primary.set_value(def.toggle_shortcuts.first().map(String::as_str));
            rec_secondary.set_value(def.toggle_shortcuts.get(1).map(String::as_str));
            rec_gui.set_value(Some(def.gui_shortcut.as_str()));
            dd_omni.set_selected(0);
            sw_modern.set_active(def.modern_tone_style);
            sw_free.set_active(def.free_marking);
            sw_spell.set_active(def.spell_check);
            sw_restore.set_active(def.auto_non_vn_restore);
            sw_bs_restore.set_active(def.backspace_restore);
            sw_dd_abbrev.set_active(def.allow_dd_abbrev);
            sw_w_begin.set_active(def.process_w_at_begin);
            sw_w_horn.set_active(def.telex_w_horn);
            sw_macro.set_active(def.macro_enabled);
            sw_smart.set_active(def.smart_switch);
            spin_gap.set_value(def.min_replace_gap_ms as f64);
            spin_key_delay.set_value(def.key_delay_us as f64);
            en_apps_view.buffer().set_text("");
            lbl_fb.set_text("Đã khôi phục mặc định — bấm Áp dụng để lưu.");
        });
    }

    {
        let win = window.clone();
        btn_cancel.connect_clicked(move |_| win.close());
    }

    footer.append(&btn_defaults);
    footer.append(&lbl_feedback);
    footer.append(&btn_apply);
    footer.append(&btn_ok);
    footer.append(&btn_cancel);

    root.append(&body);
    root.append(&footer);

    window.set_child(Some(&root));
    window.present();
}

fn dropdown_to_charset(idx: u32, is_from: bool) -> Charset {
    if is_from {
        match idx {
            0 => Charset::Tcvn3,
            1 => Charset::VniWindows,
            _ => Charset::Unicode,
        }
    } else {
        match idx {
            0 => Charset::Unicode,
            1 => Charset::Tcvn3,
            _ => Charset::VniWindows,
        }
    }
}

fn convert_clipboard_local(from: Charset, to: Charset, strip_tone: bool) -> Result<usize, String> {
    let is_wayland = std::env::var("WAYLAND_DISPLAY")
        .ok()
        .is_some_and(|v| !v.is_empty());

    let original = if is_wayland {
        let paste = Command::new("wl-paste")
            .arg("--no-newline")
            .output()
            .map_err(|e| format!("Không chạy được wl-paste (cài wl-clipboard): {e}"))?;
        if !paste.status.success() {
            return Err(String::from_utf8_lossy(&paste.stderr).trim().to_string());
        }
        String::from_utf8_lossy(&paste.stdout).into_owned()
    } else if let Ok(out) = Command::new("xclip")
        .args(["-o", "-selection", "clipboard"])
        .output()
        && out.status.success()
    {
        String::from_utf8_lossy(&out.stdout).into_owned()
    } else if let Ok(out) = Command::new("xsel").args(["-ob"]).output()
        && out.status.success()
    {
        String::from_utf8_lossy(&out.stdout).into_owned()
    } else {
        return Err("Không đọc được clipboard Xorg (hãy cài xclip hoặc xsel)".into());
    };

    let converted = convert_text(
        &original,
        from,
        to,
        ConvertOptions {
            strip_tone,
            ..Default::default()
        },
    );

    if is_wayland {
        let mut copy = Command::new("wl-copy")
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Không chạy được wl-copy: {e}"))?;
        if let Some(mut stdin) = copy.stdin.take() {
            stdin
                .write_all(converted.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        let st = copy.wait().map_err(|e| e.to_string())?;
        if !st.success() {
            return Err(format!("wl-copy lỗi: {st}"));
        }
        return Ok(converted.chars().count());
    }

    for (bin, args) in [
        ("xclip", &["-i", "-selection", "clipboard"][..]),
        ("xsel", &["-ib"][..]),
    ] {
        if let Ok(mut child) = Command::new(bin).args(args).stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(converted.as_bytes());
            }
            if child.wait().is_ok_and(|s| s.success()) {
                return Ok(converted.chars().count());
            }
        }
    }
    Err("Không ghi được clipboard Xorg (hãy cài xclip hoặc xsel)".into())
}
