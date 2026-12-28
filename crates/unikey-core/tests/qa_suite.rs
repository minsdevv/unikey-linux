//! Comprehensive automated QA test suite for `unikey-core` based on `docs/QA_PLAN.md` (Group A & E).
//! Verifies BOTH final screen output AND exact Backspace/Replace invariants (never over-deleting).

use std::collections::BTreeMap;
use unikey_core::charset::{Charset, ConvertOptions, convert_text};
use unikey_core::config::{Config, HotkeySpec, InputMethod};
use unikey_core::engine::{Engine, EngineAction, KeyInput};

#[derive(Debug)]
struct SimResult {
    text: String,
    total_backspaces_emitted: usize,
    max_single_replace_bs: usize,
}

/// Simulate typing with strict invariant checks:
/// - `EngineAction::Replace { backspaces, .. }` MUST NEVER exceed current screen length!
/// - Supports `\x08` as physical Backspace and `\x1b` as `reset_all()` (click/arrow/app switch).
fn run_sim(eng: &mut Engine, seq: &str) -> SimResult {
    let mut screen: Vec<char> = Vec::new();
    let mut total_bs = 0usize;
    let mut max_bs = 0usize;

    for ch in seq.chars() {
        if ch == '\x08' {
            let action = eng.process_backspace();
            assert_eq!(
                action,
                EngineAction::PassThrough,
                "Physical Backspace must ALWAYS be PassThrough (zero pre-edit interference)"
            );
            screen.pop();
            continue;
        }
        if ch == '\x1b' {
            eng.reset_all();
            continue;
        }

        let action = eng.process_key(KeyInput::new(ch));
        match action {
            EngineAction::PassThrough => screen.push(ch),
            EngineAction::Replace { backspaces, text } => {
                assert!(
                    backspaces <= screen.len(),
                    "OVER-DELETE BUG! Replace requested {backspaces} backspaces but screen only has {} chars ({:?}) on input {seq:?}",
                    screen.len(),
                    screen.iter().collect::<String>()
                );
                total_bs += backspaces;
                max_bs = max_bs.max(backspaces);
                for _ in 0..backspaces {
                    screen.pop();
                }
                screen.extend(text.chars());
            }
        }
    }

    SimResult {
        text: screen.into_iter().collect(),
        total_backspaces_emitted: total_bs,
        max_single_replace_bs: max_bs,
    }
}

fn eng_for(method: InputMethod) -> Engine {
    Engine::new(Config {
        input_method: method,
        modern_tone_style: false,
        ..Config::default()
    })
}

#[test]
fn qa_double_key_undo_telex_and_vni() {
    let telex_cases = [
        ("aaa ", "aa "),
        ("eee ", "ee "),
        ("ooo ", "oo "),
        ("ddd ", "dd "),
        ("ass ", "as "),
        ("aff ", "af "),
        ("arr ", "ar "),
        ("axx ", "ax "),
        ("ajj ", "aj "),
        ("uww ", "uw "),
        ("oww ", "ow "),
        ("aww ", "aw "),
        ("dddc ", "ddc "),
    ];
    for (seq, exp) in telex_cases {
        let mut eng = eng_for(InputMethod::Telex);
        assert_eq!(
            run_sim(&mut eng, seq).text,
            exp,
            "Telex undo failed: {seq:?}"
        );
    }

    let vni_cases = [
        ("a11 ", "a1 "),
        ("a22 ", "a2 "),
        ("a33 ", "a3 "),
        ("a44 ", "a4 "),
        ("a55 ", "a5 "),
        ("a66 ", "a6 "),
        ("o77 ", "o7 "),
        ("u77 ", "u7 "),
        ("a88 ", "a8 "),
        ("d99 ", "d9 "),
        ("d99c ", "d9c "),
    ];
    for (seq, exp) in vni_cases {
        let mut eng = eng_for(InputMethod::Vni);
        assert_eq!(run_sim(&mut eng, seq).text, exp, "VNI undo failed: {seq:?}");
    }
}

#[test]
fn qa_uppercase_capslock_and_mixed_case() {
    let mut telex = eng_for(InputMethod::Telex);
    assert_eq!(run_sim(&mut telex, "DD ").text, "Đ ");
    assert_eq!(run_sim(&mut telex, "VIEETJ NAM ").text, "VIỆT NAM ");
    assert_eq!(run_sim(&mut telex, "NGUYEEXN VAAN ").text, "NGUYỄN VÂN ");
    let mut telex2 = eng_for(InputMethod::Telex);
    assert_eq!(run_sim(&mut telex2, "NGUYEEXN VAWN ").text, "NGUYỄN VĂN ");
    assert_eq!(run_sim(&mut telex2, "DDC DDK ").text, "ĐC ĐK ");

    let mut vni = eng_for(InputMethod::Vni);
    assert_eq!(run_sim(&mut vni, "TIE6NG1 VIE6T5 ").text, "TIẾNG VIỆT ");
    assert_eq!(run_sim(&mut vni, "D9UOC75 ").text, "ĐƯỢC ");
    assert_eq!(run_sim(&mut vni, "D9C D9K ").text, "ĐC ĐK ");
}

#[test]
fn qa_vni_zero_strip_and_hybrid_mixing() {
    let mut vni = eng_for(InputMethod::Vni);
    // `0` strips tone first, second `0` strips vowel modifier
    assert_eq!(run_sim(&mut vni, "a610 ").text, "â ");
    assert_eq!(run_sim(&mut vni, "a6100 ").text, "a ");
    assert_eq!(run_sim(&mut vni, "d90 ").text, "d ");

    let mut hybrid = eng_for(InputMethod::Hybrid);
    assert_eq!(run_sim(&mut hybrid, "a6s ").text, "ấ ");
    assert_eq!(run_sim(&mut hybrid, "as6 ").text, "ấ ");
    assert_eq!(run_sim(&mut hybrid, "tie6ngs ").text, "tiếng ");
    assert_eq!(run_sim(&mut hybrid, "dduoc75 ").text, "được ");
    assert_eq!(run_sim(&mut hybrid, "d9uowcj ").text, "được ");
}

#[test]
fn qa_english_code_urls_emails_versions_preserved() {
    let common_tokens = [
        "window",
        "software",
        "user1",
        "google",
        "https://example.com/a_b",
        "user@mail.com",
        "snake_case",
        "camelCase",
        "v1.2.3",
        "192.168.1.1",
        "linux123",
        "config.toml",
    ];

    for method in [InputMethod::Vni, InputMethod::Telex, InputMethod::Hybrid] {
        for tok in common_tokens {
            let mut eng = eng_for(method);
            let input = format!("{tok} ");
            let got = run_sim(&mut eng, &input).text;
            assert_eq!(
                got, input,
                "[{method:?}] Non-VN token mutated: {tok:?} -> {got:?}"
            );
        }
    }

    // `pass123` stays untouched in VNI; in Telex `ss` is double-key undo (`ass` -> `as`), so `passs123` -> `pass123`
    let mut vni = eng_for(InputMethod::Vni);
    assert_eq!(run_sim(&mut vni, "pass123 ").text, "pass123 ");
    let mut telex = eng_for(InputMethod::Telex);
    assert_eq!(run_sim(&mut telex, "passs123 ").text, "pass123 ");
}

#[test]
fn qa_backspace_history_and_reset_boundaries() {
    // 1. Backspace across 1, 2, 3 spaces restores previous word for tone editing
    let mut eng = eng_for(InputMethod::Vni);
    assert_eq!(run_sim(&mut eng, "tieng \x0861 ").text, "tiếng ");
    assert_eq!(run_sim(&mut eng, "viet   \x08\x08\x0865 ").text, "việt ");

    // 2. After reset_all (mouse click / arrow / focus change), Backspace MUST NOT restore old word
    let mut eng2 = eng_for(InputMethod::Vni);
    assert_eq!(run_sim(&mut eng2, "tieng \x1b\x0861 ").text, "tieng61 ");

    // 3. Backspace inside a word never over-deletes existing text
    let mut eng3 = eng_for(InputMethod::Vni);
    let res = run_sim(&mut eng3, "xin chao2\x08\x08ao2 ");
    assert_eq!(res.text, "xin chào ");
    assert!(res.max_single_replace_bs <= 4);

    // 4. Holding Backspace across multiple committed words keeps history synchronized
    let mut eng4 = eng_for(InputMethod::Vni);
    // "xin chao2 the61 " (13 chars) -> backspace 6 times removes "the61 " ("thế " = 4) + " " -> Wait: "thế " is 4 chars + " " before it = 5 chars!
    // "xin chào thế " -> delete 5 chars (" thế ") -> back to "xin chào", then change tone `1` -> "xin cháo "
    assert_eq!(
        run_sim(&mut eng4, "xin chao2 the61 \x08\x08\x08\x08\x081 ").text,
        "xin cháo "
    );
}

#[test]
fn qa_macro_case_and_charset_roundtrip() {
    let mut macros = BTreeMap::new();
    macros.insert("vn".to_string(), "việt nam".to_string());
    let mut eng = Engine::new(Config {
        input_method: InputMethod::Vni,
        macro_enabled: true,
        macros,
        ..Config::default()
    });
    assert_eq!(run_sim(&mut eng, "vn ").text, "việt nam ");
    assert_eq!(run_sim(&mut eng, "Vn ").text, "Việt nam ");
    assert_eq!(run_sim(&mut eng, "VN ").text, "VIỆT NAM ");

    // Round-trip Unicode <-> VNI Windows across all 134 Vietnamese chars
    let all_vn: String = unikey_core::ALL_VIETNAMESE_CHARS.iter().collect();
    let vni_win = convert_text(
        &all_vn,
        Charset::Unicode,
        Charset::VniWindows,
        ConvertOptions::default(),
    );
    let back_uni = convert_text(
        &vni_win,
        Charset::VniWindows,
        Charset::Unicode,
        ConvertOptions::default(),
    );
    assert_eq!(back_uni, all_vn, "VNI Windows round-trip lost characters!");
}

#[test]
fn qa_hotkey_spec_and_malformed_config_resilience() {
    // Valid modifier-only chords & key combos
    for raw in [
        "Ctrl+Alt",
        "Ctrl+Shift",
        "Alt+Shift",
        "Alt+Z",
        "Ctrl+Space",
        "Super+Space",
        "Ctrl+Shift+F6",
    ] {
        let parsed = HotkeySpec::parse(raw).unwrap_or_else(|| panic!("Should parse {raw}"));
        assert!(parsed.is_valid(), "Should be valid: {raw}");
        // Round-trip config string
        let rt = HotkeySpec::parse(&parsed.to_config_string()).unwrap();
        assert_eq!(parsed, rt);
    }

    // Invalid specs rejected cleanly
    for bad in ["", "A", "Ctrl", "Shift", "Unknown+Key"] {
        assert!(
            HotkeySpec::parse(bad).is_none_or(|s| !s.is_valid()),
            "Should reject invalid hotkey: {bad:?}"
        );
    }

    // Malformed TOML does not panic when parsed with toml::from_str
    let bad_toml = "input_method = \"not_a_method\"\nkey_delay_us = -5\n[[broken";
    assert!(toml::from_str::<Config>(bad_toml).is_err());
}

#[test]
fn qa_deterministic_fuzz_invariants() {
    // Simple deterministic LCG PRNG (no extra crate dependency needed)
    let mut seed: u64 = 0x5EED_CAFE_BABE_1234;
    let alphabet: Vec<char> =
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 .,!?/-\x08\x1b"
            .chars()
            .collect();

    for method in [
        InputMethod::Vni,
        InputMethod::Telex,
        InputMethod::SimpleTelex,
        InputMethod::Hybrid,
    ] {
        let mut eng = eng_for(method);
        let mut buf = String::with_capacity(64);
        for _ in 0..1250 {
            buf.clear();
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let len = ((seed >> 32) % 24) as usize + 1;
            for _ in 0..len {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let idx = ((seed >> 33) as usize) % alphabet.len();
                buf.push(alphabet[idx]);
            }
            buf.push(' ');
            // Must never panic and never emit more backspaces than chars on screen
            let res = run_sim(&mut eng, &buf);
            let _ = res.total_backspaces_emitted;
        }
    }
}
