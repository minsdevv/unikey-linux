use crate::vietnamese::strip_all_diacritics;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Charset {
    Unicode,
    Tcvn3,
    VniWindows,
}

impl Charset {
    pub fn display_name(self) -> &'static str {
        match self {
            Charset::Unicode => "Unicode",
            Charset::Tcvn3 => "TCVN3 (ABC)",
            Charset::VniWindows => "VNI Windows",
        }
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "unicode" | "utf8" | "utf-8" => Some(Charset::Unicode),
            "tcvn3" | "abc" => Some(Charset::Tcvn3),
            "vni" | "vni-windows" | "vni_windows" => Some(Charset::VniWindows),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ConvertOptions {
    pub strip_tone: bool,
    pub to_upper: bool,
    pub to_lower: bool,
}

/// Complete Unicode <-> TCVN3 (ABC) mapping for Vietnamese characters (represented as Unicode Latin-1 chars).
const TCVN3_TABLE: &[(char, char)] = &[
    ('à', '\u{00B5}'),
    ('ả', '\u{00B6}'),
    ('ã', '\u{00B7}'),
    ('á', '\u{00B8}'),
    ('ạ', '\u{00B9}'),
    ('ă', '\u{00A8}'),
    ('ằ', '\u{00BB}'),
    ('ẳ', '\u{00BC}'),
    ('ẵ', '\u{00BD}'),
    ('ắ', '\u{00BE}'),
    ('ặ', '\u{00C6}'),
    ('â', '\u{00A9}'),
    ('ầ', '\u{00C7}'),
    ('ẩ', '\u{00C8}'),
    ('ẫ', '\u{00C9}'),
    ('ấ', '\u{00CA}'),
    ('ậ', '\u{00CB}'),
    ('è', '\u{00CC}'),
    ('ẻ', '\u{00CE}'),
    ('ẽ', '\u{00CF}'),
    ('é', '\u{00D0}'),
    ('ẹ', '\u{00D1}'),
    ('ê', '\u{00AA}'),
    ('ề', '\u{00D2}'),
    ('ể', '\u{00D3}'),
    ('ễ', '\u{00D4}'),
    ('ế', '\u{00D5}'),
    ('ệ', '\u{00D6}'),
    ('ì', '\u{00D7}'),
    ('ỉ', '\u{00D8}'),
    ('ĩ', '\u{00DC}'),
    ('í', '\u{00DD}'),
    ('ị', '\u{00DE}'),
    ('ò', '\u{00DF}'),
    ('ỏ', '\u{00E1}'),
    ('õ', '\u{00E2}'),
    ('ó', '\u{00E3}'),
    ('ọ', '\u{00E4}'),
    ('ô', '\u{00AB}'),
    ('ồ', '\u{00E5}'),
    ('ổ', '\u{00E6}'),
    ('ỗ', '\u{00E7}'),
    ('ố', '\u{00E8}'),
    ('ộ', '\u{00E9}'),
    ('ơ', '\u{00AC}'),
    ('ờ', '\u{00EA}'),
    ('ở', '\u{00EB}'),
    ('ỡ', '\u{00EC}'),
    ('ớ', '\u{00ED}'),
    ('ợ', '\u{00EE}'),
    ('ù', '\u{00EF}'),
    ('ủ', '\u{00F1}'),
    ('ũ', '\u{00F2}'),
    ('ú', '\u{00F3}'),
    ('ụ', '\u{00F4}'),
    ('ư', '\u{00AD}'),
    ('ừ', '\u{00F5}'),
    ('ử', '\u{00F6}'),
    ('ữ', '\u{00F7}'),
    ('ứ', '\u{00F8}'),
    ('ự', '\u{00F9}'),
    ('ỳ', '\u{00FA}'),
    ('ỷ', '\u{00FB}'),
    ('ỹ', '\u{00FC}'),
    ('ý', '\u{00FD}'),
    ('ỵ', '\u{00FE}'),
    ('đ', '\u{00AE}'),
    // Uppercase TCVN3 (ABC only encodes uppercase modified base letters)
    ('Ă', '\u{00A1}'),
    ('Â', '\u{00A2}'),
    ('Ê', '\u{00A3}'),
    ('Ô', '\u{00A4}'),
    ('Ơ', '\u{00A5}'),
    ('Ư', '\u{00A6}'),
    ('Đ', '\u{00A7}'),
];

/// Complete Unicode <-> VNI Windows mapping (1-char or 2-char sequences in Latin-1/cp1252).
const VNI_TABLE: &[(char, &str)] = &[
    // Lowercase
    ('á', "a\u{00F9}"),
    ('à', "a\u{00F8}"),
    ('ả', "a\u{00FB}"),
    ('ã', "a\u{00F5}"),
    ('ạ', "a\u{00EF}"),
    ('â', "a\u{00E2}"),
    ('ấ', "a\u{00E1}"),
    ('ầ', "a\u{00E0}"),
    ('ẩ', "a\u{00E5}"),
    ('ẫ', "a\u{00E3}"),
    ('ậ', "a\u{00E4}"),
    ('ă', "a\u{00EA}"),
    ('ắ', "a\u{00E9}"),
    ('ằ', "a\u{00E8}"),
    ('ẳ', "a\u{00FA}"),
    ('ẵ', "a\u{00FC}"),
    ('ặ', "a\u{00EB}"),
    ('é', "e\u{00F9}"),
    ('è', "e\u{00F8}"),
    ('ẻ', "e\u{00FB}"),
    ('ẽ', "e\u{00F5}"),
    ('ẹ', "e\u{00EF}"),
    ('ê', "e\u{00E2}"),
    ('ế', "e\u{00E1}"),
    ('ề', "e\u{00E0}"),
    ('ể', "e\u{00E5}"),
    ('ễ', "e\u{00E3}"),
    ('ệ', "e\u{00E4}"),
    ('í', "\u{00ED}"),
    ('ì', "\u{00EC}"),
    ('ỉ', "\u{00E6}"),
    ('ĩ', "\u{00F3}"),
    ('ị', "\u{00F2}"),
    ('ó', "o\u{00F9}"),
    ('ò', "o\u{00F8}"),
    ('ỏ', "o\u{00FB}"),
    ('õ', "o\u{00F5}"),
    ('ọ', "o\u{00EF}"),
    ('ô', "o\u{00E2}"),
    ('ố', "o\u{00E1}"),
    ('ồ', "o\u{00E0}"),
    ('ổ', "o\u{00E5}"),
    ('ỗ', "o\u{00E3}"),
    ('ộ', "o\u{00E4}"),
    ('ơ', "\u{00F4}"),
    ('ớ', "\u{00F4}\u{00F9}"),
    ('ờ', "\u{00F4}\u{00F8}"),
    ('ở', "\u{00F4}\u{00FB}"),
    ('ỡ', "\u{00F4}\u{00F5}"),
    ('ợ', "\u{00F4}\u{00EF}"),
    ('ú', "u\u{00F9}"),
    ('ù', "u\u{00F8}"),
    ('ủ', "u\u{00FB}"),
    ('ũ', "u\u{00F5}"),
    ('ụ', "u\u{00EF}"),
    ('ư', "\u{00F6}"),
    ('ứ', "\u{00F6}\u{00F9}"),
    ('ừ', "\u{00F6}\u{00F8}"),
    ('ử', "\u{00F6}\u{00FB}"),
    ('ữ', "\u{00F6}\u{00F5}"),
    ('ự', "\u{00F6}\u{00EF}"),
    ('ý', "y\u{00F9}"),
    ('ỳ', "y\u{00F8}"),
    ('ỷ', "y\u{00FB}"),
    ('ỹ', "y\u{00F5}"),
    ('ỵ', "\u{00EE}"),
    ('đ', "\u{00F1}"),
    // Uppercase
    ('Á', "A\u{00D9}"),
    ('À', "A\u{00D8}"),
    ('Ả', "A\u{00DB}"),
    ('Ã', "A\u{00D5}"),
    ('Ạ', "A\u{00CF}"),
    ('Â', "A\u{00C2}"),
    ('Ấ', "A\u{00C1}"),
    ('Ầ', "A\u{00C0}"),
    ('Ẩ', "A\u{00C5}"),
    ('Ẫ', "A\u{00C3}"),
    ('Ậ', "A\u{00C4}"),
    ('Ă', "A\u{00CA}"),
    ('Ắ', "A\u{00C9}"),
    ('Ằ', "A\u{00C8}"),
    ('Ẳ', "A\u{00DA}"),
    ('Ẵ', "A\u{00DC}"),
    ('Ặ', "A\u{00CB}"),
    ('É', "E\u{00D9}"),
    ('È', "E\u{00D8}"),
    ('Ẻ', "E\u{00DB}"),
    ('Ẽ', "E\u{00D5}"),
    ('Ẹ', "E\u{00CF}"),
    ('Ê', "E\u{00C2}"),
    ('Ế', "E\u{00C1}"),
    ('Ề', "E\u{00C0}"),
    ('Ể', "E\u{00C5}"),
    ('Ễ', "E\u{00C3}"),
    ('Ệ', "E\u{00C4}"),
    ('Í', "\u{00CD}"),
    ('Ì', "\u{00CC}"),
    ('Ỉ', "\u{00C6}"),
    ('Ĩ', "\u{00D3}"),
    ('Ị', "\u{00D2}"),
    ('Ó', "O\u{00D9}"),
    ('Ò', "O\u{00D8}"),
    ('Ỏ', "O\u{00DB}"),
    ('Õ', "O\u{00D5}"),
    ('Ọ', "O\u{00CF}"),
    ('Ô', "O\u{00C2}"),
    ('Ố', "O\u{00C1}"),
    ('Ồ', "O\u{00C0}"),
    ('Ổ', "O\u{00C5}"),
    ('Ỗ', "O\u{00C3}"),
    ('Ộ', "O\u{00C4}"),
    ('Ơ', "\u{00D4}"),
    ('Ớ', "\u{00D4}\u{00D9}"),
    ('Ờ', "\u{00D4}\u{00D8}"),
    ('Ở', "\u{00D4}\u{00DB}"),
    ('Ỡ', "\u{00D4}\u{00D5}"),
    ('Ợ', "\u{00D4}\u{00CF}"),
    ('Ú', "U\u{00D9}"),
    ('Ù', "U\u{00D8}"),
    ('Ủ', "U\u{00DB}"),
    ('Ũ', "U\u{00D5}"),
    ('Ụ', "U\u{00CF}"),
    ('Ư', "\u{00D6}"),
    ('Ứ', "\u{00D6}\u{00D9}"),
    ('Ừ', "\u{00D6}\u{00D8}"),
    ('Ử', "\u{00D6}\u{00DB}"),
    ('Ữ', "\u{00D6}\u{00D5}"),
    ('Ự', "\u{00D6}\u{00CF}"),
    ('Ý', "Y\u{00D9}"),
    ('Ỳ', "Y\u{00D8}"),
    ('Ỷ', "Y\u{00DB}"),
    ('Ỹ', "Y\u{00D5}"),
    ('Ỵ', "\u{00CE}"),
    ('Đ', "\u{00D1}"),
];

fn to_unicode(text: &str, from: Charset) -> String {
    match from {
        Charset::Unicode => text.to_string(),
        Charset::Tcvn3 => text
            .chars()
            .map(|c| {
                TCVN3_TABLE
                    .iter()
                    .find(|&&(_, t)| t == c)
                    .map(|&(u, _)| u)
                    .unwrap_or(c)
            })
            .collect(),
        Charset::VniWindows => {
            let chars: Vec<char> = text.chars().collect();
            let mut out = String::with_capacity(text.len());
            let mut i = 0;
            while i < chars.len() {
                // Try 2-char match first (greedy)
                if i + 1 < chars.len() {
                    let pair: String = [chars[i], chars[i + 1]].iter().collect();
                    if let Some(&(u, _)) = VNI_TABLE.iter().find(|&&(_, v)| v == pair) {
                        out.push(u);
                        i += 2;
                        continue;
                    }
                }
                // Try 1-char match
                let single = chars[i].to_string();
                if let Some(&(u, _)) = VNI_TABLE.iter().find(|&&(_, v)| v == single) {
                    out.push(u);
                } else {
                    out.push(chars[i]);
                }
                i += 1;
            }
            out
        }
    }
}

fn from_unicode(text: &str, to: Charset) -> String {
    match to {
        Charset::Unicode => text.to_string(),
        Charset::Tcvn3 => text
            .chars()
            .map(|c| {
                if let Some(&(_, t)) = TCVN3_TABLE.iter().find(|&&(u, _)| u == c) {
                    t
                } else {
                    // Fallback uppercase toned vowels to lowercase TCVN3 if TCVN3 has no uppercase slot
                    let lower = c.to_lowercase().next().unwrap_or(c);
                    TCVN3_TABLE
                        .iter()
                        .find(|&&(u, _)| u == lower)
                        .map(|&(_, t)| t)
                        .unwrap_or(c)
                }
            })
            .collect(),
        Charset::VniWindows => {
            let mut out = String::with_capacity(text.len() * 2);
            for c in text.chars() {
                if let Some(&(_, v)) = VNI_TABLE.iter().find(|&&(u, _)| u == c) {
                    out.push_str(v);
                } else {
                    out.push(c);
                }
            }
            out
        }
    }
}

pub fn convert_text(text: &str, from: Charset, to: Charset, opts: ConvertOptions) -> String {
    let mut uni = to_unicode(text, from);
    if opts.strip_tone {
        uni = uni.chars().map(strip_all_diacritics).collect();
    }
    if opts.to_upper {
        uni = uni.to_uppercase();
    } else if opts.to_lower {
        uni = uni.to_lowercase();
    }
    from_unicode(&uni, to)
}
