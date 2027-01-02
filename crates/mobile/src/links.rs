//! 設定から開く Web のページ

use mawok_core::links;

#[derive(Debug, Clone, uniffi::Record)]
pub struct Links {
    pub terms: String,
    pub privacy: String,
    pub contact: String,
}

#[uniffi::export]
pub fn links() -> Links {
    Links {
        terms: links::TERMS.into(),
        privacy: links::PRIVACY.into(),
        contact: links::CONTACT.into(),
    }
}
