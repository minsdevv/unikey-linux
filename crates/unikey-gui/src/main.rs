use gtk4::gdk::{Display, Key};
use gtk4::glib::Propagation;
use gtk4::pango::WrapMode;
use gtk4::prelude::*;
use gtk4::{
    Adjustment, Align, Application, ApplicationWindow, Box as GtkBox, Button, CheckButton,
    CssProvider, DropDown, Entry, EventControllerKey, GestureClick, Image, Label, ListBox,
    ListBoxRow, Orientation, PolicyType, ScrolledWindow, SelectionMode, Separator, SpinButton,
    Stack, StackTransitionType, StringList, Switch, TextView,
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

/// Authentic KDE Plasma 6 System Settings (Breeze Dark / Kirigami) popup stylesheet.
/// Uses `STYLE_PROVIDER_PRIORITY_USER` to override GNOME/Adwaita pill radii cleanly.
const KDE_PLASMA6_CSS: &str = r#"
window.kde-plasma-popup {
    background-color: #1f2228;
    color: #eff0f1;
}
.kde-sidebar-panel {
    background-color: #17191e;
    border-right: 1px solid #2b2f38;
}
.kde-sidebar-search-bar {
    border-bottom: 1px solid #2b2f38;
    padding: 9px 9px;
}
entry.kde-search-entry {
    background-image: none;
    background-color: #131519;
    color: #eff0f1;
    border: 1px solid #353b47;
    border-radius: 5px;
    min-height: 28px;
    padding: 0px 8px;
    font-size: 12.5px;
    box-shadow: none;
    outline: none;
}
entry.kde-search-entry:focus-within {
    border-color: #5ea5e6;
    box-shadow: 0 0 0 1px rgba(94, 165, 230, 0.35);
}
.kde-cat-row {
    margin-top: 10px;
    margin-bottom: 4px;
    margin-left: 10px;
    margin-right: 10px;
}
.kde-cat-label {
    color: #8f96a3;
    font-size: 11.5px;
    font-weight: 500;
}
.kde-cat-line {
    background-color: #2b2f38;
    min-height: 1px;
}
.kde-nav-list {
    background: transparent;
    padding: 0px 6px;
}
.kde-nav-list row {
    background: transparent;
    border-radius: 4px;
    padding: 6px 8px;
    margin: 1px 0px;
    min-height: 28px;
    color: #e4e6eb;
    font-size: 13px;
}
.kde-nav-list row:hover {
    background-color: rgba(255, 255, 255, 0.05);
}
.kde-nav-list row:selected {
    background-color: #293545;
    color: #ffffff;
    box-shadow: inset 2px 0 0 0 #3daee9;
}
.kde-sidebar-toggle-row {
    padding: 5px 12px 5px 14px;
    min-height: 30px;
}
.kde-sidebar-toggle-label {
    color: #e4e6eb;
    font-size: 13px;
}
.kde-sidebar-status-bar {
    border-top: 1px solid #262a33;
    padding: 7px 12px;
}
.kde-status-online {
    color: #8f96a3;
    font-size: 11.5px;
}
.kde-status-dot-on {
    color: #3ddc84;
    font-size: 10px;
}
.kde-status-dot-off {
    color: #f0ad4e;
    font-size: 10px;
}
.kde-content-pane {
    background-color: #1f2228;
}
.kde-page-header {
    background-color: #1f2228;
    border-bottom: 1px solid #2b2f38;
    padding: 8px 16px;
    min-height: 30px;
}
.kde-page-title {
    color: #f4f5f6;
    font-size: 14.5px;
    font-weight: 700;
}
.kde-page-sub {
    color: #939aa6;
    font-size: 11.5px;
}
.kde-section-heading {
    color: #8f96a3;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.4px;
    margin-top: 2px;
}
.kde-form-card {
    background-color: #252931;
    border: 1px solid #313642;
    border-radius: 5px;
    padding: 10px 12px;
}
.kde-form-sep {
    background-color: #313642;
    min-height: 1px;
}
.kde-row-title {
    color: #eff0f1;
    font-weight: 600;
    font-size: 13px;
}
.kde-row-sub {
    color: #989fab;
    font-size: 11.5px;
}
.kde-radio-row {
    padding: 3px 2px;
}
checkbutton radio {
    background-image: none;
    background-color: #1a1d23;
    border: 1px solid #5e6675;
    min-width: 15px;
    min-height: 15px;
    box-shadow: none;
}
checkbutton radio:checked {
    background-color: #3daee9;
    border-color: #3daee9;
    color: #ffffff;
}
switch {
    background-image: none;
    border-radius: 10px;
    min-width: 34px;
    min-height: 18px;
    padding: 0px;
    background-color: #191c22;
    border: 1px solid #58606e;
    box-shadow: none;
}
switch:checked {
    background-color: #2977b3;
    border-color: #3daee9;
}
switch slider {
    background-image: none;
    border-radius: 8px;
    min-width: 14px;
    min-height: 14px;
    margin: 1px;
    outline: none;
    background-color: #2f3540;
    border: 1px solid #7d8696;
    box-shadow: none;
}
switch:checked slider {
    background-color: #eff0f1;
    border-color: #ffffff;
    margin: 1px;
    outline: none;
}
window.kde-plasma-popup button {
    border-radius: 4px;
    box-shadow: none;
}
dropdown > button {
    background-image: none;
    background-color: #2b303a;
    color: #eff0f1;
    border: 1px solid #3d4352;
    border-radius: 4px;
    padding: 3px 10px;
    min-height: 26px;
    font-size: 12.5px;
    box-shadow: none;
}
dropdown > button:hover {
    background-color: #333945;
    border-color: #535c6e;
}
spinbutton {
    background-color: #1b1e24;
    color: #eff0f1;
    border: 1px solid #3d4352;
    border-radius: 4px;
    min-height: 26px;
    box-shadow: none;
}
spinbutton button {
    background-image: none;
    border-radius: 3px;
    box-shadow: none;
}
button.kde-btn {
    background-image: none;
    background-color: #2b303a;
    color: #eff0f1;
    border: 1px solid #3d4352;
    border-radius: 4px;
    padding: 4px 12px;
    min-height: 26px;
    font-size: 12.5px;
    box-shadow: none;
}
button.kde-btn:hover {
    background-color: #343a46;
    border-color: #4f586b;
}
button.kde-primary-btn {
    background-image: none;
    background-color: #2974ab;
    color: #ffffff;
    border: 1px solid #3daee9;
    border-radius: 4px;
    padding: 4px 14px;
    min-height: 26px;
    font-weight: 600;
    font-size: 12.5px;
    box-shadow: none;
}
button.kde-primary-btn:hover {
    background-color: #3187c6;
}
button.kde-keyseq-btn {
    background-image: none;
    background-color: #1a1d24;
    color: #eff0f1;
    border: 1px solid #3d4454;
    border-radius: 4px;
    padding: 4px 10px;
    min-width: 136px;
    min-height: 26px;
    font-family: monospace;
    font-weight: 600;
    font-size: 12px;
    box-shadow: none;
}
button.kde-keyseq-btn:hover {
    border-color: #3daee9;
}
button.kde-keyseq-recording {
    background-color: rgba(61, 174, 233, 0.18);
    border-color: #3daee9;
    color: #6cc7f5;
}
button.kde-chip {
    background-image: none;
    background-color: #1f232b;
    color: #d5d9e0;
    border: 1px solid #363c49;
    border-radius: 4px;
    padding: 2px 8px;
    min-height: 22px;
    font-family: monospace;
    font-size: 11.5px;
    box-shadow: none;
}
button.kde-chip:hover {
    border-color: #3daee9;
    background-color: rgba(61, 174, 233, 0.14);
    color: #ffffff;
}
button.kde-clear-btn {
    background-image: none;
    background-color: #252932;
    color: #b4bac6;
    border: 1px solid #3a404e;
    border-radius: 4px;
    padding: 2px 7px;
    min-width: 26px;
    min-height: 26px;
    box-shadow: none;
}
button.kde-clear-btn:hover {
    border-color: #da4453;
    color: #ff7b88;
}
textview, textview text {
    background-color: #1a1d23;
    color: #eff0f1;
    font-size: 12.5px;
}
scrolledwindow.kde-text-frame {
    border: 1px solid #353b48;
    border-radius: 4px;
}
.kde-footer {
    background-color: #1a1d23;
    border-top: 1px solid #2b2f38;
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
    provider.load_from_data(KDE_PLASMA6_CSS);
    if let Some(display) = Display::default() {
        // Priority USER + 1 cleanly overrides ~/.config/gtk-4.0/gtk.css pill rules (e.g. adw-gtk3/Material You)
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_USER + 1,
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
        if key == Key::Escape {
            self.cancel_recording();
            return Propagation::Stop;
        }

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

/// Build a wrapped 2-line radio row (so long descriptions NEVER overflow or clip horizontally!).
/// Clicking anywhere on the row selects the radio button.
fn make_radio_option(
    title: &str,
    subtitle: &str,
    group_with: Option<&CheckButton>,
) -> (GtkBox, CheckButton) {
    let row = GtkBox::new(Orientation::Horizontal, 10);
    row.add_css_class("kde-radio-row");
    row.set_hexpand(true);
    row.set_valign(Align::Center);

    let rb = CheckButton::new();
    rb.set_valign(Align::Start);
    rb.set_margin_top(2);
    if let Some(g) = group_with {
        rb.set_group(Some(g));
    }

    let text_col = GtkBox::new(Orientation::Vertical, 1);
    text_col.set_hexpand(true);

    let lbl_t = Label::new(Some(title));
    lbl_t.set_halign(Align::Start);
    lbl_t.set_xalign(0.0);
    lbl_t.set_wrap(true);
    lbl_t.set_wrap_mode(WrapMode::WordChar);
    lbl_t.add_css_class("kde-row-title");

    let lbl_s = Label::new(Some(subtitle));
    lbl_s.set_halign(Align::Start);
    lbl_s.set_xalign(0.0);
    lbl_s.set_wrap(true);
    lbl_s.set_wrap_mode(WrapMode::WordChar);
    lbl_s.add_css_class("kde-row-sub");

    text_col.append(&lbl_t);
    text_col.append(&lbl_s);

    let click = GestureClick::new();
    {
        let rb_ref = rb.clone();
        click.connect_released(move |_, _, _, _| {
            rb_ref.set_active(true);
        });
    }
    text_col.add_controller(click);

    row.append(&rb);
    row.append(&text_col);
    (row, rb)
}

fn make_switch_row(title: &str, subtitle: &str, active: bool) -> (GtkBox, Switch) {
    let row = GtkBox::new(Orientation::Horizontal, 14);
    row.set_valign(Align::Center);
    row.set_hexpand(true);

    let text_col = GtkBox::new(Orientation::Vertical, 1);
    text_col.set_hexpand(true);

    let lbl_title = Label::new(Some(title));
    lbl_title.set_halign(Align::Start);
    lbl_title.set_wrap(true);
    lbl_title.set_wrap_mode(WrapMode::WordChar);
    lbl_title.set_xalign(0.0);
    lbl_title.add_css_class("kde-row-title");

    let lbl_sub = Label::new(Some(subtitle));
    lbl_sub.set_halign(Align::Start);
    lbl_sub.set_wrap(true);
    lbl_sub.set_wrap_mode(WrapMode::WordChar);
    lbl_sub.set_xalign(0.0);
    lbl_sub.add_css_class("kde-row-sub");

    text_col.append(&lbl_title);
    text_col.append(&lbl_sub);

    let sw = Switch::new();
    sw.set_active(active);
    sw.set_valign(Align::Center);
    sw.set_halign(Align::End);

    row.append(&text_col);
    row.append(&sw);
    (row, sw)
}

fn make_widget_row<W: IsA<gtk4::Widget>>(title: &str, subtitle: &str, widget: &W) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 14);
    row.set_valign(Align::Center);
    row.set_hexpand(true);

    let text_col = GtkBox::new(Orientation::Vertical, 1);
    text_col.set_hexpand(true);

    let lbl_title = Label::new(Some(title));
    lbl_title.set_halign(Align::Start);
    lbl_title.set_wrap(true);
    lbl_title.set_wrap_mode(WrapMode::WordChar);
    lbl_title.set_xalign(0.0);
    lbl_title.add_css_class("kde-row-title");

    let lbl_sub = Label::new(Some(subtitle));
    lbl_sub.set_halign(Align::Start);
    lbl_sub.set_wrap(true);
    lbl_sub.set_wrap_mode(WrapMode::WordChar);
    lbl_sub.set_xalign(0.0);
    lbl_sub.add_css_class("kde-row-sub");

    text_col.append(&lbl_title);
    text_col.append(&lbl_sub);

    widget.set_valign(Align::Center);
    widget.set_halign(Align::End);
    row.append(&text_col);
    row.append(widget);
    row
}

fn make_form_card() -> GtkBox {
    let g = GtkBox::new(Orientation::Vertical, 8);
    g.add_css_class("kde-form-card");
    g
}

fn make_sep() -> Separator {
    let s = Separator::new(Orientation::Horizontal);
    s.add_css_class("kde-form-sep");
    s
}

/// Build a Plasma 6 System Settings page: crisp top header strip + vertically-only scrolled body.
fn make_plasma_page(title: &str, subtitle: &str) -> (GtkBox, GtkBox) {
    let wrapper = GtkBox::new(Orientation::Vertical, 0);
    wrapper.add_css_class("kde-content-pane");
    wrapper.set_hexpand(true);
    wrapper.set_vexpand(true);

    let hdr = GtkBox::new(Orientation::Vertical, 2);
    hdr.add_css_class("kde-page-header");
    let lbl_t = Label::new(Some(title));
    lbl_t.set_halign(Align::Start);
    lbl_t.add_css_class("kde-page-title");
    let lbl_s = Label::new(Some(subtitle));
    lbl_s.set_halign(Align::Start);
    lbl_s.set_wrap(true);
    lbl_s.set_xalign(0.0);
    lbl_s.add_css_class("kde-page-sub");
    hdr.append(&lbl_t);
    hdr.append(&lbl_s);
    wrapper.append(&hdr);

    let content = GtkBox::new(Orientation::Vertical, 10);
    content.set_margin_top(12);
    content.set_margin_bottom(14);
    content.set_margin_start(16);
    content.set_margin_end(16);

    let scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .hexpand(true)
        .vexpand(true)
        .child(&content)
        .build();
    wrapper.append(&scroll);

    (wrapper, content)
}

fn make_sidebar_nav_row(icon_name: &str, label_text: &str, page_id: &str) -> ListBoxRow {
    let row = ListBoxRow::new();
    row.set_widget_name(page_id);

    let hbox = GtkBox::new(Orientation::Horizontal, 9);
    let icon = Image::from_icon_name(icon_name);
    icon.set_pixel_size(16);
    let lbl = Label::new(Some(label_text));
    lbl.set_halign(Align::Start);
    lbl.set_xalign(0.0);
    lbl.set_hexpand(true);

    hbox.append(&icon);
    hbox.append(&lbl);
    row.set_child(Some(&hbox));
    row
}

/// Kirigami Plasma 6 section header: muted label + inline extending hairline rule.
fn make_sidebar_category(title: &str) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    row.add_css_class("kde-cat-row");

    let lbl = Label::new(Some(title));
    lbl.set_halign(Align::Start);
    lbl.add_css_class("kde-cat-label");

    let line = Separator::new(Orientation::Horizontal);
    line.set_hexpand(true);
    line.set_valign(Align::Center);
    line.add_css_class("kde-cat-line");

    row.append(&lbl);
    row.append(&line);
    row
}

fn build_popup(app: &Application) {
    let (initial_cfg, daemon_online) = load_current_config();

    // Compact floating popup (resizable=false -> Hyprland/Sway/i3/KWin automatically float & center it).
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Cấu hình Unikey Linux")
        .default_width(780)
        .default_height(520)
        .resizable(false)
        .build();
    window.add_css_class("kde-plasma-popup");

    let root = GtkBox::new(Orientation::Vertical, 0);
    let main_split = GtkBox::new(Orientation::Horizontal, 0);
    main_split.set_vexpand(true);

    // =========================================================================
    // LEFT SIDEBAR — KDE Plasma 6 System Settings style (no logo badge!)
    // Top Search bar + Kirigami `Category ───` headers + full-color icons
    // + inline 1-line `Tiếng Việt [switch]` (matching `Bluetooth [switch]`)
    // =========================================================================
    let sidebar = GtkBox::new(Orientation::Vertical, 0);
    sidebar.set_width_request(218);
    sidebar.add_css_class("kde-sidebar-panel");

    let search_bar = GtkBox::new(Orientation::Horizontal, 0);
    search_bar.add_css_class("kde-sidebar-search-bar");
    let search_entry = Entry::new();
    search_entry.set_placeholder_text(Some("Search..."));
    search_entry.set_icon_from_icon_name(
        gtk4::EntryIconPosition::Primary,
        Some("system-search-symbolic"),
    );
    search_entry.add_css_class("kde-search-entry");
    search_entry.set_hexpand(true);
    search_bar.append(&search_entry);
    sidebar.append(&search_bar);

    // Grouped Navigation Lists (Plasma 6 System Settings style)
    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::Crossfade);
    stack.set_transition_duration(80);
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    // Category 1: Bộ gõ (just like `Input & Output` in Plasma 6)
    sidebar.append(&make_sidebar_category("Bộ gõ"));
    let list_input = ListBox::new();
    list_input.add_css_class("kde-nav-list");
    list_input.set_selection_mode(SelectionMode::Single);
    let row_nav_method = make_sidebar_nav_row("input-keyboard", "Kiểu gõ", "method");
    let row_nav_shortcuts = make_sidebar_nav_row(
        "preferences-desktop-keyboard-shortcuts",
        "Phím tắt",
        "shortcuts",
    );
    let row_nav_options = make_sidebar_nav_row("preferences-system", "Tùy chọn gõ", "options");
    list_input.append(&row_nav_method);
    list_input.append(&row_nav_shortcuts);
    list_input.append(&row_nav_options);
    sidebar.append(&list_input);

    // Category 2: Trạng thái — inline 1-line toggle (identical to `Connected Devices -> Bluetooth [switch]`)
    sidebar.append(&make_sidebar_category("Trạng thái"));
    let toggle_row = GtkBox::new(Orientation::Horizontal, 9);
    toggle_row.add_css_class("kde-sidebar-toggle-row");
    let icon_lang = Image::from_icon_name("preferences-desktop-locale");
    icon_lang.set_pixel_size(16);
    let lbl_vi = Label::new(Some(if initial_cfg.enabled {
        "Tiếng Việt"
    } else {
        "Tiếng Anh"
    }));
    lbl_vi.set_halign(Align::Start);
    lbl_vi.set_xalign(0.0);
    lbl_vi.set_hexpand(true);
    lbl_vi.add_css_class("kde-sidebar-toggle-label");

    let sw_enabled = Switch::new();
    sw_enabled.set_active(initial_cfg.enabled);
    sw_enabled.set_valign(Align::Center);
    {
        let lbl_vi = lbl_vi.clone();
        sw_enabled.connect_state_set(move |_, active| {
            lbl_vi.set_text(if active {
                "Tiếng Việt"
            } else {
                "Tiếng Anh"
            });
            let _ = send_ipc(&IpcRequest::SetEnabled { enabled: active });
            Propagation::Proceed
        });
    }
    toggle_row.append(&icon_lang);
    toggle_row.append(&lbl_vi);
    toggle_row.append(&sw_enabled);
    sidebar.append(&toggle_row);

    // Category 3: Hệ thống & Công cụ
    sidebar.append(&make_sidebar_category("Hệ thống & Công cụ"));
    let list_sys = ListBox::new();
    list_sys.add_css_class("kde-nav-list");
    list_sys.set_selection_mode(SelectionMode::Single);
    let row_nav_apps =
        make_sidebar_nav_row("preferences-system-windows", "Ứng dụng & Độ trễ", "apps");
    let row_nav_tools =
        make_sidebar_nav_row("accessories-text-editor", "Gõ tắt & Chuyển mã", "tools");
    list_sys.append(&row_nav_apps);
    list_sys.append(&row_nav_tools);
    sidebar.append(&list_sys);

    // Push subtle daemon connection indicator to the bottom of the sidebar
    let spacer = GtkBox::new(Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    sidebar.append(&spacer);

    let status_bar = GtkBox::new(Orientation::Horizontal, 6);
    status_bar.add_css_class("kde-sidebar-status-bar");
    let dot = Label::new(Some("●"));
    dot.add_css_class(if daemon_online {
        "kde-status-dot-on"
    } else {
        "kde-status-dot-off"
    });
    let lbl_daemon = Label::new(Some(if daemon_online {
        "Daemon đang chạy"
    } else {
        "Daemon chưa chạy"
    }));
    lbl_daemon.set_halign(Align::Start);
    lbl_daemon.add_css_class("kde-status-online");
    status_bar.append(&dot);
    status_bar.append(&lbl_daemon);
    sidebar.append(&status_bar);

    // Coordinate single active selection across both category ListBoxes
    {
        let stack = stack.clone();
        let list_sys = list_sys.clone();
        list_input.connect_row_selected(move |_, row_opt| {
            if let Some(row) = row_opt {
                list_sys.unselect_all();
                stack.set_visible_child_name(&row.widget_name());
            }
        });
    }
    {
        let stack = stack.clone();
        let list_input = list_input.clone();
        list_sys.connect_row_selected(move |_, row_opt| {
            if let Some(row) = row_opt {
                list_input.unselect_all();
                stack.set_visible_child_name(&row.widget_name());
            }
        });
    }

    // Live sidebar search filter (matches Plasma 6 System Settings search box!)
    {
        let nav_items: Vec<(ListBoxRow, &'static str)> = vec![
            (
                row_nav_method.clone(),
                "kiểu gõ vni telex simple hybrid w input method",
            ),
            (
                row_nav_shortcuts.clone(),
                "phím tắt shortcut ctrl alt shift super space z f6",
            ),
            (
                row_nav_options.clone(),
                "tùy chọn gõ dấu chính tả tự do viết tắt đc backspace",
            ),
            (
                row_nav_apps.clone(),
                "ứng dụng độ trễ smart switch omnibox delay kitty",
            ),
            (
                row_nav_tools.clone(),
                "gõ tắt macro chuyển mã clipboard tcvn3 unicode vni",
            ),
        ];
        search_entry.connect_changed(move |entry| {
            let q = entry.text().trim().to_lowercase();
            for (row, keywords) in &nav_items {
                let visible = q.is_empty() || keywords.contains(&q);
                row.set_visible(visible);
            }
        });
    }

    main_split.append(&sidebar);
    main_split.append(&stack);

    // =========================================================================
    // PAGE 1: Kiểu gõ
    // =========================================================================
    let (page_im_wrap, page_im) = make_plasma_page(
        "Kiểu gõ",
        "Chọn chuẩn gõ tiếng Việt và tùy chỉnh hành vi phím w (không gạch chân pre-edit).",
    );

    let card_im = make_form_card();
    let (row_vni, rb_vni) = make_radio_option(
        "VNI",
        "Dùng phím số 1–9, 0 (1: sắc, 2: huyền, 3: hỏi, 4: ngã, 5: nặng, 6: ^, 7: ơ/ư, 8: ă, 9: đ)",
        None,
    );
    let (row_telex, rb_telex) = make_radio_option(
        "Telex",
        "Dùng chữ cái (s/f/r/x/j, aa/ee/oo/dd/w, phím z xóa dấu)",
        Some(&rb_vni),
    );
    let (row_simple, rb_simple) = make_radio_option(
        "Simple Telex",
        "Giống Telex nhưng luôn tắt đổi chữ w đứng riêng thành ư",
        Some(&rb_vni),
    );
    let (row_hybrid, rb_hybrid) = make_radio_option(
        "Hybrid (VNI + Telex)",
        "Dùng song song cả số VNI lẫn chữ Telex (VD: tie6ngs → tiếng, dduoc75 → được)",
        Some(&rb_vni),
    );

    card_im.append(&row_vni);
    card_im.append(&make_sep());
    card_im.append(&row_telex);
    card_im.append(&make_sep());
    card_im.append(&row_simple);
    card_im.append(&make_sep());
    card_im.append(&row_hybrid);

    match initial_cfg.input_method {
        InputMethod::Vni => rb_vni.set_active(true),
        InputMethod::Telex => rb_telex.set_active(true),
        InputMethod::SimpleTelex => rb_simple.set_active(true),
        InputMethod::Hybrid => rb_hybrid.set_active(true),
    }
    page_im.append(&card_im);

    let lbl_w_sec = Label::new(Some("PHÍM W (TELEX / HYBRID)"));
    lbl_w_sec.set_halign(Align::Start);
    lbl_w_sec.add_css_class("kde-section-heading");
    page_im.append(&lbl_w_sec);

    let card_w = make_form_card();
    let (row_w_begin, sw_w_begin) = make_switch_row(
        "Gõ w đầu từ / đứng riêng thành ư",
        "Tắt để gõ w, web, win, tw giữ nguyên chữ w.",
        initial_cfg.process_w_at_begin,
    );
    let (row_w_horn, sw_w_horn) = make_switch_row(
        "Dùng phím w bỏ dấu móc / trăng (aw→ă, ow→ơ, uw→ư)",
        "Tắt để giữ chữ w thuần 100% (rất hợp khi dùng Hybrid + số 7/8).",
        initial_cfg.telex_w_horn,
    );
    card_w.append(&row_w_begin);
    card_w.append(&make_sep());
    card_w.append(&row_w_horn);
    page_im.append(&card_w);

    stack.add_named(&page_im_wrap, Some("method"));

    // =========================================================================
    // PAGE 2: Phím tắt tùy chỉnh (KDE KKeySequenceWidget Style)
    // =========================================================================
    let (page_sc_wrap, page_sc) = make_plasma_page(
        "Phím tắt",
        "Nhấn vào ô phím tắt rồi bấm trực tiếp tổ hợp mong muốn (VD: Ctrl+Alt, Alt+Z, Ctrl+Space).",
    );

    let primary_init = initial_cfg.toggle_shortcuts.first().cloned();
    let secondary_init = initial_cfg.toggle_shortcuts.get(1).cloned();
    let gui_init = Some(initial_cfg.gui_shortcut.clone());

    let rec_primary = ShortcutRecorder::new(primary_init, true);
    let rec_secondary = ShortcutRecorder::new(secondary_init, true);
    let rec_gui = ShortcutRecorder::new(gui_init, true);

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

    let lbl_sc1 = Label::new(Some("CHUYỂN TIẾNG VIỆT (V) ↔ TIẾNG ANH (E)"));
    lbl_sc1.set_halign(Align::Start);
    lbl_sc1.add_css_class("kde-section-heading");
    page_sc.append(&lbl_sc1);

    let card_sc = make_form_card();
    card_sc.append(&make_widget_row(
        "Phím tắt chính",
        "Hỗ trợ cả tổ hợp chỉ gồm phím bổ trợ (Ctrl+Alt, Ctrl+Shift) lẫn phím ký tự (Ctrl+Space).",
        &rec_primary.container,
    ));
    card_sc.append(&make_sep());
    card_sc.append(&make_widget_row(
        "Phím tắt phụ (tùy chọn)",
        "Gán thêm phím thứ 2 hoặc bấm ✕ nếu chỉ muốn dùng 1 phím tắt duy nhất.",
        &rec_secondary.container,
    ));
    card_sc.append(&make_sep());

    let preset_wrap = GtkBox::new(Orientation::Vertical, 5);
    let lbl_pre = Label::new(Some("Gán nhanh vào phím tắt chính:"));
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
            chip.add_css_class("kde-chip");
            let rec = rec_primary.clone();
            chip.connect_clicked(move |_| {
                rec.set_value(Some(preset));
            });
            preset_row.append(&chip);
        }
        preset_wrap.append(&preset_row);
    }
    card_sc.append(&preset_wrap);
    page_sc.append(&card_sc);

    let lbl_sc2 = Label::new(Some("CỬA SỔ POPUP CÀI ĐẶT"));
    lbl_sc2.set_halign(Align::Start);
    lbl_sc2.add_css_class("kde-section-heading");
    page_sc.append(&lbl_sc2);

    let card_sc_gui = make_form_card();
    card_sc_gui.append(&make_widget_row(
        "Mở nhanh popup Unikey Linux",
        "Phím tắt mở cửa sổ này từ bất kỳ ứng dụng nào (mặc định: Ctrl + Shift + F6).",
        &rec_gui.container,
    ));
    page_sc.append(&card_sc_gui);

    let lbl_tip = Label::new(Some(
        "Tổ hợp chỉ gồm phím bổ trợ (Ctrl+Alt, Ctrl+Shift, Alt+Shift) chỉ kích hoạt khi nhả ra mà không bấm phím thứ 3 — không làm hỏng Ctrl+Alt+T hay Ctrl+Shift+C.",
    ));
    lbl_tip.set_wrap(true);
    lbl_tip.set_xalign(0.0);
    lbl_tip.add_css_class("kde-row-sub");
    page_sc.append(&lbl_tip);

    stack.add_named(&page_sc_wrap, Some("shortcuts"));

    // =========================================================================
    // PAGE 3: Tùy chọn gõ
    // =========================================================================
    let (page_opts_wrap, page_opts) = make_plasma_page(
        "Tùy chọn gõ",
        "Tinh chỉnh quy tắc đặt dấu, viết tắt với đ, chính tả và khôi phục từ.",
    );

    let card_o1 = make_form_card();
    let (row_modern, sw_modern) = make_switch_row(
        "Đặt dấu kiểu mới (oà, uý)",
        "Tắt để dùng kiểu cũ truyền thống (òa, úy).",
        initial_cfg.modern_tone_style,
    );
    let (row_free, sw_free) = make_switch_row(
        "Cho phép gõ tự do",
        "Đặt dấu ở bất kỳ vị trí nào trong âm tiết (VD: tieng61 → tiếng).",
        initial_cfg.free_marking,
    );
    let (row_bs_restore, sw_bs_restore) = make_switch_row(
        "Khôi phục từ khi nhấn Backspace qua dấu cách",
        "Xóa dấu cách quay lại từ trước vẫn sửa dấu được mà không cần xóa cả từ.",
        initial_cfg.backspace_restore,
    );
    let (row_dd_abbrev, sw_dd_abbrev) = make_switch_row(
        "Hỗ trợ viết tắt với chữ đ (đc, đk, đt...)",
        "Telex: ddc → đc (dddc → ddc). VNI: d9c hoặc dc9 → đc (d99c → d9c).",
        initial_cfg.allow_dd_abbrev,
    );
    card_o1.append(&row_modern);
    card_o1.append(&make_sep());
    card_o1.append(&row_free);
    card_o1.append(&make_sep());
    card_o1.append(&row_bs_restore);
    card_o1.append(&make_sep());
    card_o1.append(&row_dd_abbrev);
    page_opts.append(&card_o1);

    let card_o2 = make_form_card();
    let (row_spell, sw_spell) = make_switch_row(
        "Bật kiểm tra chính tả tiếng Việt",
        "Chặn bỏ dấu nhầm vào từ sai cấu trúc (pass123, user1, browser).",
        initial_cfg.spell_check,
    );
    let (row_restore, sw_restore) = make_switch_row(
        "Tự khôi phục phím với từ sai / tiếng Anh",
        "Hoàn tác về phím gốc khi phát hiện từ tiếng Anh (window, software, config).",
        initial_cfg.auto_non_vn_restore,
    );
    let (row_macro, sw_macro) = make_switch_row(
        "Cho phép gõ tắt (Macro)",
        "Tự thay thế từ viết tắt trong mục Gõ tắt & Chuyển mã khi nhấn Space.",
        initial_cfg.macro_enabled,
    );
    card_o2.append(&row_spell);
    card_o2.append(&make_sep());
    card_o2.append(&row_restore);
    card_o2.append(&make_sep());
    card_o2.append(&row_macro);
    page_opts.append(&card_o2);

    stack.add_named(&page_opts_wrap, Some("options"));

    // =========================================================================
    // PAGE 4: Ứng dụng & Độ trễ
    // =========================================================================
    let (page_apps_wrap, page_apps) = make_plasma_page(
        "Ứng dụng & Độ trễ",
        "Quản lý Smart Switch theo cửa sổ, sửa thanh địa chỉ trình duyệt và độ trễ gõ nhanh.",
    );

    let card_apps = make_form_card();
    let (row_smart, sw_smart) = make_switch_row(
        "Nhớ trạng thái V/E theo từng cửa sổ (Smart Switch)",
        "Hỗ trợ Hyprland IPC và Xorg _NET_ACTIVE_WINDOW.",
        initial_cfg.smart_switch,
    );
    let dd_omni = DropDown::new(
        Some(StringList::new(&[
            "Tắt (Mượt nhất)",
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
    card_apps.append(&row_smart);
    card_apps.append(&make_sep());
    card_apps.append(&make_widget_row(
        "Sửa lỗi thanh địa chỉ trình duyệt",
        "Tránh URL bar Chrome/Firefox ăn mất Backspace đầu khi có gợi ý autocomplete.",
        &dd_omni,
    ));
    page_apps.append(&card_apps);

    let card_en = make_form_card();
    let lbl_en = Label::new(Some(
        "Ứng dụng mặc định Tiếng Anh (mỗi dòng 1 window class, VD: kitty, code):",
    ));
    lbl_en.set_halign(Align::Start);
    lbl_en.set_wrap(true);
    lbl_en.set_xalign(0.0);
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
    sc_en.add_css_class("kde-text-frame");
    card_en.append(&lbl_en);
    card_en.append(&sc_en);
    page_apps.append(&card_en);

    let card_time = make_form_card();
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
    card_time.append(&make_widget_row(
        "Giãn cách giữa 2 lần đổi dấu liên tiếp (ms)",
        "Chống rớt chữ khi gõ nhanh 2 dấu liền (VD: 'tiếng'). Mặc định: 50 ms.",
        &spin_gap,
    ));
    card_time.append(&make_sep());
    card_time.append(&make_widget_row(
        "Độ trễ giữa từng phím tổng hợp (µs)",
        "Tăng nhẹ (500 µs) nếu app Electron/XWayland mất phím. Mặc định: 250 µs.",
        &spin_key_delay,
    ));
    page_apps.append(&card_time);

    stack.add_named(&page_apps_wrap, Some("apps"));

    // =========================================================================
    // PAGE 5: Gõ tắt & Chuyển mã
    // =========================================================================
    let (page_tools_wrap, page_tools) = make_plasma_page(
        "Gõ tắt & Chuyển mã",
        "Chỉnh bảng gõ tắt (từ_tắt = nội dung) và chuyển mã Clipboard Unicode ↔ TCVN3 ↔ VNI.",
    );

    let lbl_m = Label::new(Some("BẢNG GÕ TẮT (VD: vn = việt nam)"));
    lbl_m.set_halign(Align::Start);
    lbl_m.add_css_class("kde-section-heading");
    page_tools.append(&lbl_m);

    let card_macro = make_form_card();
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
        .min_content_height(100)
        .child(&macro_view)
        .build();
    sc_macro.add_css_class("kde-text-frame");
    card_macro.append(&sc_macro);
    page_tools.append(&card_macro);

    let lbl_c = Label::new(Some("CHUYỂN MÃ CLIPBOARD (WAYLAND / XORG)"));
    lbl_c.set_halign(Align::Start);
    lbl_c.add_css_class("kde-section-heading");
    page_tools.append(&lbl_c);

    let card_conv = make_form_card();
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
    card_conv.append(&conv_row);

    let (row_strip, sw_strip_tone) = make_switch_row(
        "Loại bỏ dấu tiếng Việt",
        "Chuyển 'Tiếng Việt' → 'Tieng Viet'.",
        false,
    );
    card_conv.append(&row_strip);

    let btn_convert_clip = Button::with_label("Chuyển mã Clipboard ngay");
    btn_convert_clip.add_css_class("kde-primary-btn");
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
    card_conv.append(&btn_convert_clip);
    card_conv.append(&lbl_tool_status);
    page_tools.append(&card_conv);

    stack.add_named(&page_tools_wrap, Some("tools"));

    // Select first page by default
    list_input.select_row(Some(&row_nav_method));

    // =========================================================================
    // WINDOW-LEVEL KEY CONTROLLER (Shortcut Recorder Capture + Esc closes Popup)
    // =========================================================================
    let key_ctrl = EventControllerKey::new();
    key_ctrl.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let recorders = [rec_primary.clone(), rec_secondary.clone(), rec_gui.clone()];
        let win = window.clone();
        let search_ref = search_entry.clone();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            for r in &recorders {
                if r.is_recording() {
                    return r.on_key_pressed(key);
                }
            }
            if key == Key::Escape {
                if !search_ref.text().is_empty() {
                    search_ref.set_text("");
                    return Propagation::Stop;
                }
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
    // BOTTOM KDE DIALOG BUTTON BOX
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
    btn_apply.add_css_class("kde-primary-btn");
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

    root.append(&main_split);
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
