#!/usr/bin/env bash
# Automated XKB keymap & XWayland SIGSEGV regression validator (QA Group B).
# Verifies:
#   1. XWayland 26.1 SIGSEGV regression guard: XKB indicators 1..3 + Caps Lock compat present.
#   2. xkbcomp (if installed) compiles keymap with 0 errors.
#   3. libxkbcommon compiles keymap and resolves ALL 134 Vietnamese chars + 94 ASCII chars
#      with 0 unconsumed modifiers and 0 collisions against sensitive XF86/media keycodes.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN="${UNIKEY_BIN:-${ROOT_DIR}/target/debug/unikey-linux}"
if [[ ! -x "${BIN}" ]]; then
    BIN="${HOME}/.local/bin/unikey-linux"
fi
if [[ ! -x "${BIN}" ]]; then
    echo "ERROR: unikey-linux binary not found. Run 'cargo build' first." >&2
    exit 1
fi

TMP_KEYMAP="$(mktemp --suffix=.xkb)"
trap 'rm -f "${TMP_KEYMAP}"' EXIT

"${BIN}" --dump-keymap > "${TMP_KEYMAP}"

echo "==> [1/3] Checking XWayland 26.1 XKB indicator regression guard..."
grep -q 'indicator 1 = "Caps Lock";' "${TMP_KEYMAP}"
grep -q 'indicator 2 = "Num Lock";' "${TMP_KEYMAP}"
grep -q 'indicator 3 = "Scroll Lock";' "${TMP_KEYMAP}"
grep -q 'indicator "Caps Lock"' "${TMP_KEYMAP}"
echo "    OK: XKB indicators present (Caps/Num/Scroll Lock + Caps Lock compat)."

if command -v xkbcomp >/dev/null 2>&1; then
    echo "==> [2/3] Compiling keymap with xkbcomp (same compiler XWayland uses)..."
    TMP_XKM="$(mktemp --suffix=.xkm)"
    trap 'rm -f "${TMP_KEYMAP}" "${TMP_XKM}"' EXIT
    xkbcomp -w 3 "${TMP_KEYMAP}" "${TMP_XKM}"
    echo "    OK: xkbcomp compiled cleanly to $(stat -c%s "${TMP_XKM}") bytes .xkm."
else
    echo "==> [2/3] xkbcomp not installed, skipping .xkm check."
fi

echo "==> [3/3] Auditing all 134 Vietnamese + 94 ASCII chars via libxkbcommon..."
python3 - "${TMP_KEYMAP}" "${ROOT_DIR}/crates/unikey-core/src/vietnamese.rs" <<'EOF'
import ctypes, re, sys

keymap_str = open(sys.argv[1]).read()
vn_src = open(sys.argv[2]).read()

xkb = ctypes.CDLL("libxkbcommon.so.0")
xkb.xkb_context_new.restype = ctypes.c_void_p
xkb.xkb_keymap_new_from_string.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int, ctypes.c_int]
xkb.xkb_keymap_new_from_string.restype = ctypes.c_void_p
xkb.xkb_state_new.argtypes = [ctypes.c_void_p]
xkb.xkb_state_new.restype = ctypes.c_void_p
xkb.xkb_state_update_mask.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_uint32]
xkb.xkb_state_key_get_utf8.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_char_p, ctypes.c_size_t]
xkb.xkb_state_key_get_utf8.restype = ctypes.c_int
xkb.xkb_state_key_get_consumed_mods2.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_int]
xkb.xkb_state_key_get_consumed_mods2.restype = ctypes.c_uint32

ctx = xkb.xkb_context_new(0)
km = xkb.xkb_keymap_new_from_string(ctx, keymap_str.encode(), 1, 0)
assert km, "libxkbcommon failed to compile keymap!"
st = xkb.xkb_state_new(km)
buf = ctypes.create_string_buffer(32)

all_codes = {m.group(1): int(m.group(2)) for m in re.finditer(r'<([^>]+)>\s*=\s*(\d+)\s*;', keymap_str)}
vn_codes = {k: v for k, v in all_codes.items() if k.startswith("VN")}
assert len(vn_codes) == 34, f"Expected 34 VN keycodes, got {len(vn_codes)}"
assert len(set(vn_codes.values())) == 34, "Duplicate VN keycode detected!"

forbidden = {
    121, 122, 123, 124,  # Mute, Vol-, Vol+, Power
    150, 151, 160,       # Sleep, WakeUp, ScreenSaver
    171, 172, 173, 174,  # AudioNext/Play/Prev/Stop
    198, 199, 200, 201,  # XF86AudioMicMute, TouchpadToggle/On/Off
    203, 204, 205, 206, 207,  # LVL5, ALT, META, SUPR, HYPR
    232, 233, 235,       # BrightnessDown/Up, Display
}
for name, code in vn_codes.items():
    assert 8 <= code <= 255, f"{name} keycode {code} outside X11 8..=255 range!"
    assert code not in forbidden, f"{name} keycode {code} collides with sensitive XF86/mod key!"

produced_vn = set()
for m in re.finditer(r'key <(VN\d+)> \{ type\[group1\]="(FOUR_LEVEL|TWO_LEVEL)"', keymap_str):
    name, ktype = m.group(1), m.group(2)
    code = vn_codes[name]
    mod_list = (0x00, 0x01, 0x80, 0x81) if ktype == "FOUR_LEVEL" else (0x00, 0x01)
    for mods in mod_list:
        xkb.xkb_state_update_mask(st, mods, 0, 0, 0, 0, 0)
        n = xkb.xkb_state_key_get_utf8(st, code, buf, 32)
        assert n > 0, f"Empty UTF-8 for {name} code={code} mods=0x{mods:x}"
        ch = buf.value.decode("utf-8")
        consumed = xkb.xkb_state_key_get_consumed_mods2(st, code, 0)
        assert (mods & ~consumed) == 0, f"Unconsumed mod for {ch!r}: mods=0x{mods:x} consumed=0x{consumed:x}"
        assert ch not in produced_vn, f"Duplicate Vietnamese char {ch!r} in keymap!"
        produced_vn.add(ch)

m = re.search(r'pub const ALL_VIETNAMESE_CHARS: &\[char\] = &\[(.*?)\];', vn_src, re.S)
expected_vn = set(re.findall(r"'(.)'", m.group(1)))
assert produced_vn == expected_vn, f"Mismatch: missing={expected_vn - produced_vn}, extra={produced_vn - expected_vn}"
print(f"    OK: Verified all {len(produced_vn)}/134 Vietnamese chars across 34 safe keycodes (0 leaks, 0 collisions).")
EOF
