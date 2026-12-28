#!/usr/bin/env bash
# Unikey Linux — Public Installer & Uninstaller
# Usage (one-liner from GitHub):
#   curl -fsSL https://raw.githubusercontent.com/minsdevv/unikey-linux/main/install.sh | bash
#
# Usage (from cloned repo):
#   ./install.sh [OPTIONS]
#
# Options:
#   --with-deps        Install system build/runtime packages via distro package manager
#   --setup-uinput     Add current user to 'input' group and install udev rule for /dev/uinput
#   --enable-service   Enable and start/restart systemd user service (unikey-linux.service)
#   --no-gui           Build and install daemon + CLI only (skip GTK4 unikey-gui)
#   --prefix <dir>     Install prefix (default: ~/.local)
#   --branch <ref>     Git branch/tag when running via curl | bash (default: main)
#   -y, --yes          Non-interactive mode (accept defaults without prompting)
#   --uninstall        Remove installed binaries, systemd unit, and desktop entry
#   --purge            With --uninstall: also remove ~/.config/unikey-linux
#   -h, --help         Show this help message
set -euo pipefail

REPO_URL="${UNIKEY_REPO_URL:-https://github.com/minsdevv/unikey-linux.git}"
REPO_BRANCH="main"
PREFIX="${HOME}/.local"
WITH_DEPS=0
SETUP_UINPUT=0
ENABLE_SERVICE=0
NO_GUI=0
ASSUME_YES=0
UNINSTALL=0
PURGE=0

TMP_CLONE_DIR=""
cleanup() {
    if [[ -n "${TMP_CLONE_DIR}" && -d "${TMP_CLONE_DIR}" ]]; then
        rm -rf "${TMP_CLONE_DIR}"
    fi
}
trap cleanup EXIT

info()  { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
ok()    { printf '\033[1;32m[OK]\033[0m %s\n' "$*"; }
warn()  { printf '\033[1;33m[WARN]\033[0m %s\n' "$*"; }
err()   { printf '\033[1;31m[ERR]\033[0m %s\n' "$*" >&2; }

usage() {
    sed -n '2,19p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --with-deps)      WITH_DEPS=1 ;;
        --setup-uinput)   SETUP_UINPUT=1 ;;
        --enable-service) ENABLE_SERVICE=1 ;;
        --no-gui)         NO_GUI=1 ;;
        --prefix)
            [[ $# -ge 2 ]] || { err "--prefix requires a path"; exit 1; }
            PREFIX="$2"
            shift
            ;;
        --branch)
            [[ $# -ge 2 ]] || { err "--branch requires a branch/tag name"; exit 1; }
            REPO_BRANCH="$2"
            shift
            ;;
        -y|--yes)         ASSUME_YES=1 ;;
        --uninstall)      UNINSTALL=1 ;;
        --purge)          PURGE=1 ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            err "Unknown option: $1 (use --help)"
            exit 1
            ;;
    esac
    shift
done

if [[ "${EUID}" -eq 0 ]]; then
    err "Không chạy script này bằng root/sudo! Script sẽ tự gọi sudo khi cần cài gói hoặc udev."
    exit 1
fi

BIN_DIR="${PREFIX}/bin"
SYSTEMD_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/systemd/user"
APPS_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/applications"
CONFIG_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/unikey-linux"

ask_yn() {
    local prompt="$1"
    local default="${2:-n}"
    if [[ "${ASSUME_YES}" -eq 1 ]]; then
        [[ "${default}" == "y" ]]
        return
    fi
    if [[ ! -t 0 ]]; then
        [[ "${default}" == "y" ]]
        return
    fi
    local hint="[y/N]"
    [[ "${default}" == "y" ]] && hint="[Y/n]"
    local reply=""
    read -r -p "${prompt} ${hint} " reply || true
    reply="${reply:-${default}}"
    [[ "${reply,,}" == "y" || "${reply,,}" == "yes" ]]
}

do_uninstall() {
    info "Đang gỡ cài đặt unikey-linux..."
    if [[ "${SYSTEMD_DIR}" == "${HOME}/.config/systemd/user" ]] && command -v systemctl >/dev/null 2>&1; then
        systemctl --user disable --now unikey-linux.service 2>/dev/null || true
    fi
    if [[ "${PREFIX}" == "${HOME}/.local" ]] && command -v "${BIN_DIR}/unikey-ctl" >/dev/null 2>&1; then
        "${BIN_DIR}/unikey-ctl" quit 2>/dev/null || true
    fi

    rm -f "${BIN_DIR}/unikey-linux" \
          "${BIN_DIR}/unikey-ctl" \
          "${BIN_DIR}/unikey-gui" \
          "${SYSTEMD_DIR}/unikey-linux.service" \
          "${APPS_DIR}/unikey-gui.desktop"

    if [[ "${SYSTEMD_DIR}" == "${HOME}/.config/systemd/user" ]] && command -v systemctl >/dev/null 2>&1; then
        systemctl --user daemon-reload 2>/dev/null || true
    fi

    if [[ "${PURGE}" -eq 1 ]]; then
        rm -rf "${CONFIG_DIR}"
        ok "Đã xóa luôn thư mục cấu hình ${CONFIG_DIR}."
    else
        info "Giữ lại file cấu hình tại ${CONFIG_DIR} (dùng --uninstall --purge để xóa sạch)."
    fi
    ok "Đã gỡ cài đặt unikey-linux xong."
}

if [[ "${UNINSTALL}" -eq 1 ]]; then
    do_uninstall
    exit 0
fi

detect_distro() {
    if [[ -r /etc/os-release ]]; then
        # shellcheck disable=SC1091
        . /etc/os-release
        echo "${ID:-unknown}:${ID_LIKE:-}"
    else
        echo "unknown:"
    fi
}

install_system_deps() {
    local distro_info
    distro_info="$(detect_distro)"
    local is_wayland=0
    [[ -n "${WAYLAND_DISPLAY:-}" ]] && is_wayland=1

    info "Đang cài đặt các gói phụ thuộc hệ thống (${distro_info%%:*})..."
    if command -v pacman >/dev/null 2>&1; then
        local pkgs=(base-devel pkgconf wayland libxkbcommon)
        [[ "${NO_GUI}" -eq 0 ]] && pkgs+=(gtk4)
        if [[ "${is_wayland}" -eq 1 ]]; then
            pkgs+=(wl-clipboard)
        else
            pkgs+=(xclip)
        fi
        sudo pacman -S --needed --noconfirm "${pkgs[@]}"
    elif command -v apt-get >/dev/null 2>&1; then
        local pkgs=(build-essential pkg-config libwayland-dev libxkbcommon-dev)
        [[ "${NO_GUI}" -eq 0 ]] && pkgs+=(libgtk-4-dev)
        if [[ "${is_wayland}" -eq 1 ]]; then
            pkgs+=(wl-clipboard)
        else
            pkgs+=(xclip)
        fi
        sudo apt-get update
        sudo apt-get install -y "${pkgs[@]}"
    elif command -v dnf >/dev/null 2>&1; then
        local pkgs=(gcc pkgconf-pkg-config wayland-devel libxkbcommon-devel)
        [[ "${NO_GUI}" -eq 0 ]] && pkgs+=(gtk4-devel)
        if [[ "${is_wayland}" -eq 1 ]]; then
            pkgs+=(wl-clipboard)
        else
            pkgs+=(xclip)
        fi
        sudo dnf install -y "${pkgs[@]}"
    elif command -v zypper >/dev/null 2>&1; then
        local pkgs=(gcc pkg-config wayland-devel libxkbcommon-devel)
        [[ "${NO_GUI}" -eq 0 ]] && pkgs+=(gtk4-devel)
        if [[ "${is_wayland}" -eq 1 ]]; then
            pkgs+=(wl-clipboard)
        else
            pkgs+=(xclip)
        fi
        sudo zypper --non-interactive install "${pkgs[@]}"
    else
        warn "Không nhận diện được trình quản lý gói. Hãy tự cài: gcc/pkg-config, wayland-dev, libxkbcommon-dev, gtk4-dev, wl-clipboard/xclip."
    fi
}

setup_uinput_permissions() {
    local root_dir="$1"
    local need_relogin=0

    if [[ " $(id -nG "${USER}") " != *" input "* ]]; then
        info "Thêm user '${USER}' vào nhóm 'input'..."
        sudo usermod -aG input "${USER}"
        need_relogin=1
    else
        ok "User '${USER}' đã thuộc nhóm 'input'."
    fi

    if [[ ! -f /etc/udev/rules.d/99-unikey-uinput.rules ]]; then
        info "Cài đặt udev rule cho /dev/uinput..."
        sudo install -m 644 "${root_dir}/udev/99-unikey-uinput.rules" /etc/udev/rules.d/99-unikey-uinput.rules
    else
        ok "udev rule /etc/udev/rules.d/99-unikey-uinput.rules đã tồn tại."
    fi

    if [[ ! -f /etc/modules-load.d/uinput.conf ]]; then
        echo "uinput" | sudo tee /etc/modules-load.d/uinput.conf >/dev/null
    fi

    sudo modprobe uinput || true
    sudo udevadm control --reload-rules || true
    sudo udevadm trigger --subsystem-match=misc --attr-match=name=uinput || true

    if [[ "${need_relogin}" -eq 1 ]]; then
        warn "Bạn vừa được thêm vào nhóm 'input' — hãy ĐĂNG XUẤT và ĐĂNG NHẬP LẠI (hoặc reboot) để quyền /dev/input có hiệu lực."
    fi
}

check_rust_toolchain() {
    if ! command -v cargo >/dev/null 2>&1; then
        if [[ -x "${HOME}/.cargo/bin/cargo" ]]; then
            export PATH="${HOME}/.cargo/bin:${PATH}"
        else
            err "Không tìm thấy 'cargo' (cần Rust >= 1.85 cho edition 2024)."
            echo "Hãy cài Rust qua rustup rồi chạy lại:"
            echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
            exit 1
        fi
    fi

    local ver
    ver="$(rustc --version | awk '{print $2}')"
    info "Rust toolchain: rustc ${ver}"
}

resolve_source_dir() {
    local script_dir=""
    if [[ -n "${BASH_SOURCE[0]:-}" && -f "${BASH_SOURCE[0]}" ]]; then
        script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    fi

    if [[ -n "${script_dir}" && -f "${script_dir}/Cargo.toml" && -d "${script_dir}/crates/unikey-daemon" ]]; then
        echo "${script_dir}"
        return
    fi

    if [[ -f "${PWD}/Cargo.toml" && -d "${PWD}/crates/unikey-daemon" ]]; then
        echo "${PWD}"
        return
    fi

    if ! command -v git >/dev/null 2>&1; then
        err "Cần cài 'git' để tải mã nguồn khi chạy trực tiếp từ GitHub."
        exit 1
    fi

    TMP_CLONE_DIR="$(mktemp -d -t unikey-linux-install.XXXXXX)"
    info "Đang tải mã nguồn ${REPO_URL} (nhánh ${REPO_BRANCH})..." >&2
    git clone --depth 1 --branch "${REPO_BRANCH}" "${REPO_URL}" "${TMP_CLONE_DIR}" >&2
    echo "${TMP_CLONE_DIR}"
}

# --- Main flow ---

if [[ "${WITH_DEPS}" -eq 1 ]]; then
    install_system_deps
fi

check_rust_toolchain
ROOT_DIR="$(resolve_source_dir)"

info "Đang biên dịch bản release (có thể mất 1–2 phút lần đầu)..."
if [[ "${NO_GUI}" -eq 1 ]]; then
    cargo build --release --manifest-path "${ROOT_DIR}/Cargo.toml" -p unikey-daemon -p unikey-ctl
else
    cargo build --release --manifest-path "${ROOT_DIR}/Cargo.toml" --workspace
fi

mkdir -p "${BIN_DIR}" "${SYSTEMD_DIR}" "${APPS_DIR}"

install -m 755 "${ROOT_DIR}/target/release/unikey-linux" "${BIN_DIR}/unikey-linux"
install -m 755 "${ROOT_DIR}/target/release/unikey-ctl" "${BIN_DIR}/unikey-ctl"
if [[ "${NO_GUI}" -eq 0 ]]; then
    install -m 755 "${ROOT_DIR}/target/release/unikey-gui" "${BIN_DIR}/unikey-gui"
    install -m 644 "${ROOT_DIR}/systemd/unikey-gui.desktop" "${APPS_DIR}/unikey-gui.desktop"
fi

# Adjust ExecStart if a custom --prefix was requested
if [[ "${PREFIX}" == "${HOME}/.local" ]]; then
    install -m 644 "${ROOT_DIR}/systemd/unikey-linux.service" "${SYSTEMD_DIR}/unikey-linux.service"
else
    sed "s|%h/.local/bin/unikey-linux|${BIN_DIR}/unikey-linux|g" \
        "${ROOT_DIR}/systemd/unikey-linux.service" > "${SYSTEMD_DIR}/unikey-linux.service"
    chmod 644 "${SYSTEMD_DIR}/unikey-linux.service"
fi

if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload 2>/dev/null || true
fi

ok "Đã cài đặt vào ${BIN_DIR}:"
echo "  - unikey-linux (daemon + system tray V/E)"
echo "  - unikey-ctl   (CLI / Waybar)"
if [[ "${NO_GUI}" -eq 0 ]]; then
    echo "  - unikey-gui   (Popup cấu hình GTK4 kiểu KDE Plasma 6)"
fi

# Check uinput / input group permissions
if [[ "${SETUP_UINPUT}" -eq 1 ]]; then
    setup_uinput_permissions "${ROOT_DIR}"
elif [[ ! -w /dev/uinput ]] || [[ " $(id -nG "${USER}") " != *" input "* ]]; then
    warn "Chưa có đủ quyền /dev/uinput hoặc nhóm 'input'."
    if ask_yn "Cài luôn udev rule và thêm '${USER}' vào nhóm 'input' (cần sudo)?" "n"; then
        setup_uinput_permissions "${ROOT_DIR}"
    else
        echo "  Bạn có thể chạy lại với --setup-uinput sau."
    fi
fi

# Enable or restart systemd user service if requested or already active
if [[ "${SYSTEMD_DIR}" == "${HOME}/.config/systemd/user" ]] && command -v systemctl >/dev/null 2>&1; then
    if [[ "${ENABLE_SERVICE}" -eq 1 ]]; then
        info "Đang bật và khởi chạy unikey-linux.service..."
        systemctl --user enable --now unikey-linux.service
        ok "unikey-linux.service đang chạy."
    elif systemctl --user is-active --quiet unikey-linux.service 2>/dev/null; then
        info "Phát hiện unikey-linux.service đang chạy — khởi động lại để nạp bản mới..."
        systemctl --user restart unikey-linux.service
        ok "Đã khởi động lại unikey-linux.service."
    fi
fi

# Check PATH
if [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
    warn "${BIN_DIR} chưa có trong \$PATH của shell hiện tại."
    echo "  Thêm vào ~/.bashrc hoặc ~/.zshrc:  export PATH=\"${BIN_DIR}:\$PATH\""
fi

echo ""
echo "Bước tiếp theo:"
echo "  1. Kiểm tra môi trường:  ${BIN_DIR}/unikey-linux --check"
echo "  2. Bật tự chạy systemd:  systemctl --user enable --now unikey-linux.service"
if [[ "${NO_GUI}" -eq 0 ]]; then
    echo "  3. Mở giao diện cài đặt: ${BIN_DIR}/unikey-gui"
fi
echo "  4. Gỡ cài đặt khi cần:   ./install.sh --uninstall"
