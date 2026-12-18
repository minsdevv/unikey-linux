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
    /// Hotkey to toggle between Vietnamese (`V`) and English (`E`).
    pub toggle_hotkey: ToggleHotkey,
    /// Remember Vietnamese/English state per Hyprland window class.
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
}
