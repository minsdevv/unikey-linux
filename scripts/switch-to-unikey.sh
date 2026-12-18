#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${HOME}/.local/bin/unikey-linux"
if [[ ! -x "${BIN}" ]]; then
    BIN="${ROOT_DIR}/target/release/unikey-linux"
fi

if [[ ! -x "${BIN}" ]]; then
    echo "Chưa tìm thấy binary unikey-linux. Hãy chạy scripts/install.sh hoặc cargo build --release trước." >&2
    exit 1
fi

for ime in fcitx5 ibus-daemon; do
    if pgrep -x "${ime}" >/dev/null 2>&1; then
        echo "==> Đang dừng ${ime} để tránh xung đột pre-edit..."
        pkill -x "${ime}" || true
        sleep 0.4
    fi
done

if pgrep -x unikey-linux >/dev/null 2>&1; then
    echo "==> unikey-linux đã đang chạy."
    exit 0
fi

echo "==> Đang khởi chạy ${BIN} (nhấn Ctrl+C để dừng và tự nhả bàn phím an toàn)..."
exec "${BIN}" "$@"
