use anyhow::{Context, Result, anyhow};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use unikey_core::ALL_VIETNAMESE_CHARS;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConnectionExt as XprotoExt, EventMask,
};
use x11rb::protocol::xtest::ConnectionExt as XtestExt;
use x11rb::rust_connection::RustConnection;

use crate::injector::TextInjector;

const X11_KEY_PRESS: u8 = 2;
const X11_KEY_RELEASE: u8 = 3;
const XK_BACKSPACE: u32 = 0xFF08;
const XK_TAB: u32 = 0xFF09;
const XK_RETURN: u32 = 0xFF0D;
const XK_SHIFT_L: u32 = 0xFFE1;
const XK_SHIFT_R: u32 = 0xFFE2;

/// Perform a synchronous X11 roundtrip (identical to `XSync` / `x11rb::wrapper::ConnectionExt::sync`).
fn x11_sync(conn: &RustConnection) -> Result<()> {
    conn.get_input_focus()?.reply()?;
    Ok(())
}

/// Convert a non-ASCII Unicode character to its standard X11 Unicode keysym (`0x0100_0000 | codepoint`).
pub fn char_to_x11_keysym(ch: char) -> u32 {
    let cp = ch as u32;
    if (0x20..=0x7E).contains(&cp) {
        cp
    } else {
        0x0100_0000 | cp
    }
}

struct ReservedKeycode {
    keycode: u8,
    original_syms: Vec<u32>,
}

pub struct X11Injector {
    conn: RustConnection,
    keysyms_per_keycode: u8,
    shift_keycode: u8,
    backspace_keycode: u8,
    enter_keycode: u8,
    /// Directly mapped characters -> (x11_keycode, needs_shift).
    char_map: HashMap<char, (u8, bool)>,
    /// Optional LRU ring of spare keycodes if X11 server had < 67 completely free keycodes.
    lru_pool: VecDeque<u8>,
    lru_assigned: HashMap<u8, char>,
    /// All keycodes we modified so `Drop` cleanly restores the user's X11 keymap.
    reserved: Vec<ReservedKeycode>,
    shift_held: bool,
    last_replace_done: Instant,
}

impl X11Injector {
    pub fn connect() -> Result<Self> {
        let (conn, _screen_num) =
            x11rb::connect(None).context("Failed to connect to X11 display (is DISPLAY set?)")?;

        // Verify XTEST extension is available on this Xorg server
        conn.xtest_get_version(2, 2)
            .context("XTEST extension not available on X11 server")?
            .reply()
            .context("XTEST get_version reply failed")?;

        let setup = conn.setup();
        let min_kc = setup.min_keycode;
        let max_kc = setup.max_keycode;
        let count = max_kc.saturating_sub(min_kc).saturating_add(1);

        let mapping = conn
            .get_keyboard_mapping(min_kc, count)?
            .reply()
            .context("X11 GetKeyboardMapping failed")?;
        let stride = mapping.keysyms_per_keycode as usize;
        if stride == 0 {
            return Err(anyhow!("X11 server reported keysyms_per_keycode = 0"));
        }

        let mut char_map: HashMap<char, (u8, bool)> = HashMap::with_capacity(256);
        let mut shift_keycode: Option<u8> = None;
        let mut backspace_keycode: Option<u8> = None;
        let mut enter_keycode: Option<u8> = None;
        let mut free_keycodes: Vec<(u8, Vec<u32>)> = Vec::new();

        for i in 0..(count as usize) {
            let kc = min_kc.wrapping_add(i as u8);
            let syms = &mapping.keysyms[i * stride..(i + 1) * stride];

            if syms.iter().all(|&s| s == 0) {
                free_keycodes.push((kc, syms.to_vec()));
                continue;
            }

            let sym0 = syms[0];
            let sym1 = if stride > 1 { syms[1] } else { 0 };

            if shift_keycode.is_none() && (sym0 == XK_SHIFT_L || sym0 == XK_SHIFT_R) {
                shift_keycode = Some(kc);
            }
            if backspace_keycode.is_none() && sym0 == XK_BACKSPACE {
                backspace_keycode = Some(kc);
            }
            if enter_keycode.is_none() && sym0 == XK_RETURN {
                enter_keycode = Some(kc);
            }
            if sym0 == XK_TAB {
                char_map.entry('\t').or_insert((kc, false));
            }
            if sym0 == XK_RETURN {
                char_map.entry('\n').or_insert((kc, false));
            }

            if (0x20..=0x7E).contains(&sym0)
                && let Some(c) = char::from_u32(sym0)
            {
                char_map.entry(c).or_insert((kc, false));
            }
            if (0x20..=0x7E).contains(&sym1)
                && let Some(c) = char::from_u32(sym1)
            {
                char_map.entry(c).or_insert((kc, true));
            }
        }

        // Standard evdev+8 fallbacks if layout didn't expose standard slots
        let shift_keycode = shift_keycode.unwrap_or(50);
        let backspace_keycode = backspace_keycode.unwrap_or(22);
        let enter_keycode = enter_keycode.unwrap_or(36);
        char_map.entry('\n').or_insert((enter_keycode, false));

        if free_keycodes.is_empty() {
            // Last-resort fallback: borrow high X11 keycodes 248..=max_kc (restored on Drop)
            for kc in 248..=max_kc {
                let idx = (kc - min_kc) as usize;
                let orig = mapping.keysyms[idx * stride..(idx + 1) * stride].to_vec();
                free_keycodes.push((kc, orig));
            }
        }

        let half = ALL_VIETNAMESE_CHARS.len() / 2;
        let vn_lower = &ALL_VIETNAMESE_CHARS[..half];
        let vn_upper = &ALL_VIETNAMESE_CHARS[half..];

        let mut reserved = Vec::new();
        let mut lru_pool = VecDeque::new();

        if free_keycodes.len() >= half && stride >= 2 {
            // Ideal path: map ALL 67 Vietnamese [lower, upper] pairs statically ONCE at startup!
            for ((&lc, &uc), (kc, orig)) in vn_lower.iter().zip(vn_upper.iter()).zip(free_keycodes)
            {
                let mut row = vec![0u32; stride];
                row[0] = char_to_x11_keysym(lc);
                row[1] = char_to_x11_keysym(uc);
                conn.change_keyboard_mapping(1, kc, mapping.keysyms_per_keycode, &row)?;
                char_map.insert(lc, (kc, false));
                char_map.insert(uc, (kc, true));
                reserved.push(ReservedKeycode {
                    keycode: kc,
                    original_syms: orig,
                });
            }
            x11_sync(&conn)?;
            tracing::info!(
                "X11 XTest backend initialized (static mapping for all 134 Vietnamese chars across 67 keycodes)"
            );
        } else {
            // Compact layout fallback: use available free keycodes as a dynamic LRU cache
            let pool_size = free_keycodes.len().min(32);
            for (kc, orig) in free_keycodes.into_iter().take(pool_size) {
                lru_pool.push_back(kc);
                reserved.push(ReservedKeycode {
                    keycode: kc,
                    original_syms: orig,
                });
            }
            tracing::info!(
                "X11 XTest backend initialized (dynamic LRU Unicode pool with {} free keycodes)",
                lru_pool.len()
            );
        }

        Ok(Self {
            conn,
            keysyms_per_keycode: mapping.keysyms_per_keycode,
            shift_keycode,
            backspace_keycode,
            enter_keycode,
            char_map,
            lru_pool,
            lru_assigned: HashMap::new(),
            reserved,
            shift_held: false,
            last_replace_done: Instant::now() - Duration::from_secs(10),
        })
    }

    fn apply_shift(&mut self, depressed: bool) {
        if self.shift_held != depressed {
            let ev = if depressed {
                X11_KEY_PRESS
            } else {
                X11_KEY_RELEASE
            };
            let _ = self
                .conn
                .xtest_fake_input(ev, self.shift_keycode, 0, x11rb::NONE, 0, 0, 0);
            self.shift_held = depressed;
        }
    }

    fn tap_keycode(&mut self, keycode: u8, delay_us: u64) -> Result<()> {
        self.conn
            .xtest_fake_input(X11_KEY_PRESS, keycode, 0, x11rb::NONE, 0, 0, 0)?;
        self.conn.flush()?;
        if delay_us > 0 {
            thread::sleep(Duration::from_micros(delay_us));
        }
        self.conn
            .xtest_fake_input(X11_KEY_RELEASE, keycode, 0, x11rb::NONE, 0, 0, 0)?;
        self.conn.flush()?;
        if delay_us > 0 {
            thread::sleep(Duration::from_micros(delay_us));
        }
        Ok(())
    }

    fn resolve_char(&mut self, ch: char) -> Result<Option<(u8, bool)>> {
        if let Some(&mapped) = self.char_map.get(&ch) {
            return Ok(Some(mapped));
        }
        // Dynamic LRU mapping for any char not statically pre-bound
        let Some(kc) = self.lru_pool.pop_front() else {
            return Ok(None);
        };
        if let Some(prev_ch) = self.lru_assigned.remove(&kc) {
            self.char_map.remove(&prev_ch);
        }

        let mut row = vec![0u32; self.keysyms_per_keycode as usize];
        row[0] = char_to_x11_keysym(ch);
        self.conn
            .change_keyboard_mapping(1, kc, self.keysyms_per_keycode, &row)?;
        x11_sync(&self.conn)?;
        // Brief settle so X11 clients process MappingNotify before key event
        thread::sleep(Duration::from_millis(2));

        self.lru_pool.push_back(kc);
        self.lru_assigned.insert(kc, ch);
        self.char_map.insert(ch, (kc, false));
        Ok(Some((kc, false)))
    }
}

impl Drop for X11Injector {
    fn drop(&mut self) {
        self.apply_shift(false);
        for slot in &self.reserved {
            let _ = self.conn.change_keyboard_mapping(
                1,
                slot.keycode,
                self.keysyms_per_keycode,
                &slot.original_syms,
            );
        }
        let _ = x11_sync(&self.conn);
    }
}

impl TextInjector for X11Injector {
    fn backend_name(&self) -> &'static str {
        "X11 (XTest)"
    }

    fn set_shift(&mut self, depressed: bool) {
        self.apply_shift(depressed);
        let _ = self.conn.flush();
    }

    fn inject_char(&mut self, ch: char, restore_shift: bool) -> Result<()> {
        let Some((kc, needs_shift)) = self.resolve_char(ch)? else {
            tracing::warn!(
                "X11: unable to map character {:?} (U+{:04X})",
                ch,
                ch as u32
            );
            return Ok(());
        };
        self.apply_shift(needs_shift);
        self.tap_keycode(kc, 0)?;
        self.apply_shift(restore_shift);
        self.conn.flush()?;
        Ok(())
    }

    fn inject_backspace(&mut self, restore_shift: bool) -> Result<()> {
        self.apply_shift(false);
        let kc = self.backspace_keycode;
        self.tap_keycode(kc, 0)?;
        self.apply_shift(restore_shift);
        self.conn.flush()?;
        Ok(())
    }

    fn inject_enter(&mut self, restore_shift: bool) -> Result<()> {
        self.apply_shift(restore_shift);
        let kc = self.enter_keycode;
        self.tap_keycode(kc, 0)?;
        self.conn.flush()?;
        Ok(())
    }

    fn sync(&mut self) -> Result<()> {
        x11_sync(&self.conn).context("X11 sync failed")?;
        Ok(())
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
        if min_replace_gap_ms > 0 {
            let min_gap = Duration::from_millis(min_replace_gap_ms);
            let elapsed = self.last_replace_done.elapsed();
            if elapsed < min_gap {
                thread::sleep(min_gap - elapsed);
            }
        }

        self.apply_shift(false);

        let mut total_bs = backspaces;
        if backspaces > 0
            && let Some(dummy) = omnibox_dummy
            && let Some((kc, needs_shift)) = self.resolve_char(dummy)?
        {
            self.apply_shift(needs_shift);
            self.tap_keycode(kc, key_delay_us)?;
            self.apply_shift(false);
            total_bs += 1;
        }

        let bs_kc = self.backspace_keycode;
        for _ in 0..total_bs {
            self.tap_keycode(bs_kc, key_delay_us)?;
        }

        for ch in text.chars() {
            if let Some((kc, needs_shift)) = self.resolve_char(ch)? {
                self.apply_shift(needs_shift);
                self.tap_keycode(kc, key_delay_us)?;
            } else {
                tracing::warn!(
                    "X11: unable to map character {:?} (U+{:04X})",
                    ch,
                    ch as u32
                );
            }
        }

        self.apply_shift(restore_shift);
        x11_sync(&self.conn).context("X11 sync failed after replace")?;
        self.last_replace_done = Instant::now();
        Ok(())
    }
}

/// Query the active window's `WM_CLASS` on Xorg/X11 (via `_NET_ACTIVE_WINDOW`).
pub fn query_x11_active_window_class() -> Option<String> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen_num].root;
    let net_active = conn
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let wm_class = conn
        .intern_atom(false, b"WM_CLASS")
        .ok()?
        .reply()
        .ok()?
        .atom;
    read_active_window_class(&conn, root, net_active, wm_class)
}

fn read_active_window_class(
    conn: &RustConnection,
    root: u32,
    net_active_atom: u32,
    wm_class_atom: u32,
) -> Option<String> {
    let prop = conn
        .get_property(false, root, net_active_atom, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    let win = prop.value32()?.next()?;
    if win == 0 {
        return None;
    }
    let cls_prop = conn
        .get_property(false, win, wm_class_atom, AtomEnum::STRING, 0, 128)
        .ok()?
        .reply()
        .ok()?;
    // WM_CLASS is `instance\0class\0`; take the instance or class name
    let parts: Vec<&str> = cls_prop
        .value
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .filter_map(|s| std::str::from_utf8(s).ok())
        .collect();
    parts.first().map(|s| s.to_string())
}

/// Spawn a background thread listening to `_NET_ACTIVE_WINDOW` changes on Xorg/X11
/// for Smart Switch and buffer auto-reset across windows.
pub fn spawn_x11_window_listener<F>(running: Arc<AtomicBool>, on_window_change: F)
where
    F: Fn(String) + Send + 'static,
{
    let _ = thread::Builder::new()
        .name("x11-window-watch".into())
        .spawn(move || {
            let Ok((conn, screen_num)) = x11rb::connect(None) else {
                return;
            };
            let root = conn.setup().roots[screen_num].root;
            let Some(net_active) = conn
                .intern_atom(false, b"_NET_ACTIVE_WINDOW")
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| r.atom)
            else {
                return;
            };
            let Some(wm_class) = conn
                .intern_atom(false, b"WM_CLASS")
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| r.atom)
            else {
                return;
            };

            let _ = conn.change_window_attributes(
                root,
                &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
            );
            let _ = conn.flush();

            if let Some(cls) = read_active_window_class(&conn, root, net_active, wm_class) {
                tracing::info!("Initial X11 active window class: {cls:?}");
                on_window_change(cls);
            }

            while running.load(Ordering::Relaxed) {
                match conn.poll_for_event() {
                    Ok(Some(Event::PropertyNotify(ev))) if ev.atom == net_active => {
                        if let Some(cls) =
                            read_active_window_class(&conn, root, net_active, wm_class)
                        {
                            on_window_change(cls);
                        }
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => thread::sleep(Duration::from_millis(50)),
                    Err(e) => {
                        tracing::debug!("X11 event poll error: {e}");
                        break;
                    }
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x11_unicode_keysym_encoding() {
        assert_eq!(char_to_x11_keysym('a'), 0x61);
        assert_eq!(char_to_x11_keysym(' '), 0x20);
        assert_eq!(char_to_x11_keysym('ế'), 0x0100_1EBF);
        assert_eq!(char_to_x11_keysym('đ'), 0x0100_0111);
        assert_eq!(char_to_x11_keysym('Đ'), 0x0100_0110);
    }
}
