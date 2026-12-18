#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
SYSTEMD_DIR="${HOME}/.config/systemd/user"
APPS_DIR="${HOME}/.local/share/applications"

echo "==> Building release binaries..."
cargo build --release --manifest-path "${ROOT_DIR}/Cargo.toml" --workspace

mkdir -p "${BIN_DIR}" "${SYSTEMD_DIR}" "${APPS_DIR}"

install -m 755 "${ROOT_DIR}/target/release/unikey-linux" "${BIN_DIR}/unikey-linux"
install -m 755 "${ROOT_DIR}/target/release/unikey-ctl" "${BIN_DIR}/unikey-ctl"
install -m 755 "${ROOT_DIR}/target/release/unikey-gui" "${BIN_DIR}/unikey-gui"
install -m 644 "${ROOT_DIR}/systemd/unikey-linux.service" "${SYSTEMD_DIR}/unikey-linux.service"
install -m 644 "${ROOT_DIR}/systemd/unikey-gui.desktop" "${APPS_DIR}/unikey-gui.desktop"

systemctl --user daemon-reload || true

echo ""
echo "Đã cài đặt xong vào ${BIN_DIR}:"
echo "  - unikey-linux (daemon + system tray V/E)"
echo "  - unikey-ctl   (CLI / Waybar)"
echo "  - unikey-gui   (Bảng điều khiển GTK4)"
echo ""
echo "Chạy kiểm tra nhanh:  unikey-linux --check"
echo "Chuyển từ fcitx5:     ${ROOT_DIR}/scripts/switch-to-unikey.sh"
echo "Bật tự chạy systemd:  systemctl --user enable --now unikey-linux.service"
