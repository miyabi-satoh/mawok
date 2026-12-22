//! 画面に返すエラーの符号。

/// 一部の設定をバックアップから戻せなかった（OS がホットキーを登録できない など）
pub const BACKUP_RESTORE_PARTIAL: &str = "backup.restore_partial";
/// 設定のファイルが読めない（手で書きかけ・形が合わない）ので、画面からの変更を書けなかった。直すまでは書かない
pub const SETTINGS_FILE_UNREADABLE: &str = "settings.file_unreadable";
/// 設定のファイルを今は読み出せない（クラウドストレージがまだ落としていない など）ので、設定を書けなかった・置き場を替えなかった。
/// 読めるようになったら書ける
pub const SETTINGS_FILE_NOT_READ: &str = "settings.file_not_read";
/// 選んだ置き場のフォルダーが無いので、設定を書けなかった。現れたら書ける
pub const SETTINGS_FOLDER_UNAVAILABLE: &str = "settings.folder_unavailable";
/// macOS のサンドボックスが設定のファイルの symlink の先を読ませないので、設定を書けなかった・置き場を替えなかった。
/// 許可されたら書ける
pub const SETTINGS_ACCESS_DENIED: &str = "settings.access_denied";
/// キーを割り当てられない理由（`draft_keys::Rejection::code`）
pub const KEYS_INVALID: &str = "keys.invalid";
pub const KEYS_EDITING: &str = "keys.editing";
pub const KEYS_FONT_SIZE: &str = "keys.font_size";
pub const KEYS_HOTKEY: &str = "keys.hotkey";
/// ほかのアクションで使っているキー。後ろにそのアクションの画面での名前が付く
pub const KEYS_ACTION_PREFIX: &str = "keys.action.";
/// テキストウィンドウで開いたファイルが、UTF-8のテキストではない
pub const FILE_NOT_UTF8: &str = "file.not_utf8";

/// ピン留めの件数より小さい履歴の件数。末尾に必要な件数を付ける
pub const HISTORY_SIZE_BELOW_PINNED: &str = "history.size_below_pinned.";
