# Unikey Linux — Kế hoạch Kiểm thử & Phân tích Lỗi (QA Plan)

> Được tạo bằng **Muse4AI MCP** (`muse_chat`, conversation `mc_fbd65147-1d30-4203-ac4e-8999baf3377c`) kết hợp kiểm tra thực tế trên codebase `unikey-linux`.

Nguyên tắc cốt lõi: **fail-open** — vì daemon grab bàn phím vật lý (`EVIOCGRAB`), mọi lỗi backend/IPC/config đều phải tự nhả bàn phím sạch sẽ, tuyệt đối không làm người dùng mất keyboard.

---

## 1. Ma trận kiểm thử

### Nhóm A — Lõi tiếng Việt (`unikey-core`) — Tự động 100%

- [x] **Từ điển vét cạn**: 24.183 âm tiết tiếng Việt hợp lệ × VNI (`mod+tone`, `tone+mod`) & Telex (`crates/unikey-core/tests/dictionary_combinations.rs`).
- [x] **Regression từ khó**: `ưu`/`uu7`/`uuw`, `nguệch`/`nguech65`, `giễu`/`gieu64`, `kêu`/`keu6`, `khuỷu`, `ngoằng`, `rượu`, `được` (`crates/unikey-core/tests/tricky_words.rs`).
- [x] **Double-key undo**: `aaa→aa`, `eee→ee`, `ooo→oo`, `ddd→dd`, `ass→as`, `aff→af`, `arr→ar`, `axx→ax`, `ajj→aj`, `uww→uw`, `dddc→ddc`, VNI `11/66/77/88/99` (`crates/unikey-core/tests/qa_suite.rs`).
- [x] **CapsLock / Shift / Viết hoa**: `DD→Đ`, `VIEETJ→VIỆT`, `TIENG61 VIET65`, `ĐC`, `ĐK`, chữ hoa xen kẽ.
- [x] **VNI `0` & Hybrid (VNI + Telex)**: gỡ dấu/móc về nguyên bản, trộn `a6s`, `as6`, `tie6ngs`, `dduoc75`.
- [x] **Tiếng Anh / Code / URL / Email**: `window`, `software`, `user1`, `pass123`, `google`, `https://example.com/a_b`, `user@mail.com`, `snake_case`, `camelCase`, `v1.2.3`, `192.168.1.1`.
- [x] **Backspace Word History**: quay lại sửa dấu qua 1/2/3 dấu cách; không restore sau `reset_all()` (click chuột, mũi tên, đổi cửa sổ).
- [x] **Macro & Chuyển mã**: giữ hoa/thường (`vn`/`Vn`/`VN`), round-trip `Unicode ↔ TCVN3 ↔ VNI Windows`.
- [x] **Property / Fuzz deterministic**: 5.000 chuỗi ngẫu nhiên (ASCII + Backspace + Space) — không panic, số Backspace không bao giờ vượt quá độ dài buffer đang hiển thị trên màn hình.

### Nhóm B — XKB Keymap & Chống crash XWayland / Compositor — Tự động qua `scripts/qa/xkb-validate.sh`

- [x] **XWayland 26.1 SIGSEGV regression (`530f662`)**: bắt buộc khai báo `indicator 1/2/3` (`Caps/Num/Scroll Lock`) và `indicator "Caps Lock"` trong `xkb_compatibility`.
- [x] **Kiểm chứng `libxkbcommon` & `xkbcomp`**: parse sạch không lỗi, đủ 134/134 ký tự tiếng Việt + 94 ký tự ASCII, 0 unconsumed modifiers (`Mod5`/`Shift`).
- [x] **Kiểm tra keycode `8..=255`**: không trùng keycode/level, không đè `XF86Audio*`, `XF86AudioMicMute`, `XF86MonBrightness*`, `XF86ScreenSaver`, `XF86Touchpad*`, `LVL5/ALT/META/SUPR/HYPR`.
- [ ] **XWayland LED stress (thủ công/bán tự động)**: mở app X11 dưới XWayland, toggle Caps/Num/Scroll Lock 100 lần, xác nhận không crash/coredump.
- [ ] **Compositor không hỗ trợ `zwp_virtual_keyboard_v1`** (GNOME/KWin Wayland): daemon báo lỗi rõ và **không grab** bàn phím.

### Nhóm C — `evdev` / `uinput` & Vòng đời Daemon

- [ ] **USB / Bluetooth hotplug**: cắm/rút bàn phím, 2 bàn phím song song, receiver chuột+phím — daemon nhận thiết bị mới, không grab trùng chính `uinput` của mình (`unikey-linux-virtual-kbd`).
- [ ] **Kẹt phím khi crash đột ngột**: giữ `W`/Shift/`Mod5` rồi `kill -9` — kiểm tra không kẹt phím ở app.
- [ ] **Hotkey không nuốt phím tắt hệ thống**: `Ctrl+Alt` chuyển mode khi nhả, nhưng `Ctrl+Alt+T`, `Ctrl+Shift+C`, `Alt+Tab`, `Super+L` vẫn đi qua nguyên vẹn.
- [ ] **Sleep / Resume / Lock screen / Chuyển VT**: khôi phục grab sạch, không gõ nhầm vào lock screen.
- [ ] **Reset buffer nâng cao**: kiểm tra thêm scroll chuột, drag-select, mũi tên, `Ctrl+A/W/U`.

### Nhóm D — Tương thích Ứng dụng Thực tế (Checklist thủ công)

- [ ] **Terminal** (Kitty, Alacritty, foot, WezTerm): gõ nhanh, Vim normal mode, tmux prefix, `sudo` password.
- [ ] **Electron Wayland** (Muse4AI, VS Code, Discord): đo rớt chữ ở tốc độ gõ nhanh (10–20 cps), điều chỉnh `key_delay_us` / `min_replace_gap_ms`.
- [ ] **Browser Omnibox** (Chrome/Brave/Firefox): test cả 4 mode `omnibox_fix` với gợi ý autocomplete.
- [ ] **XWayland apps** (Telegram, LibreOffice, app X11 cũ): gõ tiếng Việt + CapsLock LED + không crash XWayland.
- [ ] **Game GLFW/SDL** (Minecraft): tự chuyển `E` qua `english_apps`, giữ `WASD` + `Shift` + `Space` mượt, bật `V` khi chat.
- [ ] **Google Docs / Notion**: Backspace-replace không bị autocorrect chen ngang.

### Nhóm E — IPC, Config, GUI, Tray, Systemd

- [x] **Config hỏng / không hợp lệ**: TOML lỗi cú pháp vẫn fallback an toàn, không panic (`crates/unikey-core/tests/qa_suite.rs`).
- [x] **Singleton guard**: chạy tiến trình thứ 2 bị từ chối sạch, không xóa socket của daemon đang chạy.
- [ ] **Quyền socket IPC (`0600`)** & log không chứa nội dung gõ ở mức `INFO`.
- [ ] **Systemd restart compositor**: `systemctl --user` phục hồi ổn định khi restart Hyprland/Wayland.

---

## 2. Lỗi tiềm ẩn cần ưu tiên xử lý (theo Severity)

### P0 — Nghiêm trọng (mất phím / crash / rớt chữ)
1. **Grab vòng lặp**: cần đảm bảo blacklist triệt để thiết bị ảo của chính daemon và `keyd`/`kanata`/`ydotool`.
2. **Focus race khi gõ nhanh rồi Alt+Tab**: gắn "focus generation" cho mỗi đợt injection để hủy hàng đợi khi đổi cửa sổ.
3. **Kẹt phím khi SIGKILL/compositor crash**: cân nhắc cơ chế nhả phím/watchdog.
4. **Rớt chữ trong app Electron Wayland (như Muse4AI)**: cần profile delay riêng theo app hoặc tối ưu nhịp `Mod5`/`Shift` + `key_delay_us`.
5. **Game mode `V` phá phím nhấn giữ (`WASD`)**: cần chế độ auto-detect/raw-passthrough hoặc profile game.

### P1 — Quan trọng khi dùng hàng ngày
6. **USB / Bluetooth hotplug & `SYN_DROPPED`**: hiện daemon chỉ quét `/dev/input/event*` lúc khởi động, cắm bàn phím mới chưa tự gắn lại.
7. **CapsLock LED sync** giữa bàn phím vật lý, `uinput`, virtual keyboard và XWayland.
8. **Reset buffer theo scroll/drag** ngoài click chuột.
9. **Tự khôi phục khi Hyprland/Wayland restart** dưới systemd.

---

## 3. Tính năng còn thiếu so với Unikey / EVKey (Roadmap đề xuất)

1. **Profile theo từng ứng dụng (EVKey-style)**: nhớ riêng `V/E` + kiểu gõ + độ trễ (`key_delay_us`) theo window class, kèm nút "Chọn cửa sổ" ngay trên GUI.
2. **Hotplug bàn phím tự động** (inotify `/dev/input`).
3. **Phím tắt khôi phục từ vừa gõ sai về raw** + từ điển loại trừ cá nhân (tên riêng, thuật ngữ).
4. **Phím tắt chuyển mã Clipboard / đổi HOA-thường / bỏ dấu** nhanh toàn cục.
5. **Macro Editor trực quan hơn + Import/Export file macro Unikey**.
6. **Tùy chọn tự viết hoa đầu câu & gõ tắt phụ âm đầu** (`f→ph`, `j→gi`, `w→qu`, tắt mặc định).
7. **Backend IME chuẩn (`text-input-v3` / `input-method-v2` hoặc bridge fcitx5/IBus)** làm fallback cho GNOME/KWin Wayland và app Electron khó tính.
