use unikey_core::config::{Config, InputMethod};
use unikey_core::engine::{Engine, EngineAction, KeyInput};

fn simulate(method: InputMethod, seq: &str) -> String {
    let mut eng = Engine::new(Config {
        input_method: method,
        modern_tone_style: false,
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

#[test]
fn test_long_and_tricky_vietnamese_words() {
    let cases: &[(InputMethod, &str, &str)] = &[
        // --- VNI: 7-8 char syllables with ngh/kh/ng/ch/tr/th ---
        (InputMethod::Vni, "nghieng6 ", "nghiêng"),
        (InputMethod::Vni, "nghieng61 ", "nghiếng"),
        (InputMethod::Vni, "nghie6ng ", "nghiêng"),
        (InputMethod::Vni, "nghie6ng5 ", "nghiệng"),
        (InputMethod::Vni, "nghie65ng ", "nghiệng"),
        (InputMethod::Vni, "nghie5ng6 ", "nghiệng"),
        (InputMethod::Vni, "nghie6ng2 ", "nghiềng"),
        (InputMethod::Vni, "khuyen61 ", "khuyến"),
        (InputMethod::Vni, "khuyet61 ", "khuyết"),
        (InputMethod::Vni, "khuyet65 ", "khuyệt"),
        (InputMethod::Vni, "khuyet65 ", "khuyệt"),
        (InputMethod::Vni, "khuyenh6 ", "khuyênh"),
        (InputMethod::Vni, "khuenh6 ", "khuênh"),
        (InputMethod::Vni, "khuyu3 ", "khuỷu"),
        (InputMethod::Vni, "khuy3u ", "khuỷu"),
        (InputMethod::Vni, "khuy3nh ", "khuỷnh"),
        (InputMethod::Vni, "khuynh2 ", "khuỳnh"),
        (InputMethod::Vni, "khuynh3 ", "khuỷnh"),
        (InputMethod::Vni, "khuyt5 ", "khuỵt"),
        (InputMethod::Vni, "nguech65 ", "nguệch"),
        (InputMethod::Vni, "ngoac5 ", "ngoạc"),
        (InputMethod::Vni, "ngoang82 ", "ngoằng"),
        (InputMethod::Vni, "ngoan82 ", "ngoằn"),
        (InputMethod::Vni, "ngoeo5 ", "ngoẹo"),
        (InputMethod::Vni, "ngoeo2 ", "ngoèo"),
        (InputMethod::Vni, "nguyen64 ", "nguyễn"),
        (InputMethod::Vni, "nguyen65 ", "nguyện"),
        (InputMethod::Vni, "nguyet65 ", "nguyệt"),
        (InputMethod::Vni, "nguay63 ", "nguẩy"),
        (InputMethod::Vni, "nguoi72 ", "người"),
        (InputMethod::Vni, "nguong74 ", "ngưỡng"),
        (InputMethod::Vni, "nguong75 ", "ngượng"),
        (InputMethod::Vni, "nguoi65 ", "nguội"),
        (InputMethod::Vni, "nguon62 ", "nguồn"),
        // --- VNI: triphthongs & ươu/ươi/iêu/yêu/uôi ---
        (InputMethod::Vni, "huou7 ", "hươu"),
        (InputMethod::Vni, "ruou75 ", "rượu"),
        (InputMethod::Vni, "khuou7 ", "khươu"),
        (InputMethod::Vni, "buou71 ", "bướu"),
        (InputMethod::Vni, "nuong71 ", "nướng"),
        (InputMethod::Vni, "cuong74 ", "cưỡng"),
        (InputMethod::Vni, "duong74 ", "dưỡng"),
        (InputMethod::Vni, "tuoi71 ", "tưới"),
        (InputMethod::Vni, "cuoi72 ", "cười"),
        (InputMethod::Vni, "luoi71 ", "lưới"),
        (InputMethod::Vni, "muoi72 ", "mười"),
        (InputMethod::Vni, "duoi71 ", "dưới"),
        (InputMethod::Vni, "chieu62 ", "chiều"),
        (InputMethod::Vni, "nhieu64 ", "nhiễu"),
        (InputMethod::Vni, "lieu64 ", "liễu"),
        (InputMethod::Vni, "thieu61 ", "thiếu"),
        (InputMethod::Vni, "khieu61 ", "khiếu"),
        (InputMethod::Vni, "khien63 ", "khiển"),
        (InputMethod::Vni, "khieng6 ", "khiêng"),
        (InputMethod::Vni, "yeu61 ", "yếu"),
        (InputMethod::Vni, "yeu63 ", "yểu"),
        // --- VNI: qu-, gi-, d9- ---
        (InputMethod::Vni, "quynh2 ", "quỳnh"),
        (InputMethod::Vni, "quyt5 ", "quỵt"),
        (InputMethod::Vni, "quyet61 ", "quyết"),
        (InputMethod::Vni, "quyen62 ", "quyền"),
        (InputMethod::Vni, "quyen63 ", "quyển"),
        (InputMethod::Vni, "quyen65 ", "quyện"),
        (InputMethod::Vni, "quoc61 ", "quốc"),
        (InputMethod::Vni, "quang85 ", "quặng"),
        (InputMethod::Vni, "quan85 ", "quặn"),
        (InputMethod::Vni, "quay61 ", "quấy"),
        (InputMethod::Vni, "gieng61 ", "giếng"),
        (InputMethod::Vni, "giuong72 ", "giường"),
        (InputMethod::Vni, "giua74 ", "giữa"),
        (InputMethod::Vni, "gieu64 ", "giễu"),
        (InputMethod::Vni, "giay4 ", "giãy"),
        (InputMethod::Vni, "giay64 ", "giẫy"),
        (InputMethod::Vni, "gioi72 ", "giời"),
        (InputMethod::Vni, "giuc5 ", "giục"),
        (InputMethod::Vni, "d9uoc75 ", "được"),
        (InputMethod::Vni, "d9uong72 ", "đường"),
        (InputMethod::Vni, "d9ie65u ", "điệu"),
        // --- VNI: tricky rare words & uu/ưu, eu/êu ---
        (InputMethod::Vni, "keu6 ", "kêu"),
        (InputMethod::Vni, "d9eu62 ", "đều"),
        (InputMethod::Vni, "neu6 ", "nêu"),
        (InputMethod::Vni, "reu6 ", "rêu"),
        (InputMethod::Vni, "treu6 ", "trêu"),
        (InputMethod::Vni, "meu61 ", "mếu"),
        (InputMethod::Vni, "huych5 ", "huỵch"),
        (InputMethod::Vni, "tuech65 ", "tuệch"),
        (InputMethod::Vni, "tuenh62 ", "tuềnh"),
        (InputMethod::Vni, "nhuyen64 ", "nhuyễn"),
        (InputMethod::Vni, "nhue65 ", "nhuệ"),
        (InputMethod::Vni, "nhuoc75 ", "nhược"),
        (InputMethod::Vni, "thuoc65 ", "thuộc"),
        (InputMethod::Vni, "thuo73 ", "thuở"),
        (InputMethod::Vni, "thuyet61 ", "thuyết"),
        (InputMethod::Vni, "thuyen62 ", "thuyền"),
        (InputMethod::Vni, "loat81 ", "loắt"),
        (InputMethod::Vni, "choat81 ", "choắt"),
        (InputMethod::Vni, "loang8 ", "loăng"),
        (InputMethod::Vni, "xoan81 ", "xoắn"),
        (InputMethod::Vni, "xuyen64 ", "xuyễn"),
        (InputMethod::Vni, "xuyet61 ", "xuyết"),
        (InputMethod::Vni, "truu72 ", "trừu"),
        (InputMethod::Vni, "tuu73 ", "tửu"),
        (InputMethod::Vni, "huu74 ", "hữu"),
        (InputMethod::Vni, "cuu73 ", "cửu"),
        (InputMethod::Vni, "luu75 ", "lựu"),
        (InputMethod::Vni, "nguu7 ", "ngưu"),
        (InputMethod::Vni, "uu7 ", "ưu"),
        (InputMethod::Vni, "tuu75 ", "tựu"),
        // --- Telex equivalents ---
        (InputMethod::Telex, "nghieengs ", "nghiếng"),
        (InputMethod::Telex, "nghieengj ", "nghiệng"),
        (InputMethod::Telex, "khuyeens ", "khuyến"),
        (InputMethod::Telex, "khuyeets ", "khuyết"),
        (InputMethod::Telex, "khuyur ", "khuỷu"),
        (InputMethod::Telex, "khuynhf ", "khuỳnh"),
        (InputMethod::Telex, "ngueechj ", "nguệch"),
        (InputMethod::Telex, "ngoawngf ", "ngoằng"),
        (InputMethod::Telex, "nguyeexn ", "nguyễn"),
        (InputMethod::Telex, "nguyeenj ", "nguyện"),
        (InputMethod::Telex, "nguowif ", "người"),
        (InputMethod::Telex, "nguowngx ", "ngưỡng"),
        (InputMethod::Telex, "ruouwj ", "rượu"),
        (InputMethod::Telex, "huouw ", "hươu"),
        (InputMethod::Telex, "buouws ", "bướu"),
        (InputMethod::Telex, "giuowngf ", "giường"),
        (InputMethod::Telex, "giuwax ", "giữa"),
        (InputMethod::Telex, "quyeets ", "quyết"),
        (InputMethod::Telex, "dduowcj ", "được"),
        (InputMethod::Telex, "nhuyeexn ", "nhuyễn"),
        (InputMethod::Telex, "thuyeets ", "thuyết"),
        (InputMethod::Telex, "thuyeenf ", "thuyền"),
        (InputMethod::Telex, "xuyeexn ", "xuyễn"),
        (InputMethod::Telex, "truuwf ", "trừu"),
        (InputMethod::Telex, "tuuwr ", "tửu"),
        (InputMethod::Telex, "huuwx ", "hữu"),
        (InputMethod::Telex, "luuwj ", "lựu"),
        (InputMethod::Telex, "nguuw ", "ngưu"),
        (InputMethod::Telex, "uuw ", "ưu"),
    ];

    let mut failures = Vec::new();
    for &(method, seq, expected) in cases {
        let got = simulate(method, seq);
        let exp_with_space = format!("{expected} ");
        if got != exp_with_space {
            failures.push(format!(
                "[{:?}] {:?} -> got {:?}, expected {:?}",
                method, seq, got, exp_with_space
            ));
        }
    }

    if !failures.is_empty() {
        panic!(
            "{} tricky words failed:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}
