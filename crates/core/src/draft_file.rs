//! テキストウィンドウの「開く」「保存」で、ファイルの中身とテキストを行き来させる。

use crate::{error_codes, text};
use unicode_segmentation::UnicodeSegmentation;

/// ファイルの中身をテキストにする。UTF-8（BOM の有無を問わない）だけを読む。
/// ほかの文字コード（Shift_JIS など）は、推し量って読むと化けたまま書き換えてしまうので、読まずに符号を返す。
/// 行末は入力欄と履歴と同じ LF にそろえる
pub fn decode(bytes: &[u8]) -> Result<String, String> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let decoded = std::str::from_utf8(bytes).map_err(|_| error_codes::FILE_NOT_UTF8.to_string())?;
    Ok(text::lf_line_endings(decoded))
}

/// テキストをファイルに書く中身にする。UTF-8 で BOM は付けない。Windows では行末を CR+LF にする（クリップボードと同じ OS の取り決め）
pub fn encode(text: &str) -> Vec<u8> {
    text::os_line_endings(text).into_owned().into_bytes()
}

/// 保存のダイアログに入れておくファイル名。使える文字の残る最初の行に `.txt` を付ける。残る行がなければ `untitled` を使う
pub fn suggested_name(text: &str, untitled: &str) -> String {
    let stem = text
        .lines()
        .map(file_stem)
        .find(|stem| !stem.is_empty())
        .unwrap_or_else(|| untitled.into());
    format!("{stem}.txt")
}

/// 1行から、どの OS でもファイル名に使えない文字を除く。保存したファイルを、同期したほかの OS でも開けるようにする
fn file_stem(line: &str) -> String {
    /// ダイアログの欄で見渡せる長さ（書記素の数）
    const MAX_GRAPHEMES: usize = 40;
    /// ファイル名の上限（255 バイト）に、絵文字の続く行でも収める
    const MAX_BYTES: usize = 200;
    // 端の空白とピリオドも除く。先頭のピリオドは macOS と Linux で隠しファイルになる
    let edge = |c: char| c.is_whitespace() || c == '.';
    let usable: String = line
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|c| !c.is_control() && !is_invisible(*c) && !r#"/\:*?"<>|"#.contains(*c))
        .collect();
    let mut stem = String::new();
    for grapheme in usable
        .trim_matches(edge)
        .graphemes(true)
        .take(MAX_GRAPHEMES)
    {
        if stem.len() + grapheme.len() > MAX_BYTES {
            break;
        }
        stem.push_str(grapheme);
    }
    stem.truncate(stem.trim_end_matches(edge).len());
    if is_reserved_on_windows(&stem) {
        stem.insert(0, '_');
    }
    stem
}

/// 幅のない空白・見えない演算子・ソフトハイフンと、文字の向きを変える制御の文字か。Web から貼った文に混ざり、残すと名前が空に見えたり、並びが入れ替わったりする。
/// 絵文字をつなぐ U+200D は除かない
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// Windows がデバイスの名前として扱い、拡張子を付けてもファイル名に使えない名前か
fn is_reserved_on_windows(stem: &str) -> bool {
    let name = stem.split('.').next().unwrap_or_default().trim_end();
    let name = name.to_ascii_uppercase();
    matches!(name.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|device| {
            name.strip_prefix(device)
                .is_some_and(|number| matches!(number.as_bytes(), [b'1'..=b'9']))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_the_first_line_as_the_file_name() {
        for (text, name) in [
            ("買い物メモ\n牛乳", "買い物メモ.txt"),
            ("\n  \n  二行目から  \n", "二行目から.txt"),
            ("2026/12/30 12:00 <会議>?", "20261230 1200 会議.txt"),
            ("a\tb\u{7}c", "a bc.txt"),
            ("...env. ", "env.txt"),
            // 使える文字の残らない行は飛ばす
            ("???\n次の行", "次の行.txt"),
            // 見えない文字だけの行も飛ばす
            (
                "\u{200b}\u{2060}\u{2062}\u{ad}\n\u{202e}本\u{feff}文",
                "本文.txt",
            ),
            ("con", "_con.txt"),
            ("LPT1.log", "_LPT1.log.txt"),
            ("COM10", "COM10.txt"),
            ("console", "console.txt"),
            (" \n///", "無題.txt"),
        ] {
            assert_eq!(suggested_name(text, "無題"), name, "{text:?}");
        }
    }

    #[test]
    fn shortens_a_long_line_without_splitting_characters() {
        assert_eq!(
            suggested_name(&"あ".repeat(100), "無題"),
            format!("{}.txt", "あ".repeat(40))
        );
        // 切った所に残る空白も除く
        let spaced = format!("{} {}", "a".repeat(39), "b".repeat(10));
        assert_eq!(
            suggested_name(&spaced, "無題"),
            format!("{}.txt", "a".repeat(39))
        );
        // 1文字が 25 バイトの絵文字
        let family = "👨\u{200d}👩\u{200d}👧\u{200d}👦";
        assert_eq!(
            suggested_name(&family.repeat(100), "無題"),
            format!("{}.txt", family.repeat(8))
        );
    }

    #[test]
    fn reads_utf8_with_or_without_bom() {
        assert_eq!(decode("あ\nい".as_bytes()).unwrap(), "あ\nい");
        assert_eq!(decode(b"\xEF\xBB\xBFabc").unwrap(), "abc");
    }

    #[test]
    fn refuses_other_encodings() {
        // Shift_JIS の「あ」
        assert_eq!(
            decode(b"\x82\xA0").unwrap_err(),
            error_codes::FILE_NOT_UTF8.to_string()
        );
        // BOM の付いた UTF-16 も読まない
        assert!(decode(b"\xFF\xFEa\x00").is_err());
    }

    #[test]
    fn turns_line_endings_into_lf() {
        assert_eq!(decode(b"a\r\nb\rc\n").unwrap(), "a\nb\nc\n");
    }

    #[test]
    fn writes_utf8_with_the_line_endings_of_the_os() {
        let expected: &[u8] = if cfg!(windows) { b"a\r\nb" } else { b"a\nb" };
        assert_eq!(encode("a\nb"), expected);
    }
}
