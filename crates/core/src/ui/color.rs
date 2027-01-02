//! 入力欄の文字と案内の色の既定値を持つ。

/// 文字色のライトの標準。色見本に表示する #rrggbb。
pub const DEFAULT_TEXT_COLOR_LIGHT: &str = "#222222";

/// 文字色のダークの標準。色見本に表示する #rrggbb。
pub const DEFAULT_TEXT_COLOR_DARK: &str = "#d7d7d7";

/// 入力欄の案内のライトの色。入力した文字と見分ける緑。
pub const GUIDANCE_COLOR_LIGHT: &str = "#517f6b";

/// 入力欄の案内のダークの色。
pub const GUIDANCE_COLOR_DARK: &str = "#6f9e89";

#[cfg(test)]
mod tests {
    use crate::config::normalize_text_color;
    #[test]
    fn normalizes_hex_colors_to_lowercase() {
        assert_eq!(normalize_text_color("#2F4F4F"), Some("#2f4f4f".into()));
    }

    #[test]
    fn expands_short_hex_colors() {
        assert_eq!(normalize_text_color("#AbC"), Some("#aabbcc".into()));
    }

    #[test]
    fn trims_ascii_whitespace() {
        for (input, expected) in [("  #123456 ", "#123456"), ("\t#abc\r\n", "#aabbcc")] {
            assert_eq!(normalize_text_color(input), Some(expected.into()));
        }
    }

    #[test]
    fn does_not_trim_vertical_tab() {
        assert_eq!(normalize_text_color("\x0b#abc"), None);
    }

    #[test]
    fn does_not_trim_non_ascii_whitespace() {
        for input in ["\u{feff}#abc", "#abc\u{85}", "　#abc", "#abc\u{a0}"] {
            assert_eq!(normalize_text_color(input), None);
        }
    }

    #[test]
    fn keeps_empty_color() {
        for input in ["", "   "] {
            assert_eq!(normalize_text_color(input), Some(String::new()));
        }
    }

    #[test]
    fn rejects_invalid_colors() {
        for input in [
            "red",
            "123456",
            "#12345",
            "#1234567",
            "#ggg",
            "oklch(0.5 0 0)",
        ] {
            assert_eq!(normalize_text_color(input), None);
        }
    }
}
