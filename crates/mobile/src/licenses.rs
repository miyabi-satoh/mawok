//! アプリに入る、ほかの人のソフトウェアとライセンスの一覧（docs/third-party-licenses.md）

use serde::Deserialize;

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

#[derive(Deserialize)]
struct Display {
    texts: Vec<LicenseText>,
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct LicenseText {
    text: String,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    versions: Vec<String>,
    license: String,
    repository: Option<String>,
    /// `Display::texts` の添え字
    texts: Vec<usize>,
}

/// 名前の順の一覧。読めなければ空
#[uniffi::export]
pub fn licenses() -> Vec<LicensePackage> {
    parse(DATA).unwrap_or_else(|error| {
        log::warn!("couldn't read the license list: {error}");
        Vec::new()
    })
}

fn parse(data: &str) -> Result<Vec<LicensePackage>, serde_json::Error> {
    let display: Display = serde_json::from_str(data)?;
    Ok(display
        .packages
        .into_iter()
        .map(|package| LicensePackage {
            name: package.name,
            version: package.versions.join(", "),
            license: package.license,
            repository: package.repository,
            texts: package
                .texts
                .iter()
                .filter_map(|index| display.texts.get(*index))
                .map(|text| text.text.clone())
                .collect(),
        })
        .collect())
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
            parse(data).unwrap(),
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
