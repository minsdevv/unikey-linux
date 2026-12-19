use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InputMethod {
    Vni,
    Telex,
    SimpleTelex,
    Hybrid,
}

impl InputMethod {
    pub fn display_name(self) -> &'static str {
        match self {
            InputMethod::Vni => "VNI",
            InputMethod::Telex => "Telex",
            InputMethod::SimpleTelex => "Simple Telex",
            InputMethod::Hybrid => "Hybrid (VNI + Telex)",
        }
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "vni" => Some(InputMethod::Vni),
            "telex" => Some(InputMethod::Telex),
            "simple-telex" | "simple_telex" | "simpletelex" => Some(InputMethod::SimpleTelex),
            "hybrid" | "vni+telex" | "telex+vni" | "vni-telex" => Some(InputMethod::Hybrid),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToggleHotkey {
    CtrlShift,
    AltZ,
    Both,
}

impl ToggleHotkey {
    pub fn display_name(self) -> &'static str {
        match self {
            ToggleHotkey::CtrlShift => "Ctrl+Shift",
            ToggleHotkey::AltZ => "Alt+Z",
            ToggleHotkey::Both => "Ctrl+Shift & Alt+Z",
        }
    }
}

/// Custom keyboard shortcut definition supporting BOTH:
/// - Modifier-only chords (`key == None`, >= 2 modifiers, e.g. `Ctrl+Alt`, `Ctrl+Shift`, `Alt+Shift`)
///   which fire on release when no other key was pressed in between.
/// - Key combinations (`key == Some(...)`, e.g. `Alt+Z`, `Ctrl+Space`, `Super+Space`, `Ctrl+Shift+F6`)
///   which fire immediately on key press and swallow the key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HotkeySpec {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub super_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

impl HotkeySpec {
    pub fn modifier_count(&self) -> usize {
        usize::from(self.ctrl)
            + usize::from(self.shift)
            + usize::from(self.alt)
            + usize::from(self.super_key)
    }

    pub fn is_modifier_chord(&self) -> bool {
        self.key.is_none()
    }

    pub fn is_valid(&self) -> bool {
        match &self.key {
            None => self.modifier_count() >= 2,
            Some(k) => {
                if self.modifier_count() >= 1 {
                    true
                } else {
                    // Allow standalone F1..F12 / Pause / Insert without modifiers
                    matches!(
                        k.as_str(),
                        "F1" | "F2"
                            | "F3"
                            | "F4"
                            | "F5"
                            | "F6"
                            | "F7"
                            | "F8"
                            | "F9"
                            | "F10"
                            | "F11"
                            | "F12"
                            | "Pause"
                            | "Insert"
                    )
                }
            }
        }
    }

    pub fn parse(input: &str) -> Option<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut spec = Self {
            ctrl: false,
            shift: false,
            alt: false,
            super_key: false,
            key: None,
        };

        for raw_part in trimmed.split('+') {
            let part = raw_part.trim();
            if part.is_empty() {
                continue;
            }
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => spec.ctrl = true,
                "shift" => spec.shift = true,
                "alt" | "mod1" => spec.alt = true,
                "super" | "meta" | "win" | "mod4" | "logo" => spec.super_key = true,
                _ => {
                    if spec.key.is_some() {
                        return None;
                    }
                    spec.key = Some(Self::normalize_key_name(part)?);
                }
            }
        }

        if spec.is_valid() { Some(spec) } else { None }
    }

    pub fn normalize_key_name(raw: &str) -> Option<String> {
        let s = raw.trim();
        if s.len() == 1 {
            let ch = s.chars().next()?;
            return match ch {
                'a'..='z' | 'A'..='Z' => Some(ch.to_ascii_uppercase().to_string()),
                '0'..='9' => Some(ch.to_string()),
                '`' | '~' => Some("Grave".into()),
                '-' | '_' => Some("Minus".into()),
                '=' | '+' => Some("Equal".into()),
                '[' | '{' => Some("LeftBracket".into()),
                ']' | '}' => Some("RightBracket".into()),
                '\\' | '|' => Some("Backslash".into()),
                ';' | ':' => Some("Semicolon".into()),
                '\'' | '"' => Some("Apostrophe".into()),
                ',' | '<' => Some("Comma".into()),
                '.' | '>' => Some("Period".into()),
                '/' | '?' => Some("Slash".into()),
                ' ' => Some("Space".into()),
                _ => None,
            };
        }

        let lower = s.to_ascii_lowercase();
        let canonical = match lower.as_str() {
            "space" | "spc" => "Space",
            "tab" => "Tab",
            "enter" | "return" => "Enter",
            "backspace" | "bksp" => "Backspace",
            "grave" | "backtick" | "tilde" | "asciitilde" => "Grave",
            "minus" => "Minus",
            "equal" | "plus" => "Equal",
            "leftbracket" | "bracketleft" | "lbracket" => "LeftBracket",
            "rightbracket" | "bracketright" | "rbracket" => "RightBracket",
            "backslash" => "Backslash",
            "semicolon" => "Semicolon",
            "apostrophe" | "quote" => "Apostrophe",
            "comma" => "Comma",
            "period" | "dot" => "Period",
            "slash" => "Slash",
            "insert" | "ins" => "Insert",
            "delete" | "del" => "Delete",
            "home" => "Home",
            "end" => "End",
            "pageup" | "pgup" => "PageUp",
            "pagedown" | "pgdn" => "PageDown",
            "pause" => "Pause",
            "f1" => "F1",
            "f2" => "F2",
            "f3" => "F3",
            "f4" => "F4",
            "f5" => "F5",
            "f6" => "F6",
            "f7" => "F7",
            "f8" => "F8",
            "f9" => "F9",
            "f10" => "F10",
            "f11" => "F11",
            "f12" => "F12",
            _ => return None,
        };
        Some(canonical.into())
    }

    /// Compact canonical string stored in `config.toml`, e.g. `"Ctrl+Alt"`, `"Alt+Z"`.
    pub fn to_config_string(&self) -> String {
        self.join_parts("+")
    }

    /// Spaced display label for UI buttons, e.g. `"Ctrl + Alt"`, `"Alt + Z"`.
    pub fn to_pretty_string(&self) -> String {
        self.join_parts(" + ")
    }

    fn join_parts(&self, sep: &str) -> String {
        let mut parts: Vec<&str> = Vec::with_capacity(5);
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.super_key {
            parts.push("Super");
        }
        if let Some(k) = &self.key {
            parts.push(k.as_str());
        }
        parts.join(sep)
    }

    pub fn matches_modifiers(&self, ctrl: bool, shift: bool, alt: bool, super_key: bool) -> bool {
        self.ctrl == ctrl && self.shift == shift && self.alt == alt && self.super_key == super_key
    }

    pub fn matches_key_combo(
        &self,
        ctrl: bool,
        shift: bool,
        alt: bool,
        super_key: bool,
        key_name: &str,
    ) -> bool {
        let Some(expected) = &self.key else {
            return false;
        };
        self.matches_modifiers(ctrl, shift, alt, super_key)
            && expected.eq_ignore_ascii_case(key_name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OmniboxFix {
    /// Enable dot-clear workaround automatically on configured browser window classes.
    Auto,
    /// Disable omnibox workaround everywhere.
    Off,
    /// Always use dot-clear (`.` + extra Backspace) before replacing characters.
    Dot,
    /// Always use space-clear (` ` + extra Backspace) before replacing characters.
    Space,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Start enabled in Vietnamese mode (`V`) vs English mode (`E`).
    pub enabled: bool,
    /// Typing method: VNI, Telex, or Simple Telex.
    pub input_method: InputMethod,
    /// Tone placement: false = old style (`òa, úy`), true = modern style (`oà, uý`).
    pub modern_tone_style: bool,
    /// Allow placing tone/diacritic marks anywhere in the syllable.
    pub free_marking: bool,
    /// Enable Vietnamese syllable spell checking.
    pub spell_check: bool,
    /// Automatically restore raw English/non-Vietnamese keystrokes.
    pub auto_non_vn_restore: bool,
    /// In Telex/Hybrid mode, treat standalone `w` at word start / after consonant as `ư`.
    pub process_w_at_begin: bool,
    /// In Telex/Hybrid mode, allow `w` to apply horn/breve (`aw`->`ă`, `ow`->`ơ`, `uw`->`ư`).
    /// Turn off to keep `w` strictly literal (useful in Hybrid mode when using VNI 7/8).
    pub telex_w_horn: bool,
    /// Allow common Vietnamese `đ` consonant abbreviations like `đc`, `đk`, `đt` (`ddc`/`d9c` -> `đc`).
    pub allow_dd_abbrev: bool,
    /// Restore previous word into active buffer when backspacing across spaces.
    pub backspace_restore: bool,
    /// Enable text expansion macros (gõ tắt).
    pub macro_enabled: bool,
    /// Legacy toggle preset (kept for backwards compatibility with older config.toml files).
    pub toggle_hotkey: ToggleHotkey,
    /// Custom shortcuts to toggle Vietnamese (`V`) <-> English (`E`), e.g. `["Ctrl+Alt"]` or `["Ctrl+Shift", "Alt+Z"]`.
    pub toggle_shortcuts: Vec<String>,
    /// Custom shortcut to open the KDE popup settings/toolkit GUI (default: `"Ctrl+Shift+F6"`).
    pub gui_shortcut: String,
    /// Remember Vietnamese/English state per Hyprland/X11 window class.
    pub smart_switch: bool,
    /// Window classes that should default to English mode on first visit.
    pub english_apps: Vec<String>,
    /// Fix browser address bar inline autocomplete swallowing the first Backspace.
    pub omnibox_fix: OmniboxFix,
    /// Hyprland window classes treated as browsers for `OmniboxFix::Auto`.
    pub browser_classes: Vec<String>,
    /// Delay (microseconds) before emitting a replacement if a pass-through key was just sent.
    pub pre_replace_delay_us: u64,
    /// Delay (microseconds) between synthetic virtual keyboard key events.
    pub key_delay_us: u64,
    /// Minimum gap (milliseconds) between two consecutive Backspace+replace bursts so apps
    /// (terminal TUIs / browsers / Electron) finish committing burst #1 before burst #2 deletes.
    pub min_replace_gap_ms: u64,
    /// Macro table: trigger -> expansion (case-preserving).
    pub macros: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            input_method: InputMethod::Vni,
            modern_tone_style: false,
            free_marking: true,
            spell_check: true,
            auto_non_vn_restore: true,
            process_w_at_begin: false,
            telex_w_horn: true,
            allow_dd_abbrev: true,
            backspace_restore: true,
            macro_enabled: true,
            toggle_hotkey: ToggleHotkey::Both,
            toggle_shortcuts: vec!["Ctrl+Shift".into(), "Alt+Z".into()],
            gui_shortcut: "Ctrl+Shift+F6".into(),
            smart_switch: true,
            english_apps: vec![],
            omnibox_fix: OmniboxFix::Off,
            browser_classes: vec![
                "firefox".into(),
                "chromium".into(),
                "google-chrome".into(),
                "brave-browser".into(),
                "zen".into(),
                "zen-browser".into(),
                "vivaldi-stable".into(),
                "microsoft-edge".into(),
                "librewolf".into(),
                "opera".into(),
            ],
            pre_replace_delay_us: 2000,
            key_delay_us: 250,
            min_replace_gap_ms: 50,
            macros: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("unikey-linux").join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(content) => toml::from_str(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> std::io::Result<PathBuf> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(&path, content)?;
        Ok(path)
    }

    pub fn is_browser_class(&self, class: &str) -> bool {
        let lower = class.to_ascii_lowercase();
        self.browser_classes
            .iter()
            .any(|b| lower.contains(&b.to_ascii_lowercase()))
    }

    pub fn is_default_english_app(&self, class: &str) -> bool {
        let lower = class.to_ascii_lowercase();
        self.english_apps
            .iter()
            .any(|a| lower == a.to_ascii_lowercase() || lower.contains(&a.to_ascii_lowercase()))
    }

    pub fn parsed_toggle_shortcuts(&self) -> Vec<HotkeySpec> {
        self.toggle_shortcuts
            .iter()
            .filter_map(|s| HotkeySpec::parse(s))
            .collect()
    }

    pub fn parsed_gui_shortcut(&self) -> Option<HotkeySpec> {
        HotkeySpec::parse(&self.gui_shortcut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_spec_parsing_and_matching() {
        let ctrl_alt = HotkeySpec::parse("ctrl + alt").unwrap();
        assert!(ctrl_alt.is_modifier_chord());
        assert_eq!(ctrl_alt.to_config_string(), "Ctrl+Alt");
        assert_eq!(ctrl_alt.to_pretty_string(), "Ctrl + Alt");
        assert!(ctrl_alt.matches_modifiers(true, false, true, false));
        assert!(!ctrl_alt.matches_modifiers(true, true, true, false));

        let alt_z = HotkeySpec::parse("Alt+z").unwrap();
        assert!(!alt_z.is_modifier_chord());
        assert_eq!(alt_z.to_config_string(), "Alt+Z");
        assert!(alt_z.matches_key_combo(false, false, true, false, "Z"));
        assert!(!alt_z.matches_key_combo(true, false, true, false, "Z"));

        let ctrl_space = HotkeySpec::parse("Control+Space").unwrap();
        assert_eq!(ctrl_space.to_config_string(), "Ctrl+Space");
        assert!(ctrl_space.matches_key_combo(true, false, false, false, "Space"));

        let f9 = HotkeySpec::parse("F9").unwrap();
        assert!(f9.matches_key_combo(false, false, false, false, "F9"));

        // Invalid: single modifier or bare letter
        assert!(HotkeySpec::parse("Ctrl").is_none());
        assert!(HotkeySpec::parse("A").is_none());
        assert!(HotkeySpec::parse("").is_none());
    }
}
