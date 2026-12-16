//! 画面の枠組みに触れない、テキストウィンドウと設定画面のルール。

/// バックアップの変更の表示。
pub mod backup_changes;

/// 文字色の既定値。
pub mod color;

/// エラーの表示。
pub mod errors;

/// フォントと文字の大きさ。
pub mod font;

/// 入力欄の案内。
pub mod guidance;

/// 履歴の操作と検索。
pub mod history;

/// キー入力とキーの表示。
pub mod keys;

/// 一覧の絞り込み。
pub mod list_filter;

/// マニュアルの書き分けと目次。
pub mod manual;

/// 置き換えの表示。
pub mod replacement_preview;

/// 設定の一覧の編集。
pub mod row_list;

/// 定型文の一覧。
pub mod snippets;
