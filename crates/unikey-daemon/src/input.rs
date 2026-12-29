use anyhow::{Context, Result, anyhow};
use evdev::{
    AttributeSet, BusType, Device, EventType, InputEvent, KeyCode, LedCode, uinput::VirtualDevice,
};
use std::collections::HashSet;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use unikey_core::config::{HotkeySpec, OmniboxFix};
use unikey_core::engine::{EngineAction, KeyInput};

use crate::DaemonState;
use crate::injector::TextInjector;
use crate::tray::spawn_gui;

#[derive(Debug, Clone)]
pub struct DiscoveredDevice {
    pub path: PathBuf,
    pub name: String,
    pub is_keyboard: bool,
    pub is_pointer: bool,
}

pub fn discover_devices() -> Vec<DiscoveredDevice> {
    let mut found = Vec::new();
    for (path, dev) in evdev::enumerate() {
        let name = dev.name().unwrap_or("unknown").to_string();
        let lower = name.to_ascii_lowercase();

        // Never grab or watch our own virtual devices or other virtual HID/remapper devices
        if lower.contains("unikey-linux")
            || lower.contains("ydotoold")
            || lower.contains("hl-virtual-keyboard")
            || lower.contains("fcitx")
            || lower.contains("libvirtualhid")
            || lower.contains("virtualhid")
            || lower.contains("keyd")
            || lower.contains("kanata")
            || dev.input_id().bus_type() == BusType::BUS_VIRTUAL
        {
            continue;
        }

        let is_keyboard = is_full_keyboard(&dev);
        let is_pointer = is_mouse_or_touchpad(&dev);
        if is_keyboard || is_pointer {
            found.push(DiscoveredDevice {
                path,
                name,
                is_keyboard,
                is_pointer,
            });
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

fn is_full_keyboard(dev: &Device) -> bool {
    let Some(keys) = dev.supported_keys() else {
        return false;
    };
    // Never grab a device node that reports mouse movement axes
    if dev
        .supported_relative_axes()
        .is_some_and(|axes| axes.contains(evdev::RelativeAxisCode::REL_X))
    {
        return false;
    }
    keys.contains(KeyCode::KEY_A)
        && keys.contains(KeyCode::KEY_Z)
        && keys.contains(KeyCode::KEY_SPACE)
        && keys.contains(KeyCode::KEY_BACKSPACE)
        && keys.contains(KeyCode::KEY_ENTER)
        && keys.contains(KeyCode::KEY_LEFTSHIFT)
}

fn is_mouse_or_touchpad(dev: &Device) -> bool {
    let Some(keys) = dev.supported_keys() else {
        return false;
    };
    keys.contains(KeyCode::BTN_LEFT)
}

struct GrabbedKeyboard {
    path: PathBuf,
    name: String,
    device: Device,
}

impl GrabbedKeyboard {
    fn open_and_grab(path: PathBuf, name: String) -> Result<Self> {
        let mut device = Device::open(&path)
            .with_context(|| format!("Failed to open keyboard {} ({name})", path.display()))?;

        // Wait briefly for any currently held key (e.g. Enter used to launch the daemon)
        // to be released BEFORE grabbing, preventing stuck keys!
        let deadline = Instant::now() + Duration::from_millis(800);
        while Instant::now() < deadline {
            match device.get_key_state() {
                Ok(state) if state.iter().next().is_none() => break,
                Ok(_) => thread::sleep(Duration::from_millis(20)),
                Err(_) => break,
            }
        }

        set_nonblocking(device.as_raw_fd())?;
        device
            .grab()
            .with_context(|| format!("Failed to grab keyboard {} ({name})", path.display()))?;

        tracing::info!("Grabbed physical keyboard: {} ({})", name, path.display());
        Ok(Self { path, name, device })
    }
}

impl Drop for GrabbedKeyboard {
    fn drop(&mut self) {
        if let Err(e) = self.device.ungrab() {
            tracing::debug!("Ungrab {} ({}): {e}", self.name, self.path.display());
        } else {
            tracing::info!(
                "Released physical keyboard: {} ({})",
                self.name,
                self.path.display()
            );
        }
    }
}

struct WatchedPointer {
    name: String,
    device: Device,
}

impl WatchedPointer {
    fn open_readonly(path: PathBuf, name: String) -> Result<Self> {
        let device = Device::open(&path)
            .with_context(|| format!("Failed to open pointer {} ({name})", path.display()))?;
        set_nonblocking(device.as_raw_fd())?;
        tracing::info!(
            "Watching pointer clicks (read-only): {} ({})",
            name,
            path.display()
        );
        Ok(Self { name, device })
    }
}

fn set_nonblocking(fd: i32) -> Result<()> {
    // SAFETY: standard fcntl O_NONBLOCK call on valid owned fd.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags < 0 {
            return Err(anyhow!("fcntl F_GETFL failed"));
        }
        if libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
            return Err(anyhow!("fcntl F_SETFL O_NONBLOCK failed"));
        }
    }
    Ok(())
}

fn create_uinput_keyboard() -> Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    for code in 1..=767u16 {
        keys.insert(KeyCode::new(code));
    }

    let dev = VirtualDevice::builder()
        .context("Failed to open /dev/uinput (ensure user is in 'input' group)")?
        .name("unikey-linux-virtual-kbd")
        .with_keys(&keys)?
        .build()
        .context("Failed to create uinput virtual keyboard")?;

    // Give udev / libinput / Hyprland a brief moment to register the new virtual device
    thread::sleep(Duration::from_millis(120));
    tracing::info!("Created uinput pass-through keyboard: unikey-linux-virtual-kbd");
    Ok(dev)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArmedChordAction {
    ToggleEnabled,
    OpenGui,
}

#[derive(Default)]
struct ModifierTracker {
    left_shift: bool,
    right_shift: bool,
    left_ctrl: bool,
    right_ctrl: bool,
    left_alt: bool,
    right_alt: bool,
    left_meta: bool,
    right_meta: bool,
    caps_lock: bool,
    /// Armed modifier-only chord (e.g. `Ctrl+Alt`, `Ctrl+Shift`, `Alt+Shift`) waiting for release.
    armed_chord: Option<(HotkeySpec, ArmedChordAction)>,
    /// Tracks whether we currently hold KEY_LEFTSHIFT down on uinput (lazy-synced on demand
    /// so bare Shift during Vietnamese typing never causes Hyprland keyboard/keymap switching!).
    uinput_shift_down: bool,
}

impl ModifierTracker {
    fn shift(&self) -> bool {
        self.left_shift || self.right_shift
    }
    fn ctrl(&self) -> bool {
        self.left_ctrl || self.right_ctrl
    }
    fn alt(&self) -> bool {
        self.left_alt || self.right_alt
    }
    fn meta(&self) -> bool {
        self.left_meta || self.right_meta
    }
    fn any_command_mod(&self) -> bool {
        self.ctrl() || self.alt() || self.meta()
    }
}

pub fn run_input_loop(
    state: Arc<Mutex<DaemonState>>,
    running: Arc<AtomicBool>,
    mut injector: Box<dyn TextInjector>,
) -> Result<()> {
    let discovered = discover_devices();
    if discovered.iter().all(|d| !d.is_keyboard) {
        anyhow::bail!(
            "No physical keyboard found under /dev/input/event* (check 'input' group permissions)"
        );
    }

    // Create uinput virtual keyboard FIRST before grabbing physical keyboards
    let mut uinput_kbd = create_uinput_keyboard()?;

    let mut keyboards = Vec::new();
    let mut pointers = Vec::new();
    let mut caps_initial = false;

    for info in discovered {
        if info.is_keyboard {
            match GrabbedKeyboard::open_and_grab(info.path.clone(), info.name.clone()) {
                Ok(kb) => {
                    if let Ok(leds) = kb.device.get_led_state()
                        && leds.contains(LedCode::LED_CAPSL)
                    {
                        caps_initial = true;
                    }
                    keyboards.push(kb);
                }
                Err(e) => tracing::warn!("Skipping keyboard {}: {e}", info.name),
            }
        } else if info.is_pointer {
            match WatchedPointer::open_readonly(info.path.clone(), info.name.clone()) {
                Ok(ptr) => pointers.push(ptr),
                Err(e) => tracing::debug!("Skipping pointer {}: {e}", info.name),
            }
        }
    }

    if keyboards.is_empty() {
        anyhow::bail!("Failed to grab any physical keyboard");
    }

    let mut mods = ModifierTracker {
        caps_lock: caps_initial,
        ..Default::default()
    };
    // Keys routed through Wayland virtual_keyboard (allow repeat, suppress orphan uinput release)
    let mut vk_routed_keys: HashSet<u16> = HashSet::new();
    // Keys completely consumed by engine replacements or hotkeys (suppress both repeat & release)
    let mut suppressed_keys: HashSet<u16> = HashSet::new();
    let mut last_vk_emit = Instant::now() - Duration::from_secs(10);

    tracing::info!(
        "Unikey Linux input loop active ({} keyboards grabbed, {} pointers watched)",
        keyboards.len(),
        pointers.len()
    );

    let mut poll_fds: Vec<libc::pollfd> = Vec::with_capacity(keyboards.len() + pointers.len());

    while running.load(Ordering::Relaxed) {
        poll_fds.clear();
        for kb in &keyboards {
            poll_fds.push(libc::pollfd {
                fd: kb.device.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
        }
        for ptr in &pointers {
            poll_fds.push(libc::pollfd {
                fd: ptr.device.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
        }

        // SAFETY: poll_fds points to valid array of open file descriptors.
        let ret = unsafe { libc::poll(poll_fds.as_mut_ptr(), poll_fds.len() as libc::nfds_t, 100) };
        if ret < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            tracing::warn!("poll() error: {err}");
            continue;
        }
        if ret == 0 {
            continue;
        }

        let kb_count = keyboards.len();
        let mut dead_ptrs: Vec<usize> = Vec::new();
        let mut dead_kbs: Vec<usize> = Vec::new();

        // 1. Check pointer click events first (mouse click resets word & history!)
        for (i, ptr) in pointers.iter_mut().enumerate() {
            let revents = poll_fds[kb_count + i].revents;
            if revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                tracing::info!(
                    "Pointer disconnected, removing from poll loop: {}",
                    ptr.name
                );
                dead_ptrs.push(i);
                continue;
            }
            if revents & libc::POLLIN == 0 {
                continue;
            }
            match ptr.device.fetch_events() {
                Ok(events) => {
                    let mut clicked = false;
                    for ev in events {
                        if ev.event_type() == EventType::KEY
                            && ev.value() == 1
                            && matches!(
                                KeyCode::new(ev.code()),
                                KeyCode::BTN_LEFT | KeyCode::BTN_RIGHT | KeyCode::BTN_MIDDLE
                            )
                        {
                            clicked = true;
                        }
                    }
                    if clicked && let Ok(mut st) = state.lock() {
                        st.engine.reset_all();
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) if e.raw_os_error() == Some(libc::ENODEV) => {
                    tracing::info!("Pointer removed (ENODEV), dropping fd: {}", ptr.name);
                    dead_ptrs.push(i);
                }
                Err(e) => tracing::debug!("Pointer {} read error: {e}", ptr.name),
            }
        }

        // 2. Process keyboard events
        for (i, kb) in keyboards.iter_mut().enumerate() {
            let revents = poll_fds[i].revents;
            if revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                tracing::info!(
                    "Keyboard disconnected, removing from poll loop: {} ({})",
                    kb.name,
                    kb.path.display()
                );
                dead_kbs.push(i);
                continue;
            }
            if revents & libc::POLLIN == 0 {
                continue;
            }
            let events: Vec<InputEvent> = match kb.device.fetch_events() {
                Ok(iter) => iter.collect(),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(e) if e.raw_os_error() == Some(libc::ENODEV) => {
                    tracing::info!(
                        "Keyboard removed (ENODEV), dropping fd: {} ({})",
                        kb.name,
                        kb.path.display()
                    );
                    dead_kbs.push(i);
                    continue;
                }
                Err(e) => {
                    tracing::warn!("Keyboard {} read error: {e}", kb.name);
                    continue;
                }
            };

            for ev in events {
                if ev.event_type() != EventType::KEY {
                    // Skip EV_SYN/EV_MSC here; uinput emits SYN_REPORT per key we forward.
                    continue;
                }

                let code = KeyCode::new(ev.code());
                let value = ev.value(); // 0 = release, 1 = press, 2 = repeat

                // Combo devices might also report mouse buttons on the keyboard node
                if matches!(
                    code,
                    KeyCode::BTN_LEFT | KeyCode::BTN_RIGHT | KeyCode::BTN_MIDDLE
                ) {
                    if value == 1
                        && let Ok(mut st) = state.lock()
                    {
                        st.engine.reset_all();
                    }
                    emit_uinput_key(&mut uinput_kbd, code, value);
                    continue;
                }

                handle_key_event(
                    code,
                    value,
                    &mut mods,
                    &mut vk_routed_keys,
                    &mut suppressed_keys,
                    &mut last_vk_emit,
                    &mut uinput_kbd,
                    injector.as_mut(),
                    &state,
                );
            }
        }

        // Prune disconnected devices in reverse order so poll() never busy-loops on POLLHUP/POLLERR!
        for idx in dead_ptrs.into_iter().rev() {
            pointers.swap_remove(idx);
        }
        for idx in dead_kbs.into_iter().rev() {
            keyboards.swap_remove(idx);
        }
    }

    Ok(())
}

fn sync_vk_before_uinput(wayland: &mut dyn TextInjector, last_vk_emit: &Instant) {
    if last_vk_emit.elapsed() < Duration::from_millis(25) {
        let _ = wayland.sync();
    }
}

fn ensure_uinput_shift_synced(
    mods: &mut ModifierTracker,
    uinput_kbd: &mut VirtualDevice,
    wayland: &mut dyn TextInjector,
    last_vk_emit: &Instant,
) {
    if mods.shift() && !mods.uinput_shift_down {
        sync_vk_before_uinput(wayland, last_vk_emit);
        emit_uinput_key(uinput_kbd, KeyCode::KEY_LEFTSHIFT, 1);
        mods.uinput_shift_down = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_key_event(
    code: KeyCode,
    value: i32,
    mods: &mut ModifierTracker,
    vk_routed_keys: &mut HashSet<u16>,
    suppressed_keys: &mut HashSet<u16>,
    last_vk_emit: &mut Instant,
    uinput_kbd: &mut VirtualDevice,
    wayland: &mut dyn TextInjector,
    state: &Arc<Mutex<DaemonState>>,
) {
    let vn_enabled = state.lock().ok().is_some_and(|st| st.engine.is_enabled());

    // 1. Track modifier keys & customizable modifier-only chords (e.g. Ctrl+Alt, Ctrl+Shift, Alt+Shift)!
    if is_modifier_key(code) {
        let pressed = value != 0;
        let is_shift = matches!(code, KeyCode::KEY_LEFTSHIFT | KeyCode::KEY_RIGHTSHIFT);

        match code {
            KeyCode::KEY_LEFTSHIFT => mods.left_shift = pressed,
            KeyCode::KEY_RIGHTSHIFT => mods.right_shift = pressed,
            KeyCode::KEY_LEFTCTRL => mods.left_ctrl = pressed,
            KeyCode::KEY_RIGHTCTRL => mods.right_ctrl = pressed,
            KeyCode::KEY_LEFTALT => mods.left_alt = pressed,
            KeyCode::KEY_RIGHTALT => mods.right_alt = pressed,
            KeyCode::KEY_LEFTMETA => mods.left_meta = pressed,
            KeyCode::KEY_RIGHTMETA => mods.right_meta = pressed,
            KeyCode::KEY_CAPSLOCK if value == 1 => {
                mods.caps_lock = !mods.caps_lock;
            }
            _ => {}
        }

        if value != 2 {
            if is_shift {
                if pressed {
                    if !vn_enabled || mods.any_command_mod() {
                        ensure_uinput_shift_synced(mods, uinput_kbd, wayland, last_vk_emit);
                    } else {
                        // In Vietnamese mode without Ctrl/Alt/Super: keep Shift purely on Wayland vk
                        // so typing `Đây` never flips Hyprland seat keyboard/keymap between uinput and vk!
                        wayland.set_shift(true);
                        *last_vk_emit = Instant::now();
                    }
                } else {
                    if !mods.shift() && mods.uinput_shift_down {
                        emit_uinput_key(uinput_kbd, KeyCode::KEY_LEFTSHIFT, 0);
                        mods.uinput_shift_down = false;
                    }
                    if vn_enabled && !mods.shift() {
                        wayland.set_shift(false);
                        *last_vk_emit = Instant::now();
                    }
                }
            } else {
                // Non-shift modifier (Ctrl/Alt/Super/CapsLock): sync Shift to uinput if currently held
                if pressed && code != KeyCode::KEY_CAPSLOCK {
                    ensure_uinput_shift_synced(mods, uinput_kbd, wayland, last_vk_emit);
                } else {
                    sync_vk_before_uinput(wayland, last_vk_emit);
                }
                emit_uinput_key(uinput_kbd, code, value);
            }
        }

        // Dynamic modifier-only chord state machine (supports Ctrl+Alt, Ctrl+Shift, Alt+Shift, Super+Shift, ...)
        if code != KeyCode::KEY_CAPSLOCK {
            if value == 1 {
                let matched = state.lock().ok().and_then(|st| {
                    let cfg = st.engine.config();
                    for spec in cfg.parsed_toggle_shortcuts() {
                        if spec.is_modifier_chord()
                            && spec.matches_modifiers(
                                mods.ctrl(),
                                mods.shift(),
                                mods.alt(),
                                mods.meta(),
                            )
                        {
                            return Some((spec, ArmedChordAction::ToggleEnabled));
                        }
                    }
                    if let Some(gui_spec) = cfg.parsed_gui_shortcut()
                        && gui_spec.is_modifier_chord()
                        && gui_spec.matches_modifiers(
                            mods.ctrl(),
                            mods.shift(),
                            mods.alt(),
                            mods.meta(),
                        )
                    {
                        return Some((gui_spec, ArmedChordAction::OpenGui));
                    }
                    None
                });
                mods.armed_chord = matched;
            } else if value == 0
                && let Some((spec, action)) = mods.armed_chord.take()
            {
                match action {
                    ArmedChordAction::ToggleEnabled => {
                        if let Ok(mut st) = state.lock() {
                            let enabled = st.toggle_enabled_for_active_window();
                            tracing::info!(
                                "Hotkey {} -> {}",
                                spec.to_config_string(),
                                if enabled {
                                    "Vietnamese (V)"
                                } else {
                                    "English (E)"
                                }
                            );
                        }
                    }
                    ArmedChordAction::OpenGui => {
                        tracing::info!(
                            "Hotkey {} -> launching unikey-gui",
                            spec.to_config_string()
                        );
                        spawn_gui();
                    }
                }
            }
        }
        return;
    }

    // Any non-modifier key disarms modifier-only chords (so Ctrl+Alt+T / Ctrl+Shift+C never toggles!)
    if value == 1 {
        mods.armed_chord = None;
    }

    // 2. Handle release (value == 0) and hardware repeat (value == 2)
    if value != 1 {
        if suppressed_keys.contains(&code.0) {
            if value == 0 {
                suppressed_keys.remove(&code.0);
            }
            return;
        }
        if vk_routed_keys.contains(&code.0) {
            if value == 0 {
                vk_routed_keys.remove(&code.0);
                return;
            }
            // Hardware key-repeat (value == 2) on a vk-routed key:
            // Keep Backspace & Space synchronized with engine/Word History instead of wiping it!
            if code == KeyCode::KEY_BACKSPACE {
                if let Ok(mut st) = state.lock() {
                    let _ = st.engine.process_backspace();
                }
                let _ = wayland.inject_backspace(mods.shift());
                *last_vk_emit = Instant::now();
            } else if code == KeyCode::KEY_SPACE {
                if let Ok(mut st) = state.lock() {
                    let _ = st.engine.process_key(KeyInput::new(' '));
                }
                let _ = wayland.inject_char(' ', mods.shift());
                *last_vk_emit = Instant::now();
            } else {
                if let Ok(mut st) = state.lock() {
                    st.engine.reset_all();
                }
                if matches!(code, KeyCode::KEY_ENTER | KeyCode::KEY_KPENTER) {
                    let _ = wayland.inject_enter(mods.shift());
                    *last_vk_emit = Instant::now();
                } else if let Some(ki) = evdev_to_key_input(code, mods.shift(), mods.caps_lock) {
                    let _ = wayland.inject_char(ki.ch, mods.shift());
                    *last_vk_emit = Instant::now();
                }
            }
            return;
        }
        // Key was passed through uinput
        if value == 2 {
            if let Ok(mut st) = state.lock() {
                st.engine.reset_all();
            }
            return;
        }
        emit_uinput_key(uinput_kbd, code, 0);
        return;
    }

    // --- From here on, value == 1 (fresh key press) ---

    // 3. Customizable key-combo shortcuts (e.g. Alt+Z, Ctrl+Space, Super+Space, F9, Ctrl+Shift+F6)
    if let Some(key_name) = evdev_to_hotkey_name(code) {
        let matched = state.lock().ok().and_then(|st| {
            let cfg = st.engine.config();
            for spec in cfg.parsed_toggle_shortcuts() {
                if spec.matches_key_combo(
                    mods.ctrl(),
                    mods.shift(),
                    mods.alt(),
                    mods.meta(),
                    key_name,
                ) {
                    return Some((spec, ArmedChordAction::ToggleEnabled));
                }
            }
            if let Some(gui_spec) = cfg.parsed_gui_shortcut()
                && gui_spec.matches_key_combo(
                    mods.ctrl(),
                    mods.shift(),
                    mods.alt(),
                    mods.meta(),
                    key_name,
                )
            {
                return Some((gui_spec, ArmedChordAction::OpenGui));
            }
            None
        });

        if let Some((spec, action)) = matched {
            suppressed_keys.insert(code.0);
            match action {
                ArmedChordAction::ToggleEnabled => {
                    if let Ok(mut st) = state.lock() {
                        let enabled = st.toggle_enabled_for_active_window();
                        tracing::info!(
                            "Hotkey {} -> {}",
                            spec.to_config_string(),
                            if enabled {
                                "Vietnamese (V)"
                            } else {
                                "English (E)"
                            }
                        );
                    }
                }
                ArmedChordAction::OpenGui => {
                    tracing::info!("Hotkey {} -> launching unikey-gui", spec.to_config_string());
                    spawn_gui();
                }
            }
            return;
        }
    }

    // 5. Any Ctrl / Alt / Super shortcut -> reset buffer and pass straight through uinput!
    if mods.any_command_mod() {
        if let Ok(mut st) = state.lock() {
            st.engine.reset_all();
        }
        ensure_uinput_shift_synced(mods, uinput_kbd, wayland, last_vk_emit);
        sync_vk_before_uinput(wayland, last_vk_emit);
        emit_uinput_key(uinput_kbd, code, 1);
        return;
    }

    // 6. English mode (E): 100% pure hardware uinput pass-through (ideal for games & native shortcuts)
    if !vn_enabled {
        ensure_uinput_shift_synced(mods, uinput_kbd, wayland, last_vk_emit);
        sync_vk_before_uinput(wayland, last_vk_emit);
        emit_uinput_key(uinput_kbd, code, 1);
        return;
    }

    // --- Vietnamese mode (V) with NO Ctrl/Alt/Super: unified single Wayland vk FIFO stream! ---

    // 7. Backspace -> routed on unified Wayland vk stream (strict FIFO with letters & replacements!)
    if code == KeyCode::KEY_BACKSPACE {
        tracing::debug!("key Backspace -> PassThrough");
        if let Ok(mut st) = state.lock() {
            let _ = st.engine.process_backspace();
        }
        vk_routed_keys.insert(code.0);
        if let Err(e) = wayland.inject_backspace(mods.shift()) {
            tracing::error!("Wayland backspace injection failed: {e}");
        }
        *last_vk_emit = Instant::now();
        return;
    }

    // 8. Enter -> finalize word (auto-restore/macro if needed), then reset history across lines
    if matches!(code, KeyCode::KEY_ENTER | KeyCode::KEY_KPENTER) {
        let (action, omnibox_dummy, key_delay, min_replace_gap) = {
            let mut st = state.lock().unwrap();
            let act = st.engine.process_key(KeyInput::new('\n'));
            st.engine.reset_all();
            let dummy = resolve_omnibox_dummy(&st);
            let kd = st.engine.config().key_delay_us;
            let gap = st.engine.config().min_replace_gap_ms;
            (act, dummy, kd, gap)
        };
        match action {
            EngineAction::PassThrough => {
                vk_routed_keys.insert(code.0);
                if let Err(e) = wayland.inject_enter(mods.shift()) {
                    tracing::error!("Wayland enter injection failed: {e}");
                }
            }
            EngineAction::Replace { backspaces, text } => {
                suppressed_keys.insert(code.0);
                if let Err(e) = wayland.inject_replace(
                    backspaces,
                    &text,
                    omnibox_dummy,
                    key_delay,
                    min_replace_gap,
                    mods.shift(),
                ) {
                    tracing::error!("Wayland replace injection failed: {e}");
                }
            }
        }
        *last_vk_emit = Instant::now();
        return;
    }

    // 9. Navigation / control keys -> sync vk, reset buffer, pass through uinput (with lazy Shift!)
    if is_reset_navigation_key(code) {
        if let Ok(mut st) = state.lock() {
            st.engine.reset_all();
        }
        ensure_uinput_shift_synced(mods, uinput_kbd, wayland, last_vk_emit);
        sync_vk_before_uinput(wayland, last_vk_emit);
        emit_uinput_key(uinput_kbd, code, 1);
        return;
    }

    // 10. Map evdev keycode to US QWERTY printable character
    let Some(key_input) = evdev_to_key_input(code, mods.shift(), mods.caps_lock) else {
        // Non-printable key (F-keys, media keys, etc.): pass straight through uinput
        ensure_uinput_shift_synced(mods, uinput_kbd, wayland, last_vk_emit);
        sync_vk_before_uinput(wayland, last_vk_emit);
        emit_uinput_key(uinput_kbd, code, 1);
        return;
    };

    // 11. Feed into unikey-core Engine and emit everything sequentially on the SAME Wayland vk!
    let (action, omnibox_dummy, key_delay, min_replace_gap) = {
        let mut st = state.lock().unwrap();
        let act = st.engine.process_key(key_input);
        let dummy = resolve_omnibox_dummy(&st);
        let kd = st.engine.config().key_delay_us;
        let gap = st.engine.config().min_replace_gap_ms;
        (act, dummy, kd, gap)
    };

    match action {
        EngineAction::PassThrough => {
            tracing::debug!("key {:?} -> PassThrough", key_input.ch);
            vk_routed_keys.insert(code.0);
            if let Err(e) = wayland.inject_char(key_input.ch, mods.shift()) {
                tracing::error!("Wayland char injection failed: {e}");
            }
        }
        EngineAction::Replace { backspaces, text } => {
            tracing::debug!(
                "key {:?} -> Replace(bs={}, text={:?})",
                key_input.ch,
                backspaces,
                text
            );
            suppressed_keys.insert(code.0);
            if let Err(e) = wayland.inject_replace(
                backspaces,
                &text,
                omnibox_dummy,
                key_delay,
                min_replace_gap,
                mods.shift(),
            ) {
                tracing::error!("Wayland replace injection failed: {e}");
            }
        }
    }
    *last_vk_emit = Instant::now();
}

fn resolve_omnibox_dummy(st: &DaemonState) -> Option<char> {
    match st.engine.config().omnibox_fix {
        OmniboxFix::Off => None,
        OmniboxFix::Dot => Some('.'),
        OmniboxFix::Space => Some(' '),
        OmniboxFix::Auto => {
            if st.engine.config().is_browser_class(&st.active_window_class) {
                Some('.')
            } else {
                None
            }
        }
    }
}

fn emit_uinput_key(uinput_kbd: &mut VirtualDevice, code: KeyCode, value: i32) {
    let ev = InputEvent::new(EventType::KEY.0, code.0, value);
    if let Err(e) = uinput_kbd.emit(&[ev]) {
        tracing::warn!("uinput emit error for {code:?}: {e}");
    }
}

fn is_modifier_key(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::KEY_LEFTSHIFT
            | KeyCode::KEY_RIGHTSHIFT
            | KeyCode::KEY_LEFTCTRL
            | KeyCode::KEY_RIGHTCTRL
            | KeyCode::KEY_LEFTALT
            | KeyCode::KEY_RIGHTALT
            | KeyCode::KEY_LEFTMETA
            | KeyCode::KEY_RIGHTMETA
            | KeyCode::KEY_CAPSLOCK
    )
}

fn is_reset_navigation_key(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::KEY_TAB
            | KeyCode::KEY_ESC
            | KeyCode::KEY_UP
            | KeyCode::KEY_DOWN
            | KeyCode::KEY_LEFT
            | KeyCode::KEY_RIGHT
            | KeyCode::KEY_HOME
            | KeyCode::KEY_END
            | KeyCode::KEY_PAGEUP
            | KeyCode::KEY_PAGEDOWN
            | KeyCode::KEY_DELETE
            | KeyCode::KEY_INSERT
    )
}

fn evdev_to_key_input(code: KeyCode, shift: bool, caps: bool) -> Option<KeyInput> {
    let alpha_upper = shift ^ caps;
    let letter = |lower: char, upper: char| -> Option<KeyInput> {
        Some(KeyInput::new(if alpha_upper { upper } else { lower }))
    };
    let pair = |unshifted: char, shifted: char| -> Option<KeyInput> {
        Some(KeyInput::new(if shift { shifted } else { unshifted }))
    };

    match code {
        KeyCode::KEY_A => letter('a', 'A'),
        KeyCode::KEY_B => letter('b', 'B'),
        KeyCode::KEY_C => letter('c', 'C'),
        KeyCode::KEY_D => letter('d', 'D'),
        KeyCode::KEY_E => letter('e', 'E'),
        KeyCode::KEY_F => letter('f', 'F'),
        KeyCode::KEY_G => letter('g', 'G'),
        KeyCode::KEY_H => letter('h', 'H'),
        KeyCode::KEY_I => letter('i', 'I'),
        KeyCode::KEY_J => letter('j', 'J'),
        KeyCode::KEY_K => letter('k', 'K'),
        KeyCode::KEY_L => letter('l', 'L'),
        KeyCode::KEY_M => letter('m', 'M'),
        KeyCode::KEY_N => letter('n', 'N'),
        KeyCode::KEY_O => letter('o', 'O'),
        KeyCode::KEY_P => letter('p', 'P'),
        KeyCode::KEY_Q => letter('q', 'Q'),
        KeyCode::KEY_R => letter('r', 'R'),
        KeyCode::KEY_S => letter('s', 'S'),
        KeyCode::KEY_T => letter('t', 'T'),
        KeyCode::KEY_U => letter('u', 'U'),
        KeyCode::KEY_V => letter('v', 'V'),
        KeyCode::KEY_W => letter('w', 'W'),
        KeyCode::KEY_X => letter('x', 'X'),
        KeyCode::KEY_Y => letter('y', 'Y'),
        KeyCode::KEY_Z => letter('z', 'Z'),

        KeyCode::KEY_1 => pair('1', '!'),
        KeyCode::KEY_2 => pair('2', '@'),
        KeyCode::KEY_3 => pair('3', '#'),
        KeyCode::KEY_4 => pair('4', '$'),
        KeyCode::KEY_5 => pair('5', '%'),
        KeyCode::KEY_6 => pair('6', '^'),
        KeyCode::KEY_7 => pair('7', '&'),
        KeyCode::KEY_8 => pair('8', '*'),
        KeyCode::KEY_9 => pair('9', '('),
        KeyCode::KEY_0 => pair('0', ')'),

        KeyCode::KEY_MINUS => pair('-', '_'),
        KeyCode::KEY_EQUAL => pair('=', '+'),
        KeyCode::KEY_LEFTBRACE => pair('[', '{'),
        KeyCode::KEY_RIGHTBRACE => pair(']', '}'),
        KeyCode::KEY_BACKSLASH => pair('\\', '|'),
        KeyCode::KEY_SEMICOLON => pair(';', ':'),
        KeyCode::KEY_APOSTROPHE => pair('\'', '"'),
        KeyCode::KEY_GRAVE => pair('`', '~'),
        KeyCode::KEY_COMMA => pair(',', '<'),
        KeyCode::KEY_DOT => pair('.', '>'),
        KeyCode::KEY_SLASH => pair('/', '?'),
        KeyCode::KEY_SPACE => Some(KeyInput::new(' ')),

        // Numpad digits never trigger VNI diacritics
        KeyCode::KEY_KP0 => Some(KeyInput::numpad('0')),
        KeyCode::KEY_KP1 => Some(KeyInput::numpad('1')),
        KeyCode::KEY_KP2 => Some(KeyInput::numpad('2')),
        KeyCode::KEY_KP3 => Some(KeyInput::numpad('3')),
        KeyCode::KEY_KP4 => Some(KeyInput::numpad('4')),
        KeyCode::KEY_KP5 => Some(KeyInput::numpad('5')),
        KeyCode::KEY_KP6 => Some(KeyInput::numpad('6')),
        KeyCode::KEY_KP7 => Some(KeyInput::numpad('7')),
        KeyCode::KEY_KP8 => Some(KeyInput::numpad('8')),
        KeyCode::KEY_KP9 => Some(KeyInput::numpad('9')),
        KeyCode::KEY_KPSLASH => Some(KeyInput::numpad('/')),
        KeyCode::KEY_KPASTERISK => Some(KeyInput::numpad('*')),
        KeyCode::KEY_KPMINUS => Some(KeyInput::numpad('-')),
        KeyCode::KEY_KPPLUS => Some(KeyInput::numpad('+')),
        KeyCode::KEY_KPDOT => Some(KeyInput::numpad('.')),

        _ => None,
    }
}

fn evdev_to_hotkey_name(code: KeyCode) -> Option<&'static str> {
    match code {
        KeyCode::KEY_A => Some("A"),
        KeyCode::KEY_B => Some("B"),
        KeyCode::KEY_C => Some("C"),
        KeyCode::KEY_D => Some("D"),
        KeyCode::KEY_E => Some("E"),
        KeyCode::KEY_F => Some("F"),
        KeyCode::KEY_G => Some("G"),
        KeyCode::KEY_H => Some("H"),
        KeyCode::KEY_I => Some("I"),
        KeyCode::KEY_J => Some("J"),
        KeyCode::KEY_K => Some("K"),
        KeyCode::KEY_L => Some("L"),
        KeyCode::KEY_M => Some("M"),
        KeyCode::KEY_N => Some("N"),
        KeyCode::KEY_O => Some("O"),
        KeyCode::KEY_P => Some("P"),
        KeyCode::KEY_Q => Some("Q"),
        KeyCode::KEY_R => Some("R"),
        KeyCode::KEY_S => Some("S"),
        KeyCode::KEY_T => Some("T"),
        KeyCode::KEY_U => Some("U"),
        KeyCode::KEY_V => Some("V"),
        KeyCode::KEY_W => Some("W"),
        KeyCode::KEY_X => Some("X"),
        KeyCode::KEY_Y => Some("Y"),
        KeyCode::KEY_Z => Some("Z"),
        KeyCode::KEY_0 => Some("0"),
        KeyCode::KEY_1 => Some("1"),
        KeyCode::KEY_2 => Some("2"),
        KeyCode::KEY_3 => Some("3"),
        KeyCode::KEY_4 => Some("4"),
        KeyCode::KEY_5 => Some("5"),
        KeyCode::KEY_6 => Some("6"),
        KeyCode::KEY_7 => Some("7"),
        KeyCode::KEY_8 => Some("8"),
        KeyCode::KEY_9 => Some("9"),
        KeyCode::KEY_F1 => Some("F1"),
        KeyCode::KEY_F2 => Some("F2"),
        KeyCode::KEY_F3 => Some("F3"),
        KeyCode::KEY_F4 => Some("F4"),
        KeyCode::KEY_F5 => Some("F5"),
        KeyCode::KEY_F6 => Some("F6"),
        KeyCode::KEY_F7 => Some("F7"),
        KeyCode::KEY_F8 => Some("F8"),
        KeyCode::KEY_F9 => Some("F9"),
        KeyCode::KEY_F10 => Some("F10"),
        KeyCode::KEY_F11 => Some("F11"),
        KeyCode::KEY_F12 => Some("F12"),
        KeyCode::KEY_SPACE => Some("Space"),
        KeyCode::KEY_TAB => Some("Tab"),
        KeyCode::KEY_ENTER => Some("Enter"),
        KeyCode::KEY_BACKSPACE => Some("Backspace"),
        KeyCode::KEY_GRAVE => Some("Grave"),
        KeyCode::KEY_MINUS => Some("Minus"),
        KeyCode::KEY_EQUAL => Some("Equal"),
        KeyCode::KEY_LEFTBRACE => Some("LeftBracket"),
        KeyCode::KEY_RIGHTBRACE => Some("RightBracket"),
        KeyCode::KEY_BACKSLASH => Some("Backslash"),
        KeyCode::KEY_SEMICOLON => Some("Semicolon"),
        KeyCode::KEY_APOSTROPHE => Some("Apostrophe"),
        KeyCode::KEY_COMMA => Some("Comma"),
        KeyCode::KEY_DOT => Some("Period"),
        KeyCode::KEY_SLASH => Some("Slash"),
        KeyCode::KEY_INSERT => Some("Insert"),
        KeyCode::KEY_DELETE => Some("Delete"),
        KeyCode::KEY_HOME => Some("Home"),
        KeyCode::KEY_END => Some("End"),
        KeyCode::KEY_PAGEUP => Some("PageUp"),
        KeyCode::KEY_PAGEDOWN => Some("PageDown"),
        KeyCode::KEY_PAUSE => Some("Pause"),
        _ => None,
    }
}
