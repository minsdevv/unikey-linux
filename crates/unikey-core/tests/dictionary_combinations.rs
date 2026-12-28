use unikey_core::config::{Config, InputMethod};
use unikey_core::engine::{Engine, EngineAction, KeyInput};
use unikey_core::vietnamese::{
    CHECKED_CODAS, Tone, VALID_CODAS, VALID_ONSETS, VALID_VOWEL_CLUSTERS, VowelBase, VowelMod,
    compose_vowel, find_tone_target, parse_vowel, to_plain_ascii_lower,
};

fn simulate(method: InputMethod, modern_tone: bool, seq: &str) -> String {
    let mut eng = Engine::new(Config {
        input_method: method,
        modern_tone_style: modern_tone,
        ..Config::default()
    });
    let mut screen: Vec<char> = Vec::new();
    for ch in seq.chars() {
        let action = eng.process_key(KeyInput::new(ch));
        match action {
            EngineAction::PassThrough => screen.push(ch),
            EngineAction::Replace { backspaces, text } => {
                for _ in 0..backspaces {
                    screen.pop();
                }
                screen.extend(text.chars());
            }
        }
    }
    screen.into_iter().collect()
}

/// Check standard Vietnamese orthography rules for generating a clean dictionary of
/// phonotactically valid Vietnamese syllables (onset + nucleus + coda).
fn is_orthographically_valid_vn_syllable(onset: &str, nucleus: &str, coda: &str) -> bool {
    let first_ch = nucleus.chars().next().unwrap();
    let first_plain = to_plain_ascii_lower(first_ch);

    // 1. Onset vs first vowel orthography rules
    match onset {
        "c" if matches!(first_plain, 'e' | 'i' | 'y') => return false,
        "k" if !matches!(first_plain, 'e' | 'i' | 'y') => return false,
        "g" if first_plain == 'e' => return false,
        "gh" if !matches!(first_plain, 'e' | 'i') => return false,
        "ngh" if !matches!(first_plain, 'e' | 'i') => return false,
        "ng" if matches!(first_plain, 'e' | 'i') => return false,
        // After `qu-`, the vowel cluster cannot start with `u` or `ư` (e.g. `quua`, `quư`)
        "qu" if first_plain == 'u' => return false,
        // After `gi-`, `i` + vowel clusters starting with `i` are rare/invalid (`gii`, `giia`, `giiê`)
        "gi" if first_plain == 'i' => return false,
        // `gi` + `y` is invalid
        "gi" if first_plain == 'y' => return false,
        // `y` / `yê` / `ya` / `yêu` normally occur without onset or after `h/k/l/m/q/s/t/th/v/x`
        _ => {}
    }

    // `ya`, `yê`, `yêu` only valid with empty onset or after `qu`/`kh`/`th`/`t`/`h`/`l`/`m`/`n`/`ng`/`nh`/`tr`/`v`/`x`
    // (Skip `qu` + `y`? Wait: `quy`, `quý`, `quyết`, `quyền`, `quỳnh`, `khuyến`, `nguyễn`, `tuyến`, `xuyên` -> those have `u` before `y`, i.e. `uy`, `uyê`!)
    // Actually standalone `ya`, `yê`, `yêu` only follow empty onset (or `qu` handled via `u` already in `qu` onset).
    if matches!(nucleus, "ya" | "yê" | "yêu")
        && !matches!(
            onset,
            "" | "qu"
                | "kh"
                | "ng"
                | "th"
                | "t"
                | "nh"
                | "l"
                | "h"
                | "x"
                | "v"
                | "s"
                | "m"
                | "n"
                | "tr"
        )
    {
        return false;
    }

    // 2. Nucleus vs coda rules
    const NO_CODA_NUCLEI: &[&str] = &[
        "ai", "ao", "au", "ay", "âu", "ây", "eo", "êu", "ia", "iu", "oi", "ôi", "ơi", "ui", "ưa",
        "ưi", "ưu", "iêu", "oai", "oao", "oay", "oeo", "uai", "uay", "uây", "uôi", "uya", "uyu",
        "ươi", "ươu", "yêu", "ya",
    ];
    if !coda.is_empty() && NO_CODA_NUCLEI.contains(&nucleus) {
        return false;
    }

    // Nuclei that REQUIRE a coda in standard Vietnamese
    const MUST_HAVE_CODA: &[&str] = &["ă", "â", "iê", "yê", "uô", "ươ", "oă", "uâ", "uyê"];
    if coda.is_empty() && MUST_HAVE_CODA.contains(&nucleus) {
        return false;
    }

    // `oo` only occurs with `c` or `ng` (`boong`, `soong`, `xoong`, `moóc`, `koóc`)
    if nucleus == "oo" && !matches!(coda, "c" | "ng") {
        return false;
    }

    // `ch` and `nh` codas only follow `a`, `ê`, `i`, `oa`, `uê`, `uy`
    // (e.g. `sach`, `êch`, `ich`, `oach`, `uêch`, `uych`, `anh`, `ênh`, `inh`, `oanh`, `uênh`, `uynh`)
    if matches!(coda, "ch" | "nh") && !matches!(nucleus, "a" | "ê" | "i" | "oa" | "uê" | "uy") {
        return false;
    }

    // `uo` (plain without circumflex/horn) is only intermediate; real words use `uô` or `ươ`
    if nucleus == "uo" {
        return false;
    }

    // `uơ` only appears in open syllables like `thuở`, `huơ`, `quơ`
    if nucleus == "uơ" && !coda.is_empty() {
        return false;
    }

    // `uy` + `c`/`m`/`n`/`ng`/`nh`/`p`/`t`/`ch` - `uym` is rare, allow standard codas
    true
}

/// Decompose a target syllable into `(plain_ascii, vni_mod_keys, telex_mod_keys)`
/// for typing all modifiers at the end of the syllable.
fn extract_typing_sequences(onset: &str, nucleus: &str, coda: &str) -> (String, String, String) {
    let mut plain = String::new();
    let mut vni_mods = String::new();
    let mut telex_mods = String::new();

    for c in onset.chars() {
        if c == 'đ' {
            plain.push('d');
            vni_mods.push('9');
            telex_mods.push('d');
        } else {
            plain.push(c);
        }
    }

    // Detect `ươ` pair so we only emit one `7` (VNI) / `w` (Telex) for the pair
    // (just like real Vietnamese typists do: `duoc75`, `nguoi72`, `dduowcj`).
    let nchars: Vec<char> = nucleus.chars().collect();
    let mut has_uo_horn = false;
    for w in nchars.windows(2) {
        if w[0] == 'ư' && w[1] == 'ơ' {
            has_uo_horn = true;
            break;
        }
    }

    let mut i = 0;
    while i < nchars.len() {
        let c = nchars[i];
        if has_uo_horn && i + 1 < nchars.len() && c == 'ư' && nchars[i + 1] == 'ơ' {
            plain.push('u');
            plain.push('o');
            vni_mods.push('7');
            telex_mods.push('w');
            i += 2;
            continue;
        }
        if let Some(v) = parse_vowel(c) {
            let base_ch = match v.base {
                VowelBase::A => 'a',
                VowelBase::E => 'e',
                VowelBase::I => 'i',
                VowelBase::O => 'o',
                VowelBase::U => 'u',
                VowelBase::Y => 'y',
            };
            plain.push(base_ch);
            match v.modifier {
                VowelMod::None => {}
                VowelMod::Circumflex => {
                    vni_mods.push('6');
                    telex_mods.push(base_ch);
                }
                VowelMod::Breve => {
                    vni_mods.push('8');
                    telex_mods.push('w');
                }
                VowelMod::Horn => {
                    vni_mods.push('7');
                    telex_mods.push('w');
                }
            }
        } else {
            plain.push(c);
        }
        i += 1;
    }

    plain.push_str(coda);
    (plain, vni_mods, telex_mods)
}

/// Apply tone to a tone-less syllable according to `modern_tone` style.
fn apply_expected_tone(syllable: &str, tone: Tone, modern_tone: bool) -> String {
    if tone == Tone::None {
        return syllable.to_string();
    }
    let mut chars: Vec<char> = syllable.chars().collect();
    let idx = find_tone_target(&chars, modern_tone).expect("valid syllable must have tone target");
    let mut v = parse_vowel(chars[idx]).expect("tone target must be vowel");
    v.tone = tone;
    chars[idx] = compose_vowel(v).expect("valid composed vowel");
    chars.into_iter().collect()
}

fn vni_tone_key(tone: Tone) -> &'static str {
    match tone {
        Tone::None => "",
        Tone::Acute => "1",
        Tone::Grave => "2",
        Tone::Hook => "3",
        Tone::Tilde => "4",
        Tone::Dot => "5",
    }
}

fn telex_tone_key(tone: Tone) -> &'static str {
    match tone {
        Tone::None => "",
        Tone::Acute => "s",
        Tone::Grave => "f",
        Tone::Hook => "r",
        Tone::Tilde => "x",
        Tone::Dot => "j",
    }
}

#[test]
fn exhaust_all_valid_vietnamese_syllables_vni_and_telex() {
    let mut total_syllables = 0usize;
    let mut total_checks = 0usize;
    let mut vni_mod_tone_failures = Vec::new();
    let mut vni_tone_mod_failures = Vec::new();
    let mut telex_failures = Vec::new();

    for &onset in VALID_ONSETS {
        for &nucleus in VALID_VOWEL_CLUSTERS {
            for &coda in VALID_CODAS {
                if !is_orthographically_valid_vn_syllable(onset, nucleus, coda) {
                    continue;
                }
                let base_syl = format!("{onset}{nucleus}{coda}");
                let (plain, vni_mods, telex_mods) = extract_typing_sequences(onset, nucleus, coda);

                let tones: &[Tone] = if CHECKED_CODAS.contains(&coda) {
                    &[Tone::None, Tone::Acute, Tone::Dot]
                } else {
                    &[
                        Tone::None,
                        Tone::Acute,
                        Tone::Grave,
                        Tone::Hook,
                        Tone::Tilde,
                        Tone::Dot,
                    ]
                };

                for &tone in tones {
                    total_syllables += 1;
                    let expected = apply_expected_tone(&base_syl, tone, false);
                    let exp_sp = format!("{expected} ");

                    // 1. VNI: plain + modifiers + tone at end (e.g. `nguech65 `, `duoc975 `, `cuu71 `)
                    let vni_seq_1 = format!("{plain}{vni_mods}{} ", vni_tone_key(tone));
                    let got_1 = simulate(InputMethod::Vni, false, &vni_seq_1);
                    total_checks += 1;
                    if got_1 != exp_sp {
                        vni_mod_tone_failures.push(format!(
                            "base={base_syl} seq={vni_seq_1:?} -> got={got_1:?} exp={exp_sp:?}"
                        ));
                    }

                    // 2. VNI: plain + tone + modifiers at end (e.g. `tieng16 `, `cuu17 `)
                    if !vni_mods.is_empty() && tone != Tone::None {
                        let vni_seq_2 = format!("{plain}{}{vni_mods} ", vni_tone_key(tone));
                        let got_2 = simulate(InputMethod::Vni, false, &vni_seq_2);
                        total_checks += 1;
                        if got_2 != exp_sp {
                            vni_tone_mod_failures.push(format!(
                                "base={base_syl} seq={vni_seq_2:?} -> got={got_2:?} exp={exp_sp:?}"
                            ));
                        }
                    }

                    // 3. Telex: plain + modifiers + tone at end
                    // Note: in Telex, typing literal `oo` (for `ooc`, `oong` -> `boong`, `xoong`)
                    // uses triple `ooo` which intentionally locks the word as raw via double-key undo,
                    // so toned `moóc`/`boòng` cannot be entered with `ooo` + trailing tone key in Telex.
                    if nucleus == "oo" {
                        if tone == Tone::None {
                            let fixed_plain = plain.replacen("oo", "ooo", 1);
                            // Apply onset `đ` (`dd`) BEFORE `ooo` locks the word as raw!
                            let telex_seq = if onset == "đ" {
                                let with_dd = fixed_plain.replacen('d', "dd", 1);
                                format!("{with_dd} ")
                            } else {
                                format!("{fixed_plain} ")
                            };
                            let got_t = simulate(InputMethod::Telex, false, &telex_seq);
                            total_checks += 1;
                            if got_t != exp_sp {
                                telex_failures.push(format!(
                                    "base={base_syl} seq={telex_seq:?} -> got={got_t:?} exp={exp_sp:?}"
                                ));
                            }
                        }
                    } else {
                        let telex_seq = format!("{plain}{telex_mods}{} ", telex_tone_key(tone));
                        let got_t = simulate(InputMethod::Telex, false, &telex_seq);
                        total_checks += 1;
                        if got_t != exp_sp {
                            telex_failures.push(format!(
                                "base={base_syl} seq={telex_seq:?} -> got={got_t:?} exp={exp_sp:?}"
                            ));
                        }
                    }
                }
            }
        }
    }

    println!(
        "Tested {total_syllables} valid Vietnamese syllables ({total_checks} input sequences)."
    );
    println!("  VNI (mod+tone) failures: {}", vni_mod_tone_failures.len());
    println!("  VNI (tone+mod) failures: {}", vni_tone_mod_failures.len());
    println!("  Telex (mod+tone) failures: {}", telex_failures.len());

    if !vni_mod_tone_failures.is_empty() {
        println!("\n--- VNI (mod+tone) sample failures (up to 40) ---");
        for f in vni_mod_tone_failures.iter().take(40) {
            println!("  {f}");
        }
    }
    if !vni_tone_mod_failures.is_empty() {
        println!("\n--- VNI (tone+mod) sample failures (up to 40) ---");
        for f in vni_tone_mod_failures.iter().take(40) {
            println!("  {f}");
        }
    }
    if !telex_failures.is_empty() {
        println!("\n--- All Telex failures ({}) ---", telex_failures.len());
        for f in &telex_failures {
            println!("  {f}");
        }
    }

    assert!(
        vni_mod_tone_failures.is_empty()
            && vni_tone_mod_failures.is_empty()
            && telex_failures.is_empty(),
        "Dictionary syllable test found failures (vni_mt={}, vni_tm={}, telex={})",
        vni_mod_tone_failures.len(),
        vni_tone_mod_failures.len(),
        telex_failures.len()
    );
}

#[test]
fn real_dictionary_words_phrases_and_tone_styles() {
    let vni_phrases: &[(&str, &str)] = &[
        // Geography, names & formal terms
        (
            "Co6ng5 ho2a xa4 ho6i5 chu3 nghi4a Vie6t5 Nam",
            "Cộng hòa xã hội chủ nghĩa Việt Nam",
        ),
        ("Nguye6n4 Va8n A", "Nguyễn Văn A"),
        ("Pha5m Thi5 Bi1ch Ngo5c", "Phạm Thị Bích Ngọc"),
        (
            "TP. Ho62 Chi1 Minh, Ha2 No6i5, D9a2 Na8ng4, Hue61",
            "TP. Hồ Chí Minh, Hà Nội, Đà Nẵng, Huế",
        ),
        ("Thu7a2 Thie6n Hue61", "Thừa Thiên Huế"),
        (
            "Ninh Thua6n5, Bi2nh Thua6n5, Tuye6n Quang",
            "Ninh Thuận, Bình Thuận, Tuyên Quang",
        ),
        // Everyday, tricky & long compound words
        ("nguech65 ngoac5", "nguệch ngoạc"),
        ("khuenh6 khoang", "khuênh khoang"),
        ("ngoa8ng2 ngoe2o", "ngoằng ngoèo"),
        ("khuynh2 tay", "khuỳnh tay"),
        ("khuyu3 tay", "khuỷu tay"),
        ("hoang5 ho6t1", "hoạng hốt"),
        ("hoa8c5", "hoặc"),
        ("ruou75 ca6n2", "rượu cần"),
        ("con huou7 cao co63", "con hươu cao cổ"),
        (
            "keu6 goi5, ne6u ba6t5, d9e6u2 d9a8n5",
            "kêu gọi, nêu bật, đều đặn",
        ),
        (
            "u7u tie6n, luu7 tru74, cuu71 ho65, huu74 i1ch",
            "ưu tiên, lưu trữ, cứu hộ, hữu ích",
        ),
        (
            "uu7 d9ie6m3, tuu75 truong72, nguu7 ma4",
            "ưu điểm, tựu trường, ngưu mã",
        ),
        ("truu72 tuong75 ho1a", "trừu tượng hóa"),
        (
            "gie6u4 co7t5, giuong72 chie6u1, giua74 troi72",
            "giễu cợt, giường chiếu, giữa trời",
        ),
        ("nghie6ng nga3, nghieng65 nga4", "nghiêng ngả, nghiệng ngã"),
        (
            "khuye6n1 khi1ch, khuye6t1 ta6t5",
            "khuyến khích, khuyết tật",
        ),
        ("chuye6n3 d9o6i3 so61", "chuyển đổi số"),
        (
            "quye6t1 d9i5nh, quye6n2 lo7i5, quy2nh huong7",
            "quyết định, quyền lợi, quỳnh hương",
        ),
        (
            "nguye6n5 vo5ng, nguye6t5 thu7c5",
            "nguyện vọng, nguyệt thực",
        ),
        (
            "thuye6t1 tri2nh, thuye6n2 buo6m2",
            "thuyết trình, thuyền buồm",
        ),
        ("tuech65 toac5, tuenh62 toang2", "tuệch toạc, tuềnh toàng"),
        ("nhuye6n4 nhe5, nhuoc75 d9ie6m3", "nhuyễn nhẹ, nhược điểm"),
        ("loa8t1 choa8t1, xoa8n1 to1c", "loắt choắt, xoắn tóc"),
        (
            "hoan2 toa2n, hoa1 ho5c, toan2 die6n5",
            "hoàn toàn, hóa học, toàn diện",
        ),
        (
            "ngo2ai o6, ngoa2i o6, ngoay1, khuay61",
            "ngoài ô, ngoài ô, ngoáy, khuấy",
        ),
    ];

    for &(seq, expected) in vni_phrases {
        let got = simulate(InputMethod::Vni, false, &format!("{seq} "));
        let exp = format!("{expected} ");
        assert_eq!(got, exp, "VNI phrase failed for {seq:?}");
    }

    // Old vs Modern tone style on `oa`, `oe`, `uy`
    assert_eq!(
        simulate(InputMethod::Vni, false, "hoa2 hoe2 thuy3 "),
        "hòa hòe thủy "
    );
    assert_eq!(
        simulate(InputMethod::Vni, true, "hoa2 hoe2 thuy3 "),
        "hoà hoè thuỷ "
    );
    assert_eq!(
        simulate(InputMethod::Telex, false, "hoaf hoef thuyr "),
        "hòa hòe thủy "
    );
    assert_eq!(
        simulate(InputMethod::Telex, true, "hoaf hoef thuyr "),
        "hoà hoè thuỷ "
    );

    // Hybrid (VNI + Telex mixed)
    assert_eq!(
        simulate(
            InputMethod::Hybrid,
            false,
            "tie6ngs Vie6tj dduoc75 ngueechj uu7 keu6 "
        ),
        "tiếng Việt được nguệch ưu kêu "
    );
}
