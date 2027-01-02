//! 定型文の一覧に出す名前と本文を扱う。

use super::list_filter::matches_filter;
use crate::config::Snippet;

/// 一覧で選ぶ、名前と本文の組。
pub trait NamedText {
    /// 一覧に出す名前。
    fn name(&self) -> &str;
    /// 挿入する本文。
    fn body(&self) -> &str;
}

impl NamedText for Snippet {
    fn name(&self) -> &str {
        &self.name
    }

    fn body(&self) -> &str {
        &self.body
    }
}

/// 新しく足す定型文の1件。有効かは、Snippet の既定と同じにする。
pub fn new_snippet(name: &str, body: &str) -> Snippet {
    Snippet {
        name: name.into(),
        body: body.into(),
        ..Snippet::default()
    }
}

/// 本文の行。改行は LF と CRLF のどちらでもよい。
pub(crate) fn lines(body: &str) -> impl Iterator<Item = &str> {
    body.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}

/// 本文の最初の空でない行。なければ空文字。
pub fn first_line(body: &str) -> &str {
    lines(body)
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
}

/// 一覧に出す見出し。名前が空なら、本文の最初の空でない行を代わりに出す。
pub fn snippet_label<T: NamedText>(item: &T) -> &str {
    if item.name().trim().is_empty() {
        first_line(item.body())
    } else {
        item.name()
    }
}

/// 見出しの下に添える本文の1行目。名前がなく本文の行を見出しにしたときは、同じ行を重ねて出さない。
pub fn snippet_preview<T: NamedText>(item: &T) -> &str {
    if item.name().trim().is_empty() {
        ""
    } else {
        first_line(item.body())
    }
}

/// 一覧に出すか。本文が空のものは差し込むものがないので出さない。打った文字列が名前か本文に含まれるものだけを出す。
pub fn is_listed<T: NamedText>(item: &T, query: &str) -> bool {
    !item.body().is_empty() && matches_filter(query, &[item.name(), item.body()])
}

/// 一覧に出すもの（`is_listed`）を、登録した順のまま残す。
pub fn filter_snippets<'a, T: NamedText>(items: &'a [T], query: &str) -> Vec<&'a T> {
    items
        .iter()
        .filter(|item| is_listed(*item, query))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixtures() -> Vec<Snippet> {
        vec![
            new_snippet(
                "レビュー依頼",
                "次の差分をレビューしてください。\n指摘は重要度の高い順に。",
            ),
            new_snippet("", "\n  \ngit status\ngit diff"),
            new_snippet("空の定型文", ""),
        ]
    }

    #[test]
    fn uses_name_as_label_and_first_line_as_preview() {
        let s = fixtures();
        assert_eq!(snippet_label(&s[0]), "レビュー依頼");
        assert_eq!(snippet_preview(&s[0]), "次の差分をレビューしてください。");
    }

    #[test]
    fn uses_first_nonempty_line_as_label_when_name_is_empty() {
        let s = fixtures();
        assert_eq!(snippet_label(&s[1]), "git status");
        assert_eq!(snippet_preview(&s[1]), "");
    }

    #[test]
    fn treats_whitespace_name_as_empty() {
        assert_eq!(
            snippet_label(&new_snippet("  ", "git status")),
            "git status"
        );
    }

    #[test]
    fn splits_windows_line_endings() {
        assert_eq!(
            snippet_preview(&new_snippet("確認", "1行目\r\n2行目")),
            "1行目"
        );
    }

    #[test]
    fn empty_query_keeps_nonempty_bodies_in_order() {
        let s = fixtures();
        assert_eq!(filter_snippets(&s, ""), vec![&s[0], &s[1]]);
    }

    #[test]
    fn matches_name_or_any_part_of_body() {
        let s = fixtures();
        assert_eq!(filter_snippets(&s, "依頼"), vec![&s[0]]);
        assert_eq!(filter_snippets(&s, "diff"), vec![&s[1]]);
        assert_eq!(filter_snippets(&s, "重要度"), vec![&s[0]]);
    }

    #[test]
    fn excludes_empty_body_even_if_name_matches() {
        assert!(filter_snippets(&fixtures(), "空の").is_empty());
    }

    #[test]
    fn ignores_ascii_case() {
        let s = fixtures();
        assert_eq!(filter_snippets(&s, "GIT"), vec![&s[1]]);
        assert_eq!(
            filter_snippets(&[new_snippet("README", "x")], "readme").len(),
            1
        );
    }

    #[test]
    fn does_not_fold_non_ascii_characters() {
        assert!(filter_snippets(&fixtures(), "ｇｉｔ").is_empty());
    }

    #[test]
    fn trims_query_whitespace() {
        let s = fixtures();
        assert_eq!(filter_snippets(&s, " 依頼 "), vec![&s[0]]);
    }

    #[test]
    fn does_not_use_fuzzy_matching() {
        assert!(filter_snippets(&fixtures(), "レ依").is_empty());
    }

    #[test]
    fn preserves_registration_order_regardless_of_match() {
        let s = vec![
            new_snippet("あとで", "git を使う"),
            new_snippet("git", "先頭で当たる"),
        ];
        assert_eq!(filter_snippets(&s, "git"), vec![&s[0], &s[1]]);
    }
}
