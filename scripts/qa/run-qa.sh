#!/usr/bin/env bash
# Run the full local automated QA gate for unikey-linux.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${ROOT_DIR}"

echo "=== [1/5] cargo fmt --check ==="
cargo fmt --all -- --check

echo "=== [2/5] cargo clippy --workspace --all-targets -- -D warnings ==="
cargo clippy --workspace --all-targets -- -D warnings

echo "=== [3/5] cargo test --workspace (unit + tricky + 24k dictionary + QA suite) ==="
cargo test --workspace

echo "=== [4/5] XKB & XWayland 26.1 SIGSEGV regression validation ==="
cargo build --bin unikey-linux
chmod +x scripts/qa/xkb-validate.sh
./scripts/qa/xkb-validate.sh

echo "=== [5/5] Preflight environment check (read-only) ==="
./target/debug/unikey-linux --check

echo ""
echo "ALL AUTOMATED QA GATES PASSED!"
