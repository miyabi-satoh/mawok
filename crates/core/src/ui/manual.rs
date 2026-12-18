//! マニュアルの OS ごとの書き分けと目次を扱う。

use crate::draft_keys::Platform;

/// マニュアルの書き分けやリンクの誤り。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualError {
    /// 誤りの行番号。1から数え、閉じていない場合は開始行。
    pub line: usize,
    /// 誤りを知らせる文。
    pub message: String,
}

/// 目次に載せる節（見出し2）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualSection {
    /// 目次から移るための、並びの番号による ID。
    pub id: String,
    /// 見出しの文。
    pub title: String,
    /// GitHub と同じ見出しの #。
    pub slug: String,
}

/// マニュアルの題名と目次。HTML は作らない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualOutline {
    /// 見出しの文。
    pub title: String,
    /// 目次に載せる見出し2の並び。
    pub sections: Vec<ManualSection>,
}

fn error(line: usize, message: String) -> ManualError {
    ManualError { line, message }
}

/// 原典の OS ごとの書き分けから、platform の分だけを残す。アプリの中では開いた OS が分かるので、ほかの OS の書き方を併記しない。
/// 文の中は `{macos:…}{windows:…}{linux:…}`、段落や項目は `::: macos` などと `:::` で囲む。印の行は残さない。
pub fn select_platform(markdown: &str, platform: Platform) -> Result<String, ManualError> {
    let mut lines = Vec::new();
    let mut block: Option<(Platform, usize)> = None;
    for (index, line) in markdown.split('\n').enumerate() {
        let n = index + 1;
        let start = match line {
            "::: macos" => Some(Platform::MacOs),
            "::: windows" => Some(Platform::Windows),
            "::: linux" => Some(Platform::Linux),
            _ => None,
        };
        if let Some(p) = start {
            if let Some((_, first)) = block {
                return Err(error(n,format!("{n} 行目: {first} 行目の OS の書き分けが閉じる前に、次の書き分けが始まっています")));
            }
            block = Some((p, n));
            continue;
        }
        if line == ":::" {
            if block.is_none() {
                return Err(error(
                    n,
                    format!("{n} 行目: 始まっていない OS の書き分けを閉じています"),
                ));
            }
            block = None;
            continue;
        }
        if line.trim_start().starts_with(":::") {
            return Err(error(n,format!("{n} 行目: OS の書き分けの印は、字下げせずに `::: macos`・`::: windows`・`::: linux`・`:::` と書きます")));
        }
        let mut rest = line;
        let mut selected = String::new();
        while let Some(pos) = rest.find("{macos:") {
            selected.push_str(&rest[..pos]);
            let candidate = &rest[pos..];
            let parse = || -> Option<(&str, &str, &str, &str)> {
                let macos = candidate.strip_prefix("{macos:")?;
                let (macos, remaining) = macos.split_once('}')?;
                let remaining = remaining.strip_prefix("{windows:")?;
                let (windows, remaining) = remaining.split_once('}')?;
                let remaining = remaining.strip_prefix("{linux:")?;
                let (linux, remaining) = remaining.split_once('}')?;
                if [macos, windows, linux]
                    .iter()
                    .any(|part| part.contains('{'))
                {
                    return None;
                }
                Some((macos, windows, linux, remaining))
            };
            if let Some((macos, windows, linux, remaining)) = parse() {
                selected.push_str(match platform {
                    Platform::MacOs => macos,
                    Platform::Windows => windows,
                    Platform::Linux => linux,
                });
                rest = remaining;
            } else {
                selected.push_str(candidate);
                rest = "";
                break;
            }
        }
        selected.push_str(rest);
        if ["{macos:", "{windows:", "{linux:"]
            .iter()
            .any(|marker| selected.contains(marker))
        {
            return Err(error(n,format!("{n} 行目: 文の中の OS の書き分けは、`{{macos:…}}{{windows:…}}{{linux:…}}` と3つ続けて書きます")));
        }
        if block.is_none_or(|(p, _)| p == platform) {
            lines.push(selected);
        }
    }
    if let Some((_, n)) = block {
        return Err(error(
            n,
            format!("{n} 行目で始まった OS の書き分けが閉じていません"),
        ));
    }
    Ok(lines.join("\n"))
}

/// GitHub が見出しに振る # と同じ形にする。小文字にし、記号を除き、空白をハイフンにする。
pub fn github_slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter_map(|character| {
            if character.is_alphanumeric() || character == '_' || character == '-' {
                Some(character)
            } else if character.is_whitespace() {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

/// 原典のコードが `Cmd+Enter`・`Option+Cmd+↑ / Option+Cmd+↓` のようにキーだけを書いたものか。
pub fn is_key_combo(code: &str) -> bool {
    !code.is_empty()
        && code.split(" / ").all(|combo| {
            combo.split('+').all(|key| {
                matches!(
                    key,
                    "Cmd"
                        | "Ctrl"
                        | "Shift"
                        | "Option"
                        | "Alt"
                        | "Space"
                        | "Enter"
                        | "Esc"
                        | "Tab"
                        | "↑"
                        | "↓"
                        | "←"
                        | "→"
                        | ","
                ) || (key.len() == 1 && key.as_bytes()[0].is_ascii_uppercase())
                    || (key.len() == 1 && key.as_bytes()[0].is_ascii_digit())
            })
        })
}

/// キーの組み合わせを、組とキーの並びに分ける。キーキャップの HTML は作らない。
pub fn key_combo_keys(code: &str) -> Vec<Vec<String>> {
    code.split(" / ")
        .map(|combo| combo.split('+').map(str::to_string).collect())
        .collect()
}

/// 見出し1を題名、見出し2を番号付きの目次にする。本文の節へのリンクに対応する見出しが無ければエラーにする。
pub fn manual_outline(markdown: &str) -> Result<ManualOutline, ManualError> {
    let mut title = String::new();
    let mut sections = Vec::new();
    let mut fenced = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if let Some(t) = line.strip_prefix("# ") {
            title = t.trim().into();
        } else if let Some(t) = line.strip_prefix("## ") {
            let title = t.trim().to_string();
            sections.push(ManualSection {
                id: format!("section-{}", sections.len() + 1),
                slug: github_slug(&title),
                title,
            });
        }
    }
    fenced = false;
    for (i, line) in markdown.lines().enumerate() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut rest = line;
        while let Some(start) = rest.find("](#") {
            let after = &rest[start + 3..];
            if let Some(end) = after.find(')') {
                let slug = &after[..end];
                if !sections.iter().any(|section| section.slug == slug) {
                    return Err(error(
                        i + 1,
                        format!("節へのリンク #{slug} の先の見出しがありません"),
                    ));
                }
                rest = &after[end + 1..];
            } else {
                break;
            }
        }
    }
    Ok(ManualOutline { title, sections })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn japanese_manual_keeps_numbers_and_units_together() {
        let manual = include_str!("../../../../docs/manual/ja.md");
        let units = [
            "秒", "分", "時間", "日", "週", "か月", "年", "件", "回", "文字", "行", "個", "つ",
            "KB", "MB", "GB", "TB",
        ];
        for (index, line) in manual.lines().enumerate() {
            for (at, _) in line.match_indices(' ') {
                let (before, after) = (&line[..at], &line[at + 1..]);
                let unit = units.iter().any(|unit| after.starts_with(unit));
                let japanese = after.starts_with(
                    |c: char| matches!(c, '一'..='龠' | '々' | 'ぁ'..='ん' | 'ァ'..='ヶ'),
                );
                assert!(
                    !(before.ends_with(|c: char| c.is_ascii_digit()) && (unit || japanese)
                        || before.ends_with('}') && unit),
                    "{}: {line}",
                    index + 1
                );
            }
        }
    }
    #[test]
    fn makes_github_slugs() {
        for (text, slug) in [
            ("Mac で使う", "mac-で使う"),
            ("What is sent and privacy", "what-is-sent-and-privacy"),
            ("Insert a snippet, then copy", "insert-a-snippet-then-copy"),
        ] {
            assert_eq!(github_slug(text), slug);
        }
    }

    #[test]
    fn finds_title_sections_and_links() {
        let m = manual_outline("# 題\n\n## 一つ目\n\n[Mac で使う](#mac-で使う)\n\n## Mac で使う\n")
            .unwrap();
        assert_eq!(m.title, "題");
        assert_eq!(m.sections[1].id, "section-2");
        assert_eq!(m.sections[1].slug, "mac-で使う");
        assert!(manual_outline("## 一つ目\n\n[無い節](#無い節)\n").is_err());
    }

    #[test]
    fn selects_every_manual_for_each_platform() {
        for p in [Platform::MacOs, Platform::Windows, Platform::Linux] {
            let ja = select_platform(include_str!("../../../../docs/manual/ja.md"), p).unwrap();
            let en = select_platform(include_str!("../../../../docs/manual/en.md"), p).unwrap();
            let j = manual_outline(&ja).unwrap();
            let e = manual_outline(&en).unwrap();
            assert!(!j.sections.is_empty());
            assert_eq!(j.sections.len(), e.sections.len());
            assert!(!ja.contains(":::"));
            assert!(!en.contains(":::"));
        }
    }

    #[test]
    fn validates_inline_and_block_markers() {
        for text in [
            "A\n::: macos\nB",
            "A\n:::",
            "::: macos\n::: windows\n:::",
            "1. A\n   ::: windows\n   B\n   :::",
            "::: mac\nA\n:::",
            "A\n{macos:`Cmd+K`}{windows:`Ctrl+K`} を押す",
            "A\n{windows:`Ctrl+K`}{macos:`Cmd+K`}{linux:`Ctrl+K`}",
            "::: macos\n{macos:a}{windows:b}\n:::",
        ] {
            assert!(select_platform(text, Platform::Linux).is_err(), "{text}");
        }
    }

    #[test]
    fn recognizes_key_combinations() {
        for text in ["Cmd+,", "Esc", "Ctrl+Alt+↑ / Ctrl+Alt+↓"] {
            assert!(is_key_combo(text));
        }
        for text in ["~/notes", "git status"] {
            assert!(!is_key_combo(text));
        }
        assert_eq!(key_combo_keys("Cmd+,"), vec![vec!["Cmd", ","]]);
        assert_eq!(key_combo_keys("Esc"), vec![vec!["Esc"]]);
        assert_eq!(
            key_combo_keys("Ctrl+Alt+↑ / Ctrl+Alt+↓"),
            vec![vec!["Ctrl", "Alt", "↑"], vec!["Ctrl", "Alt", "↓"]]
        );
    }

    #[test]
    fn selects_inline_and_block_content_for_each_platform() {
        let source="1. {macos:`Cmd+K`}{windows:`Ctrl+K`}{linux:`Ctrl+K`} を押す\n2. 選ぶ\n::: windows\n3. cmd で動く\n:::\n::: macos\n3. シェルで動く\n:::\n::: linux\n3. sh で動く\n:::\n{macos:}{windows:Windows だけの文。}{linux:}";
        for (p, expected) in [
            (
                Platform::MacOs,
                "1. `Cmd+K` を押す\n2. 選ぶ\n3. シェルで動く\n",
            ),
            (
                Platform::Windows,
                "1. `Ctrl+K` を押す\n2. 選ぶ\n3. cmd で動く\nWindows だけの文。",
            ),
            (
                Platform::Linux,
                "1. `Ctrl+K` を押す\n2. 選ぶ\n3. sh で動く\n",
            ),
        ] {
            assert_eq!(select_platform(source, p).unwrap(), expected);
        }
    }

    #[test]
    fn rejects_unclosed_extra_nested_and_invalid_block_markers() {
        for (source, line) in [
            ("A\n::: macos\nB", 2),
            ("A\n:::", 2),
            ("::: macos\n::: windows\n:::", 2),
            ("1. A\n   ::: windows\n   B\n   :::", 2),
            ("::: mac\nA\n:::", 1),
        ] {
            assert_eq!(
                select_platform(source, Platform::MacOs).unwrap_err().line,
                line
            );
        }
    }

    #[test]
    fn rejects_incomplete_inline_platform_selection() {
        for source in [
            "A\n{macos:`Cmd+K`}{windows:`Ctrl+K`} を押す",
            "A\n{windows:`Ctrl+K`}{macos:`Cmd+K`}{linux:`Ctrl+K`}",
            "::: macos\n{macos:a}{windows:b}\n:::",
        ] {
            assert_eq!(
                select_platform(source, Platform::Linux).unwrap_err().line,
                2
            );
        }
    }

    #[test]
    fn collects_title_and_level_two_headings() {
        let m = manual_outline("# 題\n\n## 一つ目\n\n### 小見出し\n\n## `二つ目`\n").unwrap();
        assert_eq!(m.title, "題");
        assert_eq!(
            m.sections,
            vec![
                ManualSection {
                    id: "section-1".into(),
                    title: "一つ目".into(),
                    slug: "一つ目".into()
                },
                ManualSection {
                    id: "section-2".into(),
                    title: "`二つ目`".into(),
                    slug: "二つ目".into()
                }
            ]
        );
    }

    #[test]
    fn accepts_link_to_later_section() {
        assert!(manual_outline(
            "# 題\n\n## 一つ目\n\n「[Mac で使う](#mac-で使う)」を参照\n\n## Mac で使う\n"
        )
        .is_ok());
    }

    #[test]
    fn rejects_link_to_missing_section() {
        let e = manual_outline("## 一つ目\n\n[無い節](#無い節)\n").unwrap_err();
        assert!(e.message.contains("#無い節"));
    }

    #[test]
    fn selected_manuals_exclude_other_platform_words() {
        for source in [
            include_str!("../../../../docs/manual/ja.md"),
            include_str!("../../../../docs/manual/en.md"),
        ] {
            for (p, words) in [
                (
                    Platform::MacOs,
                    vec![
                        "Ctrl+",
                        "Windows",
                        "システム トレイ",
                        "エクスプローラー",
                        "system tray",
                        "File Explorer",
                        "Linux",
                        "GNOME",
                        "Hyprland",
                        "Wayland",
                        "X11",
                        "AUR",
                    ],
                ),
                (
                    Platform::Windows,
                    vec![
                        "Cmd+",
                        "Option+",
                        "macOS",
                        "メニューバー",
                        "Finder",
                        "キーチェーン",
                        "menu bar",
                        "Keychain",
                        "Linux",
                        "GNOME",
                        "Hyprland",
                        "Wayland",
                        "X11",
                        "AUR",
                    ],
                ),
                (
                    Platform::Linux,
                    vec![
                        "Cmd+",
                        "Option+",
                        "macOS",
                        "Windows",
                        "メニューバー",
                        "システム トレイ",
                        "Finder",
                        "エクスプローラー",
                        "キーチェーン",
                        "menu bar",
                        "File Explorer",
                        "Keychain",
                    ],
                ),
            ] {
                let selected = select_platform(source, p).unwrap();
                for word in words {
                    assert!(!selected.contains(word), "{p:?}: {word}");
                }
                if p != Platform::Linux {
                    for (offset, _) in selected.match_indices("トレイ") {
                        assert!(selected[..offset].ends_with("システム "), "{p:?}: トレイ");
                    }
                    for token in ["apt", "tray"] {
                        for (offset, _) in selected.match_indices(token) {
                            let before = selected[..offset].chars().next_back();
                            let after = selected[offset + token.len()..].chars().next();
                            let word = |c: Option<char>| {
                                c.is_some_and(|character| {
                                    character.is_ascii_alphanumeric() || character == '_'
                                })
                            };
                            if !word(before) && !word(after) {
                                assert!(
                                    token == "tray" && selected[..offset].ends_with("system "),
                                    "{p:?}: {token}"
                                );
                            }
                        }
                    }
                }
                assert!(!selected
                    .lines()
                    .any(|line| line.trim_start().starts_with(":::")));
            }
        }
    }
}
