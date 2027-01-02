//! アプリに入る、ほかの人のソフトウェアとライセンスの一覧（docs/third-party-licenses.md）

use mawok_core::licenses::{self, LicenseList};

/// `just licenses-mobile` が作った一覧。作らずにビルドしたら空
const DATA: &str = include_str!(concat!(env!("OUT_DIR"), "/third-party-licenses.json"));

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LicensePackage {
    pub name: String,
    pub version: String,
    pub license: String,
    pub repository: Option<String>,
    /// 条文
    pub texts: Vec<String>,
}

/// 名前の順の一覧。読めなければ空
#[uniffi::export]
pub fn licenses() -> Vec<LicensePackage> {
    parse(DATA)
}

fn parse(data: &str) -> Vec<LicensePackage> {
    let Some(LicenseList { texts, packages }) = licenses::parse(data) else {
        return Vec::new();
    };
    packages
        .into_iter()
        .map(|package| LicensePackage {
            name: package.name,
            version: package.versions.join(", "),
            license: package.license,
            repository: package.repository,
            texts: package
                .texts
                .iter()
                .filter_map(|index| texts.get(*index))
                .map(|text| text.text.clone())
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_the_texts_under_each_package() {
        let data = r#"{
            "texts": [{"id": "MIT", "name": "MIT License", "text": "A"}, {"id": "ISC", "name": "ISC License", "text": "B"}],
            "packages": [{"name": "x", "versions": ["1.0.0", "2.0.0"], "license": "MIT AND ISC", "repository": null, "texts": [1, 0]}]
        }"#;
        assert_eq!(
            parse(data),
            [LicensePackage {
                name: "x".into(),
                version: "1.0.0, 2.0.0".into(),
                license: "MIT AND ISC".into(),
                repository: None,
                texts: vec!["B".into(), "A".into()],
            }]
        );
    }
}
