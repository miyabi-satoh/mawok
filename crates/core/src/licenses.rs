//! 第三者のソフトウェアの一覧（`scripts/license-display.mjs` が作る形）を読む。アプリがビルドのときに埋め込む（docs/third-party-licenses.md）

use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
pub struct LicenseText {
    pub name: String,
    pub text: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LicensePackage {
    pub name: String,
    pub versions: Vec<String>,
    pub license: String,
    pub repository: Option<String>,
    /// `LicenseList::texts` の添え字
    pub texts: Vec<usize>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LicenseList {
    pub texts: Vec<LicenseText>,
    /// 名前の順
    pub packages: Vec<LicensePackage>,
}

/// 一覧を読む。無い・読めないときは `None`（画面は読めないと出す）
pub fn parse(data: &str) -> Option<LicenseList> {
    if data.trim().is_empty() {
        return None;
    }
    serde_json::from_str(data)
        .inspect_err(|error| log::warn!("couldn't read the license list: {error}"))
        .ok()
}
