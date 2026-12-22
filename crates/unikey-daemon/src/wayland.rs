use anyhow::{Context, Result, anyhow};
use std::collections::HashMap;
use std::ffi::CString;
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::thread;
use std::time::{Duration, Instant};
use unikey_core::ALL_VIETNAMESE_CHARS;
use wayland_client::protocol::{wl_keyboard::KeymapFormat, wl_registry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

use crate::injector::TextInjector;

/// Standard evdev Backspace keycode (XKB 22).
pub const EVDEV_BACKSPACE: u32 = 14;
/// Standard evdev Enter keycode (XKB 36).
pub const EVDEV_ENTER: u32 = 28;
/// Standard evdev Space keycode (XKB 65).
pub const EVDEV_SPACE: u32 = 57;

/// XKB real modifier bitmasks (fixed by the X11/XKB protocol ABI).
const MOD_NONE: u32 = 0;
const MOD_SHIFT: u32 = 1 << 0; // 0x01
const MOD_LEVEL3: u32 = 1 << 7; // 0x80 (Mod5 / ISO_Level3_Shift / AltGr)
const MOD_SHIFT_LEVEL3: u32 = MOD_SHIFT | MOD_LEVEL3; // 0x81

/// 34 safe, non-colliding XKB keycodes (in range 8..=255) for all 134 Vietnamese characters
/// packed as 4-level keys (`[ lower_a, upper_a, lower_b, upper_b ]` via Shift + Mod5/LevelThree).
///
/// Why 34 × 4 levels instead of 67 × 2 levels?
/// Wayland compositors (notably Hyprland) evaluate global keybinds (e.g. `XF86AudioMicMute` on
/// XKB 198 / `KEY_F20`, `XF86ScreenSaver` on 160, `XF86Touchpad*` on 199..201) against the seat's
/// default `us + inet(evdev)` keymap rather than the virtual keyboard's custom keymap.
/// Packing 4 chars per key lets us use ONLY:
///   - 14 completely unmapped (`NoSymbol`) XKB keycodes in `us + inet(evdev)`,
///   - 14 non-XF86 legacy/CJK/Sun/F19 keycodes, and
///   - 6 ultra-obscure legacy XF86 keycodes never bound by compositors/DEs/laptops.
///
/// All 34 keycodes stay strictly within X11/XWayland's 8-bit keycode range `8..=255`.
const VIETNAMESE_QUAD_XKB_KEYCODES: [u32; 34] = [
    // 14 completely UNMAPPED (NoSymbol) keycodes in standard `us + inet(evdev)`:
    97, 103, 120, 132, 149, 154, 168, 178, 183, 184, 219, 222, 230, 248,
    // 14 non-XF86 safe keys (CJK/Sun/math/F19 — never globally bound):
    98, 99, 100, 101, 102, 126, 129, 130, 131, 138, 140, 187, 188, 197,
    // 6 ultra-obscure legacy XF86 keys (XF86Xfer/DOS/Go/Finance/Game/Shop):
    155, 159, 226, 227, 228, 229,
];

/// Standard US ASCII keys: (xkb_name, evdev_code, unshifted_char, unshifted_sym, shifted_char, shifted_sym)
const ASCII_KEYS: &[(&str, u32, char, &str, char, &str)] = &[
    ("TLDE", 41, '`', "grave", '~', "asciitilde"),
    ("AE01", 2, '1', "1", '!', "exclam"),
    ("AE02", 3, '2', "2", '@', "at"),
    ("AE03", 4, '3', "3", '#', "numbersign"),
    ("AE04", 5, '4', "4", '$', "dollar"),
    ("AE05", 6, '5', "5", '%', "percent"),
    ("AE06", 7, '6', "6", '^', "asciicircum"),
    ("AE07", 8, '7', "7", '&', "ampersand"),
    ("AE08", 9, '8', "8", '*', "asterisk"),
    ("AE09", 10, '9', "9", '(', "parenleft"),
    ("AE10", 11, '0', "0", ')', "parenright"),
    ("AE11", 12, '-', "minus", '_', "underscore"),
    ("AE12", 13, '=', "equal", '+', "plus"),
    ("AD01", 16, 'q', "q", 'Q', "Q"),
    ("AD02", 17, 'w', "w", 'W', "W"),
    ("AD03", 18, 'e', "e", 'E', "E"),
    ("AD04", 19, 'r', "r", 'R', "R"),
    ("AD05", 20, 't', "t", 'T', "T"),
    ("AD06", 21, 'y', "y", 'Y', "Y"),
    ("AD07", 22, 'u', "u", 'U', "U"),
    ("AD08", 23, 'i', "i", 'I', "I"),
    ("AD09", 24, 'o', "o", 'O', "O"),
    ("AD10", 25, 'p', "p", 'P', "P"),
    ("AD11", 26, '[', "bracketleft", '{', "braceleft"),
    ("AD12", 27, ']', "bracketright", '}', "braceright"),
    ("BKSL", 43, '\\', "backslash", '|', "bar"),
    ("AC01", 30, 'a', "a", 'A', "A"),
    ("AC02", 31, 's', "s", 'S', "S"),
    ("AC03", 32, 'd', "d", 'D', "D"),
    ("AC04", 33, 'f', "f", 'F', "F"),
    ("AC05", 34, 'g', "g", 'G', "G"),
    ("AC06", 35, 'h', "h", 'H', "H"),
    ("AC07", 36, 'j', "j", 'J', "J"),
    ("AC08", 37, 'k', "k", 'K', "K"),
    ("AC09", 38, 'l', "l", 'L', "L"),
    ("AC10", 39, ';', "semicolon", ':', "colon"),
    ("AC11", 40, '\'', "apostrophe", '"', "quotedbl"),
    ("AB01", 44, 'z', "z", 'Z', "Z"),
    ("AB02", 45, 'x', "x", 'X', "X"),
    ("AB03", 46, 'c', "c", 'C', "C"),
    ("AB04", 47, 'v', "v", 'V', "V"),
    ("AB05", 48, 'b', "b", 'B', "B"),
    ("AB06", 49, 'n', "n", 'N', "N"),
    ("AB07", 50, 'm', "m", 'M', "M"),
    ("AB08", 51, ',', "comma", '<', "less"),
    ("AB09", 52, '.', "period", '>', "greater"),
    ("AB10", 53, '/', "slash", '?', "question"),
];

/// Build the complete self-contained XKB keymap string and character -> (evdev_code, mod_mask) table.
pub fn build_vietnamese_xkb_keymap() -> (String, HashMap<char, (u32, u32)>) {
    let half = ALL_VIETNAMESE_CHARS.len() / 2;
    let vn_lower = &ALL_VIETNAMESE_CHARS[..half];
    let vn_upper = &ALL_VIETNAMESE_CHARS[half..];
    debug_assert!(VIETNAMESE_QUAD_XKB_KEYCODES.len() * 2 >= half);
    let mut char_map: HashMap<char, (u32, u32)> = HashMap::with_capacity(256);

    let mut keycodes_sec = String::from(
        "xkb_keycodes \"unikey_vn\" {\n\
         \tminimum = 8;\n\
         \tmaximum = 255;\n\
         \tindicator 1 = \"Caps Lock\";\n\
         \tindicator 2 = \"Num Lock\";\n\
         \tindicator 3 = \"Scroll Lock\";\n\
         \t<ESC>  = 9;\n\
         \t<BKSP> = 22;\n\
         \t<TAB>  = 23;\n\
         \t<RTRN> = 36;\n\
         \t<LCTL> = 37;\n\
         \t<LFSH> = 50;\n\
         \t<RTSH> = 62;\n\
         \t<LALT> = 64;\n\
         \t<SPCE> = 65;\n\
         \t<CAPS> = 66;\n\
         \t<LVL3> = 92;\n",
    );

    let mut symbols_sec = String::from(
        "xkb_symbols \"unikey_vn\" {\n\
         \tname[group1] = \"Unikey Linux (US + Vietnamese)\";\n\
         \tkey <ESC>  { [ Escape ] };\n\
         \tkey <BKSP> { [ BackSpace ] };\n\
         \tkey <TAB>  { [ Tab ] };\n\
         \tkey <RTRN> { [ Return ] };\n\
         \tkey <SPCE> { [ space ] };\n\
         \tkey <LFSH> { [ Shift_L ] };\n\
         \tkey <RTSH> { [ Shift_R ] };\n\
         \tkey <LCTL> { [ Control_L ] };\n\
         \tkey <LALT> { [ Alt_L ] };\n\
         \tkey <CAPS> { [ Caps_Lock ] };\n\
         \tkey <LVL3> { type[group1]=\"ONE_LEVEL\", symbols[group1]=[ ISO_Level3_Shift ] };\n\
         \tmodifier_map Shift { <LFSH>, <RTSH> };\n\
         \tmodifier_map Control { <LCTL> };\n\
         \tmodifier_map Mod1 { <LALT> };\n\
         \tmodifier_map Lock { <CAPS> };\n\
         \tmodifier_map Mod5 { <LVL3> };\n",
    );

    // Special whitespace controls
    char_map.insert(' ', (EVDEV_SPACE, MOD_NONE));
    char_map.insert('\n', (EVDEV_ENTER, MOD_NONE));
    char_map.insert('\t', (15, MOD_NONE));

    // Standard US ASCII printable keys
    for &(name, evdev_code, lower_c, lower_sym, upper_c, upper_sym) in ASCII_KEYS {
        let xkb_code = evdev_code + 8;
        keycodes_sec.push_str(&format!("\t<{name}> = {xkb_code};\n"));
        symbols_sec.push_str(&format!(
            "\tkey <{name}> {{ [ {lower_sym}, {upper_sym} ] }};\n"
        ));
        char_map.insert(lower_c, (evdev_code, MOD_NONE));
        char_map.insert(upper_c, (evdev_code, MOD_SHIFT));
    }

    // All 67 Vietnamese lowercase/uppercase pairs (134 chars total) packed 2 pairs (4 levels)
    // per safe non-colliding keycode:
    //   Level 1 (MOD_NONE)         -> pair A lowercase
    //   Level 2 (MOD_SHIFT)        -> pair A uppercase
    //   Level 3 (MOD_LEVEL3)       -> pair B lowercase
    //   Level 4 (MOD_SHIFT_LEVEL3) -> pair B uppercase
    for (slot_idx, &xkb_code) in VIETNAMESE_QUAD_XKB_KEYCODES.iter().enumerate() {
        let pair_a = slot_idx * 2;
        if pair_a >= half {
            break;
        }
        let pair_b = pair_a + 1;
        let evdev_code = xkb_code - 8;
        let sym_name = format!("VN{slot_idx:02}");
        let lc_a = vn_lower[pair_a];
        let uc_a = vn_upper[pair_a];
        keycodes_sec.push_str(&format!("\t<{sym_name}> = {xkb_code};\n"));

        if pair_b < half {
            let lc_b = vn_lower[pair_b];
            let uc_b = vn_upper[pair_b];
            symbols_sec.push_str(&format!(
                "\tkey <{sym_name}> {{ type[group1]=\"FOUR_LEVEL\", symbols[group1]=[ U{:04X}, U{:04X}, U{:04X}, U{:04X} ] }};\n",
                lc_a as u32, uc_a as u32, lc_b as u32, uc_b as u32
            ));
            char_map.insert(lc_a, (evdev_code, MOD_NONE));
            char_map.insert(uc_a, (evdev_code, MOD_SHIFT));
            char_map.insert(lc_b, (evdev_code, MOD_LEVEL3));
            char_map.insert(uc_b, (evdev_code, MOD_SHIFT_LEVEL3));
        } else {
            symbols_sec.push_str(&format!(
                "\tkey <{sym_name}> {{ type[group1]=\"TWO_LEVEL\", symbols[group1]=[ U{:04X}, U{:04X} ] }};\n",
                lc_a as u32, uc_a as u32
            ));
            char_map.insert(lc_a, (evdev_code, MOD_NONE));
            char_map.insert(uc_a, (evdev_code, MOD_SHIFT));
        }
    }

    keycodes_sec.push_str("};\n");
    symbols_sec.push_str("};\n");

    let keymap = format!(
        "xkb_keymap {{\n\
         {keycodes_sec}\
         xkb_types \"unikey_vn\" {{\n\
         \tvirtual_modifiers Alt, LevelThree;\n\
         \ttype \"ONE_LEVEL\" {{\n\
         \t\tmodifiers = none;\n\
         \t\tlevel_name[Level1] = \"Any\";\n\
         \t}};\n\
         \ttype \"TWO_LEVEL\" {{\n\
         \t\tmodifiers = Shift;\n\
         \t\tmap[Shift] = Level2;\n\
         \t\tlevel_name[Level1] = \"Base\";\n\
         \t\tlevel_name[Level2] = \"Shift\";\n\
         \t}};\n\
         \ttype \"ALPHABETIC\" {{\n\
         \t\tmodifiers = Shift+Lock;\n\
         \t\tmap[Shift] = Level2;\n\
         \t\tmap[Lock] = Level2;\n\
         \t\tlevel_name[Level1] = \"Base\";\n\
         \t\tlevel_name[Level2] = \"Caps\";\n\
         \t}};\n\
         \ttype \"FOUR_LEVEL\" {{\n\
         \t\tmodifiers = Shift+LevelThree;\n\
         \t\tmap[Shift] = Level2;\n\
         \t\tmap[LevelThree] = Level3;\n\
         \t\tmap[Shift+LevelThree] = Level4;\n\
         \t\tlevel_name[Level1] = \"Base\";\n\
         \t\tlevel_name[Level2] = \"Shift\";\n\
         \t\tlevel_name[Level3] = \"Alt Base\";\n\
         \t\tlevel_name[Level4] = \"Shift Alt\";\n\
         \t}};\n\
         }};\n\
         xkb_compatibility \"unikey_vn\" {{\n\
         \tvirtual_modifiers Alt, LevelThree;\n\
         \tinterpret ISO_Level3_Shift+AnyOf(all) {{\n\
         \t\tvirtualModifier = LevelThree;\n\
         \t\tuseModMapMods = level1;\n\
         \t\taction = SetMods(modifiers=LevelThree,clearLocks);\n\
         \t}};\n\
         \tinterpret ISO_Level3_Shift {{\n\
         \t\taction = SetMods(modifiers=LevelThree,clearLocks);\n\
         \t}};\n\
         \tinterpret Any+AnyOf(all) {{\n\
         \t\taction = SetMods(modifiers=modMapMods,clearLocks);\n\
         \t}};\n\
         \tindicator \"Caps Lock\" {{\n\
         \t\t!allowExplicit;\n\
         \t\twhichModState = Locked;\n\
         \t\tmodifiers = Lock;\n\
         \t}};\n\
         }};\n\
         {symbols_sec}\
         }};\n"
    );

    (keymap, char_map)
}

struct WaylandState {
    seat: Option<WlSeat>,
    vk_manager: Option<ZwpVirtualKeyboardManagerV1>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for WaylandState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            if interface == "wl_seat" && state.seat.is_none() {
                let seat = registry.bind::<WlSeat, _, _>(name, version.min(7), qh, ());
                state.seat = Some(seat);
            } else if interface == "zwp_virtual_keyboard_manager_v1" && state.vk_manager.is_none() {
                let mgr = registry.bind::<ZwpVirtualKeyboardManagerV1, _, _>(
                    name,
                    version.min(1),
                    qh,
                    (),
                );
                state.vk_manager = Some(mgr);
            }
        }
    }
}

impl Dispatch<WlSeat, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: <WlSeat as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardManagerV1,
        _: <ZwpVirtualKeyboardManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardV1, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardV1,
        _: <ZwpVirtualKeyboardV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

pub struct WaylandInjector {
    conn: Connection,
    event_queue: EventQueue<WaylandState>,
    state: WaylandState,
    vk: ZwpVirtualKeyboardV1,
    char_map: HashMap<char, (u32, u32)>,
    start_time: Instant,
    last_ts: u32,
    vk_mods_depressed: Option<u32>,
    dirty_since_sync: bool,
    last_replace_done: Instant,
}

impl WaylandInjector {
    pub fn connect() -> Result<Self> {
        let conn = Connection::connect_to_env()
            .context("Failed to connect to Wayland display (is WAYLAND_DISPLAY set?)")?;
        let display = conn.display();
        let mut event_queue = conn.new_event_queue::<WaylandState>();
        let qh = event_queue.handle();

        let _registry = display.get_registry(&qh, ());
        let mut state = WaylandState {
            seat: None,
            vk_manager: None,
        };

        event_queue
            .roundtrip(&mut state)
            .context("Wayland registry roundtrip failed")?;

        let seat = state
            .seat
            .as_ref()
            .ok_or_else(|| anyhow!("Wayland compositor did not advertise wl_seat"))?;
        let manager = state.vk_manager.as_ref().ok_or_else(|| {
            anyhow!(
                "Wayland compositor does not support zwp_virtual_keyboard_manager_v1 \
                 (Hyprland/wlroots is required for direct virtual keyboard injection)"
            )
        })?;

        let vk = manager.create_virtual_keyboard(seat, &qh, ());
        let (keymap_str, char_map) = build_vietnamese_xkb_keymap();
        let keymap_bytes = keymap_str.as_bytes();
        // Include trailing NUL byte as required by XKB keymap spec
        let mut buf = Vec::with_capacity(keymap_bytes.len() + 1);
        buf.extend_from_slice(keymap_bytes);
        buf.push(0);

        let fd = create_memfd("unikey-xkb-keymap", &buf)?;
        vk.keymap(KeymapFormat::XkbV1.into(), fd.as_fd(), buf.len() as u32);
        event_queue
            .roundtrip(&mut state)
            .context("Failed to upload XKB keymap to Hyprland virtual keyboard")?;

        tracing::info!(
            "Wayland zwp_virtual_keyboard_v1 initialized ({} chars mapped in static XKB keymap)",
            char_map.len()
        );

        Ok(Self {
            conn,
            event_queue,
            state,
            vk,
            char_map,
            start_time: Instant::now(),
            last_ts: 0,
            vk_mods_depressed: None,
            dirty_since_sync: false,
            last_replace_done: Instant::now() - Duration::from_secs(10),
        })
    }

    /// Strictly monotonically increasing millisecond timestamp so Wayland clients never
    /// coalesce or misorder rapid press/release events sharing the same millisecond.
    fn next_timestamp_ms(&mut self) -> u32 {
        let now = self.start_time.elapsed().as_millis() as u32;
        let next = if now > self.last_ts {
            now
        } else {
            self.last_ts.wrapping_add(1)
        };
        self.last_ts = next;
        next
    }

    fn apply_mods(&mut self, mods: u32) {
        if self.vk_mods_depressed != Some(mods) {
            self.vk.modifiers(mods, 0, 0, 0);
            self.vk_mods_depressed = Some(mods);
        }
    }

    fn shift_mask(depressed: bool) -> u32 {
        if depressed { MOD_SHIFT } else { MOD_NONE }
    }

    fn tap_key(&mut self, evdev_code: u32, key_delay_us: u64) {
        let t1 = self.next_timestamp_ms();
        self.vk.key(t1, evdev_code, 1);
        let _ = self.conn.flush();
        if key_delay_us > 0 {
            thread::sleep(Duration::from_micros(key_delay_us));
        }
        let t2 = self.next_timestamp_ms();
        self.vk.key(t2, evdev_code, 0);
        let _ = self.conn.flush();
        if key_delay_us > 0 {
            thread::sleep(Duration::from_micros(key_delay_us));
        }
        self.dirty_since_sync = true;
    }

    /// Update the virtual keyboard Shift modifier state (e.g. for Shift+Click while typing in V mode).
    pub fn set_shift(&mut self, depressed: bool) {
        self.apply_mods(Self::shift_mask(depressed));
        let _ = self.conn.flush();
    }

    /// Inject a single character on the unified Wayland virtual keyboard stream (FIFO ordered
    /// with all replacements and backspaces — eliminates uinput vs virtual_keyboard races!).
    pub fn inject_char(&mut self, ch: char, restore_shift: bool) -> Result<()> {
        let Some(&(evdev_code, mod_mask)) = self.char_map.get(&ch) else {
            tracing::warn!(
                "Character {:?} (U+{:04X}) not in static keymap",
                ch,
                ch as u32
            );
            return Ok(());
        };
        self.apply_mods(mod_mask);
        let t1 = self.next_timestamp_ms();
        self.vk.key(t1, evdev_code, 1);
        self.conn
            .flush()
            .context("Wayland flush failed during char press")?;
        let t2 = self.next_timestamp_ms();
        self.vk.key(t2, evdev_code, 0);
        let restore_mods = Self::shift_mask(restore_shift);
        if mod_mask != restore_mods {
            self.apply_mods(restore_mods);
        }
        self.conn
            .flush()
            .context("Wayland flush failed during char release")?;
        self.dirty_since_sync = true;
        Ok(())
    }

    /// Inject a single native Backspace on the unified Wayland virtual keyboard stream.
    pub fn inject_backspace(&mut self, restore_shift: bool) -> Result<()> {
        self.apply_mods(MOD_NONE);
        let t1 = self.next_timestamp_ms();
        self.vk.key(t1, EVDEV_BACKSPACE, 1);
        let _ = self.conn.flush();
        let t2 = self.next_timestamp_ms();
        self.vk.key(t2, EVDEV_BACKSPACE, 0);
        if restore_shift {
            self.apply_mods(MOD_SHIFT);
        }
        self.conn
            .flush()
            .context("Wayland flush failed during backspace injection")?;
        self.dirty_since_sync = true;
        Ok(())
    }

    /// Inject a single Enter key on the unified Wayland virtual keyboard stream.
    pub fn inject_enter(&mut self, restore_shift: bool) -> Result<()> {
        self.apply_mods(Self::shift_mask(restore_shift));
        let t1 = self.next_timestamp_ms();
        self.vk.key(t1, EVDEV_ENTER, 1);
        let _ = self.conn.flush();
        let t2 = self.next_timestamp_ms();
        self.vk.key(t2, EVDEV_ENTER, 0);
        self.conn
            .flush()
            .context("Wayland flush failed during enter injection")?;
        self.dirty_since_sync = true;
        Ok(())
    }

    /// Ensure the compositor has processed all queued virtual keyboard events before
    /// switching back to uinput (e.g. before a Ctrl/Alt/Super shortcut or arrow key).
    pub fn sync(&mut self) -> Result<()> {
        self.event_queue
            .roundtrip(&mut self.state)
            .context("Wayland roundtrip sync failed")?;
        self.dirty_since_sync = false;
        Ok(())
    }

    /// Inject `backspaces` Backspace keystrokes followed by `text` on one strictly ordered Wayland stream.
    /// If `omnibox_dummy` is Some(ch) and `backspaces > 0`, emits `ch` first + 1 extra Backspace
    /// to safely clear inline browser autocomplete selection without deleting real characters.
    pub fn inject_replace(
        &mut self,
        backspaces: usize,
        text: &str,
        omnibox_dummy: Option<char>,
        key_delay_us: u64,
        min_replace_gap_ms: u64,
        restore_shift: bool,
    ) -> Result<()> {
        // Ensure apps (especially terminal TUIs / browsers / Electron) finish committing
        // the previous Backspace+replace burst before a back-to-back replacement starts deleting!
        if min_replace_gap_ms > 0 {
            let min_gap = Duration::from_millis(min_replace_gap_ms);
            let elapsed = self.last_replace_done.elapsed();
            if elapsed < min_gap {
                thread::sleep(min_gap - elapsed);
            }
        }

        // Ensure compositor finished dispatching all preceding characters before Backspace begins
        if self.dirty_since_sync {
            self.sync()?;
        }

        // Ensure clean modifier state on virtual keyboard
        self.apply_mods(MOD_NONE);

        let mut total_bs = backspaces;
        if backspaces > 0
            && let Some(dummy) = omnibox_dummy
            && let Some(&(code, mod_mask)) = self.char_map.get(&dummy)
        {
            self.apply_mods(mod_mask);
            self.tap_key(code, key_delay_us);
            self.apply_mods(MOD_NONE);
            total_bs += 1;
        }

        for _ in 0..total_bs {
            self.tap_key(EVDEV_BACKSPACE, key_delay_us);
        }

        for ch in text.chars() {
            if let Some(&(evdev_code, mod_mask)) = self.char_map.get(&ch) {
                self.apply_mods(mod_mask);
                self.tap_key(evdev_code, key_delay_us);
            } else {
                tracing::warn!(
                    "Character {:?} (U+{:04X}) not in static keymap",
                    ch,
                    ch as u32
                );
            }
        }

        self.apply_mods(Self::shift_mask(restore_shift));

        // Flush and wait for compositor processing before returning to evdev loop!
        self.sync()?;
        self.last_replace_done = Instant::now();
        Ok(())
    }
}

impl TextInjector for WaylandInjector {
    fn backend_name(&self) -> &'static str {
        "Wayland (zwp_virtual_keyboard_v1)"
    }

    fn set_shift(&mut self, depressed: bool) {
        WaylandInjector::set_shift(self, depressed);
    }

    fn inject_char(&mut self, ch: char, restore_shift: bool) -> Result<()> {
        WaylandInjector::inject_char(self, ch, restore_shift)
    }

    fn inject_backspace(&mut self, restore_shift: bool) -> Result<()> {
        WaylandInjector::inject_backspace(self, restore_shift)
    }

    fn inject_enter(&mut self, restore_shift: bool) -> Result<()> {
        WaylandInjector::inject_enter(self, restore_shift)
    }

    fn sync(&mut self) -> Result<()> {
        WaylandInjector::sync(self)
    }

    fn inject_replace(
        &mut self,
        backspaces: usize,
        text: &str,
        omnibox_dummy: Option<char>,
        key_delay_us: u64,
        min_replace_gap_ms: u64,
        restore_shift: bool,
    ) -> Result<()> {
        WaylandInjector::inject_replace(
            self,
            backspaces,
            text,
            omnibox_dummy,
            key_delay_us,
            min_replace_gap_ms,
            restore_shift,
        )
    }
}

fn create_memfd(name: &str, data: &[u8]) -> Result<OwnedFd> {
    let cname = CString::new(name)?;
    // SAFETY: memfd_create is a standard Linux syscall; cname is valid NUL-terminated.
    let raw_fd = unsafe { libc::memfd_create(cname.as_ptr(), libc::MFD_CLOEXEC) };
    if raw_fd < 0 {
        return Err(anyhow!(
            "memfd_create failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: raw_fd is a freshly created valid file descriptor owned by us.
    let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };

    let mut written = 0;
    while written < data.len() {
        // SAFETY: writing valid slice bytes into our own memfd.
        let n = unsafe {
            libc::write(
                raw_fd,
                data[written..].as_ptr().cast(),
                data.len() - written,
            )
        };
        if n < 0 {
            return Err(anyhow!(
                "write to memfd failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        written += n as usize;
    }

    // Rewind to beginning so compositor reads from byte 0
    // SAFETY: seeking our own memfd.
    let pos = unsafe { libc::lseek(raw_fd, 0, libc::SEEK_SET) };
    if pos < 0 {
        return Err(anyhow!(
            "lseek on memfd failed: {}",
            std::io::Error::last_os_error()
        ));
    }

    Ok(fd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_xkb_keymap_contains_all_vietnamese_and_ascii_chars() {
        let (keymap, map) = build_vietnamese_xkb_keymap();
        let half = ALL_VIETNAMESE_CHARS.len() / 2;
        for &ch in &ALL_VIETNAMESE_CHARS[..half] {
            let entry = map.get(&ch);
            assert!(entry.is_some(), "Missing Vietnamese lowercase char: {ch}");
            let (evdev_code, mods) = *entry.unwrap();
            assert_eq!(
                mods & MOD_SHIFT,
                0,
                "Vietnamese lowercase {ch} must not have Shift bit set"
            );
            let xkb_code = evdev_code + 8;
            // Guard against known compositor-bound media/hotkey XKB keycodes
            for forbidden in [
                121, 122, 123, 124, // Mute, Vol-, Vol+, Power
                150, 151, 160, // Sleep, WakeUp, ScreenSaver
                171, 172, 173, 174, // AudioNext/Play/Prev/Stop
                198, 199, 200, 201, // XF86AudioMicMute (F20!), TouchpadToggle/On/Off
                203, 204, 205, 206, 207, // LVL5, ALT, META, SUPR, HYPR
                232, 233, 235, // BrightnessDown/Up, Display
            ] {
                assert_ne!(
                    xkb_code, forbidden,
                    "Vietnamese char {ch} collided with sensitive XKB keycode {forbidden}"
                );
            }
        }
        for &ch in &ALL_VIETNAMESE_CHARS[half..] {
            let entry = map.get(&ch);
            assert!(entry.is_some(), "Missing Vietnamese uppercase char: {ch}");
            assert_ne!(
                entry.unwrap().1 & MOD_SHIFT,
                0,
                "Vietnamese uppercase {ch} must have Shift bit set"
            );
        }
        for b in 0x20u8..=0x7Eu8 {
            let c = b as char;
            assert!(map.contains_key(&c), "Missing ASCII printable char: {c:?}");
        }
        assert!(map.contains_key(&'\n'));
        assert!(map.contains_key(&'\t'));
        assert!(keymap.contains("xkb_keymap"));
        assert!(keymap.contains("FOUR_LEVEL"));
        assert!(keymap.contains("indicator 1 = \"Caps Lock\""));
        assert!(keymap.contains("indicator \"Caps Lock\""));
        assert!(keymap.contains("U00FA")); // ú
        assert!(keymap.contains("U1EBF")); // ế
        assert!(keymap.contains("U0111")); // đ
    }
}
