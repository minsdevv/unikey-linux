# Unikey Linux

Bộ gõ tiếng Việt viết bằng **Rust** mô phỏng trực tiếp cơ chế của **Unikey / EVKey trên Windows** cho **Linux (Wayland & Xorg)** — **không dùng vùng gạch chân pre-edit của Fcitx5 / IBus**.

> Khắc phục triệt để 3 nỗi đau phổ biến khi gõ tiếng Việt trên Linux:
> 1. **0 dấu gạch chân (*No Pre-edit*)** — chữ vào thẳng ứng dụng ngay lập tức, không nhấp nháy, không kẹt buffer.
> 2. **Gõ dấu cách xong quay lại sửa dấu được ngay (*Word History / Backspace-restore*)** — gõ `tieng `, nhấn `Backspace` xóa dấu cách rồi gõ `6` `1` sẽ thành `tiếng` mà không cần xóa cả từ.
> 3. **Nhấn Backspace không xóa nhầm đoạn text cũ** — `Backspace` luôn gửi thẳng 1 phím xóa duy nhất, không bao giờ xung đột pre-edit với autocomplete trên Chrome, Electron, VS Code, Discord hay Terminal.

---

## Tính năng chính

- **4 kiểu gõ**: **VNI**, **Telex**, **Simple Telex**, và **Hybrid (VNI + Telex cùng lúc)** — VD: `tie6ngs` → `tiếng`, `dduoc75` → `được`.
- **Viết tắt với chữ `đ`**: `ddc` → `đc`, `ddk` → `đk`, `ddt` → `đt` (gõ 3 chữ `d` `dddc` → `ddc`), bên VNI hỗ trợ cả `d9c` và `dc9` → `đc` (`d99c` → `d9c`).
- **Tùy biến chi tiết phím `w`**: tách riêng 2 công tắc — tắt gõ `w` đầu từ / đứng riêng thành `ư`, hoặc tắt hẳn `w` bỏ dấu `ă/ơ/ư` (cực tiện cho chế độ `Hybrid` + số `7`/`8`).
- **Bỏ dấu tự do, kiểm tra chính tả & tự khôi phục tiếng Anh**: hỗ trợ cả kiểu cũ (`òa, úy`) lẫn kiểu mới (`oà, uý`), ghép `ươ/gi/qu`, giữ nguyên từ tiếng Anh (`window`, `software`, `config`, `pass123`, `user1`).
- **Tự động nhận diện Wayland & Xorg**:
  - **Wayland**: `zwp_virtual_keyboard_v1` với keymap XKB tĩnh 34 keycode 4 tầng (`Shift` + `Level3/Mod5` cho đủ 134 ký tự tiếng Việt, tránh toàn bộ phím `XF86Audio*`/`XF86AudioMicMute`/`XF86ScreenSaver`) trên một luồng FIFO duy nhất.
  - **Xorg / X11**: `XTest` (`x11rb` thuần Rust, không cần thư viện C Xlib) + ánh xạ Unicode keysym (`0x0100_0000 | codepoint`) và tự khôi phục keymap khi thoát.
- **Smart Switch theo ứng dụng**: tự nhớ trạng thái `V`/`E` cho từng cửa sổ qua Hyprland IPC (`.socket2.sock`) hoặc X11 `_NET_ACTIVE_WINDOW` (`WM_CLASS`).
- **Giao diện cấu hình dạng Popup phong cách KDE Plasma 6 System Settings** (`unikey-gui`): tự động float giữa màn hình (nhấn `Esc` để đóng nhanh), thanh tìm kiếm + sidebar phân nhóm icon màu + công tắc `Tiếng Việt` trực tiếp trên sidebar, trình ghi phím tắt tùy chỉnh kiểu KDE `KKeySequenceWidget` (hỗ trợ cả tổ hợp bổ trợ như `Ctrl+Alt`, `Ctrl+Shift`, `Alt+Shift` lẫn phím ký tự như `Alt+Z`, `Ctrl+Space`, `Super+Space`), bảng gõ tắt (macro giữ viết hoa), công cụ chuyển mã `Unicode ↔ TCVN3 (ABC) ↔ VNI Windows` và icon System Tray **`V` đỏ / `E` xanh**.

---

## Bảng tương thích (Thực tế & Lý thuyết)

| Môi trường / Display Server | Backend | Trạng thái | Smart Switch theo cửa sổ | Ghi chú kỹ thuật |
| :--- | :--- | :---: | :---: | :--- |
| **Hyprland** (Wayland + XWayland) | `zwp_virtual_keyboard_v1` | ✅ **Đã test thực tế** | ✅ Hyprland IPC | Hoạt động mượt trên Kitty, trình duyệt, app GTK/Qt/Electron và XWayland. |
| **Sway / River / Wayfire / LabWC / Niri / DWL** (wlroots / Smithay Wayland) | `zwp_virtual_keyboard_v1` | 🟡 **Tương thích theo lý thuyết** | ⚪ Tạm nghỉ | Các compositor này đều expose `zwp_virtual_keyboard_manager_v1`. Click chuột & phím điều hướng vẫn tự reset bình thường. |
| **Xorg / X11** (i3, bspwm, dwm, AwesomeWM, XFCE, MATE, Cinnamon, KDE X11, GNOME X11) | `XTest` (`x11rb`) | 🟡 **Tương thích theo lý thuyết** | ✅ `_NET_ACTIVE_WINDOW` | Hỗ trợ đủ 134 ký tự Unicode qua `ChangeKeyboardMapping` (tĩnh nếu còn ≥ 67 keycode trống, tự fallback LRU động nếu ít hơn) và tự hoàn trả keymap khi tắt. |
| **GNOME Wayland (Mutter)** | — | ❌ **Chưa hỗ trợ** | — | Mutter không cung cấp giao thức `zwp_virtual_keyboard_manager_v1` vì mô hình bảo mật. Cần backend `libei` / XDG RemoteDesktop Portal hoặc plugin IBus/Fcitx5 dùng `unikey-core` trong tương lai. |
| **KDE Plasma Wayland (KWin)** | — | ❌ **Chưa hỗ trợ** | — | KWin không expose `zwp_virtual_keyboard_v1` cho client thường (chỉ mở cho input-method đặc quyền hoặc portal `libei`). Trên phiên **KDE X11** vẫn chạy bình thường qua backend `x11`. |

> **Lưu ý về phân tích lý thuyết trên Xorg & wlroots khác:**
> - **Xorg (`x11.rs`)**: Dùng chuẩn X11 core `GetKeyboardMapping`/`ChangeKeyboardMapping` + `XTEST` extension (giống cơ chế của `xdotool` và chế độ XTest của `ibus-bamboo`). Nếu X server chỉ còn ít keycode trống (< 67), daemon tự dùng vòng đệm LRU động + `2ms` chờ `MappingNotify`. Một số game dùng Raw Input (`XI_RawKeyPress`) có thể đọc trực tiếp `uinput` thay vì `XTest`; khi chơi game nên chuyển sang chế độ **`E` (English)** để 100% phím đi thẳng qua `uinput` phần cứng.
> - **App dùng XWayland trên Wayland (Steam, Electron cũ, Wine/Proton)**: Hyprland chuyển tiếp sự kiện từ `zwp_virtual_keyboard_v1` sang XWayland (cả 34 keycode tiếng Việt đều nằm trong giới hạn 8-bit X11 `8..=255` và tránh hoàn toàn `XF86Audio*`, `XF86AudioMicMute`, `XF86MonBrightness*`, `XF86ScreenSaver`, `KEY_POWER`, `KEY_PAUSE`).
> - **Bố cục bàn phím**: Hiện map đầu vào `evdev` theo bố cục chuẩn **US QWERTY** (`kb_layout = "us"`).

---

## Tech Stack & Cấu trúc dự án

- **Ngôn ngữ**: Rust (edition 2024, `rustc >= 1.85`)
- **Input cấp thấp**: `evdev` 0.13 (đọc bàn phím/chuột + `uinput` pass-through có RAII Drop guard)
- **Wayland**: `wayland-client` 0.31 + `wayland-protocols-misc` (`zwp_virtual_keyboard_v1`)
- **Xorg / X11**: `x11rb` 0.14 (thuần Rust, feature `xtest`)
- **System Tray**: `ksni` 0.3 (`StatusNotifierItem` với `async-io` trên luồng nền chống deadlock)
- **GUI**: `gtk4` 0.11 (popup phong cách KDE Plasma 6 System Settings / Breeze Dark)

```text
unikey-linux/
├── Cargo.toml
├── LICENSE
├── crates/
│   ├── unikey-core/          # Lõi xử lý tiếng Việt thuần Rust (không phụ thuộc OS, unit test đầy đủ)
│   │   └── src/
│   │       ├── config.rs     # Cấu hình TOML (~/.config/unikey-linux/config.toml)
│   │       ├── vietnamese.rs # Bảng 134 ký tự, phân tích âm tiết, luật đặt dấu & chính tả
│   │       ├── engine.rs     # State machine VNI / Telex / Simple Telex / Hybrid + Word History + Macro
│   │       ├── charset.rs    # Chuyển mã Unicode ↔ TCVN3 (ABC) ↔ VNI Windows
│   │       └── ipc.rs        # Giao thức JSON IPC dùng chung
│   ├── unikey-daemon/        # Binary `unikey-linux`: evdev + uinput + Wayland/X11 + Hyprland/X11 watcher + Tray
│   │   └── src/
│   │       ├── main.rs       # CLI (--check, --backend, --dump-keymap) & điều phối daemon
│   │       ├── injector.rs   # Trait `TextInjector` & tự động chọn backend Wayland/X11
│   │       ├── wayland.rs    # Wayland `zwp_virtual_keyboard_v1` + keymap XKB tĩnh 34 phím 4 tầng (134 ký tự)
│   │       ├── x11.rs        # Xorg `XTest` + Unicode keysym + `_NET_ACTIVE_WINDOW` watcher
│   │       ├── input.rs      # `evdev` grabber, `uinput` pass-through, lazy Shift, hotkey Ctrl+Shift / Alt+Z
│   │       ├── hyprland.rs   # Hyprland `.socket2.sock` activewindow watcher
│   │       ├── tray.rs       # System Tray icon V/E không chặn luồng phím
│   │       └── ipc_server.rs # Unix socket IPC & chuyển mã clipboard (Wayland/Xorg)
│   ├── unikey-ctl/           # Binary `unikey-ctl`: CLI điều khiển & JSON cho Waybar
│   └── unikey-gui/           # Binary `unikey-gui`: Popup cấu hình GTK4 phong cách KDE Plasma 6 System Settings
├── scripts/
│   ├── install.sh            # Build release & cài vào ~/.local/bin + systemd user + .desktop
│   ├── switch-to-unikey.sh   # Tạm tắt fcitx5/ibus và chạy unikey-linux
│   └── switch-back-fcitx5.sh # Tắt unikey-linux và bật lại fcitx5
├── systemd/
│   ├── unikey-linux.service  # Systemd user unit
│   └── unikey-gui.desktop    # Desktop entry mở GUI từ launcher
└── udev/
    └── 99-unikey-uinput.rules # Quy tắc udev cấp quyền /dev/uinput cho nhóm `input`
```

---

## Yêu cầu hệ thống (Prerequisites)

### 1. Gói hệ thống để biên dịch & chạy

**Arch Linux / EndeavourOS / CachyOS:**
```bash
sudo pacman -S --needed rust base-devel pkgconf gtk4 wayland libxkbcommon
# Công cụ clipboard (chọn theo display server bạn dùng):
sudo pacman -S --needed wl-clipboard   # Nếu dùng Wayland
sudo pacman -S --needed xclip          # Nếu dùng Xorg/X11
```

**Ubuntu / Debian / Pop!_OS:**
```bash
sudo apt update
sudo apt install -y build-essential pkg-config libgtk-4-dev libwayland-dev libxkbcommon-dev
# Clipboard:
sudo apt install -y wl-clipboard       # Wayland
sudo apt install -y xclip              # Xorg/X11
```

**Fedora:**
```bash
sudo dnf install -y gcc pkgconf-pkg-config gtk4-devel wayland-devel libxkbcommon-devel
# Clipboard:
sudo dnf install -y wl-clipboard       # Wayland
sudo dnf install -y xclip              # Xorg/X11
```

*(Nếu hệ thống chưa có Rust mới >= 1.85, cài qua [rustup](https://rustup.rs/).)*

### 2. Cấp quyền đọc phím & tạo bàn phím ảo (`/dev/input` và `/dev/uinput`)

`unikey-linux` **không cần chạy bằng `root`**, chỉ cần user thuộc nhóm `input` và có quyền ghi `/dev/uinput`:

```bash
# 1. Thêm user hiện tại vào nhóm input
sudo usermod -aG input "$USER"

# 2. Cài rule udev cho /dev/uinput và nạp module kernel uinput
sudo install -m 644 udev/99-unikey-uinput.rules /etc/udev/rules.d/99-unikey-uinput.rules
echo "uinput" | sudo tee /etc/modules-load.d/uinput.conf >/dev/null
sudo modprobe uinput
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=misc --attr-match=name=uinput
```

> **Quan trọng:** Sau khi chạy `usermod -aG input "$USER"`, hãy **đăng xuất và đăng nhập lại** (hoặc khởi động lại máy) để nhóm `input` có hiệu lực. Kiểm tra lại bằng lệnh `groups` (có chữ `input`) và `ls -l /dev/uinput`.

---

## Cài đặt & Sử dụng nhanh

### Cách 1 — Cài nhanh 1 lệnh trực tiếp từ GitHub (khuyên dùng)
```bash
# Cài cơ bản (build & cài vào ~/.local/bin + systemd user + .desktop)
curl -fsSL https://raw.githubusercontent.com/minsdevv/unikey-linux/main/install.sh | bash

# Hoặc cài trọn gói (tự cài gói hệ thống + cấp quyền uinput/input + bật systemd service):
curl -fsSL https://raw.githubusercontent.com/minsdevv/unikey-linux/main/install.sh | bash -s -- --with-deps --setup-uinput --enable-service
```

### Cách 2 — Clone repo & chạy `./install.sh`
```bash
git clone https://github.com/minsdevv/unikey-linux.git
cd unikey-linux

# Cài đầy đủ (xem thêm tùy chọn bằng ./install.sh --help)
./install.sh --setup-uinput --enable-service

# Kiểm tra môi trường (an toàn, chỉ đọc, không grab phím)
unikey-linux --check

# Gỡ cài đặt (thêm --purge nếu muốn xóa luôn ~/.config/unikey-linux)
./install.sh --uninstall
```

*(Đảm bảo `~/.local/bin` nằm trong `$PATH` của shell. Các cờ hữu ích của `install.sh`: `--with-deps`, `--setup-uinput`, `--enable-service`, `--no-gui`, `--prefix <dir>`, `-y/--yes`, `--uninstall`, `--purge`.)*

### 2. Chạy thử ngay (tự tạm dừng `fcitx5` / `ibus-daemon` để tránh gõ trùng dấu)

**Trên Wayland (Hyprland / Sway / wlroots):**
```bash
./scripts/switch-to-unikey.sh
```

**Trên Xorg / X11 (i3, bspwm, XFCE, KDE X11, GNOME X11):**
```bash
./scripts/switch-to-unikey.sh
# Hoặc ép rõ backend X11:
./scripts/switch-to-unikey.sh --backend x11
```

Nhấn `Ctrl+C` ở terminal hoặc chạy `unikey-ctl quit` để dừng an toàn (mọi bàn phím vật lý và keymap X11 sẽ được tự động nhả/khôi phục ngay lập tức). Nếu muốn quay lại `fcitx5`, chạy `./scripts/switch-back-fcitx5.sh`.

### 3. Tự động khởi chạy cùng phiên đăng nhập

**Cách A — Systemd user (khuyên dùng cho cả Wayland & Xorg):**
```bash
systemctl --user enable --now unikey-linux.service
```

**Cách B — Cấu hình Window Manager trực tiếp:**
- **Hyprland** (`~/.config/hypr/hyprland.conf` — nhớ bỏ `exec-once = fcitx5 -d`):
  ```ini
  exec-once = ~/.local/bin/unikey-linux
  ```
- **Sway** (`~/.config/sway/config`):
  ```ini
  exec ~/.local/bin/unikey-linux
  ```
- **i3 / bspwm / Xorg** (`~/.config/i3/config` hoặc `~/.xinitrc`):
  ```ini
  exec --no-startup-id ~/.local/bin/unikey-linux --backend x11
  ```

---

## Phím tắt, CLI & Waybar

| Phím tắt / Lệnh | Chức năng |
| :--- | :--- |
| `Ctrl + Shift` *(nhả ra không bấm thêm phím thứ 3)* | Chuyển Tiếng Việt (`V`) ↔ Tiếng Anh (`E`) |
| `Alt + Z` | Chuyển Tiếng Việt (`V`) ↔ Tiếng Anh (`E`) |
| `Ctrl + Shift + F6` hoặc `unikey-gui` | Mở giao diện cấu hình & chuyển mã GTK4 |
| `unikey-ctl status` | Xem trạng thái, kiểu gõ & cửa sổ đang active |
| `unikey-ctl toggle` / `on` / `off` | Bật/tắt chế độ Tiếng Việt |
| `unikey-ctl method vni \| telex \| simple-telex \| hybrid` | Đổi kiểu gõ nóng không cần khởi động lại |
| `unikey-ctl convert --from tcvn3 --to unicode [--strip-tone]` | Chuyển mã nội dung Clipboard |
| `unikey-ctl waybar` | Xuất JSON cho custom module Waybar |
| `unikey-ctl reload` | Tải lại `~/.config/unikey-linux/config.toml` |
| `unikey-ctl quit` | Tắt daemon an toàn |

**Ví dụ cấu hình Waybar (`~/.config/waybar/config.jsonc`):**
```jsonc
"custom/unikey": {
  "exec": "unikey-ctl waybar",
  "return-type": "json",
  "interval": 1,
  "on-click": "unikey-ctl toggle",
  "on-click-right": "unikey-gui"
}
```

---

## Tham khảo cấu hình (`~/.config/unikey-linux/config.toml`)

Tệp cấu hình tự sinh khi chạy lần đầu và có thể chỉnh trực quan bằng `unikey-gui`:

```toml
enabled = true
input_method = "vni"          # "vni" | "telex" | "simple-telex" | "hybrid"
modern_tone_style = false     # false = òa, úy | true = oà, uý
free_marking = true
spell_check = true
auto_non_vn_restore = true
process_w_at_begin = false    # true: gõ w đứng riêng/đầu từ thành ư
telex_w_horn = true           # false: giữ w thuần (rất hợp cho mode hybrid + số 7/8)
allow_dd_abbrev = true        # ddc/d9c/dc9 -> đc, dddc -> ddc
backspace_restore = true      # Khôi phục từ khi nhấn Backspace qua dấu cách
macro_enabled = true
toggle_shortcuts = ["Ctrl+Shift", "Alt+Z"]  # Tùy chỉnh tự do: ["Ctrl+Alt"], ["Ctrl+Space"], ["Alt+Shift"], ...
gui_shortcut = "Ctrl+Shift+F6"              # Phím mở popup cấu hình KDE Breeze
smart_switch = true           # Nhớ V/E theo từng cửa sổ (Hyprland / X11)
english_apps = ["kitty"]      # Các window class mặc định tắt tiếng Việt
omnibox_fix = "off"           # "off" | "auto" | "dot" | "space"
key_delay_us = 250            # Độ trễ giữa từng phím tổng hợp (µs)
min_replace_gap_ms = 50       # Giãn cách tối thiểu giữa 2 lần đổi dấu liên tiếp (ms)

[macros]
vn = "việt nam"
```

---

## Kiểm thử & Phát triển

```bash
# Chạy toàn bộ unit test (lõi tiếng Việt + XKB keymap + X11 keysym + chống deadlock tray)
cargo test --workspace

# Kiểm tra lint nghiêm ngặt
cargo clippy --workspace --all-targets -- -D warnings

# Chạy với debug log để soi từng phím & phép biến đổi
RUST_LOG=debug unikey-linux

# Xuất keymap XKB tĩnh để kiểm tra
unikey-linux --dump-keymap
```

---

## Xử lý sự cố (Troubleshooting)

- **`/dev/uinput not writable` hoặc `No physical keyboard found`**: User chưa thuộc nhóm `input` hoặc chưa cài `udev/99-unikey-uinput.rules`. Xem lại mục *Cấp quyền đọc phím* rồi đăng xuất/đăng nhập lại.
- **Gõ bị nhân đôi dấu hoặc vẫn có gạch chân**: `fcitx5` hoặc `ibus-daemon` vẫn đang chạy song song. Tắt chúng (hoặc dùng `./scripts/switch-to-unikey.sh`) và bỏ dòng khởi động `fcitx5`/`ibus` khỏi config WM/autostart.
- **Gõ nhanh 2 dấu liên tiếp bị mất chữ trên terminal TUI / Electron**: Mở `unikey-gui` → **Ứng dụng & Hiệu năng**, tăng `min_replace_gap_ms` (VD `50` → `70`) hoặc `key_delay_us` (`250` → `500`) rồi bấm **Áp dụng**.
- **Thanh địa chỉ Chrome/Firefox bị ăn mất ký tự đầu khi có gợi ý URL**: Mở `unikey-gui` → **Ứng dụng & Hiệu năng** → đổi *Sửa lỗi thanh địa chỉ trình duyệt* sang **Tự động (chỉ trình duyệt)**.
- **Lỗi `zwp_virtual_keyboard_manager_v1` trên GNOME / KDE Wayland**: Hai compositor này không mở protocol bàn phím ảo cho client thông thường. Bạn có thể chuyển sang phiên X11 (`--backend x11`) hoặc dùng trên Hyprland / Sway / wlroots.

---

## Giấy phép

Phát hành theo giấy phép [MIT](LICENSE).
