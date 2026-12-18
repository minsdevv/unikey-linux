use gtk4::gdk::Display;
use gtk4::prelude::*;
use gtk4::{
    Adjustment, Align, Application, ApplicationWindow, Box as GtkBox, Button, CheckButton,
    CssProvider, DropDown, Label, Orientation, ScrolledWindow, Separator, SpinButton, Stack,
    StackSidebar, StackTransitionType, StringList, Switch, TextView,
};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::Duration;
use unikey_core::config::{Config, InputMethod, OmniboxFix, ToggleHotkey};
use unikey_core::ipc::{IpcRequest, IpcResponse, socket_path};
use unikey_core::{Charset, ConvertOptions, convert_text};

const APP_CSS: &str = r#"
.sidebar-pane {
    background-color: alpha(@window_fg_color, 0.035);
    border-right: 1px solid alpha(@window_fg_color, 0.12);
}
.status-card {
    background-color: alpha(@window_fg_color, 0.045);
    border: 1px solid alpha(@window_fg_color, 0.12);
    border-radius: 10px;
    padding: 10px 12px;
}
.badge-vi {
    background-color: #d63031;
    color: #ffffff;
    font-weight: 800;
    font-size: 16px;
    border-radius: 7px;
    padding: 3px 10px;
}
.badge-en {
    background-color: #2980b9;
    color: #ffffff;
    font-weight: 800;
    font-size: 16px;
    border-radius: 7px;
    padding: 3px 10px;
}
.page-title {
    font-size: 18px;
    font-weight: 700;
}
.section-heading {
    font-size: 13px;
    font-weight: 700;
    opacity: 0.75;
    margin-top: 6px;
}
.option-card {
    background-color: alpha(@window_fg_color, 0.035);
    border: 1px solid alpha(@window_fg_color, 0.10);
    border-radius: 10px;
    padding: 10px 14px;
}
.row-title {
    font-weight: 600;
    font-size: 13.5px;
}
.row-subtitle {
    font-size: 12px;
    opacity: 0.72;
}
.footer-bar {
    border-top: 1px solid alpha(@window_fg_color, 0.12);
    padding: 10px 14px;
}
.method-radio {
    padding: 6px 4px;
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
        install_css();
        build_ui(app);
    });
    app.run();
}

fn install_css() {
    let provider = CssProvider::new();
    provider.load_from_data(APP_CSS);
    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Build an fcitx5-configtool-style preference row: Title + muted Subtitle on the left, widget on the right.
fn make_switch_row(title: &str, subtitle: &str, active: bool) -> (GtkBox, Switch) {
    let row = GtkBox::new(Orientation::Horizontal, 14);
    row.set_valign(Align::Center);

    let text_col = GtkBox::new(Orientation::Vertical, 2);
    text_col.set_hexpand(true);

    let lbl_title = Label::new(Some(title));
    lbl_title.set_halign(Align::Start);
    lbl_title.set_wrap(true);
    lbl_title.set_xalign(0.0);
    lbl_title.add_css_class("row-title");

    let lbl_sub = Label::new(Some(subtitle));
    lbl_sub.set_halign(Align::Start);
    lbl_sub.set_wrap(true);
    lbl_sub.set_xalign(0.0);
    lbl_sub.add_css_class("row-subtitle");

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
    let row = GtkBox::new(Orientation::Horizontal, 14);
    row.set_valign(Align::Center);

    let text_col = GtkBox::new(Orientation::Vertical, 2);
    text_col.set_hexpand(true);

    let lbl_title = Label::new(Some(title));
    lbl_title.set_halign(Align::Start);
    lbl_title.set_wrap(true);
    lbl_title.set_xalign(0.0);
    lbl_title.add_css_class("row-title");

    let lbl_sub = Label::new(Some(subtitle));
    lbl_sub.set_halign(Align::Start);
    lbl_sub.set_wrap(true);
    lbl_sub.set_xalign(0.0);
    lbl_sub.add_css_class("row-subtitle");

    text_col.append(&lbl_title);
    text_col.append(&lbl_sub);

    widget.set_valign(Align::Center);
    row.append(&text_col);
    row.append(widget);
    row
}

fn make_card() -> GtkBox {
    let card = GtkBox::new(Orientation::Vertical, 10);
    card.add_css_class("option-card");
    card
}

fn make_page_container(title: &str, subtitle: &str) -> (ScrolledWindow, GtkBox) {
    let outer = GtkBox::new(Orientation::Vertical, 12);
    outer.set_margin_top(16);
    outer.set_margin_bottom(18);
    outer.set_margin_start(18);
    outer.set_margin_end(18);

    let header = GtkBox::new(Orientation::Vertical, 3);
    let lbl_t = Label::new(Some(title));
    lbl_t.set_halign(Align::Start);
    lbl_t.add_css_class("page-title");
    let lbl_s = Label::new(Some(subtitle));
    lbl_s.set_halign(Align::Start);
    lbl_s.set_wrap(true);
    lbl_s.set_xalign(0.0);
    lbl_s.add_css_class("row-subtitle");
    header.append(&lbl_t);
    header.append(&lbl_s);
    outer.append(&header);

    let scroll = ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .child(&outer)
        .build();
    (scroll, outer)
}

fn build_ui(app: &Application) {
    let (initial_cfg, daemon_online) = load_current_config();

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Cấu hình Unikey Linux")
        .default_width(780)
        .default_height(600)
        .build();

    let root = GtkBox::new(Orientation::Vertical, 0);
    let body = GtkBox::new(Orientation::Horizontal, 0);
    body.set_vexpand(true);

    // =========================================================================
    // LEFT SIDEBAR (fcitx5-configtool style)
    // =========================================================================
    let sidebar_box = GtkBox::new(Orientation::Vertical, 10);
    sidebar_box.set_width_request(225);
    sidebar_box.add_css_class("sidebar-pane");
    sidebar_box.set_margin_top(0);
    sidebar_box.set_margin_bottom(0);

    // Top live V/E status card inside sidebar
    let status_card = GtkBox::new(Orientation::Vertical, 8);
    status_card.add_css_class("status-card");
    status_card.set_margin_top(12);
    status_card.set_margin_start(10);
    status_card.set_margin_end(10);

    let top_row = GtkBox::new(Orientation::Horizontal, 10);
    let badge = Label::new(Some(if initial_cfg.enabled { "V" } else { "E" }));
    badge.add_css_class(if initial_cfg.enabled {
        "badge-vi"
    } else {
        "badge-en"
    });
    let lbl_mode = Label::new(Some(if initial_cfg.enabled {
        "Tiếng Việt"
    } else {
        "Tiếng Anh"
    }));
    lbl_mode.set_hexpand(true);
    lbl_mode.set_halign(Align::Start);
    lbl_mode.add_css_class("row-title");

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
            gtk4::glib::Propagation::Proceed
        });
    }

    top_row.append(&badge);
    top_row.append(&lbl_mode);
    top_row.append(&sw_enabled);
    status_card.append(&top_row);

    let lbl_daemon = Label::new(Some(if daemon_online {
        "● Daemon đang chạy (0 gạch chân)"
    } else {
        "○ Daemon chưa chạy (chỉ lưu file)"
    }));
    lbl_daemon.set_halign(Align::Start);
    lbl_daemon.add_css_class("row-subtitle");
    status_card.append(&lbl_daemon);

    sidebar_box.append(&status_card);

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::Crossfade);
    stack.set_transition_duration(120);
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let stack_sidebar = StackSidebar::new();
    stack_sidebar.set_stack(&stack);
    stack_sidebar.set_vexpand(true);
    sidebar_box.append(&stack_sidebar);

    body.append(&sidebar_box);
    body.append(&stack);

    // =========================================================================
    // PAGE 1: Kiểu gõ (Input Method)
    // =========================================================================
    let (scroll_im, page_im) = make_page_container(
        "Kiểu gõ & Phím tắt",
        "Chọn chuẩn gõ tiếng Việt và phím chuyển đổi nhanh giữa Tiếng Việt (V) và Tiếng Anh (E).",
    );

    let card_method = make_card();
    let lbl_m = Label::new(Some("KIỂU GÕ TIẾNG VIỆT"));
    lbl_m.set_halign(Align::Start);
    lbl_m.add_css_class("section-heading");
    card_method.append(&lbl_m);

    let rb_vni = CheckButton::with_label(
        "VNI — Dùng phím số 1–9, 0 (1: sắc, 2: huyền, 3: hỏi, 4: ngã, 5: nặng, 6: ^, 7: ơ/ư, 8: ă, 9: đ)",
    );
    let rb_telex =
        CheckButton::with_label("Telex — Dùng chữ cái (s/f/r/x/j, aa/ee/oo/dd/w, z xóa dấu)");
    rb_telex.set_group(Some(&rb_vni));
    let rb_simple = CheckButton::with_label(
        "Simple Telex — Giống Telex nhưng luôn tắt gõ w đứng riêng thành ư",
    );
    rb_simple.set_group(Some(&rb_vni));
    let rb_hybrid = CheckButton::with_label(
        "Hybrid (VNI + Telex) — Dùng song song cả số VNI lẫn chữ Telex (VD: tie6ngs, dduoc75, ddc, d9c)",
    );
    rb_hybrid.set_group(Some(&rb_vni));

    for rb in [&rb_vni, &rb_telex, &rb_simple, &rb_hybrid] {
        rb.add_css_class("method-radio");
        card_method.append(rb);
    }

    match initial_cfg.input_method {
        InputMethod::Vni => rb_vni.set_active(true),
        InputMethod::Telex => rb_telex.set_active(true),
        InputMethod::SimpleTelex => rb_simple.set_active(true),
        InputMethod::Hybrid => rb_hybrid.set_active(true),
    }

    page_im.append(&card_method);

    let card_hotkey = make_card();
    let dd_hotkey = DropDown::new(
        Some(StringList::new(&[
            "Cả hai (Ctrl+Shift & Alt+Z)",
            "Chỉ Ctrl+Shift",
            "Chỉ Alt+Z",
        ])),
        None::<gtk4::Expression>,
    );
    dd_hotkey.set_selected(match initial_cfg.toggle_hotkey {
        ToggleHotkey::Both => 0,
        ToggleHotkey::CtrlShift => 1,
        ToggleHotkey::AltZ => 2,
    });
    card_hotkey.append(&make_widget_row(
        "Phím tắt chuyển V ↔ E",
        "Ctrl+Shift chỉ kích hoạt khi nhả ra mà không bấm phím thứ 3 (không đụng Ctrl+Shift+C/V).",
        &dd_hotkey,
    ));
    page_im.append(&card_hotkey);

    stack.add_titled(&scroll_im, Some("input-method"), "Kiểu gõ");

    // =========================================================================
    // PAGE 2: Tùy chọn bộ gõ (fcitx5-unikey style switches)
    // =========================================================================
    let (scroll_opts, page_opts) = make_page_container(
        "Tùy chọn bộ gõ Unikey",
        "Bật hoặc tắt từng quy tắc bỏ dấu, phím w, viết tắt với đ, chính tả và khôi phục từ.",
    );

    let card_typing = make_card();
    let (row_modern, sw_modern) = make_switch_row(
        "Đặt dấu kiểu mới (oà, uý)",
        "Tắt để dùng kiểu cũ truyền thống (òa, úy).",
        initial_cfg.modern_tone_style,
    );
    let (row_free, sw_free) = make_switch_row(
        "Cho phép gõ tự do",
        "Bỏ dấu thanh và dấu mũ ở bất kỳ vị trí nào trong từ (VD: tieng61 → tiếng).",
        initial_cfg.free_marking,
    );
    let (row_bs_restore, sw_bs_restore) = make_switch_row(
        "Khôi phục từ khi nhấn Backspace qua dấu cách",
        "Gõ 'tieng ' rồi bấm Backspace xóa dấu cách vẫn sửa được thành 'tiếng' không cần xóa cả từ.",
        initial_cfg.backspace_restore,
    );
    let (row_dd_abbrev, sw_dd_abbrev) = make_switch_row(
        "Hỗ trợ viết tắt với chữ đ (đc, đk, đt...)",
        "Telex: ddc → đc (gõ 3 chữ d 'dddc' để ra 'ddc'). VNI: d9c hoặc dc9 → đc (d99c → d9c).",
        initial_cfg.allow_dd_abbrev,
    );
    card_typing.append(&row_modern);
    card_typing.append(&Separator::new(Orientation::Horizontal));
    card_typing.append(&row_free);
    card_typing.append(&Separator::new(Orientation::Horizontal));
    card_typing.append(&row_bs_restore);
    card_typing.append(&Separator::new(Orientation::Horizontal));
    card_typing.append(&row_dd_abbrev);
    page_opts.append(&card_typing);

    let card_w = make_card();
    let lbl_w = Label::new(Some("PHÍM W (TELEX / HYBRID)"));
    lbl_w.set_halign(Align::Start);
    lbl_w.add_css_class("section-heading");
    card_w.append(&lbl_w);

    let (row_w_begin, sw_w_begin) = make_switch_row(
        "Gõ w ở đầu từ / đứng riêng thành ư",
        "Tắt để gõ w, web, win, tw không bị tự động biến thành ư.",
        initial_cfg.process_w_at_begin,
    );
    let (row_w_horn, sw_w_horn) = make_switch_row(
        "Dùng phím w để bỏ dấu móc / trăng (aw→ă, ow→ơ, uw→ư)",
        "Tắt nếu bạn muốn phím w luôn là chữ w thuần (rất hợp khi dùng chế độ Hybrid + số 7/8).",
        initial_cfg.telex_w_horn,
    );
    card_w.append(&row_w_begin);
    card_w.append(&Separator::new(Orientation::Horizontal));
    card_w.append(&row_w_horn);
    page_opts.append(&card_w);

    let card_spell = make_card();
    let (row_spell, sw_spell) = make_switch_row(
        "Bật kiểm tra chính tả tiếng Việt",
        "Chặn bỏ dấu vào các từ sai cấu trúc tiếng Việt (như pass123, user1, browser).",
        initial_cfg.spell_check,
    );
    let (row_restore, sw_restore) = make_switch_row(
        "Tự động khôi phục phím với từ sai / từ tiếng Anh",
        "Tự hoàn tác về phím gốc khi phát hiện từ tiếng Anh (VD: window, software, config, async).",
        initial_cfg.auto_non_vn_restore,
    );
    let (row_macro, sw_macro) = make_switch_row(
        "Cho phép gõ tắt (Macro)",
        "Tự thay thế từ viết tắt trong mục Gõ tắt khi bấm Space hoặc dấu câu.",
        initial_cfg.macro_enabled,
    );
    card_spell.append(&row_spell);
    card_spell.append(&Separator::new(Orientation::Horizontal));
    card_spell.append(&row_restore);
    card_spell.append(&Separator::new(Orientation::Horizontal));
    card_spell.append(&row_macro);
    page_opts.append(&card_spell);

    stack.add_titled(&scroll_opts, Some("options"), "Tùy chọn bộ gõ");

    // =========================================================================
    // PAGE 3: Ứng dụng & Hiệu năng (Smart Switch, English Apps, Timing)
    // =========================================================================
    let (scroll_apps, page_apps) = make_page_container(
        "Ứng dụng & Hiệu năng",
        "Quản lý trạng thái V/E theo cửa sổ Hyprland, thanh địa chỉ trình duyệt và độ trễ gõ nhanh.",
    );

    let card_apps = make_card();
    let (row_smart, sw_smart) = make_switch_row(
        "Nhớ trạng thái V/E theo từng ứng dụng (Smart Switch)",
        "Tự động ghi nhớ chế độ V hoặc E riêng cho từng window class trên Hyprland.",
        initial_cfg.smart_switch,
    );

    let dd_omni = DropDown::new(
        Some(StringList::new(&[
            "Tắt (Khuyên dùng cho web app)",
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
    card_apps.append(&Separator::new(Orientation::Horizontal));
    card_apps.append(&make_widget_row(
        "Sửa lỗi thanh địa chỉ trình duyệt (Omnibox Fix)",
        "Tránh thanh URL Chrome/Firefox ăn mất Backspace đầu tiên khi có gợi ý autocomplete.",
        &dd_omni,
    ));
    page_apps.append(&card_apps);

    let card_en = make_card();
    let lbl_en = Label::new(Some(
        "Ứng dụng mặc định Tiếng Anh (mỗi dòng một window class, VD: kitty, code)",
    ));
    lbl_en.set_halign(Align::Start);
    lbl_en.add_css_class("row-title");
    card_en.append(&lbl_en);

    let en_apps_view = TextView::new();
    en_apps_view.set_monospace(true);
    en_apps_view
        .buffer()
        .set_text(&initial_cfg.english_apps.join("\n"));
    let scroll_en = ScrolledWindow::builder()
        .min_content_height(78)
        .child(&en_apps_view)
        .build();
    card_en.append(&scroll_en);
    page_apps.append(&card_en);

    let card_timing = make_card();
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
    card_timing.append(&make_widget_row(
        "Giãn cách tối thiểu giữa 2 lần đổi dấu liên tiếp (ms)",
        "Chống mất chữ khi gõ 2 dấu cực nhanh liên tiếp (như 'tiếng'). Mặc định: 50 ms.",
        &spin_gap,
    ));
    card_timing.append(&Separator::new(Orientation::Horizontal));
    card_timing.append(&make_widget_row(
        "Độ trễ giữa các phím tổng hợp (µs)",
        "Tăng nhẹ (500–1000 µs) nếu app Electron/XWayland bị rớt phím. Mặc định: 250 µs.",
        &spin_key_delay,
    ));
    page_apps.append(&card_timing);

    stack.add_titled(&scroll_apps, Some("apps"), "Ứng dụng & Hiệu năng");

    // =========================================================================
    // PAGE 4: Gõ tắt (Macros)
    // =========================================================================
    let (scroll_macro, page_macro) = make_page_container(
        "Bảng gõ tắt (Macro)",
        "Mỗi dòng một quy tắc theo cú pháp: từ_tắt = nội dung thay thế (tự giữ viết hoa: vn → việt nam, Vn → Việt nam, VN → VIỆT NAM).",
    );

    let macro_view = TextView::new();
    macro_view.set_monospace(true);
    let initial_macro_text: String = initial_cfg
        .macros
        .iter()
        .map(|(k, v)| format!("{k} = {v}"))
        .collect::<Vec<_>>()
        .join("\n");
    macro_view.buffer().set_text(&initial_macro_text);

    let scroll_macro_text = ScrolledWindow::builder()
        .vexpand(true)
        .min_content_height(320)
        .child(&macro_view)
        .build();
    let card_macro = make_card();
    card_macro.set_vexpand(true);
    card_macro.append(&scroll_macro_text);
    page_macro.append(&card_macro);

    stack.add_titled(&scroll_macro, Some("macros"), "Gõ tắt");

    // =========================================================================
    // PAGE 5: Công cụ chuyển mã (Unikey Toolkit - Ctrl+Shift+F6)
    // =========================================================================
    let (scroll_tool, page_tool) = make_page_container(
        "Công cụ chuyển mã (Ctrl+Shift+F6)",
        "Chuyển đổi bảng mã Tiếng Việt giữa Unicode, TCVN3 (ABC), VNI Windows hoặc loại bỏ dấu.",
    );

    let card_tool = make_card();
    let dd_from = DropDown::new(
        Some(StringList::new(&["TCVN3 (ABC)", "VNI Windows", "Unicode"])),
        None::<gtk4::Expression>,
    );
    dd_from.set_selected(0);
    let dd_to = DropDown::new(
        Some(StringList::new(&["Unicode", "TCVN3 (ABC)", "VNI Windows"])),
        None::<gtk4::Expression>,
    );
    dd_to.set_selected(0);

    card_tool.append(&make_widget_row(
        "Bảng mã nguồn",
        "Định dạng văn bản đầu vào.",
        &dd_from,
    ));
    card_tool.append(&Separator::new(Orientation::Horizontal));
    card_tool.append(&make_widget_row(
        "Bảng mã đích",
        "Định dạng muốn chuyển sang.",
        &dd_to,
    ));
    card_tool.append(&Separator::new(Orientation::Horizontal));

    let (row_strip, sw_strip_tone) = make_switch_row(
        "Loại bỏ dấu tiếng Việt",
        "Chuyển 'Tiếng Việt' → 'Tieng Viet' trong quá trình chuyển mã.",
        false,
    );
    card_tool.append(&row_strip);

    let btn_convert_clip = Button::with_label("Chuyển mã Clipboard (Wayland / Xorg)");
    btn_convert_clip.add_css_class("suggested-action");
    let lbl_tool_status = Label::new(Some(""));
    lbl_tool_status.set_halign(Align::Start);
    lbl_tool_status.add_css_class("row-subtitle");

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
                    "Đã chuyển mã clipboard: {} → {} ({n} ký tự)",
                    from.display_name(),
                    to.display_name()
                )),
                Err(e) => lbl_st.set_text(&format!("Lỗi chuyển mã: {e}")),
            }
        });
    }

    card_tool.append(&btn_convert_clip);
    card_tool.append(&lbl_tool_status);
    page_tool.append(&card_tool);

    // Quick inline converter box
    let card_preview = make_card();
    let lbl_prev = Label::new(Some("Thử chuyển mã nhanh trực tiếp:"));
    lbl_prev.set_halign(Align::Start);
    lbl_prev.add_css_class("row-title");
    let tv_in = TextView::new();
    let sc_in = ScrolledWindow::builder()
        .min_content_height(64)
        .child(&tv_in)
        .build();
    let btn_conv_inline = Button::with_label("Chuyển văn bản ở trên");
    let tv_out = TextView::new();
    tv_out.set_editable(false);
    let sc_out = ScrolledWindow::builder()
        .min_content_height(64)
        .child(&tv_out)
        .build();

    {
        let dd_from = dd_from.clone();
        let dd_to = dd_to.clone();
        let sw_strip = sw_strip_tone.clone();
        let tv_in = tv_in.clone();
        let tv_out = tv_out.clone();
        btn_conv_inline.connect_clicked(move |_| {
            let from = dropdown_to_charset(dd_from.selected(), true);
            let to = dropdown_to_charset(dd_to.selected(), false);
            let buf = tv_in.buffer();
            let raw = buf.text(&buf.start_iter(), &buf.end_iter(), false);
            let res = convert_text(
                &raw,
                from,
                to,
                ConvertOptions {
                    strip_tone: sw_strip.is_active(),
                    ..Default::default()
                },
            );
            tv_out.buffer().set_text(&res);
        });
    }

    card_preview.append(&lbl_prev);
    card_preview.append(&sc_in);
    card_preview.append(&btn_conv_inline);
    card_preview.append(&sc_out);
    page_tool.append(&card_preview);

    stack.add_titled(&scroll_tool, Some("toolkit"), "Chuyển mã");

    // =========================================================================
    // BOTTOM ACTION BAR (fcitx5-configtool style: Defaults | Apply | OK | Cancel)
    // =========================================================================
    let footer = GtkBox::new(Orientation::Horizontal, 8);
    footer.add_css_class("footer-bar");

    let lbl_feedback = Label::new(Some(""));
    lbl_feedback.set_hexpand(true);
    lbl_feedback.set_halign(Align::Start);
    lbl_feedback.add_css_class("row-subtitle");

    let btn_defaults = Button::with_label("Mặc định");
    let btn_apply = Button::with_label("Áp dụng");
    btn_apply.add_css_class("suggested-action");
    let btn_ok = Button::with_label("OK");
    let btn_close = Button::with_label("Đóng");

    // Helper closure to collect current form state into Config and save + send IPC
    let collect_and_apply = {
        let base_cfg = initial_cfg.clone();
        let sw_enabled = sw_enabled.clone();
        let rb_vni = rb_vni.clone();
        let rb_telex = rb_telex.clone();
        let rb_simple = rb_simple.clone();
        let dd_hotkey = dd_hotkey.clone();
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
            cfg.toggle_hotkey = match dd_hotkey.selected() {
                0 => ToggleHotkey::Both,
                1 => ToggleHotkey::CtrlShift,
                _ => ToggleHotkey::AltZ,
            };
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
                    lbl_feedback.set_text("Đã áp dụng ngay lên daemon và lưu config.toml!");
                    true
                }
                Err(_) => match saved {
                    Ok(p) => {
                        lbl_feedback
                            .set_text(&format!("Đã lưu tại {} (daemon chưa chạy)", p.display()));
                        true
                    }
                    Err(e) => {
                        lbl_feedback.set_text(&format!("Lỗi lưu config: {e}"));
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
        btn_defaults.connect_clicked(move |_| {
            let def = Config::default();
            sw_enabled.set_active(def.enabled);
            rb_vni.set_active(true);
            dd_hotkey.set_selected(0);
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
            lbl_fb.set_text("Đã đặt lại giá trị mặc định — bấm 'Áp dụng' để lưu.");
        });
    }

    {
        let win = window.clone();
        btn_close.connect_clicked(move |_| win.close());
    }

    footer.append(&lbl_feedback);
    footer.append(&btn_defaults);
    footer.append(&btn_apply);
    footer.append(&btn_ok);
    footer.append(&btn_close);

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
