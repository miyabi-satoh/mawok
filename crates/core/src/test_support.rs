//! テストで共通に使うもの

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::text::Replacement;

/// テストごとの一時フォルダー。落ちたテストでも残さないよう、複製も含めてすべて手放したときにフォルダーごと消す
#[derive(Clone)]
pub struct TempDir(Arc<Folder>);

struct Folder(PathBuf);

impl TempDir {
    /// `name` は、並んで走るほかのテストと重ならないものにする
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mawok-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temporary folder can be made");
        Self(Arc::new(Folder(dir)))
    }

    pub fn path(&self) -> &Path {
        &self.0 .0
    }

    pub fn join(&self, name: impl AsRef<Path>) -> PathBuf {
        self.path().join(name)
    }

    /// 名前が `prefix` で始まるファイルがあるか
    pub fn has_file_starting_with(&self, prefix: &str) -> bool {
        fs::read_dir(self.path())
            .expect("the temporary folder can be listed")
            .filter_map(Result::ok)
            .any(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 置き換え辞書の、オンの1行
pub fn replacement(from: &str, to: &str) -> Replacement {
    Replacement {
        from: from.into(),
        to: to.into(),
        ..Replacement::default()
    }
}

/// 数字と単位・日本語の間に、折り返す普通の空白があるか（ノーブレークスペースにする所）
pub fn has_breakable_unit(text: &str) -> bool {
    const UNITS: [&str; 17] = [
        "秒", "分", "時間", "日", "週", "か月", "年", "件", "回", "文字", "行", "個", "つ", "KB",
        "MB", "GB", "TB",
    ];
    let is_japanese = |c: char| matches!(c, '一'..='龠' | '々' | 'ぁ'..='ん' | 'ァ'..='ヶ');
    text.match_indices(' ').any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + 1..]);
        let unit_follows = UNITS.iter().any(|unit| after.starts_with(unit));
        (before.ends_with(|c: char| c.is_ascii_digit())
            && (unit_follows || after.starts_with(is_japanese)))
            || (before.ends_with('}') && unit_follows)
    })
}
