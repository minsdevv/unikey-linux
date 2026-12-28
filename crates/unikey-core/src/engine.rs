use crate::config::{Config, InputMethod};
use crate::vietnamese::{
    Tone, VowelBase, VowelMod, analyze_syllable, compose_vowel, find_tone_target,
    has_vietnamese_mark, is_d_or_dd, is_dd_abbreviation, is_plausible_vn_prefix,
    is_valid_complete_syllable, is_vowel, parse_vowel, strip_tone, toggle_dd, valid_modifier_for,
};
use std::collections::VecDeque;

const MAX_HISTORY_ENTRIES: usize = 24;
const MAX_WORD_LEN: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineAction {
    /// Let the original keystroke pass through untouched.
    PassThrough,
    /// Swallow the triggering keystroke, send `backspaces` Backspace keys, then inject `text`.
    Replace { backspaces: usize, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyInput {
    pub ch: char,
    pub is_numpad: bool,
}

impl KeyInput {
    pub fn new(ch: char) -> Self {
        Self {
            ch,
            is_numpad: false,
        }
    }

    pub fn numpad(ch: char) -> Self {
        Self {
            ch,
            is_numpad: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct WordState {
    /// Characters currently displayed on screen for this word.
    chars: Vec<char>,
    /// Raw ASCII keystrokes typed by the user for this word (used for auto-restore).
    raw_keys: Vec<char>,
    /// True once the word was auto-restored or manually undone into non-Vietnamese text.
    locked_raw: bool,
    /// Tracks whether `u` was auto-horned together with `o` (`uo` -> `ươ`) so double-key undo reverts both.
    paired_uo_horn: bool,
}

impl WordState {
    fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    fn clear(&mut self) {
        self.chars.clear();
        self.raw_keys.clear();
        self.locked_raw = false;
        self.paired_uo_horn = false;
    }

    fn has_marks(&self) -> bool {
        self.chars.iter().any(|&c| has_vietnamese_mark(c))
    }

    fn as_string(&self) -> String {
        self.chars.iter().collect()
    }
}

#[derive(Debug, Clone)]
struct HistoryEntry {
    word: WordState,
    separators: Vec<char>,
}

#[derive(Debug, Clone)]
pub struct Engine {
    config: Config,
    current: WordState,
    history: VecDeque<HistoryEntry>,
}

impl Engine {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            current: WordState::default(),
            history: VecDeque::with_capacity(MAX_HISTORY_ENTRIES),
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut Config {
        &mut self.config
    }

    pub fn set_config(&mut self, config: Config) {
        self.config = config;
    }

    pub fn is_enabled(&self) -> bool {
        self.config.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if self.config.enabled != enabled {
            self.config.enabled = enabled;
            self.reset_all();
        }
    }

    pub fn toggle_enabled(&mut self) -> bool {
        let next = !self.config.enabled;
        self.set_enabled(next);
        next
    }

    pub fn set_input_method(&mut self, method: InputMethod) {
        if self.config.input_method != method {
            self.config.input_method = method;
            self.reset_all();
        }
    }

    /// Clear both active word and word history (call on mouse click, window focus change,
    /// arrow keys, Ctrl/Alt/Super combos, Enter, Tab, Home/End, Delete).
    pub fn reset_all(&mut self) {
        self.current.clear();
        self.history.clear();
    }

    /// Handle Backspace press. Always returns `PassThrough` so the target app deletes
    /// exactly one character natively (zero pre-edit interference!), while keeping our
    /// internal buffer and word history 100% synchronized with the screen.
    pub fn process_backspace(&mut self) -> EngineAction {
        if !self.config.enabled {
            return EngineAction::PassThrough;
        }

        if !self.current.is_empty() {
            let popped = self.current.chars.pop();
            // Keep raw_keys roughly aligned if user edits backwards
            if self.current.chars.is_empty() {
                self.current.clear();
            } else if let Some(p) = popped {
                if self.current.raw_keys.len() > self.current.chars.len() {
                    // Trim trailing mark/letter keys from raw_keys to stay consistent
                    self.current.raw_keys.pop();
                } else if self.current.raw_keys.last().copied() == Some(p)
                    || self.current.raw_keys.len() == self.current.chars.len() + 1
                {
                    self.current.raw_keys.pop();
                }
                // Re-enable editing if user deleted back to clean prefix
                if self.current.locked_raw && is_plausible_vn_prefix(&self.current.chars) {
                    self.current.locked_raw = false;
                }
            }
            return EngineAction::PassThrough;
        }

        // Current word is empty -> pop from word history if backspace_restore is enabled!
        if self.config.backspace_restore
            && let Some(entry) = self.history.back_mut()
        {
            if !entry.separators.is_empty() {
                entry.separators.pop();
                if entry.separators.is_empty()
                    && let Some(restored) = self.history.pop_back()
                {
                    self.current = restored.word;
                }
            } else if let Some(mut restored) = self.history.pop_back() {
                restored.word.chars.pop();
                if !restored.word.is_empty() {
                    self.current = restored.word;
                }
            }
        }

        EngineAction::PassThrough
    }

    /// Process a printable character keystroke.
    pub fn process_key(&mut self, input: KeyInput) -> EngineAction {
        if !self.config.enabled {
            return EngineAction::PassThrough;
        }

        let ch = input.ch;

        // Word-ending separator (Space or punctuation)
        if is_word_separator(ch) {
            return self.handle_separator(ch);
        }

        // Guard against excessively long tokens (URLs, hashes, tokens)
        if self.current.chars.len() >= MAX_WORD_LEN {
            self.current.locked_raw = true;
            return EngineAction::PassThrough;
        }

        // Numpad digits should never trigger VNI diacritics
        if input.is_numpad && ch.is_ascii_digit() {
            return self.append_literal_and_lock(ch);
        }

        // If word is already locked as non-Vietnamese / restored, just track raw chars
        if self.current.locked_raw {
            self.current.chars.push(ch);
            self.current.raw_keys.push(ch);
            return EngineAction::PassThrough;
        }

        let old_chars = self.current.chars.clone();

        // Dispatch by input method
        let transformed = match self.config.input_method {
            InputMethod::Vni => self.try_vni_key(ch),
            InputMethod::Telex => self.try_telex_key(ch, false),
            InputMethod::SimpleTelex => self.try_telex_key(ch, true),
            InputMethod::Hybrid => {
                if ch.is_ascii_digit() {
                    self.try_vni_key(ch)
                } else {
                    self.try_telex_key(ch, false)
                }
            }
        };

        if let Some(action) = transformed {
            return action;
        }

        // Not a Vietnamese modifier/tone key (or couldn't apply) -> append literal char
        self.append_normal_char(ch, &old_chars)
    }

    fn handle_separator(&mut self, sep: char) -> EngineAction {
        if self.current.is_empty() {
            // Multiple spaces / punctuation after a committed word -> append to last history entry
            if self.config.backspace_restore
                && let Some(last) = self.history.back_mut()
            {
                last.separators.push(sep);
            }
            return EngineAction::PassThrough;
        }

        let old_chars = self.current.chars.clone();
        let word_str = self.current.as_string();

        // 1. Check macro expansion (gõ tắt) on Space or common punctuation
        if self.config.macro_enabled
            && !self.config.macros.is_empty()
            && let Some(expanded) = self.lookup_macro(&word_str)
        {
            let mut new_chars: Vec<char> = expanded.chars().collect();
            new_chars.push(sep);

            let committed = WordState {
                chars: expanded.chars().collect(),
                raw_keys: expanded.chars().collect(),
                locked_raw: true,
                paired_uo_horn: false,
            };
            self.push_history(committed, sep);
            self.current.clear();

            let (backspaces, text) = compute_diff(&old_chars, &new_chars);
            return EngineAction::Replace { backspaces, text };
        }

        // 2. Check auto_non_vn_restore on word completion (e.g. `sòt` -> `soft`, `tẽt` -> `text`)
        if self.config.spell_check
            && self.config.auto_non_vn_restore
            && !self.current.locked_raw
            && self.current.has_marks()
            && !(self.config.allow_dd_abbrev && is_dd_abbreviation(&self.current.chars))
            && !is_valid_complete_syllable(&self.current.chars)
        {
            let mut restored_chars = self.current.raw_keys.clone();
            let committed = WordState {
                chars: restored_chars.clone(),
                raw_keys: restored_chars.clone(),
                locked_raw: true,
                paired_uo_horn: false,
            };
            restored_chars.push(sep);
            self.push_history(committed, sep);
            self.current.clear();

            let (backspaces, text) = compute_diff(&old_chars, &restored_chars);
            return EngineAction::Replace { backspaces, text };
        }

        // 3. Normal commit
        let committed = self.current.clone();
        self.push_history(committed, sep);
        self.current.clear();
        EngineAction::PassThrough
    }

    fn push_history(&mut self, word: WordState, sep: char) {
        if !self.config.backspace_restore {
            return;
        }
        if self.history.len() >= MAX_HISTORY_ENTRIES {
            self.history.pop_front();
        }
        self.history.push_back(HistoryEntry {
            word,
            separators: vec![sep],
        });
    }

    fn lookup_macro(&self, word: &str) -> Option<String> {
        // Exact match first
        if let Some(val) = self.config.macros.get(word) {
            return Some(val.clone());
        }
        // Case-insensitive match with Unikey-style case preservation
        let lower = word.to_lowercase();
        let val = self.config.macros.get(&lower)?;

        let all_upper = word.chars().all(|c| !c.is_alphabetic() || c.is_uppercase())
            && word.chars().any(|c| c.is_alphabetic());
        let first_upper = word.chars().next().is_some_and(|c| c.is_uppercase());

        if all_upper {
            Some(val.to_uppercase())
        } else if first_upper {
            let mut chars = val.chars();
            match chars.next() {
                Some(first) => Some(first.to_uppercase().collect::<String>() + chars.as_str()),
                None => Some(String::new()),
            }
        } else {
            Some(val.clone())
        }
    }

    fn append_literal_and_lock(&mut self, ch: char) -> EngineAction {
        self.current.chars.push(ch);
        self.current.raw_keys.push(ch);
        self.current.locked_raw = true;
        EngineAction::PassThrough
    }

    fn append_normal_char(&mut self, ch: char, old_chars: &[char]) -> EngineAction {
        // Digits in non-VNI or non-matching VNI lock the word (e.g., `pass1`, `v1`, `h2o`)
        if ch.is_ascii_digit() {
            if self.config.spell_check
                && self.config.auto_non_vn_restore
                && self.current.has_marks()
            {
                // Keep marks if word before digit was valid? Wait: `user1` has no marks; `c1` has no marks.
                // If user typed `tôi1`, keep `tôi1` and lock.
            }
            return self.append_literal_and_lock(ch);
        }

        self.current.chars.push(ch);
        self.current.raw_keys.push(ch);

        // Auto-upgrade `uơ` -> `ươ` when a coda consonant or `i`/`u` is typed (except after `qu`)
        self.maybe_upgrade_uo_horn();

        // Dynamically reposition tone mark if needed (e.g. `hòa` + `n` -> `hoàn`, `tíe` -> `tiế`)
        self.reposition_tone();

        // Check mid-word structural impossibility for `auto_non_vn_restore`
        // (e.g. `còn` + `i` -> `confi`, `ưin` + `d` -> `wind`, `áy` + `n` -> `asyn`)
        // Keep intentional Vietnamese `đ` consonant abbreviations like `đc`, `đk`, `đt` when enabled!
        if self.config.spell_check
            && self.config.auto_non_vn_restore
            && self.current.has_marks()
            && !(self.config.allow_dd_abbrev && is_dd_abbreviation(&self.current.chars))
            && !is_plausible_vn_prefix(&self.current.chars)
        {
            self.current.chars = self.current.raw_keys.clone();
            self.current.locked_raw = true;
            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            return EngineAction::Replace { backspaces, text };
        }

        // If only the newly typed character was added with no mutation to previous chars,
        // return PassThrough for zero latency and native hardware feel!
        if self.current.chars.len() == old_chars.len() + 1
            && self.current.chars[..old_chars.len()] == *old_chars
            && self.current.chars[old_chars.len()] == ch
        {
            EngineAction::PassThrough
        } else {
            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            EngineAction::Replace { backspaces, text }
        }
    }

    // -------------------------------------------------------------------------
    // VNI Handler
    // -------------------------------------------------------------------------

    fn try_vni_key(&mut self, ch: char) -> Option<EngineAction> {
        if !ch.is_ascii_digit() {
            return None;
        }
        if self.current.is_empty() {
            return None;
        }

        // Allow VNI `9` on consonant abbreviations starting with `d`/`đ` (e.g. `dc9` -> `đc`, `dk9` -> `đk`)
        let is_vni_dd_abbrev =
            ch == '9' && self.config.allow_dd_abbrev && is_d_abbrev_candidate(&self.current.chars);

        // Allow VNI `6` to turn empty-onset `ue` (even after tone on `u`, e.g. `ue16` -> `uế`) into `uê`
        let is_ue_circumflex = ch == '6' && is_ue_circumflex_candidate(&self.current.chars);

        // In VNI, if spell_check is on and the current buffer is already invalid Vietnamese
        // (e.g. `pass`, `user`, `http`), refuse to mark and let digit pass through!
        if self.config.spell_check
            && !is_vni_dd_abbrev
            && !is_ue_circumflex
            && !is_plausible_vn_prefix(&self.current.chars)
        {
            return None;
        }

        let old_chars = self.current.chars.clone();

        match ch {
            '1' => self.apply_tone_key(Tone::Acute, ch, &old_chars),
            '2' => self.apply_tone_key(Tone::Grave, ch, &old_chars),
            '3' => self.apply_tone_key(Tone::Hook, ch, &old_chars),
            '4' => self.apply_tone_key(Tone::Tilde, ch, &old_chars),
            '5' => self.apply_tone_key(Tone::Dot, ch, &old_chars),
            '0' => self.apply_remove_tone_key(ch, &old_chars, true),
            '6' => self.apply_circumflex_key(None, ch, &old_chars),
            '7' => self.apply_horn_key(ch, &old_chars),
            '8' => self.apply_breve_key(ch, &old_chars),
            '9' => self.apply_dd_key(ch, &old_chars),
            _ => None,
        }
    }

    // -------------------------------------------------------------------------
    // Telex / Simple Telex Handler
    // -------------------------------------------------------------------------

    fn try_telex_key(&mut self, ch: char, simple: bool) -> Option<EngineAction> {
        let lower = ch.to_ascii_lowercase();
        let old_chars = self.current.chars.clone();

        // Handle `w`: horn/breve (`aw`->`ă`, `ow`->`ơ`, `uw`->`ư`) and optional standalone `w`->`ư`
        if lower == 'w' {
            // First try applying horn/breve to existing vowels (`a`, `o`, `u`, `uo`) if enabled
            if self.config.telex_w_horn
                && !self.current.is_empty()
                && (!self.config.spell_check || is_plausible_vn_prefix(&self.current.chars))
                && let Some(action) = self.apply_telex_w(ch, &old_chars)
            {
                return Some(action);
            }
            // Standalone `w` -> `ư` only if full Telex/Hybrid AND `process_w_at_begin` is enabled
            if !simple && self.config.process_w_at_begin {
                let can_standalone_w = if self.current.is_empty() {
                    true
                } else {
                    // Only if buffer currently has pure valid onset consonants (no vowels yet),
                    // e.g. `tw` -> `tư`, `ngw` -> `ngư`, `chw` -> `chư`, `đw` -> `đư`
                    // (avoid `sw` in `switch`? Wait: `s` IS a valid onset (`sư`), and `switch` auto-restores on `t`!)
                    analyze_syllable(&self.current.chars).is_some_and(|p| {
                        p.nucleus.is_empty()
                            && (!self.config.spell_check
                                || is_plausible_vn_prefix(&self.current.chars))
                    })
                };
                if can_standalone_w {
                    let u_horn = if ch.is_uppercase() { 'Ư' } else { 'ư' };
                    self.current.chars.push(u_horn);
                    self.current.raw_keys.push(ch);
                    let (backspaces, text) = compute_diff(&old_chars, &self.current.chars);
                    return Some(EngineAction::Replace { backspaces, text });
                }
            }
            return None;
        }

        if self.current.is_empty() {
            return None;
        }

        if self.config.spell_check && !is_plausible_vn_prefix(&self.current.chars) {
            return None;
        }

        match lower {
            's' => self.apply_tone_key(Tone::Acute, ch, &old_chars),
            'f' => self.apply_tone_key(Tone::Grave, ch, &old_chars),
            'r' => self.apply_tone_key(Tone::Hook, ch, &old_chars),
            'x' => self.apply_tone_key(Tone::Tilde, ch, &old_chars),
            'j' => self.apply_tone_key(Tone::Dot, ch, &old_chars),
            'z' => self.apply_remove_tone_key(ch, &old_chars, false),
            'a' => self.apply_circumflex_key(Some(VowelBase::A), ch, &old_chars),
            'e' => self.apply_circumflex_key(Some(VowelBase::E), ch, &old_chars),
            'o' => self.apply_circumflex_key(Some(VowelBase::O), ch, &old_chars),
            'd' => self.apply_dd_key(ch, &old_chars),
            _ => None,
        }
    }

    // -------------------------------------------------------------------------
    // Core Vietnamese Transformations (Shared by VNI & Telex)
    // -------------------------------------------------------------------------

    fn apply_tone_key(
        &mut self,
        tone: Tone,
        trigger: char,
        old_chars: &[char],
    ) -> Option<EngineAction> {
        let target_idx = find_tone_target(&self.current.chars, self.config.modern_tone_style)?;

        // Respect free_marking=false: only allow tone on/right after vowels when disabled
        if !self.config.free_marking
            && let Some(parts) = analyze_syllable(&self.current.chars)
            && !parts.coda.is_empty()
        {
            return None;
        }

        // Find current tone in the nuclear vowel cluster (if any)
        let existing_tone = self.current_word_tone();

        // Double-key undo: pressing the SAME tone key again removes tone and emits literal trigger!
        if existing_tone == tone {
            self.clear_word_tone();
            self.current.chars.push(trigger);
            self.current.raw_keys.push(trigger);
            self.current.locked_raw = true;
            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            return Some(EngineAction::Replace { backspaces, text });
        }

        // Remove any previous tone from all vowels, then apply new tone to target_idx
        self.clear_word_tone();
        let mut v = parse_vowel(self.current.chars[target_idx])?;
        v.tone = tone;
        self.current.chars[target_idx] = compose_vowel(v)?;
        self.current.raw_keys.push(trigger);

        let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
        Some(EngineAction::Replace { backspaces, text })
    }

    fn apply_remove_tone_key(
        &mut self,
        trigger: char,
        old_chars: &[char],
        also_strip_mod: bool,
    ) -> Option<EngineAction> {
        if self.current_word_tone() != Tone::None {
            self.clear_word_tone();
            self.current.raw_keys.push(trigger);
            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            return Some(EngineAction::Replace { backspaces, text });
        }

        // In VNI, `0` can also strip vowel modifier / đ if no tone is present
        if also_strip_mod && self.current.has_marks() {
            for c in &mut self.current.chars {
                if let Some(mut v) = parse_vowel(*c) {
                    if v.modifier != VowelMod::None {
                        v.modifier = VowelMod::None;
                        if let Some(nc) = compose_vowel(v) {
                            *c = nc;
                        }
                    }
                } else if matches!(*c, 'đ' | 'Đ')
                    && let Some(nc) = toggle_dd(*c)
                {
                    *c = nc;
                }
            }
            self.current.paired_uo_horn = false;
            self.current.raw_keys.push(trigger);
            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            return Some(EngineAction::Replace { backspaces, text });
        }

        None
    }

    fn apply_circumflex_key(
        &mut self,
        restrict_base: Option<VowelBase>,
        trigger: char,
        old_chars: &[char],
    ) -> Option<EngineAction> {
        let parts = analyze_syllable(&self.current.chars)?;
        if parts.vowel_start == parts.vowel_end {
            return None;
        }
        if !self.config.free_marking && !parts.coda.is_empty() {
            return None;
        }

        // Find the last vowel in nucleus that can take circumflex (matching `restrict_base` if Telex)
        let mut target_idx = None;
        for idx in (parts.vowel_start..parts.vowel_end).rev() {
            if let Some(v) = parse_vowel(self.current.chars[idx])
                && valid_modifier_for(v.base, VowelMod::Circumflex)
                && restrict_base.is_none_or(|b| b == v.base)
            {
                target_idx = Some(idx);
                break;
            }
        }
        let idx = target_idx?;
        let mut v = parse_vowel(self.current.chars[idx])?;

        // Double-key undo: if already Circumflex -> remove Circumflex & emit literal trigger
        if v.modifier == VowelMod::Circumflex {
            v.modifier = VowelMod::None;
            self.current.chars[idx] = compose_vowel(v)?;
            self.reposition_tone();
            self.current.chars.push(trigger);
            self.current.raw_keys.push(trigger);
            self.current.locked_raw = true;
            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            return Some(EngineAction::Replace { backspaces, text });
        }

        // Validate that applying circumflex produces a valid Vietnamese vowel cluster
        // (prevents e.g. `hoa` + `a` -> `hoâ`, `bo`? no `bô` valid, `toan` + `a` -> `toân` invalid!)
        let mut candidate = self.current.chars.clone();
        v.modifier = VowelMod::Circumflex;
        candidate[idx] = compose_vowel(v)?;

        // Special case: if we had `ươ` and user presses `6` -> change `ơ` to `ô`? Clear `ư` horn if needed
        if self.config.spell_check && !is_plausible_vn_prefix(&candidate) {
            return None;
        }

        self.current.chars = candidate;
        self.current.paired_uo_horn = false;
        self.reposition_tone();
        self.current.raw_keys.push(trigger);

        let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
        Some(EngineAction::Replace { backspaces, text })
    }

    fn apply_breve_key(&mut self, trigger: char, old_chars: &[char]) -> Option<EngineAction> {
        let parts = analyze_syllable(&self.current.chars)?;
        if parts.vowel_start == parts.vowel_end {
            return None;
        }
        if !self.config.free_marking && !parts.coda.is_empty() {
            return None;
        }

        let idx = (parts.vowel_start..parts.vowel_end).rev().find(|&i| {
            parse_vowel(self.current.chars[i]).is_some_and(|v| v.base == VowelBase::A)
        })?;
        let mut v = parse_vowel(self.current.chars[idx])?;

        if v.modifier == VowelMod::Breve {
            v.modifier = VowelMod::None;
            self.current.chars[idx] = compose_vowel(v)?;
            self.reposition_tone();
            self.current.chars.push(trigger);
            self.current.raw_keys.push(trigger);
            self.current.locked_raw = true;
            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            return Some(EngineAction::Replace { backspaces, text });
        }

        let mut candidate = self.current.chars.clone();
        v.modifier = VowelMod::Breve;
        candidate[idx] = compose_vowel(v)?;

        if self.config.spell_check && !is_plausible_vn_prefix(&candidate) {
            return None;
        }

        self.current.chars = candidate;
        self.reposition_tone();
        self.current.raw_keys.push(trigger);

        let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
        Some(EngineAction::Replace { backspaces, text })
    }

    fn apply_horn_key(&mut self, trigger: char, old_chars: &[char]) -> Option<EngineAction> {
        let parts = analyze_syllable(&self.current.chars)?;
        if parts.vowel_start == parts.vowel_end {
            return None;
        }
        if !self.config.free_marking && !parts.coda.is_empty() {
            return None;
        }

        // Check for `uo` pair inside nucleus (not `qu` + `o`!)
        let uo_pos = (parts.vowel_start..parts.vowel_end.saturating_sub(1)).find(|&i| {
            let v0 = parse_vowel(self.current.chars[i]);
            let v1 = parse_vowel(self.current.chars[i + 1]);
            matches!(
                (v0, v1),
                (
                    Some(VowelInfoLike {
                        base: VowelBase::U,
                        ..
                    }),
                    Some(VowelInfoLike {
                        base: VowelBase::O,
                        ..
                    })
                )
            )
        });

        if let Some(u_idx) = uo_pos {
            let o_idx = u_idx + 1;
            let mut vu = parse_vowel(self.current.chars[u_idx])?;
            let mut vo = parse_vowel(self.current.chars[o_idx])?;

            // Double-key undo if already `ươ` or `uơ`
            if vo.modifier == VowelMod::Horn {
                vo.modifier = VowelMod::None;
                if vu.modifier == VowelMod::Horn && self.current.paired_uo_horn {
                    vu.modifier = VowelMod::None;
                }
                self.current.chars[u_idx] = compose_vowel(vu)?;
                self.current.chars[o_idx] = compose_vowel(vo)?;
                self.current.paired_uo_horn = false;
                self.reposition_tone();
                self.current.chars.push(trigger);
                self.current.raw_keys.push(trigger);
                self.current.locked_raw = true;
                let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
                return Some(EngineAction::Replace { backspaces, text });
            }

            // Decide `uơ` vs `ươ`:
            // - If there's a coda OR a vowel following `o` (e.g. `tuong`, `duoc`, `muoi`, `huou`),
            //   OR `u` is already `ư`: convert BOTH to `ươ`!
            // - If `uo` is at the end with no coda (e.g. `huo7` -> `huơ`, `thuo7` -> `thuơ`),
            //   convert only `o` -> `ơ` (and `maybe_upgrade_uo_horn` will upgrade `u` -> `ư` if coda/i/u follows!).
            let has_following = !parts.coda.is_empty() || (o_idx + 1 < parts.vowel_end);
            vo.modifier = VowelMod::Horn;
            if has_following && vu.modifier == VowelMod::None {
                vu.modifier = VowelMod::Horn;
                self.current.paired_uo_horn = true;
            } else {
                self.current.paired_uo_horn = vu.modifier == VowelMod::Horn;
            }

            self.current.chars[u_idx] = compose_vowel(vu)?;
            self.current.chars[o_idx] = compose_vowel(vo)?;
            self.reposition_tone();
            self.current.raw_keys.push(trigger);

            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            return Some(EngineAction::Replace { backspaces, text });
        }

        // Single `o` or `u` in nucleus:
        // - For `uu` / `ưu`, Vietnamese ONLY allows horn on the FIRST `u` (`ưu`, never `uư`).
        // - Otherwise search from right to left so `u` in `ưa`/`ưu` or `o` in `quơ`/`ơi` works.
        let uu_pos = (parts.vowel_start..parts.vowel_end.saturating_sub(1)).find(|&i| {
            parse_vowel(self.current.chars[i]).is_some_and(|v| v.base == VowelBase::U)
                && parse_vowel(self.current.chars[i + 1]).is_some_and(|v| v.base == VowelBase::U)
        });
        let idx = if let Some(first_u) = uu_pos {
            first_u
        } else {
            (parts.vowel_start..parts.vowel_end).rev().find(|&i| {
                parse_vowel(self.current.chars[i])
                    .is_some_and(|v| matches!(v.base, VowelBase::O | VowelBase::U))
            })?
        };
        let mut v = parse_vowel(self.current.chars[idx])?;

        // Double-key undo
        if v.modifier == VowelMod::Horn {
            // Special Telex case: standalone `w` -> `ư`, then `w` again -> `w`!
            if trigger.eq_ignore_ascii_case(&'w')
                && v.base == VowelBase::U
                && self
                    .current
                    .raw_keys
                    .last()
                    .is_some_and(|c| c.eq_ignore_ascii_case(&'w'))
                && self.current.chars.len() == self.current.raw_keys.len()
            {
                self.current.chars[idx] = trigger;
                self.current.raw_keys.push(trigger);
                self.current.locked_raw = true;
                let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
                return Some(EngineAction::Replace { backspaces, text });
            }

            v.modifier = VowelMod::None;
            self.current.chars[idx] = compose_vowel(v)?;
            self.reposition_tone();
            self.current.chars.push(trigger);
            self.current.raw_keys.push(trigger);
            self.current.locked_raw = true;
            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            return Some(EngineAction::Replace { backspaces, text });
        }

        let mut candidate = self.current.chars.clone();
        v.modifier = VowelMod::Horn;
        candidate[idx] = compose_vowel(v)?;

        if self.config.spell_check && !is_plausible_vn_prefix(&candidate) {
            return None;
        }

        self.current.chars = candidate;
        self.reposition_tone();
        self.current.raw_keys.push(trigger);

        let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
        Some(EngineAction::Replace { backspaces, text })
    }

    fn apply_telex_w(&mut self, trigger: char, old_chars: &[char]) -> Option<EngineAction> {
        let parts = analyze_syllable(&self.current.chars)?;
        if parts.vowel_start == parts.vowel_end {
            return None;
        }

        // Check `a` vs `o/u` in nucleus:
        // In `oa` (`hoaw` -> `hoă` -> `hoặc`, `loaw` -> `loăng`), `a` takes breve, NOT `o` horn!
        // In `ua` (`muaw` -> `mưa`, `cuaw` -> `cửa`), `u` takes horn (`ưa`), NOT `uă`!
        let nucleus_vowels: Vec<(usize, crate::vietnamese::VowelInfo)> = (parts.vowel_start
            ..parts.vowel_end)
            .filter_map(|i| parse_vowel(self.current.chars[i]).map(|v| (i, v)))
            .collect();

        // If `oa` / `oă` -> prefer breve on `a`!
        if nucleus_vowels.len() >= 2
            && nucleus_vowels[0].1.base == VowelBase::O
            && nucleus_vowels[1].1.base == VowelBase::A
        {
            return self.apply_breve_key(trigger, old_chars);
        }

        // If `uo` / `uơ` / `ươ` -> horn handler!
        if nucleus_vowels
            .windows(2)
            .any(|w| w[0].1.base == VowelBase::U && w[1].1.base == VowelBase::O)
        {
            return self.apply_horn_key(trigger, old_chars);
        }

        // If `ua` / `ưa` -> horn on `u` (`mưa`, `cửa`), NOT breve on `a`!
        if nucleus_vowels.len() == 2
            && nucleus_vowels[0].1.base == VowelBase::U
            && nucleus_vowels[1].1.base == VowelBase::A
        {
            return self.apply_horn_key(trigger, old_chars);
        }

        // Otherwise try horn (`o`, `u`) first, then breve (`a`)
        if let Some(act) = self.apply_horn_key(trigger, old_chars) {
            return Some(act);
        }
        self.apply_breve_key(trigger, old_chars)
    }

    fn apply_dd_key(&mut self, trigger: char, old_chars: &[char]) -> Option<EngineAction> {
        // Only transform `d`/`đ` at index 0 (initial consonant)
        let first = *self.current.chars.first()?;
        if !is_d_or_dd(first) {
            return None;
        }
        // Don't transform `d` in multi-char consonant onset (like English `drop`/`dvd`)
        // EXCEPT explicit VNI `9` on `d` abbreviations like `dc9` -> `đc`, `dk9` -> `đk`, `dt9` -> `đt`!
        if self.current.chars.len() > 1 && !is_vowel(self.current.chars[1]) {
            let allow_vni_abbrev = trigger == '9'
                && self.config.allow_dd_abbrev
                && is_d_abbrev_candidate(&self.current.chars);
            if !allow_vni_abbrev {
                return None;
            }
        }
        if !self.config.free_marking && self.current.chars.len() > 1 {
            return None;
        }

        // Double-key undo: `đ` + `9`/`d` -> `d9`/`dd`
        if matches!(first, 'đ' | 'Đ') {
            self.current.chars[0] = toggle_dd(first)?;
            self.current.chars.push(trigger);
            self.current.raw_keys.push(trigger);
            self.current.locked_raw = true;
            let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
            return Some(EngineAction::Replace { backspaces, text });
        }

        self.current.chars[0] = toggle_dd(first)?;
        self.current.raw_keys.push(trigger);
        let (backspaces, text) = compute_diff(old_chars, &self.current.chars);
        Some(EngineAction::Replace { backspaces, text })
    }

    /// Upgrade `uơ` -> `ươ` automatically once a coda consonant or `i`/`u` is typed after `ơ`
    /// (unless onset is `qu`, since `quơ` keeps `u` in `qu`).
    fn maybe_upgrade_uo_horn(&mut self) {
        let Some(parts) = analyze_syllable(&self.current.chars) else {
            return;
        };
        if parts.onset == "qu" {
            return;
        }
        if parts.vowel_end - parts.vowel_start < 2 {
            return;
        }
        for i in parts.vowel_start..parts.vowel_end - 1 {
            let (Some(mut vu), Some(vo)) = (
                parse_vowel(self.current.chars[i]),
                parse_vowel(self.current.chars[i + 1]),
            ) else {
                continue;
            };
            if vu.base == VowelBase::U
                && vu.modifier == VowelMod::None
                && vo.base == VowelBase::O
                && vo.modifier == VowelMod::Horn
            {
                let has_following = !parts.coda.is_empty() || (i + 2 < parts.vowel_end);
                if has_following {
                    vu.modifier = VowelMod::Horn;
                    if let Some(ch) = compose_vowel(vu) {
                        self.current.chars[i] = ch;
                        self.current.paired_uo_horn = true;
                    }
                }
            }
        }
    }

    fn current_word_tone(&self) -> Tone {
        let Some(parts) = analyze_syllable(&self.current.chars) else {
            return Tone::None;
        };
        for &c in &self.current.chars[parts.vowel_start..parts.vowel_end] {
            if let Some(v) = parse_vowel(c)
                && v.tone != Tone::None
            {
                return v.tone;
            }
        }
        // Also check onset `u` / `i` in case `qu`/`gi` was formed dynamically (e.g. `gì` + `a` -> `già`)
        for &c in &self.current.chars[..parts.vowel_start] {
            if let Some(v) = parse_vowel(c)
                && v.tone != Tone::None
            {
                return v.tone;
            }
        }
        Tone::None
    }

    fn clear_word_tone(&mut self) {
        for c in &mut self.current.chars {
            *c = strip_tone(*c);
        }
    }

    fn reposition_tone(&mut self) {
        let tone = self.current_word_tone();
        if tone == Tone::None {
            return;
        }
        let Some(target) = find_tone_target(&self.current.chars, self.config.modern_tone_style)
        else {
            return;
        };
        self.clear_word_tone();
        if let Some(mut v) = parse_vowel(self.current.chars[target]) {
            v.tone = tone;
            if let Some(nc) = compose_vowel(v) {
                self.current.chars[target] = nc;
            }
        }
    }
}

type VowelInfoLike = crate::vietnamese::VowelInfo;

/// Check if `chars` starts with `d`/`D`/`đ`/`Đ` followed by 1..=3 ASCII consonants
/// (e.g. `dc`, `dk`, `dt`, `đc`, `đk` — used so VNI `dc9` -> `đc` and `đc9` -> `dc9` work cleanly).
fn is_d_abbrev_candidate(chars: &[char]) -> bool {
    if chars.len() < 2 || chars.len() > 4 {
        return false;
    }
    if !is_d_or_dd(chars[0]) {
        return false;
    }
    chars[1..].iter().all(|&c| {
        c.is_ascii_alphabetic()
            && !is_vowel(c)
            && !matches!(c.to_ascii_lowercase(), 'f' | 'j' | 'w' | 'z')
    })
}

/// Check if `chars` is an empty-onset `ue` cluster awaiting circumflex `^` (`uê`, e.g. `ue16` -> `uế`).
fn is_ue_circumflex_candidate(chars: &[char]) -> bool {
    let Some(parts) = analyze_syllable(chars) else {
        return false;
    };
    parts.onset.is_empty() && parts.nucleus == "ue"
}

pub fn is_word_separator(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            ',' | '.'
                | ';'
                | ':'
                | '!'
                | '?'
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '"'
                | '\''
                | '`'
                | '-'
                | '_'
                | '/'
                | '\\'
                | '@'
                | '#'
                | '$'
                | '%'
                | '^'
                | '&'
                | '*'
                | '+'
                | '='
                | '<'
                | '>'
                | '|'
                | '~'
        )
}

pub fn compute_diff(old_chars: &[char], new_chars: &[char]) -> (usize, String) {
    let mut lcp = 0;
    while lcp < old_chars.len() && lcp < new_chars.len() && old_chars[lcp] == new_chars[lcp] {
        lcp += 1;
    }
    let backspaces = old_chars.len() - lcp;
    let text: String = new_chars[lcp..].iter().collect();
    (backspaces, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charset::{Charset, ConvertOptions, convert_text};

    /// Simulate typing a sequence of events against a virtual screen buffer!
    /// Special control chars in test helper:
    /// - `\x08` (BS): Backspace
    /// - `\x00`: Reset (mouse click / window switch)
    fn simulate(engine: &mut Engine, keys: &str) -> String {
        let mut screen: Vec<char> = Vec::new();
        for ch in keys.chars() {
            if ch == '\x08' {
                match engine.process_backspace() {
                    EngineAction::PassThrough => {
                        screen.pop();
                    }
                    EngineAction::Replace { backspaces, text } => {
                        for _ in 0..backspaces {
                            screen.pop();
                        }
                        screen.extend(text.chars());
                    }
                }
            } else if ch == '\x00' {
                engine.reset_all();
            } else {
                match engine.process_key(KeyInput::new(ch)) {
                    EngineAction::PassThrough => screen.push(ch),
                    EngineAction::Replace { backspaces, text } => {
                        for _ in 0..backspaces {
                            screen.pop();
                        }
                        screen.extend(text.chars());
                    }
                }
            }
        }
        screen.into_iter().collect()
    }

    fn vni_engine() -> Engine {
        Engine::new(Config {
            input_method: InputMethod::Vni,
            modern_tone_style: false,
            ..Config::default()
        })
    }

    fn telex_engine() -> Engine {
        Engine::new(Config {
            input_method: InputMethod::Telex,
            modern_tone_style: false,
            ..Config::default()
        })
    }

    #[test]
    fn vni_tieng_all_fast_typing_orders() {
        for seq in [
            "tieng61 ", "tieng16 ", "tie6ng1 ", "tie1ng6 ", "tie61ng ", "tie16ng ", "tien61g ",
            "tien16g ", "ti1e6ng ",
        ] {
            let mut eng = vni_engine();
            assert_eq!(simulate(&mut eng, seq), "tiếng ", "failed for seq={seq:?}");
        }
    }

    #[test]
    fn vni_basic_words_and_sentences() {
        let mut eng = vni_engine();
        assert_eq!(
            simulate(&mut eng, "Tie6ng1 Vie6t5 ra6t1 d9e5p! "),
            "Tiếng Việt rất đẹp! "
        );
        assert_eq!(
            simulate(&mut eng, "To6i d9ang go4 tie6ng1 Vie6t5 tre6n Hyprland."),
            "Tôi đang gõ tiếng Việt trên Hyprland."
        );
    }

    #[test]
    fn vni_free_marking_and_dynamic_tone_shift() {
        let mut eng = vni_engine();
        assert_eq!(simulate(&mut eng, "tieng61 "), "tiếng ");
        assert_eq!(simulate(&mut eng, "duoc75 "), "dược ");
        assert_eq!(simulate(&mut eng, "duoc975 "), "được ");
        assert_eq!(simulate(&mut eng, "tuong7 "), "tương ");
        assert_eq!(simulate(&mut eng, "muoi72 "), "mười ");
        assert_eq!(simulate(&mut eng, "nguoi72 "), "người ");
        assert_eq!(simulate(&mut eng, "huou7 "), "hươu ");
        assert_eq!(simulate(&mut eng, "ruou75 "), "rượu ");
        assert_eq!(simulate(&mut eng, "thuo73 "), "thuở ");
        assert_eq!(simulate(&mut eng, "huo7 "), "huơ ");
        assert_eq!(simulate(&mut eng, "quo73 "), "quở ");
        // Dynamic upgrade `thuơ` + `ng` -> `thương`!
        assert_eq!(simulate(&mut eng, "thuo7ng "), "thương ");
        // Dynamic tone shift: `hòa` + `n` -> `hoàn`!
        assert_eq!(simulate(&mut eng, "hoa2n "), "hoàn ");
        assert_eq!(simulate(&mut eng, "thuy2e6n "), "thuyền ");
        assert_eq!(simulate(&mut eng, "gia2 "), "già ");
        assert_eq!(simulate(&mut eng, "gi2a "), "già ");
        assert_eq!(simulate(&mut eng, "gi2 "), "gì ");
        assert_eq!(simulate(&mut eng, "gieng61 "), "giếng ");
        assert_eq!(simulate(&mut eng, "giuong72 "), "giường ");
        assert_eq!(simulate(&mut eng, "giua74 "), "giữa ");
        assert_eq!(simulate(&mut eng, "qua3 "), "quả ");
        assert_eq!(simulate(&mut eng, "qu3a "), "quả ");
        assert_eq!(simulate(&mut eng, "quy1 "), "quý ");
        assert_eq!(simulate(&mut eng, "quye6t1 "), "quyết ");
        assert_eq!(simulate(&mut eng, "quoc61 "), "quốc ");
        assert_eq!(simulate(&mut eng, "nguye6n4 "), "nguyễn ");
        assert_eq!(simulate(&mut eng, "khuye6n1 "), "khuyến ");
        assert_eq!(simulate(&mut eng, "huye6n2 "), "huyền ");
        assert_eq!(simulate(&mut eng, "khuyu3 "), "khuỷu ");
        assert_eq!(simulate(&mut eng, "ngoai2 "), "ngoài ");
        assert_eq!(simulate(&mut eng, "xoay1 "), "xoáy ");
        assert_eq!(simulate(&mut eng, "qua6y3 "), "quẩy ");
    }

    #[test]
    fn vni_uppercase_switching_and_remove() {
        let mut eng = vni_engine();
        assert_eq!(
            simulate(&mut eng, "TIE6NG1 VIE6T5 D9U7O7C5 NGUYE6N4 "),
            "TIẾNG VIỆT ĐƯỢC NGUYỄN "
        );
        assert_eq!(simulate(&mut eng, "DUONG972 A8N HOA2N "), "ĐƯỜNG ĂN HOÀN ");
        // Switch tones and modifiers directly
        assert_eq!(simulate(&mut eng, "a12345 "), "ạ ");
        assert_eq!(simulate(&mut eng, "a68 o67 o76 "), "ă ơ ô ");
        // Remove tone then remove modifier with `0`
        assert_eq!(simulate(&mut eng, "tieng610 tieng6100 "), "tiêng tieng ");
    }

    #[test]
    fn old_vs_modern_tone_style() {
        let mut old = vni_engine();
        old.config_mut().modern_tone_style = false;
        assert_eq!(simulate(&mut old, "hoa2 khoe3 thuy3 "), "hòa khỏe thủy ");

        let mut modern = vni_engine();
        modern.config_mut().modern_tone_style = true;
        assert_eq!(simulate(&mut modern, "hoa2 khoe3 thuy3 "), "hoà khoẻ thuỷ ");
        // `quý` is always `quý` in both styles (`qu` is onset!)
        assert_eq!(simulate(&mut old, "quy1 "), "quý ");
        assert_eq!(simulate(&mut modern, "quy1 "), "quý ");
    }

    #[test]
    fn vni_double_key_undo_and_digits() {
        let mut eng = vni_engine();
        assert_eq!(simulate(&mut eng, "a11 "), "a1 ");
        assert_eq!(simulate(&mut eng, "o66 "), "o6 ");
        assert_eq!(simulate(&mut eng, "d99 "), "d9 ");
        assert_eq!(simulate(&mut eng, "o77 "), "o7 ");
        assert_eq!(simulate(&mut eng, "tuong77 "), "tuong7 ");
        assert_eq!(simulate(&mut eng, "a88 "), "a8 ");
        assert_eq!(simulate(&mut eng, "pass123 "), "pass123 ");
        assert_eq!(simulate(&mut eng, "user1 "), "user1 ");
        assert_eq!(simulate(&mut eng, "v1 "), "v1 ");
        assert_eq!(simulate(&mut eng, "12345 "), "12345 ");
    }

    #[test]
    fn vni_numpad_digits_pass_through() {
        let mut eng = vni_engine();
        assert_eq!(
            eng.process_key(KeyInput::new('a')),
            EngineAction::PassThrough
        );
        assert_eq!(
            eng.process_key(KeyInput::numpad('1')),
            EngineAction::PassThrough
        );
    }

    #[test]
    fn backspace_restore_across_space_vni() {
        // User's exact #2 pain point:
        // Type `tieng `, press Backspace to delete space, then press `6` `1` -> `tiếng`!
        let mut eng = vni_engine();
        assert_eq!(simulate(&mut eng, "tieng \x0861 "), "tiếng ");

        // Multiple words back!
        let mut eng = vni_engine();
        assert_eq!(
            simulate(&mut eng, "tieng viet \x0865\x08\x08\x08\x08\x0861 "),
            "tiếng "
        );

        // Two spaces back!
        let mut eng = vni_engine();
        assert_eq!(simulate(&mut eng, "hoa  \x08\x082 "), "hòa ");

        // After a mouse click (`\x00`), backspace does NOT corrupt earlier words
        let mut eng = vni_engine();
        assert_eq!(simulate(&mut eng, "tieng \x00\x086"), "tieng6");
    }

    #[test]
    fn backspace_inside_word_never_overdeletes() {
        // User's exact #3 pain point: Backspace inside word deletes ONLY 1 char natively!
        let mut eng = vni_engine();
        assert_eq!(simulate(&mut eng, "tie6ng1\x08\x08p"), "tiếp");

        // Continuous buffer: edit inside word, press Space, Backspace past Space, change tone!
        let mut eng = vni_engine();
        assert_eq!(simulate(&mut eng, "tie6ng1\x08\x08p \x082"), "tiềp");

        // Backspace back into vowel and retype
        let mut eng = vni_engine();
        assert_eq!(simulate(&mut eng, "tieng61\x08\x08\x08a2 "), "tìa ");
    }

    #[test]
    fn telex_basic_and_advanced() {
        let mut eng = telex_engine();
        assert_eq!(
            simulate(&mut eng, "Tieengs Vieetj raats ddepj! "),
            "Tiếng Việt rất đẹp! "
        );
        assert_eq!(
            simulate(&mut eng, "dduowcj nguowif muowif thuowr huow quowr "),
            "được người mười thuở huơ quở "
        );
        assert_eq!(simulate(&mut eng, "muwa cuwar "), "mưa cửa ");
        assert_eq!(simulate(&mut eng, "hoawcj loawng "), "hoặc loăng ");
        // By default `process_w_at_begin = false`: standalone `w` / `tw` stays literal `w`!
        assert_eq!(simulate(&mut eng, "w web win tw "), "w web win tw ");
        // When explicitly enabled, `w` at word start / after consonant becomes `ư`
        eng.config_mut().process_w_at_begin = true;
        assert_eq!(simulate(&mut eng, "twf ngw w ww "), "từ ngư ư w ");
        eng.config_mut().process_w_at_begin = false;
        assert_eq!(
            simulate(&mut eng, "giuawx gieets khuyeens quocos "),
            "giữa giết khuyến quốc "
        );
        assert_eq!(simulate(&mut eng, "tuwowngf muwowif "), "tường mười ");
        assert_eq!(simulate(&mut eng, "gifa quaf boooong "), "già quà booong ");
        assert_eq!(simulate(&mut eng, "booong "), "boong ");
        assert_eq!(simulate(&mut eng, "asfrxj "), "ạ ");
        // Double-key undo
        assert_eq!(simulate(&mut eng, "ass aaa ddd ooo "), "as aa dd oo ");
        // Tone removal with `z`
        assert_eq!(simulate(&mut eng, "tieengsz "), "tiêng ");
    }

    #[test]
    fn vietnamese_dd_abbreviations_telex_and_vni() {
        // Telex: `ddc` -> `đc`, `ddk` -> `đk`, `ddt` -> `đt`, `dddc` -> `ddc` (3 d's = 2 d's!)
        let mut telex = telex_engine();
        assert_eq!(
            simulate(&mut telex, "ddc ddk ddt ddb ddh dddc DDc dvd drop add "),
            "đc đk đt đb đh ddc Đc dvd drop add "
        );

        // VNI: `d9c` -> `đc`, `dc9` -> `đc`, `d9k` -> `đk`, `dk9` -> `đk`, `d99c` -> `d9c`
        let mut vni = vni_engine();
        assert_eq!(
            simulate(&mut vni, "d9c dc9 d9k dk9 d9t dt9 d99c D9c "),
            "đc đc đk đk đt đt d9c Đc "
        );
    }

    #[test]
    fn hybrid_vni_plus_telex_and_w_toggles() {
        let mut hybrid = Engine::new(Config {
            input_method: InputMethod::Hybrid,
            process_w_at_begin: false,
            telex_w_horn: true,
            ..Config::default()
        });
        assert_eq!(
            simulate(
                &mut hybrid,
                "tie6ng1 tieengs tie6ngs tieeng1 d9uocwj dduoc75 ddc d9c dc9 dddc "
            ),
            "tiếng tiếng tiếng tiếng được được đc đc đc ddc "
        );
        // English & standalone w remain clean (in Telex/Hybrid, `pass` uses triple-s `passs` to undo `pá`)
        assert_eq!(
            simulate(
                &mut hybrid,
                "w web window software linux123 passs123 user1 "
            ),
            "w web window software linux123 pass123 user1 "
        );

        // Turning off `telex_w_horn` too keeps ALL `w` literal (use VNI 7/8 for ư/ơ/ă!)
        hybrid.config_mut().telex_w_horn = false;
        assert_eq!(
            simulate(&mut hybrid, "how now show raw law view dduoc75 "),
            "how now show raw law view được "
        );
    }

    #[test]
    fn telex_english_auto_restore() {
        let mut eng = telex_engine();
        assert_eq!(
            simulate(
                &mut eng,
                "window software browser linux config async text struct function http "
            ),
            "window software browser linux config async text struct function http "
        );
        // `rust` via double-s undo
        assert_eq!(simulate(&mut eng, "russt "), "rust ");
        // `rút` stays valid Vietnamese
        assert_eq!(simulate(&mut eng, "rust "), "rút ");
    }

    #[test]
    fn macros_case_preserving() {
        let mut eng = vni_engine();
        eng.config_mut()
            .macros
            .insert("vn".into(), "việt nam".into());
        assert_eq!(simulate(&mut eng, "vn "), "việt nam ");
        assert_eq!(simulate(&mut eng, "Vn "), "Việt nam ");
        assert_eq!(simulate(&mut eng, "VN "), "VIỆT NAM ");
    }

    #[test]
    fn charset_roundtrip_conversion() {
        let sample = "Tiếng Việt trên Linux thật tuyệt vời! ĐẸP Ă Â Ê Ô Ơ Ư";
        let vni = convert_text(
            sample,
            Charset::Unicode,
            Charset::VniWindows,
            ConvertOptions::default(),
        );
        let back_vni = convert_text(
            &vni,
            Charset::VniWindows,
            Charset::Unicode,
            ConvertOptions::default(),
        );
        assert_eq!(back_vni, sample);

        let lower_sample = "tiếng việt ăn âu êu ôi ơi ưi đượm";
        let tcvn = convert_text(
            lower_sample,
            Charset::Unicode,
            Charset::Tcvn3,
            ConvertOptions::default(),
        );
        let back_tcvn = convert_text(
            &tcvn,
            Charset::Tcvn3,
            Charset::Unicode,
            ConvertOptions::default(),
        );
        assert_eq!(back_tcvn, lower_sample);

        let stripped = convert_text(
            "Tiếng Việt Đẹp",
            Charset::Unicode,
            Charset::Unicode,
            ConvertOptions {
                strip_tone: true,
                ..Default::default()
            },
        );
        assert_eq!(stripped, "Tieng Viet Dep");
    }

    #[test]
    fn uu_horn_and_ue_circumflex_clusters() {
        // VNI: both `u7u` and `uu7` must produce `ưu`
        assert_eq!(simulate(&mut vni_engine(), "u7u "), "ưu ");
        assert_eq!(simulate(&mut vni_engine(), "uu7 "), "ưu ");
        assert_eq!(simulate(&mut vni_engine(), "luu7 "), "lưu ");
        assert_eq!(simulate(&mut vni_engine(), "cuu71 "), "cứu ");
        assert_eq!(simulate(&mut vni_engine(), "cuu17 "), "cứu ");
        assert_eq!(simulate(&mut vni_engine(), "huu7 "), "hưu ");

        // Telex: both `uwu` and `uuw` must produce `ưu`
        assert_eq!(simulate(&mut telex_engine(), "uwu "), "ưu ");
        assert_eq!(simulate(&mut telex_engine(), "uuw "), "ưu ");
        assert_eq!(simulate(&mut telex_engine(), "luuw "), "lưu ");
        assert_eq!(simulate(&mut telex_engine(), "cuuws "), "cứu ");

        // VNI & Telex: `ue` -> `uê` clusters (nguệch, tuệch, khuênh, huê)
        assert_eq!(simulate(&mut vni_engine(), "nguech65 "), "nguệch ");
        assert_eq!(simulate(&mut vni_engine(), "ngue65ch "), "nguệch ");
        assert_eq!(simulate(&mut vni_engine(), "tuech65 "), "tuệch ");
        assert_eq!(simulate(&mut vni_engine(), "khuenh6 "), "khuênh ");
        assert_eq!(simulate(&mut vni_engine(), "hue6 "), "huê ");
        assert_eq!(simulate(&mut telex_engine(), "ngueechj "), "nguệch ");
    }

    #[test]
    fn all_134_vietnamese_chars_present_and_unique() {
        assert_eq!(crate::vietnamese::ALL_VIETNAMESE_CHARS.len(), 134);
        let mut sorted = crate::vietnamese::ALL_VIETNAMESE_CHARS.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 134);
    }
}
