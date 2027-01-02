//! アプリの側とやり取りする値

use mawok_core::{
    config::{self, Config},
    i18n, text,
};

pub type Language = config::Language;
pub type Theme = config::Theme;
pub type ClearTextAfter = config::ClearTextAfter;
pub type PunctuationStyle = text::PunctuationStyle;
pub type WidthStyle = text::WidthStyle;
pub type KatakanaWidth = text::KatakanaWidth;
pub type Replacement = text::Replacement;
pub type Snippet = config::Snippet;
pub type Lang = i18n::Lang;

#[uniffi::remote(Enum)]
pub enum Language {
    System,
    Ja,
    En,
}

#[uniffi::remote(Enum)]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[uniffi::remote(Enum)]
pub enum ClearTextAfter {
    Never,
    Seconds30,
    Minutes1,
    Minutes5,
    Minutes15,
    Hours1,
}

#[uniffi::remote(Enum)]
pub enum PunctuationStyle {
    Keep,
    Kutouten,
    Comma,
}

#[uniffi::remote(Enum)]
pub enum WidthStyle {
    Keep,
    Full,
    Half,
}

#[uniffi::remote(Enum)]
pub enum KatakanaWidth {
    Keep,
    Full,
}

#[uniffi::remote(Enum)]
pub enum Lang {
    Ja,
    En,
}

#[uniffi::remote(Record)]
pub struct Replacement {
    pub from: String,
    pub to: String,
    pub enabled: bool,
}

#[uniffi::remote(Record)]
pub struct Snippet {
    pub name: String,
    pub body: String,
    pub enabled: bool,
}

/// スマホ版の画面に出す設定。PC 版だけの項目は持たず、ファイルにある値をそのまま残す
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Settings {
    pub punctuation: PunctuationStyle,
    pub alphabet: WidthStyle,
    pub digit: WidthStyle,
    pub space: WidthStyle,
    pub symbol: WidthStyle,
    pub katakana: KatakanaWidth,
    pub trim_trailing_whitespace: bool,
    pub replacements: Vec<Replacement>,
    pub snippets: Vec<Snippet>,
    pub keep_clipboard_on_device: bool,
    pub history_size: u16,
    pub text_font_size: u16,
    /// フォントの名前をカンマで区切ったもの。空なら OS 標準
    pub text_font_family: String,
    /// 小文字の #rrggbb。空なら標準の文字色
    pub text_color_light: String,
    pub text_color_dark: String,
    /// None なら既定の案内、空文字なら出さない
    pub guidance: Option<String>,
    pub clear_text_after: ClearTextAfter,
    pub theme: Theme,
    pub language: Language,
}

impl Settings {
    pub(crate) fn of(config: &Config) -> Self {
        Self {
            punctuation: config.punctuation_style,
            alphabet: config.char_widths.alphabet,
            digit: config.char_widths.digit,
            space: config.char_widths.space,
            symbol: config.char_widths.symbol,
            katakana: config.char_widths.katakana,
            trim_trailing_whitespace: config.trim_trailing_whitespace,
            replacements: config.replacements.clone(),
            snippets: config.snippets.clone(),
            keep_clipboard_on_device: config.keep_clipboard_on_device,
            history_size: config.text_history_size,
            text_font_size: config.text_font_size,
            text_font_family: config.text_font_family.clone(),
            text_color_light: config.text_color_light.clone(),
            text_color_dark: config.text_color_dark.clone(),
            guidance: config.input_guidance.clone(),
            clear_text_after: config.clear_text_after,
            theme: config.theme,
            language: config.language,
        }
    }

    /// 画面の値を `config` に入れた設定。色として読めない値と、範囲の外の文字の大きさは、受け付ける形に直す
    pub(crate) fn applied_to(self, config: &Config) -> Config {
        Config {
            punctuation_style: self.punctuation,
            char_widths: text::CharWidths {
                alphabet: self.alphabet,
                digit: self.digit,
                space: self.space,
                symbol: self.symbol,
                katakana: self.katakana,
            },
            trim_trailing_whitespace: self.trim_trailing_whitespace,
            replacements: self.replacements,
            snippets: self.snippets,
            keep_clipboard_on_device: self.keep_clipboard_on_device,
            text_history_size: self.history_size,
            text_font_size: config::clamp_draft_font_size(self.text_font_size),
            text_font_family: self.text_font_family,
            text_color_light: config::normalize_text_color(&self.text_color_light)
                .unwrap_or_default(),
            text_color_dark: config::normalize_text_color(&self.text_color_dark)
                .unwrap_or_default(),
            input_guidance: self.guidance,
            clear_text_after: self.clear_text_after,
            theme: self.theme,
            language: self.language,
            ..config.clone()
        }
    }
}

/// 文字の大きさの範囲と、標準の文字色と、案内の色
#[derive(Debug, Clone, uniffi::Record)]
pub struct DraftDefaults {
    pub min_font_size: u16,
    pub max_font_size: u16,
    pub text_color_light: String,
    pub text_color_dark: String,
    pub guidance_color_light: String,
    pub guidance_color_dark: String,
}

#[uniffi::export]
pub fn draft_defaults() -> DraftDefaults {
    use mawok_core::ui::color;
    DraftDefaults {
        min_font_size: config::MIN_DRAFT_FONT_SIZE,
        max_font_size: config::MAX_DRAFT_FONT_SIZE,
        text_color_light: color::DEFAULT_TEXT_COLOR_LIGHT.into(),
        text_color_dark: color::DEFAULT_TEXT_COLOR_DARK.into(),
        guidance_color_light: color::GUIDANCE_COLOR_LIGHT.into(),
        guidance_color_dark: color::GUIDANCE_COLOR_DARK.into(),
    }
}

/// フォントの設定に書いてある名前。総称ファミリー（`monospace` など）は OS の書体に当てず、読み飛ばす
#[uniffi::export]
pub fn font_names(setting: String) -> Vec<String> {
    use mawok_core::ui::font::{FontFamily, font_families};
    font_families(&setting)
        .into_iter()
        .filter_map(|family| match family {
            FontFamily::Named(name) => Some(name),
            _ => None,
        })
        .collect()
}

/// 設定の表示言語と、OS の言語（`ja-JP` など）から決める、画面の言語
#[uniffi::export]
pub fn resolve_language(setting: Language, system: String) -> Lang {
    Lang::resolve(setting, Lang::from_locale(&system))
}

/// 定型文の一覧の1行
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SnippetRow {
    /// 設定の並びでの位置
    pub index: u32,
    pub label: String,
    pub preview: String,
    pub body: String,
}

/// 履歴の一覧の1行
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct HistoryRow {
    /// 本文から決まる番号。行を見分けるのと、選んだ行を渡すのに使う
    pub id: u64,
    pub title: String,
    /// 見出しの次の行。絞り込みの語が見出しに無ければ、当たった行。なければ空
    pub preview: String,
    pub pinned: bool,
    /// 覚えた時刻。UNIX のミリ秒
    pub at: u64,
}

/// 履歴をたどるボタンの状態
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct Browsing {
    pub can_go_older: bool,
    pub can_go_newer: bool,
}

/// コピーすると置き換わる範囲。位置は UTF-16 の数（NSString と同じ）
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReplacementMatch {
    pub start: u32,
    pub len: u32,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Error)]
pub enum MawokError {
    /// UTF-8 のテキストでない
    NotUtf8,
    /// 履歴の件数が、ピン留めの数（`pinned`）より小さい
    HistorySizeBelowPinned { pinned: u32 },
    /// 読み書きに失敗した。理由はログに残す
    Io,
    /// インポートするファイルを読めない
    UnreadableImport,
}

impl std::fmt::Display for MawokError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for MawokError {}

/// 失敗の理由をログに残して、画面に返す形にする
pub(crate) fn io_error<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> MawokError + '_ {
    move |error| {
        log::warn!("{what}: {error}");
        MawokError::Io
    }
}
