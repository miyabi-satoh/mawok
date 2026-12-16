//! src/lib/list-filter.ts と対応する。Tauri 版がある間は両方を一緒に変更する。
//! 設定の一覧を語で絞り込む。

use super::row_list::{Row, RowKey};
use std::collections::HashSet;

/// 設定の一覧（置き換え辞書・定型文）に絞り込みの欄を出す件数。少ないうちは見渡せるので出さない。
pub const FILTER_MIN_ROWS: usize = 6;

/// 絞り込みの欄を出すか。語が残っている間は、件数が減っても出し続ける（消すと絞り込みを解けなくなるため）。
pub fn shows_filter(count: usize, query: &str) -> bool {
    count >= FILTER_MIN_ROWS || !query.is_empty()
}

/// 絞り込みの語を、どれかの文字列がそのまま含むか（部分一致）。英字の大文字と小文字は区別しない。
/// 語の前後の空白は除き、空の語なら絞り込まない。文字が飛び飛びでも当たるあいまい一致は、日本語だと関係ない候補が残りやすいので採らない。
pub fn matches_filter(query: &str, texts: &[&str]) -> bool {
    let needle = query.trim().to_ascii_lowercase();
    needle.is_empty()
        || texts
            .iter()
            .any(|text| text.to_ascii_lowercase().contains(&needle))
}

/// 設定の一覧で、絞り込みに当たった行の key。語が空（空白だけ）なら None（絞り込まない）。
pub fn matched_keys<T>(
    rows: &[Row<T>],
    query: &str,
    texts: impl Fn(&T) -> Vec<String>,
) -> Option<HashSet<RowKey>> {
    if query.trim().is_empty() {
        return None;
    }
    Some(
        rows.iter()
            .filter(|row| {
                let values = texts(&row.item);
                matches_filter(
                    query,
                    &values.iter().map(String::as_str).collect::<Vec<_>>(),
                )
            })
            .map(|row| row.key)
            .collect(),
    )
}

/// 当たった行だけを、並びのまま返す。keys が None（絞り込んでいない）ならすべて。
pub fn shown_rows<'a, T>(rows: &'a [Row<T>], keys: Option<&HashSet<RowKey>>) -> Vec<&'a Row<T>> {
    rows.iter()
        .filter(|row| keys.is_none_or(|keys| keys.contains(&row.key)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_any_text_case_insensitively_for_ascii() {
        assert!(matches_filter("GIT", &["確認", "git status"]));
        assert!(!matches_filter("diff", &["確認", "git status"]));
    }

    #[test]
    fn does_not_fold_non_ascii_letters() {
        assert!(!matches_filter("ｇｉｔ", &["Ｇｉｔ"]));
    }

    #[test]
    fn trims_query_and_empty_query_does_not_filter() {
        assert!(matches_filter(" git ", &["git status"]));
        assert!(matches_filter("  ", &["git status"]));
    }

    #[test]
    fn whitespace_query_shows_all_rows() {
        let rows = vec![
            Row {
                key: 0,
                item: "確認",
            },
            Row {
                key: 1,
                item: "git status",
            },
        ];
        let keys = matched_keys(&rows, " ", |text| vec![text.to_string()]);
        assert_eq!(keys, None);
        assert_eq!(
            shown_rows(&rows, keys.as_ref()),
            rows.iter().collect::<Vec<_>>()
        );
    }

    #[test]
    fn shows_matching_rows_in_order() {
        let rows = vec![
            Row {
                key: 0,
                item: "確認",
            },
            Row {
                key: 1,
                item: "git status",
            },
        ];
        let keys = matched_keys(&rows, "git", |text| vec![text.to_string()]);
        assert_eq!(shown_rows(&rows, keys.as_ref()), vec![&rows[1]]);
    }

    #[test]
    fn shows_filter_from_six_rows_or_while_query_remains() {
        assert!(!shows_filter(5, ""));
        assert!(shows_filter(6, ""));
        assert!(shows_filter(0, "git"));
    }
}
