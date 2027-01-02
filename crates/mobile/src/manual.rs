//! スマホ版の使い方（docs/manual/phone/）を、画面が並べる節と段落に分ける

use crate::types::Lang;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Manual {
    pub sections: Vec<ManualSection>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ManualSection {
    pub title: String,
    pub blocks: Vec<ManualBlock>,
}

/// 文の中の太字などは Markdown のまま渡す（画面が描く）
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum ManualBlock {
    Paragraph {
        text: String,
    },
    /// 箇条書きの1つ
    Bullet {
        text: String,
    },
    /// 番号付きの手順の1つ
    Step {
        number: u32,
        text: String,
    },
}

#[uniffi::export]
pub fn manual(lang: Lang) -> Manual {
    parse(match lang {
        Lang::Ja => include_str!("../../../docs/manual/phone/ja.md"),
        Lang::En => include_str!("../../../docs/manual/phone/en.md"),
    })
}

/// 使うのは、見出し2・1行の段落・`- ` の箇条書き・`1. ` の手順だけ。見出し1は画面の題に使うので落とす
fn parse(markdown: &str) -> Manual {
    let mut sections: Vec<ManualSection> = Vec::new();
    for line in markdown.lines().map(str::trim_end) {
        if line.is_empty() || line.starts_with("# ") {
            continue;
        }
        if let Some(title) = line.strip_prefix("## ") {
            sections.push(ManualSection {
                title: title.into(),
                blocks: Vec::new(),
            });
        } else if let Some(section) = sections.last_mut() {
            section.blocks.push(block(line));
        }
    }
    Manual { sections }
}

fn block(line: &str) -> ManualBlock {
    if let Some(text) = line.strip_prefix("- ") {
        return ManualBlock::Bullet { text: text.into() };
    }
    if let Some((number, text)) = line.split_once(". ")
        && let Ok(number) = number.parse()
    {
        return ManualBlock::Step {
            number,
            text: text.into(),
        };
    }
    ManualBlock::Paragraph { text: line.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_sections_and_blocks() {
        let manual = parse("# 題\n\n## 一\n\n文。\n\n1. 押します。\n- **太字**: 説明\n\n## 二\n");
        assert_eq!(
            manual.sections,
            [
                ManualSection {
                    title: "一".into(),
                    blocks: vec![
                        ManualBlock::Paragraph {
                            text: "文。".into()
                        },
                        ManualBlock::Step {
                            number: 1,
                            text: "押します。".into()
                        },
                        ManualBlock::Bullet {
                            text: "**太字**: 説明".into()
                        },
                    ],
                },
                ManualSection {
                    title: "二".into(),
                    blocks: vec![],
                },
            ]
        );
    }

    /// 画面が描けない書き方（表・コードのブロック・字下げ・見出し3）が入っていないことと、2つの言語の形が揃っていること
    #[test]
    fn both_languages_have_the_same_shape() {
        let shape = |lang| -> Vec<Vec<std::mem::Discriminant<ManualBlock>>> {
            manual(lang)
                .sections
                .iter()
                .map(|section| section.blocks.iter().map(std::mem::discriminant).collect())
                .collect()
        };
        assert!(shape(Lang::Ja).len() > 3);
        assert_eq!(shape(Lang::Ja), shape(Lang::En));
        for lang in [Lang::Ja, Lang::En] {
            for block in manual(lang).sections.iter().flat_map(|s| &s.blocks) {
                let (ManualBlock::Paragraph { text }
                | ManualBlock::Bullet { text }
                | ManualBlock::Step { text, .. }) = block;
                assert!(!text.starts_with(['#', '|', ' ', '`', ':']), "{text}");
            }
        }
    }

    #[test]
    fn japanese_manual_keeps_numbers_and_units_together() {
        for line in include_str!("../../../docs/manual/phone/ja.md").lines() {
            assert!(
                !mawok_core::test_support::has_breakable_unit(line),
                "{line}"
            );
        }
    }
}
