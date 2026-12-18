#!/usr/bin/env bash
set -euo pipefail

if pgrep -x unikey-linux >/dev/null 2>&1; then
    echo "==> Đang dừng unikey-linux..."
    pkill -TERM -x unikey-linux || true
    sleep 0.4
fi

if ! pgrep -x fcitx5 >/dev/null 2>&1; then
    echo "==> Khởi động lại fcitx5..."
    nohup fcitx5 -d >/dev/null 2>&1 &
fi

echo "Đã chuyển về fcitx5."
