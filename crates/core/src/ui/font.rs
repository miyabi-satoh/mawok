//! src/lib/font.ts と対応する。Tauri 版がある間は両方を一緒に変更する。
//! テキストのフォントと文字の大きさを扱う。

use crate::config::{DEFAULT_DRAFT_FONT_SIZE, MAX_DRAFT_FONT_SIZE, MIN_DRAFT_FONT_SIZE};

/// テキストウィンドウで文字の大きさを変える操作（文字の大きさのキーとボタン）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontSizeChange {
    /// 文字を大きくする。
    Larger,
    /// 文字を小さくする。
    Smaller,
    /// 文字の大きさを既定に戻す。
    Reset,
}

/// 文字の大きさを 1 px ずつ変えた後の大きさ。範囲の端では今の大きさのまま。
pub fn next_font_size(current: u16, change: FontSizeChange) -> u16 {
    let value = match change {
        FontSizeChange::Larger => current.saturating_add(1),
        FontSizeChange::Smaller => current.saturating_sub(1),
        FontSizeChange::Reset => DEFAULT_DRAFT_FONT_SIZE,
    };
    value.clamp(MIN_DRAFT_FONT_SIZE, MAX_DRAFT_FONT_SIZE)
}

/// CSS が用意している総称ファミリー。具体的な名前と区別して OS のフォントへ対応付ける。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenericFamily {
    /// serif。
    Serif,
    /// sans-serif。
    SansSerif,
    /// monospace。
    Monospace,
    /// cursive。
    Cursive,
    /// fantasy。
    Fantasy,
    /// system-ui。
    SystemUi,
    /// ui-serif。
    UiSerif,
    /// ui-sans-serif。
    UiSansSerif,
    /// ui-monospace。
    UiMonospace,
    /// ui-rounded。
    UiRounded,
    /// math。
    Math,
    /// emoji。
    Emoji,
    /// fangsong。
    Fangsong,
}

/// フォント名か総称ファミリー。CSS の文字列でなく構造化して返す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontFamily {
    /// 具体的なフォント名。
    Named(String),
    /// 総称ファミリー。
    Generic(GenericFamily),
}

/// 設定のフォント名をカンマで分け、前後の空白と引用符を取り除く。空の要素を落とし、総称ファミリーを名前と区別する。
/// OS 標準の書体の受け皿は含まない。呼ぶ側が後ろに足す（空の設定や入っていない書体でも日本語を読めるようにするため）。
pub fn font_families(setting: &str) -> Vec<FontFamily> {
    setting
        .split(',')
        .filter_map(|part| {
            let part = part.trim();
            let part = if part.len() >= 2
                && ((part.starts_with('"') && part.ends_with('"'))
                    || (part.starts_with('\'') && part.ends_with('\'')))
            {
                &part[1..part.len() - 1]
            } else {
                part
            }
            .trim();
            if part.is_empty() {
                return None;
            }
            let generic = match part.to_ascii_lowercase().as_str() {
                "serif" => Some(GenericFamily::Serif),
                "sans-serif" => Some(GenericFamily::SansSerif),
                "monospace" => Some(GenericFamily::Monospace),
                "cursive" => Some(GenericFamily::Cursive),
                "fantasy" => Some(GenericFamily::Fantasy),
                "system-ui" => Some(GenericFamily::SystemUi),
                "ui-serif" => Some(GenericFamily::UiSerif),
                "ui-sans-serif" => Some(GenericFamily::UiSansSerif),
                "ui-monospace" => Some(GenericFamily::UiMonospace),
                "ui-rounded" => Some(GenericFamily::UiRounded),
                "math" => Some(GenericFamily::Math),
                "emoji" => Some(GenericFamily::Emoji),
                "fangsong" => Some(GenericFamily::Fangsong),
                _ => None,
            };
            Some(match generic {
                Some(family) => FontFamily::Generic(family),
                None => FontFamily::Named(
                    part.chars()
                        .filter(|character| {
                            !matches!(character, '\n' | '\r' | '\x0c' | '\u{2028}' | '\u{2029}')
                        })
                        .collect(),
                ),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn named(name: &str) -> FontFamily {
        FontFamily::Named(name.into())
    }

    fn mono() -> FontFamily {
        FontFamily::Generic(GenericFamily::Monospace)
    }

    #[test]
    fn changes_font_size_within_range() {
        assert_eq!(next_font_size(10, FontSizeChange::Smaller), 10);
        assert_eq!(next_font_size(32, FontSizeChange::Larger), 32);
        assert_eq!(next_font_size(16, FontSizeChange::Larger), 17);
        assert_eq!(next_font_size(20, FontSizeChange::Reset), 16);
    }

    #[test]
    fn empty_setting_has_no_families() {
        assert!(font_families("").is_empty());
        assert!(font_families("   ").is_empty());
    }

    #[test]
    fn accepts_a_font_name() {
        assert_eq!(
            font_families("HackGen Console NF"),
            vec![named("HackGen Console NF")]
        );
    }

    #[test]
    fn accepts_comma_separated_names() {
        assert_eq!(
            font_families("HackGen, Menlo"),
            vec![named("HackGen"), named("Menlo")]
        );
    }

    #[test]
    fn recognizes_generic_families() {
        assert_eq!(font_families("monospace"), vec![mono()]);
        assert_eq!(
            font_families("UI-Monospace"),
            vec![FontFamily::Generic(GenericFamily::UiMonospace)]
        );
    }

    #[test]
    fn mixes_generic_and_named_families() {
        assert_eq!(
            font_families("HackGen, monospace"),
            vec![named("HackGen"), mono()]
        );
    }

    #[test]
    fn drops_empty_entries() {
        assert_eq!(font_families("HackGen, , "), vec![named("HackGen")]);
    }

    #[test]
    fn unquotes_names() {
        assert_eq!(
            font_families("\"JetBrains Mono\", monospace"),
            vec![named("JetBrains Mono"), mono()]
        );
        assert_eq!(
            font_families("'JetBrains Mono'"),
            vec![named("JetBrains Mono")]
        );
    }

    #[test]
    fn preserves_quotes_and_backslashes_in_names() {
        assert_eq!(font_families("a\"b"), vec![named("a\"b")]);
        assert_eq!(font_families("a\\b"), vec![named("a\\b")]);
    }

    #[test]
    fn removes_line_breaks() {
        assert_eq!(font_families("Menlo\nfoo"), vec![named("Menlofoo")]);
        assert_eq!(font_families("Menlo\r\nfoo"), vec![named("Menlofoo")]);
    }
}
