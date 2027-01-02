//! 画面の文言の表。日本語と英語を1つのキーに並べ、表示言語（`i18n::Lang`）で引く（rencon の `messages!` の形）。
//!
//! 言語が欠けると、マクロの形が合わずにビルドが落ちる。
//! 文言の差し込みは名前で書く（`{copy}`）。`Msg::fmt` が名前で埋める。

use std::fmt::Display;

use crate::i18n::Lang;

macro_rules! messages {
    ($($key:ident = $id:literal => $ja:literal, $en:literal;)*) => {
        /// 画面の文言のキー
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Msg { $($key),* }

        impl Msg {
            /// すべてのキー
            pub const ALL: &'static [Msg] = &[$(Msg::$key),*];

            /// 文言の ID
            pub fn id(self) -> &'static str {
                match self { $(Msg::$key => $id),* }
            }

            /// `lang` での文言。差し込む所は `{名前}` のまま
            pub fn text(self, lang: Lang) -> &'static str {
                match (self, lang) {
                    $((Msg::$key, Lang::Ja) => $ja, (Msg::$key, Lang::En) => $en,)*
                }
            }
        }
    };
}

impl Msg {
    /// `lang` での文言の `{名前}` を、`args` の同じ名前の値で埋める。`args` に無い名前はそのまま残す。
    /// このクレートのテストでは、名前の過不足を落とす（埋め忘れた文が画面に出るため）。ほかのクレートのテストからは見ない
    pub fn fmt(self, lang: Lang, args: &[(&str, &dyn Display)]) -> String {
        let text = self.text(lang);
        if cfg!(test) {
            let mut wanted = placeholders(text);
            wanted.sort_unstable();
            // 同じ名前を2回差し込む文もある
            wanted.dedup();
            let mut given: Vec<&str> = args.iter().map(|(name, _)| *name).collect();
            given.sort_unstable();
            assert_eq!(wanted, given, "{self:?} in {lang:?}");
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find('{') {
            out.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            let Some(end) = after.find('}') else {
                out.push_str(&rest[start..]);
                return out;
            };
            let name = &after[..end];
            match args.iter().find(|(arg, _)| *arg == name) {
                Some((_, value)) => out.push_str(&value.to_string()),
                None => out.push_str(&rest[start..start + end + 2]),
            }
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        out
    }
}

/// 文言の中の `{名前}` の名前。出てきた順
fn placeholders(text: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else { break };
        names.push(&after[..end]);
        rest = &after[end + 1..];
    }
    names
}

messages! {
    CommonCancel = "common_cancel" => "キャンセル", "Cancel";
    CommonClose = "common_close" => "閉じる", "Close";
    DraftLabel = "draft_label" => "テキスト", "Text";
    CopyFailed = "copy_failed" => "クリップボードにコピーできませんでした。", "Couldn't copy to the clipboard.";
    DraftCopy = "draft_copy" => "コピーして閉じる", "Copy and close";
    DraftSnippets = "draft_snippets" => "定型文", "Snippets";
    DraftSnippetsHint = "draft_snippets_hint" => "定型文を挿入", "Insert a snippet";
    DraftMenu = "draft_menu" => "メニュー", "Menu";
    DraftMenuSettings = "draft_menu_settings" => "設定...", "Settings...";
    DraftMenuManual = "draft_menu_manual" => "使い方", "User guide";
    DraftMenuQuit = "draft_menu_quit" => "Mawok を終了", "Quit Mawok";
    DraftHistoryOlder = "draft_history_older" => "前", "Previous";
    DraftHistoryOlderHint = "draft_history_older_hint" => "前にコピーしたテキストを表示 (入力欄の先頭で ↑)", "Show earlier text you copied (↑ at the start of the text box)";
    DraftHistoryNewer = "draft_history_newer" => "次", "Next";
    DraftHistoryNewerHint = "draft_history_newer_hint" => "新しい方のテキストに戻る (入力欄の末尾で ↓)", "Go back to newer text (↓ at the end of the text box)";
    DraftHistorySearch = "draft_history_search" => "履歴を検索", "Search history";
    DraftDeleteFromHistory = "draft_delete_from_history" => "履歴から削除", "Delete from history";
    DraftNew = "draft_new" => "新規", "New";
    DraftOpen = "draft_open" => "開く...", "Open...";
    DraftSave = "draft_save" => "保存...", "Save...";
    DraftGuidanceWrite = "draft_guidance_write" => "ここに書いて {copy} を押すと、コピーして閉じます。", "Write here and press {copy} to copy it and close.";
    DraftGuidanceWriteNoCopy = "draft_guidance_write_no_copy" => "ここに書いて「コピーして閉じる」を押します。", "Write here and click “Copy and close”.";
    DraftGuidanceSummon = "draft_guidance_summon" => "{hotkey} でいつでも呼び出せます。", "Bring this back anytime with {hotkey}.";
    DraftGuidanceHotkeyUnavailable = "draft_guidance_hotkey_unavailable" => "ホットキー ({hotkey}) を登録できません。設定の「キー操作」で別のキーにします。", "Couldn't register the hotkey ({hotkey}). Choose a different key under “Keyboard shortcuts” in Settings.";
    DraftGuidanceChange = "draft_guidance_change" => "この案内は設定 ({settings}) で変えたり消したりできます。", "Change or remove this hint in Settings ({settings}).";
    DraftGuidanceChangeNoSettings = "draft_guidance_change_no_settings" => "この案内は設定で変えたり消したりできます。", "Change or remove this hint in Settings.";
    SettingsCategoryGeneral = "settings_category_general" => "一般", "General";
    SettingsCategoryDraft = "settings_category_draft" => "テキストの見た目", "Text appearance";
    SettingsCategoryCopy = "settings_category_copy" => "コピーの整え", "Copy cleanup";
    SettingsCategorySnippets = "settings_category_snippets" => "定型文", "Snippets";
    SettingsCategoryAbout = "settings_category_about" => "このアプリについて", "About";
    SettingsSectionStartup = "settings_section_startup" => "起動", "Startup";
    SettingsSectionDraftWindow = "settings_section_draft_window" => "テキストウィンドウ", "Text window";
    SettingsSectionAppearance = "settings_section_appearance" => "表示", "Appearance";
    SettingsAutostart = "settings_autostart" => "ログイン時に起動", "Launch at login";
    SettingsAutostartFailed = "settings_autostart_failed" => "ログイン時の起動を設定できません。", "Couldn't set up launch at login.";
    SettingsAutostartFailedReason = "settings_autostart_failed_reason" => "ログイン時の起動を設定できません。{reason}", "Couldn't set up launch at login. {reason}";
    SettingsDraftAlwaysOnTop = "settings_draft_always_on_top" => "常に最前面に表示", "Always on top";
    SettingsHideDraftOnBlur = "settings_hide_draft_on_blur" => "ほかのアプリに移ったら非表示にする", "Hide when you switch apps";
    SettingsDraftButtons = "settings_draft_buttons" => "ボタンを表示", "Show buttons";
    SettingsDraftOpacity = "settings_draft_opacity" => "背景の不透明度", "Background opacity";
    SettingsDraftDisplay = "settings_draft_display" => "表示するディスプレイ", "Display";
    SettingsDraftDisplayLast = "settings_draft_display_last" => "前回と同じ", "Same as last time";
    SettingsDraftDisplayPointer = "settings_draft_display_pointer" => "マウスの位置", "Where the mouse is";
    SettingsClearTextAfter = "settings_clear_text_after" => "非表示後に入力をクリア", "Clear text box after hiding";
    SettingsClearTextAfterNever = "settings_clear_text_after_never" => "しない", "Never";
    SettingsClearTextAfter30s = "settings_clear_text_after_30s" => "30\u{a0}秒後", "After 30 seconds";
    SettingsClearTextAfter1m = "settings_clear_text_after_1m" => "1\u{a0}分後", "After 1 minute";
    SettingsClearTextAfter5m = "settings_clear_text_after_5m" => "5\u{a0}分後", "After 5 minutes";
    SettingsClearTextAfter15m = "settings_clear_text_after_15m" => "15\u{a0}分後", "After 15 minutes";
    SettingsClearTextAfter1h = "settings_clear_text_after_1h" => "1\u{a0}時間後", "After 1 hour";
    SettingsDraftHistorySize = "settings_draft_history_size" => "履歴の件数", "History size";
    SettingsDraftHistoryClear = "settings_draft_history_clear" => "履歴を削除...", "Clear history...";
    SettingsDraftHistoryClearTitle = "settings_draft_history_clear_title" => "履歴を削除しますか？", "Clear history?";
    SettingsDraftHistoryClearDescription = "settings_draft_history_clear_description" => "履歴が消えます。ピン留めした履歴は残ります。元には戻せません。", "History will be deleted, except pinned history. This can't be undone.";
    SettingsDraftHistoryClearConfirm = "settings_draft_history_clear_confirm" => "削除", "Clear";
    SettingsLanguage = "settings_language" => "表示言語", "Language";
    SettingsLanguageSystem = "settings_language_system" => "システム", "System";
    SettingsTheme = "settings_theme" => "テーマ", "Theme";
    SettingsThemeSystem = "settings_theme_system" => "システム", "System";
    SettingsThemeLight = "settings_theme_light" => "ライト", "Light";
    SettingsThemeDark = "settings_theme_dark" => "ダーク", "Dark";
    SettingsHotkey = "settings_hotkey" => "ホットキー", "Hotkey";
    SettingsHotkeyRecording = "settings_hotkey_recording" => "キーを押してください", "Press a key combination";
    SettingsHotkeyRecordingDescription = "settings_hotkey_recording_description" => "修飾キーと組み合わせて押します。反応しないキーは、ほかのアプリが使っています。Esc でやめます。", "Include a modifier key. If a key doesn't respond, another app is using it. Press Esc to cancel.";
    SettingsHotkeyUnavailable = "settings_hotkey_unavailable" => "{keys} を登録できません。ホットキーは {current} のままです。", "Couldn't register {keys}. The hotkey is still {current}.";
    SettingsHotkeyUnregistered = "settings_hotkey_unregistered" => "{keys} を登録できません。", "Couldn't register {keys}.";
    SettingsHotkeyByDesktop = "settings_hotkey_by_desktop" => "このデスクトップでは、Mawok からホットキーを登録できません。デスクトップのキーボードの設定で、次のコマンドにキーを割り当ててください。", "On this desktop, Mawok can't register a hotkey. Assign a key to the following command in your desktop's keyboard settings.";
    SettingsHotkeyConfigureDesktop = "settings_hotkey_configure_desktop" => "変更...", "Change...";
    SettingsHotkeyChangeInDesktop = "settings_hotkey_change_in_desktop" => "デスクトップの設定で変えられます。", "You can change it in your desktop's settings.";
    SettingsTrimTrailing = "settings_trim_trailing" => "末尾の空白文字を取り除く", "Trim trailing whitespace";
    SettingsExcludeHistory = "settings_exclude_history" => "クリップボードの履歴に残さない", "Keep out of clipboard history";
    SettingsExcludeHistoryDescription = "settings_exclude_history_description" => "Mawok でコピーしたテキストを、クリップボードの履歴から貼り直せなくなります。", "Text copied from Mawok can't be pasted again from clipboard history.";
    SettingsCharWidth = "settings_char_width" => "文字を揃える", "Unify characters";
    SettingsCharWidthPunctuation = "settings_char_width_punctuation" => "句読点", "Punctuation";
    SettingsCharWidthAlphabet = "settings_char_width_alphabet" => "英字", "Letters";
    SettingsCharWidthDigit = "settings_char_width_digit" => "数字", "Digits";
    SettingsCharWidthSpace = "settings_char_width_space" => "空白", "Spaces";
    SettingsCharWidthSymbol = "settings_char_width_symbol" => "記号", "Symbols";
    SettingsCharWidthKatakana = "settings_char_width_katakana" => "カタカナ", "Katakana";
    SettingsCharWidthKeep = "settings_char_width_keep" => "揃えない", "Leave as is";
    SettingsCharWidthFull = "settings_char_width_full" => "全角", "Full-width";
    SettingsCharWidthHalf = "settings_char_width_half" => "半角", "Half-width";
    SettingsDraftFont = "settings_draft_font" => "テキストのフォント", "Text font";
    SettingsDraftFontSize = "settings_draft_font_size" => "文字の大きさ (px)", "Font size (px)";
    SettingsDraftFontDescription = "settings_draft_font_description" => "カンマ区切りで複数書けます。", "List several fonts separated by commas.";
    SettingsDraftTextColor = "settings_draft_text_color" => "文字色", "Text color";
    SettingsDraftTextColorLight = "settings_draft_text_color_light" => "ライト", "Light";
    SettingsDraftTextColorDark = "settings_draft_text_color_dark" => "ダーク", "Dark";
    SettingsDraftTextColorPickLight = "settings_draft_text_color_pick_light" => "ライトの文字色を選ぶ", "Pick the light text color";
    SettingsDraftTextColorPickDark = "settings_draft_text_color_pick_dark" => "ダークの文字色を選ぶ", "Pick the dark text color";
    SettingsDraftTextColorInvalid = "settings_draft_text_color_invalid" => "{value} は色として読めません。#rrggbb の形で書いてください。", "Couldn't read {value} as a color. Use the #rrggbb form.";
    SettingsDraftGuidance = "settings_draft_guidance" => "入力欄の案内", "Input hint";
    SettingsDraftGuidanceReset = "settings_draft_guidance_reset" => "既定に戻す", "Reset to default";
    SettingsReplacements = "settings_replacements" => "置き換え辞書", "Replacements";
    SettingsReplacementsAdd = "settings_replacements_add" => "追加", "Add";
    SettingsReplacementsFrom = "settings_replacements_from" => "置き換える前の文字列", "Text to replace";
    SettingsReplacementsTo = "settings_replacements_to" => "置き換えた後の文字列", "Replace with";
    SettingsReplacementsEnabled = "settings_replacements_enabled" => "「{from}」を使う", "Use “{from}”";
    SettingsReplacementsEnabledUnnamed = "settings_replacements_enabled_unnamed" => "この行を使う", "Use this row";
    SettingsReplacementsRemove = "settings_replacements_remove" => "「{from}」を削除", "Remove “{from}”";
    SettingsReplacementsRemoveUnnamed = "settings_replacements_remove_unnamed" => "この行を削除", "Remove this row";
    SettingsModified = "settings_modified" => "既定の値から変更しています", "Changed from the default";
    SettingsSnippetsAdd = "settings_snippets_add" => "追加", "Add";
    SettingsSnippetsName = "settings_snippets_name" => "定型文の名前", "Snippet name";
    SettingsSnippetsBody = "settings_snippets_body" => "定型文の本文", "Snippet text";
    SettingsReorderUp = "settings_reorder_up" => "上へ移動", "Move up";
    SettingsReorderDown = "settings_reorder_down" => "下へ移動", "Move down";
    SettingsReorderTop = "settings_reorder_top" => "先頭へ移動", "Move to top";
    SettingsReorderBottom = "settings_reorder_bottom" => "末尾へ移動", "Move to bottom";
    SettingsRowMenu = "settings_row_menu" => "「{name}」の操作", "Options for “{name}”";
    SettingsRowMenuUnnamed = "settings_row_menu_unnamed" => "この行の操作", "Options for this row";
    SettingsRowRemove = "settings_row_remove" => "削除", "Remove";
    SettingsReorderDrag = "settings_reorder_drag" => "ドラッグして並べ替え", "Drag to reorder";
    SnippetsSearch = "snippets_search" => "定型文を絞り込む", "Filter snippets";
    SnippetsList = "snippets_list" => "定型文", "Snippets";
    SnippetsEmpty = "snippets_empty" => "定型文はまだありません。設定 ({settings}) の「定型文」で登録できます。", "No snippets yet. Add them under Snippets in Settings ({settings}).";
    SnippetsNoMatch = "snippets_no_match" => "一致する定型文はありません。", "No matching snippets.";
    HistoryList = "history_list" => "履歴", "History";
    HistorySearch = "history_search" => "履歴を絞り込む", "Filter history";
    HistoryEmpty = "history_empty" => "履歴はまだありません。", "No history yet.";
    HistoryNoMatch = "history_no_match" => "一致する履歴はありません。", "No matching history.";
    SettingsRevealMacos = "settings_reveal_macos" => "Finder で表示", "Show in Finder";
    SettingsRevealWindows = "settings_reveal_windows" => "エクスプローラーで表示", "Show in File Explorer";
    SettingsRevealLinux = "settings_reveal_linux" => "ファイルマネージャーで表示", "Show in File Manager";
    SettingsBackup = "settings_backup" => "設定のバックアップ", "Settings backup";
    SettingsBackupNow = "settings_backup_now" => "今すぐバックアップ", "Back up now";
    SettingsBackupRestoreOpen = "settings_backup_restore_open" => "バックアップから戻す...", "Restore from backup...";
    SettingsBackupDone = "settings_backup_done" => "バックアップしました。", "Backed up the settings.";
    SettingsBackupUnchanged = "settings_backup_unchanged" => "今の設定は、もうバックアップしてあります。", "The current settings are already backed up.";
    BackupRestoreTitle = "backup_restore_title" => "バックアップから戻す", "Restore from backup";
    BackupRestoreDescription = "backup_restore_description" => "戻す前に、今の設定もバックアップします。", "Your current settings are backed up before restoring.";
    BackupRestoreEmpty = "backup_restore_empty" => "バックアップはまだありません。", "There are no backups yet.";
    BackupRestoreSame = "backup_restore_same" => "今の設定と同じです。", "Same as the current settings.";
    BackupRestoreChanges = "backup_restore_changes" => "変わるもの: {names}", "Changes: {names}";
    BackupRestoreRemoves = "backup_restore_removes" => "消えるもの: {names}", "Removes: {names}";
    BackupRestoreBringsBack = "backup_restore_brings_back" => "戻るもの: {names}", "Brings back: {names}";
    BackupRestoreMore = "backup_restore_more" => "ほか {count}\u{a0}件", "{count} more";
    BackupRestoreConfirm = "backup_restore_confirm" => "この設定に戻す", "Restore these settings";
    BackupRestored = "backup_restored" => "戻しました。戻す前の設定は、いちばん上にバックアップしてあります。", "Restored. The settings from before are backed up at the top.";
    BackupRestorePartial = "backup_restore_partial" => "一部の設定を戻せませんでした。", "Some settings couldn't be restored.";
    BackupLabelSub = "backup_label_sub" => "{group} ({item})", "{group} ({item})";
    BackupRowReplacement = "backup_row_replacement" => "置き換え辞書「{name}」", "Replacement “{name}”";
    BackupRowSnippet = "backup_row_snippet" => "定型文「{name}」", "Snippet “{name}”";
    BackupOrder = "backup_order" => "{name}の並び", "Order of {name}";
    SettingsVersion = "settings_version" => "Version {version}", "Version {version}";
    SettingsAppNameMacos = "settings_app_name_macos" => "Mawok for macOS", "Mawok for macOS";
    SettingsAppNameWindows = "settings_app_name_windows" => "Mawok for Windows", "Mawok for Windows";
    SettingsAppNameLinux = "settings_app_name_linux" => "Mawok for Linux", "Mawok for Linux";
    SettingsAppCatchphrase = "settings_app_catchphrase" => "貼り付ける前に書くためのアプリ", "A place to write before you paste";
    SettingsTerms = "settings_terms" => "利用規約", "Terms of Use";
    SettingsPrivacy = "settings_privacy" => "プライバシーポリシー", "Privacy Policy";
    SettingsContact = "settings_contact" => "問い合わせ", "Contact";
    SettingsLog = "settings_log" => "ログ", "Log";
    SettingsRevealLogMacos = "settings_reveal_log_macos" => "ログを Finder で表示", "Show log in Finder";
    SettingsRevealLogWindows = "settings_reveal_log_windows" => "ログをエクスプローラーで表示", "Show log in File Explorer";
    SettingsRevealLogLinux = "settings_reveal_log_linux" => "ログをファイルマネージャーで表示", "Show log in File Manager";
    SettingsManual = "settings_manual" => "使い方", "User guide";
    SettingsManualShow = "settings_manual_show" => "使い方を表示", "Show user guide";
    ManualContents = "manual_contents" => "目次", "Contents";
    ManualTable = "manual_table" => "表", "Table";
    SettingsLicenses = "settings_licenses" => "第三者のソフトウェア", "Third-party software";
    SettingsLicensesShow = "settings_licenses_show" => "ライセンスを表示", "Show licenses";
    LicensesTitle = "licenses_title" => "第三者のソフトウェア", "Third-party software";
    LicensesSource = "licenses_source" => "ソース", "Source";
    LicensesOpenFailed = "licenses_open_failed" => "ページを開けませんでした。", "Couldn't open the page.";
    LicensesUnavailable = "licenses_unavailable" => "一覧を読み込めませんでした。", "Couldn't load the list.";
    SettingsFailed = "settings_failed" => "設定を変更できませんでした。", "Couldn't change the setting.";
    HistoryPinned = "history_pinned" => "ピン留め", "Pinned";
    SettingsSelectValue = "settings_select_value" => "{label}、{value}", "{label}, {value}";
    KeyHint = "key_hint" => "{label} ({keys})", "{label} ({keys})";
    DraftHistoryOlderHintKey = "draft_history_older_hint_key" => "前にコピーしたテキストを表示 ({keys}、入力欄の先頭で ↑)", "Show earlier text you copied ({keys}, or ↑ at the start of the text box)";
    DraftHistoryNewerHintKey = "draft_history_newer_hint_key" => "新しい方のテキストに戻る ({keys}、入力欄の末尾で ↓)", "Go back to newer text ({keys}, or ↓ at the end of the text box)";
    SnippetsEmptyNoKey = "snippets_empty_no_key" => "定型文はまだありません。設定の「定型文」で登録できます。", "No snippets yet. Add them under Snippets in Settings.";
    SettingsCategoryKeys = "settings_category_keys" => "キー操作", "Keyboard shortcuts";
    SettingsKeysRecordingDescription = "settings_keys_recording_description" => "修飾キーと組み合わせて押します。Esc でやめます。", "Include a modifier key. Press Esc to cancel.";
    SettingsKeyCopy = "settings_key_copy" => "コピーして閉じる", "Copy and close";
    SettingsKeySettings = "settings_key_settings" => "設定を開く", "Open Settings";
    SettingsKeySnippets = "settings_key_snippets" => "定型文の一覧を開く", "Open the snippet list";
    SettingsKeyHistoryOlder = "settings_key_historyOlder" => "前の履歴", "Previous in history";
    SettingsKeyHistoryNewer = "settings_key_historyNewer" => "次の履歴", "Next in history";
    SettingsKeyHistorySearch = "settings_key_historySearch" => "履歴を検索", "Search history";
    SettingsKeyDelete = "settings_key_delete" => "履歴から削除", "Delete from history";
    SettingsKeyNew = "settings_key_new" => "新規", "New";
    SettingsKeyOpen = "settings_key_open" => "ファイルを開く", "Open a file";
    SettingsKeySave = "settings_key_save" => "ファイルに保存", "Save to a file";
    SettingsKeyNone = "settings_key_none" => "なし", "None";
    SettingsKeyChange = "settings_key_change" => "「{action}」のキーを変更 (今は {key})", "Change the key for “{action}” (now {key})";
    SettingsKeyResetAction = "settings_key_reset_action" => "既定に戻す", "Reset to default";
    SettingsKeyClearAction = "settings_key_clear_action" => "割り当てを解除", "Remove";
    SettingsKeyUsedByAction = "settings_key_used_by_action" => "{keys} は「{action}」で使っています。", "{keys} is already used for “{action}”.";
    SettingsKeyUnsupported = "settings_key_unsupported" => "このキーは使えません。", "This key can't be used.";
    SettingsKeyUsedByHotkey = "settings_key_used_by_hotkey" => "{keys} はホットキーで使っています。", "{keys} is already used as the hotkey.";
    SettingsKeyEditing = "settings_key_editing" => "{keys} は入力欄の編集 (コピーや貼り付け、カーソルの移動など) で使うキーなので、割り当てられません。", "{keys} is used for editing text (copy, paste, moving the cursor, and so on), so it can't be assigned.";
    SettingsKeyFontSize = "settings_key_font_size" => "{keys} は文字の大きさを変えるキーなので、割り当てられません。", "{keys} is used to change the text size, so it can't be assigned.";
    DraftFontSmaller = "draft_font_smaller" => "文字を小さく", "Smaller text";
    DraftFontLarger = "draft_font_larger" => "文字を大きく", "Larger text";
    DraftFontReset = "draft_font_reset" => "文字の大きさを戻す", "Reset text size";
    SettingsKeyInvalid = "settings_key_invalid" => "{keys} は割り当てられません。", "{keys} can't be assigned.";
    SettingsHotkeyChangeLabel = "settings_hotkey_change_label" => "ホットキーを変更 (今は {key})", "Change the hotkey (now {key})";
    SettingsSnippetsFilter = "settings_snippets_filter" => "定型文を絞り込む", "Filter snippets";
    SettingsReplacementsFilter = "settings_replacements_filter" => "置き換え辞書を絞り込む", "Filter replacements";
    SettingsFilterNoMatch = "settings_filter_no_match" => "一致するものはありません。", "No matches.";
    SettingsRowEmpty = "settings_row_empty" => "(未入力)", "(Empty)";
    SettingsSnippetsEnabled = "settings_snippets_enabled" => "「{name}」を使う", "Use “{name}”";
    SettingsSnippetsEnabledUnnamed = "settings_snippets_enabled_unnamed" => "この定型文を使う", "Use this snippet";
    DraftReplacementPreviewRemoved = "draft_replacement_preview_removed" => "(取り除かれます)", "(will be removed)";
    SnippetsRegisterDraft = "snippets_register_draft" => "テキストを定型文に登録", "Save the text as a snippet";
    SnippetsRegisterSelection = "snippets_register_selection" => "選択範囲を定型文に登録", "Save the selection as a snippet";
    SnippetsRegisterDraftNamed = "snippets_register_draft_named" => "テキストを「{name}」として定型文に登録", "Save the text as snippet “{name}”";
    SnippetsRegisterSelectionNamed = "snippets_register_selection_named" => "選択範囲を「{name}」として定型文に登録", "Save the selection as snippet “{name}”";
    DraftSnippetRegistered = "draft_snippet_registered" => "定型文に登録しました。", "Saved as a snippet.";
    DraftSnippetAlreadyRegistered = "draft_snippet_already_registered" => "同じ本文の定型文がすでにあります。", "A snippet with the same text already exists.";
    DraftSnippetRegisterFailed = "draft_snippet_register_failed" => "定型文を登録できませんでした", "Couldn't save the snippet";
    DraftSaveUntitled = "draft_save_untitled" => "無題", "Untitled";
    DraftSaved = "draft_saved" => "「{name}」に保存しました。", "Saved to “{name}”.";
    DraftOpenFailed = "draft_open_failed" => "ファイルを開けませんでした", "Couldn't open the file";
    DraftSaveFailed = "draft_save_failed" => "ファイルを保存できませんでした", "Couldn't save the file";
    DraftFileNotUtf8 = "draft_file_not_utf8" => "UTF-8\u{a0}のテキストファイルではありません。", "The file isn't UTF-8 text.";
    SettingsFolder = "settings_folder" => "設定の保存先", "Settings folder";
    SettingsFolderChange = "settings_folder_change" => "変更...", "Change...";
    SettingsFolderReset = "settings_folder_reset" => "既定に戻す", "Reset to default";
    SettingsFolderRevealMacos = "settings_folder_reveal_macos" => "設定の保存先を Finder で表示", "Show settings folder in Finder";
    SettingsFolderRevealWindows = "settings_folder_reveal_windows" => "設定の保存先をエクスプローラーで表示", "Show settings folder in File Explorer";
    SettingsFolderRevealLinux = "settings_folder_reveal_linux" => "設定の保存先をファイルマネージャーで表示", "Show settings folder in File Manager";
    SettingsFolderHasSettingsTitle = "settings_folder_has_settings_title" => "このフォルダーには設定があります", "This folder already has settings";
    SettingsFolderHasSettingsDescription = "settings_folder_has_settings_description" => "このデバイスの設定で上書きすると、このフォルダーにある設定は消えます。", "If you overwrite them with this device's settings, the settings in this folder will be lost.";
    SettingsFolderUseExisting = "settings_folder_use_existing" => "このフォルダーの設定を使う", "Use settings in this folder";
    SettingsFolderOverwrite = "settings_folder_overwrite" => "このデバイスの設定で上書き", "Overwrite with this device's settings";
    SettingsFolderUnreadable = "settings_folder_unreadable" => "このフォルダーにある設定のファイルを読めないため、変更できませんでした。", "Couldn't change the folder because a settings file in it can't be read.";
    SettingsFolderLinkMissing = "settings_folder_link_missing" => "このフォルダーか、中にある設定のファイルの symlink の先が見つからないため、変更できませんでした。", "Couldn't change the folder because it, or a settings file in it, is a symlink to a missing location.";
    SettingsFileUnreadable = "settings_file_unreadable" => "設定のファイルを読めないため、保存できませんでした。", "Couldn't save because a settings file can't be read.";
    SettingsFolderAccessNeeded = "settings_folder_access_needed" => "{path} を読む許可がありません。", "Mawok doesn't have permission to read {path}.";
    SettingsFolderDirMissing = "settings_folder_dir_missing" => "設定の保存先が見つかりません。", "Couldn't find the settings folder.";
    SettingsFolderMissing = "settings_folder_missing" => "{path} が見つかりません。", "Couldn't find {path}.";
    SettingsFileUnreadableNotice = "settings_file_unreadable_notice" => "設定のファイル {files} を読めません。", "Couldn't read the settings file {files}.";
    SettingsFileNotReadNotice = "settings_file_not_read_notice" => "設定のファイル {files} をまだ読み込めません。読み込めるようになると、すぐに読み直します。", "Can't load the settings file {files} yet. Mawok will load it as soon as it can.";
    SettingsFileNotRead = "settings_file_not_read" => "設定のファイルをまだ読み込めないため、保存できませんでした。", "Couldn't save because a settings file can't be loaded yet.";
    SettingsFolderNotRead = "settings_folder_not_read" => "このフォルダーにある設定のファイルをまだ読み込めないため、変更できませんでした。少し待ってから選び直してください。", "Couldn't change the folder because a settings file in it can't be loaded yet. Wait a moment, then choose it again.";
    SettingsFolderGrantAccess = "settings_folder_grant_access" => "アクセスを許可...", "Allow access...";
    SettingsFolderAccessDenied = "settings_folder_access_denied" => "このフォルダーにある symlink の先を読む許可が無いため、変更できませんでした。", "Couldn't change the folder because Mawok doesn't have permission to read where a symlink in it points to.";
    SettingsAccessDenied = "settings_access_denied" => "設定を読む許可が無いため、保存できませんでした。", "Couldn't save because Mawok doesn't have permission to read the settings.";
    SettingsFolderUnavailable = "settings_folder_unavailable" => "設定の保存先が見つからないため、保存できませんでした。", "Couldn't save because the settings folder isn't available.";
    DraftPin = "draft_pin" => "ピン留め", "Pin";
    DraftPinsFull = "draft_pins_full" => "ピン留めできるのは、履歴の件数と同じ {count}\u{a0}件までです。", "You can pin up to {count} items, the history size.";
    SettingsHistorySizePinnedError = "settings_history_size_pinned_error" => "ピン留めした履歴が {count}\u{a0}件あるので、{count}\u{a0}件以上にしてください。", "{count} items are pinned. Enter {count} or more.";
    SettingsKeyPin = "settings_key_pin" => "ピン留め", "Pin";
    // スマホ版だけの文言
    PhoneCopy = "phone_copy" => "コピー", "Copy";
    PhoneCopied = "phone_copied" => "コピーしました", "Copied";
    PhoneCopiedButton = "phone_copied_button" => "コピー済み", "Copied";
    PhoneGuidance = "phone_guidance" => "ここに書いて「コピー」を押すと、ほかのアプリに貼り付けられます。", "Write here and tap “Copy” to paste it into another app.";
    PhoneSettings = "phone_settings" => "設定", "Settings";
    PhoneHistoryNewest = "phone_history_newest" => "新しい順", "Newest first";
    PhoneUnpin = "phone_unpin" => "ピン留めを外す", "Unpin";
    PhoneDelete = "phone_delete" => "削除", "Delete";
    PhoneYesterday = "phone_yesterday" => "昨日", "Yesterday";
    PhoneSectionClipboard = "phone_section_clipboard" => "クリップボード", "Clipboard";
    PhoneKeepClipboard = "phone_keep_clipboard" => "ほかのデバイスに渡さない", "Keep on this device";
    PhoneKeepClipboardDescription = "phone_keep_clipboard_description" => "オンにすると、Mawok でコピーしたテキストを Mac や iPad で貼り付けられなくなります。", "When this is on, text copied from Mawok can't be pasted on your Mac or iPad.";
    PhoneFontSize = "phone_font_size" => "文字の大きさ", "Text size";
    PhoneFont = "phone_font" => "フォント", "Font";
    PhoneFontSystem = "phone_font_system" => "システム", "System";
    PhoneTextColorDefault = "phone_text_color_default" => "標準", "Default";
    PhoneTextColorCustom = "phone_text_color_custom" => "カスタム", "Custom";
    PhoneClearTextAfter = "phone_clear_text_after" => "入力の自動クリア", "Auto-clear text";
    PhoneClearTextAfterDescription = "phone_clear_text_after_description" => "Mawok を離れてから選んだ時間がたつと、入力欄を空にします。", "The text box is cleared once you've been away from Mawok for the time you choose.";
    PhoneSectionData = "phone_section_data" => "データ", "Data";
    PhoneExport = "phone_export" => "エクスポート...", "Export...";
    PhoneExportFailed = "phone_export_failed" => "エクスポートできませんでした", "Couldn't export";
    PhoneImport = "phone_import" => "インポート...", "Import...";
    PhoneImportTitle = "phone_import_title" => "インポートしますか？", "Import this file?";
    PhoneImportConfirm = "phone_import_confirm" => "インポート", "Import";
    PhoneImportSame = "phone_import_same" => "今の設定と履歴から変わるものはありません。", "Nothing in your settings or history will change.";
    PhoneImportHistoryAdds = "phone_import_history_adds" => "増える履歴: {count}\u{a0}件", "New history items: {count}";
    PhoneImportHistoryRemoves = "phone_import_history_removes" => "消える履歴: {count}\u{a0}件", "Removed history items: {count}";
    PhoneImportHistoryRepins = "phone_import_history_repins" => "ピン留めが変わる履歴: {count}\u{a0}件", "History items with changed pins: {count}";
    PhoneImported = "phone_imported" => "インポートしました", "Imported";
    PhoneImportFailed = "phone_import_failed" => "インポートできませんでした", "Couldn't import";
    PhoneImportUnreadable = "phone_import_unreadable" => "ファイルを読み込めませんでした。設定と履歴は変わっていません。", "Couldn't read the file. Your settings and history haven't changed.";
    PhoneAbout = "phone_about" => "このアプリについて", "About";
    PhoneVersion = "phone_version" => "バージョン", "Version";
    PhoneReplacementsEmpty = "phone_replacements_empty" => "置き換え辞書はまだありません。", "No replacements yet.";
    PhoneSnippetsEmpty = "phone_snippets_empty" => "定型文はまだありません。", "No snippets yet.";
    PhoneEnabled = "phone_enabled" => "使う", "Use";
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fills_the_named_holes() {
        assert_eq!(
            Msg::DraftGuidanceWrite.fmt(Lang::Ja, &[("copy", &"⌘Enter")]),
            "ここに書いて ⌘Enter を押すと、コピーして閉じます。"
        );
        assert_eq!(Msg::CommonCancel.fmt(Lang::En, &[]), "Cancel");
        assert_eq!(
            Msg::SettingsHistorySizePinnedError.fmt(Lang::En, &[("count", &3)]),
            "3 items are pinned. Enter 3 or more."
        );
    }

    #[test]
    #[should_panic(expected = "DraftGuidanceWrite")]
    fn a_call_with_the_wrong_names_fails_in_the_tests() {
        let _ = Msg::DraftGuidanceWrite.fmt(Lang::Ja, &[("hotkey", &"x")]);
    }

    /// 数字と単位の間は、そこで折り返さないようノーブレークスペースにする。
    #[test]
    fn no_breakable_space_between_number_and_unit() {
        let breakable: Vec<Msg> = Msg::ALL
            .iter()
            .copied()
            .filter(|msg| crate::test_support::has_breakable_unit(msg.text(Lang::Ja)))
            .collect();
        assert!(breakable.is_empty(), "{breakable:#?}");
    }

    #[test]
    fn both_languages_take_the_same_names() {
        for msg in Msg::ALL {
            let mut ja = placeholders(msg.text(Lang::Ja));
            let mut en = placeholders(msg.text(Lang::En));
            ja.sort_unstable();
            en.sort_unstable();
            assert_eq!(ja, en, "{msg:?}");
        }
    }
}
