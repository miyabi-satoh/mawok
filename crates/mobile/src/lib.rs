//! スマホ版のアプリ（mobile/ios）から、PC 版と同じロジック（crates/core）を呼ぶ口。UniFFI で包む。
//! 画面の部品と OS の機能（クリップボード・ファイルの選択など）だけをアプリの側に置き、結果が PC 版と食い違わないようにする。

mod app;
mod licenses;
mod links;
mod logging;
mod manual;
mod texts;
mod transfer;
mod types;

pub use app::{Mawok, file_contents, snippet_label, snippet_preview, suggested_name};
pub use licenses::{LicensePackage, licenses};
pub use links::{Links, links};
pub use logging::{LogSink, start_logging};
pub use manual::{Manual, ManualBlock, ManualSection, manual};
pub use texts::{Wording, wording, wording_with};
pub use transfer::{ImportChanges, ImportFile};
pub use types::*;

uniffi::setup_scaffolding!();
