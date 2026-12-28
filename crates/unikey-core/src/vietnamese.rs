#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VowelBase {
    A,
    E,
    I,
    O,
    U,
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VowelMod {
    None,
    /// `^`: â, ê, ô
    Circumflex,
    /// `(`: ă
    Breve,
    /// `+`: ơ, ư
    Horn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    None = 0,
    /// sắc (1 / s)
    Acute = 1,
    /// huyền (2 / f)
    Grave = 2,
    /// hỏi (3 / r)
    Hook = 3,
    /// ngã (4 / x)
    Tilde = 4,
    /// nặng (5 / j)
    Dot = 5,
}

impl Tone {
    pub fn is_checked_compatible(self) -> bool {
        matches!(self, Tone::None | Tone::Acute | Tone::Dot)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VowelInfo {
    pub base: VowelBase,
    pub modifier: VowelMod,
    pub tone: Tone,
    pub upper: bool,
}

/// All 134 accented/modified Vietnamese Unicode characters (67 lowercase + 67 uppercase).
/// Used directly by the Wayland virtual keyboard static XKB keymap generator.
pub const ALL_VIETNAMESE_CHARS: &[char] = &[
    // a (17 lowercase)
    'á', 'à', 'ả', 'ã', 'ạ', 'ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ', 'â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ',
    // e (11 lowercase)
    'é', 'è', 'ẻ', 'ẽ', 'ẹ', 'ê', 'ế', 'ề', 'ể', 'ễ', 'ệ', // i (5 lowercase)
    'í', 'ì', 'ỉ', 'ĩ', 'ị', // o (17 lowercase)
    'ó', 'ò', 'ỏ', 'õ', 'ọ', 'ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ', 'ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ',
    // u (11 lowercase)
    'ú', 'ù', 'ủ', 'ũ', 'ụ', 'ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự', // y (5 lowercase)
    'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ', // d (1 lowercase)
    'đ', // A (17 uppercase)
    'Á', 'À', 'Ả', 'Ã', 'Ạ', 'Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ', 'Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ',
    // E (11 uppercase)
    'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ', 'Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ', // I (5 uppercase)
    'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị', // O (17 uppercase)
    'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ', 'Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ', 'Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ',
    // U (11 uppercase)
    'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ', 'Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự', // Y (5 uppercase)
    'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ', // D (1 uppercase)
    'Đ',
];

const VOWEL_GROUPS: &[(VowelBase, VowelMod, [char; 6], [char; 6])] = &[
    (
        VowelBase::A,
        VowelMod::None,
        ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
        ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
    ),
    (
        VowelBase::A,
        VowelMod::Breve,
        ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
        ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
    ),
    (
        VowelBase::A,
        VowelMod::Circumflex,
        ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
        ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
    ),
    (
        VowelBase::E,
        VowelMod::None,
        ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
        ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
    ),
    (
        VowelBase::E,
        VowelMod::Circumflex,
        ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
        ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
    ),
    (
        VowelBase::I,
        VowelMod::None,
        ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
        ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
    ),
    (
        VowelBase::O,
        VowelMod::None,
        ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
        ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
    ),
    (
        VowelBase::O,
        VowelMod::Circumflex,
        ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
        ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
    ),
    (
        VowelBase::O,
        VowelMod::Horn,
        ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
        ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
    ),
    (
        VowelBase::U,
        VowelMod::None,
        ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
        ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
    ),
    (
        VowelBase::U,
        VowelMod::Horn,
        ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
        ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
    ),
    (
        VowelBase::Y,
        VowelMod::None,
        ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
        ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
    ),
];

pub fn parse_vowel(c: char) -> Option<VowelInfo> {
    for &(base, modifier, lower_arr, upper_arr) in VOWEL_GROUPS {
        for (idx, &lc) in lower_arr.iter().enumerate() {
            if c == lc {
                return Some(VowelInfo {
                    base,
                    modifier,
                    tone: tone_from_index(idx),
                    upper: false,
                });
            }
        }
        for (idx, &uc) in upper_arr.iter().enumerate() {
            if c == uc {
                return Some(VowelInfo {
                    base,
                    modifier,
                    tone: tone_from_index(idx),
                    upper: true,
                });
            }
        }
    }
    None
}

pub fn compose_vowel(info: VowelInfo) -> Option<char> {
    let idx = info.tone as usize;
    for &(base, modifier, lower_arr, upper_arr) in VOWEL_GROUPS {
        if base == info.base && modifier == info.modifier {
            return Some(if info.upper {
                upper_arr[idx]
            } else {
                lower_arr[idx]
            });
        }
    }
    None
}

pub fn is_vowel(c: char) -> bool {
    parse_vowel(c).is_some()
}

pub fn is_d_or_dd(c: char) -> bool {
    matches!(c, 'd' | 'D' | 'đ' | 'Đ')
}

pub fn toggle_dd(c: char) -> Option<char> {
    match c {
        'd' => Some('đ'),
        'D' => Some('Đ'),
        'đ' => Some('d'),
        'Đ' => Some('D'),
        _ => None,
    }
}

pub fn to_plain_ascii_lower(c: char) -> char {
    if let Some(v) = parse_vowel(c) {
        return match v.base {
            VowelBase::A => 'a',
            VowelBase::E => 'e',
            VowelBase::I => 'i',
            VowelBase::O => 'o',
            VowelBase::U => 'u',
            VowelBase::Y => 'y',
        };
    }
    match c {
        'đ' | 'Đ' => 'd',
        _ => c.to_ascii_lowercase(),
    }
}

pub fn strip_tone(c: char) -> char {
    if let Some(mut v) = parse_vowel(c) {
        v.tone = Tone::None;
        return compose_vowel(v).unwrap_or(c);
    }
    c
}

pub fn strip_all_diacritics(c: char) -> char {
    if let Some(v) = parse_vowel(c) {
        let plain = match v.base {
            VowelBase::A => 'a',
            VowelBase::E => 'e',
            VowelBase::I => 'i',
            VowelBase::O => 'o',
            VowelBase::U => 'u',
            VowelBase::Y => 'y',
        };
        return if v.upper {
            plain.to_ascii_uppercase()
        } else {
            plain
        };
    }
    match c {
        'đ' => 'd',
        'Đ' => 'D',
        _ => c,
    }
}

pub fn has_vietnamese_mark(c: char) -> bool {
    if matches!(c, 'đ' | 'Đ') {
        return true;
    }
    if let Some(v) = parse_vowel(c) {
        return v.modifier != VowelMod::None || v.tone != Tone::None;
    }
    false
}

pub fn valid_modifier_for(base: VowelBase, modifier: VowelMod) -> bool {
    match modifier {
        VowelMod::None => true,
        VowelMod::Circumflex => matches!(base, VowelBase::A | VowelBase::E | VowelBase::O),
        VowelMod::Breve => matches!(base, VowelBase::A),
        VowelMod::Horn => matches!(base, VowelBase::O | VowelBase::U),
    }
}

fn tone_from_index(idx: usize) -> Tone {
    match idx {
        1 => Tone::Acute,
        2 => Tone::Grave,
        3 => Tone::Hook,
        4 => Tone::Tilde,
        5 => Tone::Dot,
        _ => Tone::None,
    }
}

/// Valid Vietnamese initial consonants (lowercased, `đ` kept distinct or mapped).
pub const VALID_ONSETS: &[&str] = &[
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh",
    "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
];

/// Valid Vietnamese final consonants (codas).
pub const VALID_CODAS: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];

/// Checked final consonants (only allow Acute / Dot / None tone).
pub const CHECKED_CODAS: &[&str] = &["c", "ch", "p", "t"];

/// Valid Vietnamese vowel nuclei (after stripping tones, keeping circumflex/breve/horn).
/// Does NOT include the `u` of `qu-` or `i` of `gi-` when followed by another vowel.
pub const VALID_VOWEL_CLUSTERS: &[&str] = &[
    // Single vowels
    "a", "ă", "â", "e", "ê", "i", "o", "ô", "ơ", "u", "ư", "y", // Diphthongs
    "ai", "ao", "au", "ay", "âu", "ây", "eo", "êu", "ia", "iê", "iu", "oa", "oă", "oe", "oi", "oo",
    "ôi", "ơi", "ua", "uâ", "uê", "ui", "uo", "uô", "uơ", "uy", "ưa", "ưi", "ươ", "ưu", "ya", "yê",
    // Triphthongs
    "iêu", "oai", "oao", "oay", "oeo", "uai", "uay", "uây", "uôi", "uya", "uyê", "uyu", "ươi",
    "ươu", "yêu",
];

/// Syllable decomposition of a Vietnamese word candidate.
#[derive(Debug, Clone)]
pub struct SyllableParts {
    /// Start index of nuclear vowel cluster in `chars`.
    pub vowel_start: usize,
    /// Exclusive end index of nuclear vowel cluster in `chars`.
    pub vowel_end: usize,
    /// Lowercase onset string (includes `qu` or `gi` when acting as onset).
    pub onset: String,
    /// Lowercase tone-stripped vowel cluster string (retains circumflex/breve/horn).
    pub nucleus: String,
    /// Lowercase coda string.
    pub coda: String,
    /// True if there are non-letter chars or extra vowel segments after coda.
    pub has_multiple_vowel_blocks: bool,
}

/// Decompose a slice of characters into onset, nuclear vowels, and coda.
pub fn analyze_syllable(chars: &[char]) -> Option<SyllableParts> {
    if chars.is_empty() {
        return None;
    }

    // All characters must be alphabetic (Vietnamese letters).
    if !chars.iter().all(|&c| c.is_alphabetic()) {
        return None;
    }

    let n = chars.len();
    // Find first vowel index
    let mut v_start = 0;
    while v_start < n && !is_vowel(chars[v_start]) {
        v_start += 1;
    }

    if v_start == n {
        // Pure consonants (no vowels yet)
        let onset: String = chars
            .iter()
            .map(|&c| {
                if c == 'Đ' {
                    'đ'
                } else {
                    c.to_ascii_lowercase()
                }
            })
            .collect();
        return Some(SyllableParts {
            vowel_start: n,
            vowel_end: n,
            onset,
            nucleus: String::new(),
            coda: String::new(),
            has_multiple_vowel_blocks: false,
        });
    }

    // Special onset handling for `qu` + vowel and `gi` + vowel
    // e.g. `quả`, `quý`, `quyết` -> `qu` is onset (`u` must be plain `u`, not `ư`)
    if v_start == 1
        && chars[0].eq_ignore_ascii_case(&'q')
        && parse_vowel(chars[1])
            .is_some_and(|v| v.base == VowelBase::U && v.modifier == VowelMod::None)
        && n > 2
        && is_vowel(chars[2])
    {
        v_start = 2;
    } else if v_start == 1
        && chars[0].eq_ignore_ascii_case(&'g')
        && parse_vowel(chars[1])
            .is_some_and(|v| v.base == VowelBase::I && v.modifier == VowelMod::None)
        && n > 2
        && is_vowel(chars[2])
    {
        // `già`, `gió`, `giết`, `giường`, `giữa` -> `gi` is onset!
        // Exception: `gi` + `e`/`ê` or any vowel: `gi` is onset, `a/o/ê/ư...` is nucleus.
        v_start = 2;
    }

    let mut v_end = v_start;
    while v_end < n && is_vowel(chars[v_end]) {
        v_end += 1;
    }

    // Check if there are any vowels AFTER the coda (e.g. "user", "linux", "config")
    let has_multiple_vowel_blocks = chars[v_end..].iter().any(|&c| is_vowel(c));

    let onset: String = chars[..v_start]
        .iter()
        .map(|&c| match c {
            'Đ' | 'đ' => 'đ',
            other => to_plain_ascii_lower(other),
        })
        .collect();

    let nucleus: String = chars[v_start..v_end]
        .iter()
        .map(|&c| {
            let stripped = strip_tone(c);
            stripped.to_lowercase().next().unwrap_or(stripped)
        })
        .collect();

    let coda: String = chars[v_end..]
        .iter()
        .map(|&c| match c {
            'Đ' | 'đ' => 'đ',
            other => other.to_ascii_lowercase(),
        })
        .collect();

    Some(SyllableParts {
        vowel_start: v_start,
        vowel_end: v_end,
        onset,
        nucleus,
        coda,
        has_multiple_vowel_blocks,
    })
}

/// Check if `chars` is a common Vietnamese consonant-only abbreviation starting with `đ`/`Đ`
/// (e.g. `đc`, `đk`, `đt`, `đb`, `đh`, `đg`, `đn`, `đm`, `đr`).
pub fn is_dd_abbreviation(chars: &[char]) -> bool {
    if chars.len() < 2 || chars.len() > 4 {
        return false;
    }
    if !matches!(chars[0], 'đ' | 'Đ') {
        return false;
    }
    // Must be pure consonants (no vowels, no foreign letters f/j/w/z)
    chars[1..].iter().all(|&c| {
        c.is_ascii_alphabetic()
            && !is_vowel(c)
            && !matches!(c.to_ascii_lowercase(), 'f' | 'j' | 'w' | 'z')
    })
}

/// Check if a word is structurally impossible as Vietnamese DURING typing.
/// This is more permissive than `is_valid_complete_syllable` because the user might
/// still be typing (e.g. `ngh` before `i`, or `gi` before `a`, or `tẽt` before finalizing).
pub fn is_plausible_vn_prefix(chars: &[char]) -> bool {
    let Some(parts) = analyze_syllable(chars) else {
        return false;
    };

    if parts.has_multiple_vowel_blocks {
        return false;
    }

    // Foreign letters f, j, w, z never appear in valid Vietnamese syllables
    if chars
        .iter()
        .any(|&c| matches!(c.to_ascii_lowercase(), 'f' | 'j' | 'w' | 'z'))
    {
        return false;
    }

    // Pure consonant prefix before any vowel is typed
    if parts.nucleus.is_empty() {
        return VALID_ONSETS
            .iter()
            .any(|&o| o == parts.onset || o.starts_with(&parts.onset))
            || parts.onset == "q";
    }

    // Validate onset
    if !VALID_ONSETS.contains(&parts.onset.as_str()) {
        // Allow `q` followed by `u` (when user just typed `qu`, before typing next vowel)
        if !(parts.onset == "q" && parts.nucleus == "u" && parts.coda.is_empty()) {
            return false;
        }
    }

    // Validate coda
    if !VALID_CODAS.contains(&parts.coda.as_str()) {
        return false;
    }

    // Validate vowel cluster
    if !VALID_VOWEL_CLUSTERS.contains(&parts.nucleus.as_str()) {
        // Allow temporary intermediate clusters during typing like `iê` being typed as `ie`,
        // `uô` as `uo`, `uyê` as `uye`, `iêu` as `ieu`, `yêu` as `yeu`, `ươu` as `uou`, `ươi` as `uoi`
        const INTERMEDIATE_CLUSTERS: &[&str] = &[
            "ie", "ye", "eu", "uu", "ieu", "yeu", "uoi", "uou", "uye", "uây", "oă", "uâ", "iêu",
            "yêu", "ưo", "ưoi", "ưou",
        ];
        // Allow `ue` as an intermediate cluster for `uê` when preceded by an onset
        // (e.g. `nguech65` -> `nguệch`, `tuech65` -> `tuệch`, `hue6` -> `huê`, `khuenh6` -> `khuênh`)
        // or when empty-onset `u` has no tone yet (e.g. `ue6` -> `uê`, `uec16` -> `uếc`, `uee` -> `uê`),
        // so English words starting with `u` + tone like `user1` (`ús` + `e` -> `úe`) still auto-restore!
        let is_ue_candidate = parts.nucleus == "ue"
            && (!parts.onset.is_empty()
                || parse_vowel(chars[parts.vowel_start]).is_some_and(|v| v.tone == Tone::None));
        if !is_ue_candidate && !INTERMEDIATE_CLUSTERS.contains(&parts.nucleus.as_str()) {
            return false;
        }
    }

    // Basic onset + vowel orthography checks (catches `ci`, `ce`, `ka`, `ko`, `ge`, `nga`? no `nga` is valid!)
    if !parts.nucleus.is_empty() {
        let first_v = to_plain_ascii_lower(chars[parts.vowel_start]);
        match parts.onset.as_str() {
            "c" if matches!(first_v, 'e' | 'i' | 'y') => return false,
            "k" if matches!(first_v, 'a' | 'o' | 'u') => return false,
            "g" if matches!(first_v, 'e') => return false,
            "gh" if !matches!(first_v, 'e' | 'i') => return false,
            "ngh" if !matches!(first_v, 'e' | 'i') => return false,
            "ng" if matches!(first_v, 'e' | 'i') => return false,
            "q" if first_v != 'u' => return false,
            _ => {}
        }
    }

    // Diphthongs ending in i/y/o/u generally cannot take a coda (e.g. `ayn` in `async`, `ain`, `aon`, `oun`, `oin`)
    if !parts.coda.is_empty() {
        const NO_CODA_NUCLEI: &[&str] = &[
            "ai", "ao", "au", "ay", "âu", "ây", "eo", "êu", "ia", "iu", "oi", "ôi", "ơi", "ui",
            "ưa", "ưi", "ưu", "iêu", "oai", "oao", "oay", "oeo", "uai", "uay", "uây", "uôi", "uya",
            "uyu", "ươi", "ươu", "yêu", "ieu", "yeu", "uoi", "uou",
        ];
        if NO_CODA_NUCLEI.contains(&parts.nucleus.as_str()) {
            return false;
        }
        // `ch` / `nh` coda only follows a, â? no: a, ê, i, o? (`ach, êch, ich, oach, uêch, uych, anh, ênh, inh, oanh, uênh, uynh`)
        // Wait: keep it safe so we don't accidentally reject valid regional/rare words; only reject impossible ones like `uch`, `ưch`, `ôch`?
        // Actually `o` + `nh` (`oanh`), `u` + `nh` (`uynh`), `a/e/i` + `ch/nh`. Reject `m/p`? No, all normal codas allowed except checked-tone check at finalize!
    }

    true
}

/// Strict validation at word completion (Space / punctuation) for `auto_non_vn_restore`.
pub fn is_valid_complete_syllable(chars: &[char]) -> bool {
    if !is_plausible_vn_prefix(chars) {
        return false;
    }
    let Some(parts) = analyze_syllable(chars) else {
        return false;
    };
    if parts.nucleus.is_empty() {
        // Abbreviations like `đc`, `đk` with `đ` are intentional Vietnamese shorthand; keep them!
        return parts.onset == "đ" || chars.iter().any(|&c| matches!(c, 'đ' | 'Đ'));
    }

    // Must be a real Vietnamese vowel cluster (not just intermediate `ie` with coda? Wait: `tieng` without circumflex is valid unaccented typing if user didn't put marks, we only call this when the word HAS Vietnamese marks!)
    // Checked codas (`c, ch, p, t`) only allow Acute (sắc), Dot (nặng), or None!
    if CHECKED_CODAS.contains(&parts.coda.as_str()) {
        for &c in &chars[parts.vowel_start..parts.vowel_end] {
            if let Some(v) = parse_vowel(c)
                && !v.tone.is_checked_compatible()
            {
                return false;
            }
        }
    }

    // Vowel clusters that MUST have a coda (`ă`, `â`, `iê`, `yê`, `uô`, `ươ`, `oă`, `uâ`, `uyê`)
    // Wait: standalone `ư`, `ơ`, `ê`, `ô`, `a` are fine without coda.
    // `ă` alone without coda is not valid Vietnamese (`bă` -> probably English `baw`), except standalone `ă`? Usually `ă` requires coda (`ăn`, `ắt`, `bắc`, `sắc`).
    // Wait: don't over-reject if user typed `bă` intentionally; keep `auto_non_vn_restore` focused on unmistakable English/non-VN errors!
    if matches!(
        parts.nucleus.as_str(),
        "ie" | "ye" | "uo" | "uye" | "ieu" | "yeu" | "uoi" | "uou"
    ) {
        // If user put a tone on `ie/uo/ieu/uoi` without circumflex/horn (e.g. `tía` is `ia`, fine; `tiến` has `ê`, fine; `tién` without `^` -> wait: someone typing fast might forget `6`? No, in Unikey `tién` is kept if they typed `t i e n 1`? Actually in Unikey `t i e n 1` produces `tién` unless spellcheck blocks it; let's allow `ie/uo` if no invalid coda/tone!)
    }

    true
}

/// Determine which character index in `chars` should carry the tone mark.
/// Follows standard Vietnamese orthography (supporting both Old `òa, úy` and Modern `oà, uý`).
pub fn find_tone_target(chars: &[char], modern_style: bool) -> Option<usize> {
    let parts = analyze_syllable(chars)?;
    let v_start = parts.vowel_start;
    let v_end = parts.vowel_end;
    let v_len = v_end - v_start;

    if v_len == 0 {
        return None;
    }

    // Rule 1: If any vowel in the nuclear cluster has a modifier (ă, â, ê, ô, ơ, ư):
    // - If both `ư` and `ơ` exist (i.e. `ươ`), tone ALWAYS goes on `ơ`!
    // - Otherwise, tone goes on the modified vowel (last modified if multiple).
    let mut modified_indices = Vec::new();
    for (idx, &ch) in chars.iter().enumerate().take(v_end).skip(v_start) {
        if let Some(v) = parse_vowel(ch)
            && v.modifier != VowelMod::None
        {
            modified_indices.push((idx, v));
        }
    }
    if !modified_indices.is_empty() {
        // If `ươ` pair, prefer `ơ`
        if let Some(&(idx, _)) = modified_indices
            .iter()
            .find(|&&(_, v)| v.base == VowelBase::O && v.modifier == VowelMod::Horn)
        {
            return Some(idx);
        }
        return Some(modified_indices.last().unwrap().0);
    }

    // Rule 2: No modified vowels in nucleus -> depends on vowel count & coda
    match v_len {
        1 => Some(v_start),
        2 => {
            let v0 = parse_vowel(chars[v_start])?.base;
            let v1 = parse_vowel(chars[v_start + 1])?.base;
            let has_coda = !parts.coda.is_empty();

            if has_coda {
                // With final consonant: tone goes on the 2nd vowel (`toán`, `hoàn`, `huỳnh`, `tién`, `luật`)
                Some(v_start + 1)
            } else {
                // Without final consonant:
                // `oa`, `oe`, `uy` differ between Old (`òa, òe, ủy`) and Modern (`oà, oè, uỷ`)
                let is_oa_oe_uy = matches!(
                    (v0, v1),
                    (VowelBase::O, VowelBase::A)
                        | (VowelBase::O, VowelBase::E)
                        | (VowelBase::U, VowelBase::Y)
                );
                if is_oa_oe_uy {
                    if modern_style {
                        Some(v_start + 1)
                    } else {
                        Some(v_start)
                    }
                } else {
                    // `ai, ao, au, ay, eo, ia, iu, oi, ua, ui`: tone goes on 1st vowel (`mái, báo, mía, múa, nói, vui`)
                    Some(v_start)
                }
            }
        }
        _ => {
            // 3+ vowels (`oai, oay, uya, uyu, oeo, uai, uay, ieu, yeu, uoi, uou`):
            // Tone goes on the middle (2nd) vowel (`ngoài`, `khuỷu`, `khuỷa`, `ngoẹo`).
            Some(v_start + 1)
        }
    }
}
