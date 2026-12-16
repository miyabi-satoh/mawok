//! src/lib/replacement-preview.svelte.ts と対応する。Tauri 版がある間は両方を一緒に変更する。
//! 置き換わる範囲を表示用の区間に分ける。

use crate::text::ReplacementMatch;

/// 置き換わる範囲と置き換わらない範囲。置き換わる範囲だけ置き換え後の文字列を持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewSegment {
    /// 置き換わらない範囲。
    Plain(String),
    /// 置き換わる範囲と置き換え後の文字列。
    Highlighted {
        /// 元のテキスト。
        text: String,
        /// 置き換え後のテキスト。
        to: String,
    },
}

/// 表示用に、テキストをハイライトする範囲・しない範囲の並びに分ける。
/// start・len は Rust 側と同じく Unicode の文字数で数える。非同期の ReplacementPreview は移植しない。
pub fn preview_segments(text: &str, matches: &[ReplacementMatch]) -> Vec<PreviewSegment> {
    let chars: Vec<char> = text.chars().collect();
    let slice = |start: usize, end: usize| -> String {
        chars
            .iter()
            .skip(start)
            .take(end.saturating_sub(start))
            .collect()
    };
    let mut result = Vec::new();
    let mut position = 0;
    for found in matches {
        if found.start > position {
            result.push(PreviewSegment::Plain(slice(position, found.start)));
        }
        let end = found.start.saturating_add(found.len);
        result.push(PreviewSegment::Highlighted {
            text: slice(found.start, end),
            to: found.to.clone(),
        });
        position = end;
    }
    if position < chars.len() {
        result.push(PreviewSegment::Plain(slice(position, chars.len())));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(start: usize, len: usize) -> ReplacementMatch {
        ReplacementMatch {
            start,
            len,
            to: "Node.js".into(),
        }
    }

    fn plain(text: &str) -> PreviewSegment {
        PreviewSegment::Plain(text.into())
    }

    fn highlighted(text: &str) -> PreviewSegment {
        PreviewSegment::Highlighted {
            text: text.into(),
            to: "Node.js".into(),
        }
    }

    #[test]
    fn no_matches_produces_one_plain_segment() {
        assert_eq!(
            preview_segments("高濃度の溶液", &[]),
            vec![plain("高濃度の溶液")]
        );
    }

    #[test]
    fn empty_text_produces_no_segments() {
        assert!(preview_segments("", &[]).is_empty());
    }

    #[test]
    fn highlights_only_matching_range() {
        assert_eq!(
            preview_segments("高濃度の溶液", &[m(1, 2)]),
            vec![plain("高"), highlighted("濃度"), plain("の溶液")]
        );
    }

    #[test]
    fn match_at_start_has_no_leading_plain_segment() {
        assert_eq!(
            preview_segments("濃度の溶液", &[m(0, 2)]),
            vec![highlighted("濃度"), plain("の溶液")]
        );
    }

    #[test]
    fn match_at_end_has_no_trailing_plain_segment() {
        assert_eq!(
            preview_segments("高濃度", &[m(1, 2)]),
            vec![plain("高"), highlighted("濃度")]
        );
    }

    #[test]
    fn multiple_matches_have_separate_segments() {
        assert_eq!(
            preview_segments("濃度と濃度のバージョン", &[m(0, 2), m(3, 2)]),
            vec![
                highlighted("濃度"),
                plain("と"),
                highlighted("濃度"),
                plain("のバージョン")
            ]
        );
    }

    #[test]
    fn positions_count_unicode_code_points() {
        assert_eq!(
            preview_segments("𠮟る濃度", &[m(2, 2)]),
            vec![plain("𠮟る"), highlighted("濃度")]
        );
    }
}
