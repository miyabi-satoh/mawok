// アプリの識別子は crates/app/src/lib.rs の値に合わせる。

/** 設定や履歴のフォルダー名になる、アプリの識別子 */
export const APP_IDENTIFIER = 'com.amiiby.mawok';
// 自動の確認は、常用の Mawok と設定・履歴・ログの置き場を分けて起動する (crates/core/src/profile.rs)。
// 常用の置き場で動くと、利用者の設定を書き換えるうえ、置き場を同期しているほかのデバイスへもテストの設定が届くため
export const PROFILE_ENV = 'MAWOK_PROFILE';
export const PROFILE = 'e2e';
/** プロファイルを分けて起動したときの、設定や履歴のフォルダー名 */
export const PROFILE_IDENTIFIER = `${APP_IDENTIFIER}.${PROFILE}`;

/** 下書きウィンドウのタイトル */
export const DRAFT_TITLE = 'Mawok';
// crates/app/src/draft.rs の window_min_size の写し
/** 下書きウィンドウの最小の大きさ (中身の大きさ、論理ピクセル) */
export const DRAFT_MIN_SIZE = { width: 480, height: 300 };

// crates/app/src/windows.rs の SETTINGS_MIN_SIZE の写し (中身の大きさ、論理ピクセル)
export const SETTINGS_MIN_SIZE = { width: 560, height: 400 };

// crates/core/src/i18n.rs の settings_title の写し。表示言語で変わるので、日本語で起動して使う
export const SETTINGS_TITLE = '設定';
// 表示言語を決めずに起動したときに、どちらの言語でも見分けるための一覧
export const SETTINGS_TITLES = [SETTINGS_TITLE, 'Settings'];

// crates/core/src/i18n.rs の licenses_title の写し。設定ウィンドウのタイトルと同じく表示言語で変わる
export const LICENSES_TITLE = '第三者のソフトウェア';
// crates/core/src/i18n.rs の manual の写し。メニューの項目と同じ文言
export const MANUAL_TITLE = '使い方';

// crates/core/src/i18n.rs の、トレイ (メニューバー) のメニューの項目の写し (日本語)
export const TRAY_MENU_JA = {
	toggleDraft: 'テキストウィンドウを表示／非表示',
	settings: '設定…',
	manual: MANUAL_TITLE,
	quit: '終了'
};
