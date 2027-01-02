//! 画面の文言。中身は PC 版と同じ表（crates/core/src/messages.rs）にあり、ここではスマホ版で使うものを、Swift から引ける名前にする。
//! `Text` としないのは、SwiftUI の `Text` と重なるため

use std::collections::HashMap;

use mawok_core::messages::Msg;

use crate::types::Lang;

macro_rules! texts {
    ($($name:ident => $msg:ident,)*) => {
        /// スマホ版の画面で使う文言
        #[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
        pub enum Wording { $($name),* }

        impl Wording {
            fn message(self) -> Msg {
                match self { $(Self::$name => Msg::$msg),* }
            }
        }
    };
}

texts! {
    Copy => PhoneCopy,
    Copied => PhoneCopied,
    CopiedButton => PhoneCopiedButton,
    Guidance => PhoneGuidance,
    TextBox => DraftLabel,
    Cancel => CommonCancel,
    Close => CommonClose,
    Delete => PhoneDelete,
    Menu => DraftMenu,
    New => DraftNew,
    Open => DraftOpen,
    Save => DraftSave,
    OpenFailed => DraftOpenFailed,
    SaveFailed => DraftSaveFailed,
    NotUtf8 => DraftFileNotUtf8,
    Saved => DraftSaved,
    Untitled => DraftSaveUntitled,
    Settings => PhoneSettings,
    Manual => DraftMenuManual,
    History => HistoryList,
    HistoryOlder => SettingsKeyHistoryOlder,
    HistoryNewer => SettingsKeyHistoryNewer,
    HistoryFilter => HistorySearch,
    HistoryPinned => HistoryPinned,
    HistoryNewest => PhoneHistoryNewest,
    HistoryEmpty => HistoryEmpty,
    HistoryNoMatch => HistoryNoMatch,
    Pin => DraftPin,
    Unpin => PhoneUnpin,
    PinsFull => DraftPinsFull,
    Yesterday => PhoneYesterday,
    Snippets => DraftSnippets,
    SnippetsFilter => SnippetsSearch,
    SnippetsEmpty => PhoneSnippetsEmpty,
    SnippetsNoMatch => SnippetsNoMatch,
    SnippetsRegister => SnippetsRegisterDraft,
    SnippetsRegisterSelection => SnippetsRegisterSelection,
    SnippetsRegisterNamed => SnippetsRegisterDraftNamed,
    SnippetsRegisterSelectionNamed => SnippetsRegisterSelectionNamed,
    SnippetRegistered => DraftSnippetRegistered,
    SnippetAlreadyRegistered => DraftSnippetAlreadyRegistered,
    SnippetRegisterFailed => DraftSnippetRegisterFailed,
    SnippetName => SettingsSnippetsName,
    SnippetBody => SettingsSnippetsBody,
    Add => SettingsSnippetsAdd,
    Enabled => PhoneEnabled,
    RowEmpty => SettingsRowEmpty,
    SectionCopy => SettingsCategoryCopy,
    Punctuation => SettingsCharWidthPunctuation,
    Alphabet => SettingsCharWidthAlphabet,
    Digit => SettingsCharWidthDigit,
    Space => SettingsCharWidthSpace,
    Symbol => SettingsCharWidthSymbol,
    Katakana => SettingsCharWidthKatakana,
    WidthKeep => SettingsCharWidthKeep,
    WidthFull => SettingsCharWidthFull,
    WidthHalf => SettingsCharWidthHalf,
    TrimTrailing => SettingsTrimTrailing,
    Replacements => SettingsReplacements,
    ReplacementsEmpty => PhoneReplacementsEmpty,
    ReplacementFrom => SettingsReplacementsFrom,
    ReplacementTo => SettingsReplacementsTo,
    SectionClipboard => PhoneSectionClipboard,
    KeepClipboard => PhoneKeepClipboard,
    KeepClipboardDescription => PhoneKeepClipboardDescription,
    HistorySize => SettingsDraftHistorySize,
    HistorySizeBelowPinned => SettingsHistorySizePinnedError,
    ClearHistory => SettingsDraftHistoryClear,
    ClearHistoryTitle => SettingsDraftHistoryClearTitle,
    ClearHistoryDescription => SettingsDraftHistoryClearDescription,
    ClearHistoryConfirm => SettingsDraftHistoryClearConfirm,
    SectionText => DraftLabel,
    FontSize => PhoneFontSize,
    Font => PhoneFont,
    FontSystem => PhoneFontSystem,
    TextColor => SettingsDraftTextColor,
    TextColorLight => SettingsDraftTextColorLight,
    TextColorDark => SettingsDraftTextColorDark,
    TextColorDefault => PhoneTextColorDefault,
    TextColorCustom => PhoneTextColorCustom,
    InputGuidance => SettingsDraftGuidance,
    ResetToDefault => SettingsDraftGuidanceReset,
    ClearTextAfter => PhoneClearTextAfter,
    ClearTextAfterDescription => PhoneClearTextAfterDescription,
    ClearNever => SettingsClearTextAfterNever,
    Clear30s => SettingsClearTextAfter30s,
    Clear1m => SettingsClearTextAfter1m,
    Clear5m => SettingsClearTextAfter5m,
    Clear15m => SettingsClearTextAfter15m,
    Clear1h => SettingsClearTextAfter1h,
    SectionAppearance => SettingsSectionAppearance,
    Theme => SettingsTheme,
    ThemeSystem => SettingsThemeSystem,
    ThemeLight => SettingsThemeLight,
    ThemeDark => SettingsThemeDark,
    Language => SettingsLanguage,
    LanguageSystem => SettingsLanguageSystem,
    SectionData => PhoneSectionData,
    Export => PhoneExport,
    ExportFailed => PhoneExportFailed,
    Import => PhoneImport,
    ImportTitle => PhoneImportTitle,
    ImportConfirm => PhoneImportConfirm,
    ImportSame => PhoneImportSame,
    ImportHistoryAdds => PhoneImportHistoryAdds,
    ImportHistoryRemoves => PhoneImportHistoryRemoves,
    ImportHistoryRepins => PhoneImportHistoryRepins,
    Imported => PhoneImported,
    ImportFailed => PhoneImportFailed,
    ImportUnreadable => PhoneImportUnreadable,
    About => PhoneAbout,
    Terms => SettingsTerms,
    Privacy => SettingsPrivacy,
    Contact => SettingsContact,
    Licenses => SettingsLicenses,
    LicensesSource => LicensesSource,
    LicensesUnavailable => LicensesUnavailable,
    Version => PhoneVersion,
    SettingsFailed => SettingsFailed,
}

#[uniffi::export]
pub fn wording(key: Wording, lang: Lang) -> String {
    key.message().text(lang).into()
}

/// 文言の `{名前}` を `args` の値で埋める
#[uniffi::export]
pub fn wording_with(key: Wording, lang: Lang, args: HashMap<String, String>) -> String {
    let args: Vec<(&str, &dyn std::fmt::Display)> = args
        .iter()
        .map(|(name, value)| (name.as_str(), value as &dyn std::fmt::Display))
        .collect();
    key.message().fmt(lang, &args)
}
