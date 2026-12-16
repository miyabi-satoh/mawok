import { errorCode, settingsFailure } from '#lib/errors.ts';
import { CONSTANTS, ERROR_CODES } from '#lib/bindings/constants.ts';
import type { DraftAction as GeneratedDraftAction } from '#lib/bindings/DraftAction.ts';
import type { DraftKeys as GeneratedDraftKeys } from '#lib/bindings/DraftKeys.ts';
import type { Platform as GeneratedPlatform } from '#lib/bindings/Platform.ts';
import type { FontSizeChange } from '#lib/font.ts';
import { m } from '#lib/paraglide/messages.js';

/** IME が処理したキーか（変換中の Enter や Esc など）。変換の操作なので、アプリのキーとしては扱わない */
export function isImeKey(event: Pick<KeyboardEvent, 'isComposing' | 'keyCode'>): boolean {
	// IME が処理したキーは keyCode 229 で届く
	return event.isComposing || event.keyCode === 229;
}

/** 修飾キー（Cmd・Ctrl・Alt・Shift）をどれも押していないか */
export function hasNoModifiers(
	event: Pick<KeyboardEvent, 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>
): boolean {
	return !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey;
}

/**
 * 下書きをコピーせずに隠すキーか（Esc）。うっかり押しても書きかけとクリップボードを失わないよう、コピーする操作とは分ける。
 * IME の変換中の Esc は変換の取り消しなので対象外にする
 */
export function isDismissKey(
	event: Pick<KeyboardEvent, 'key' | 'isComposing' | 'keyCode'>
): boolean {
	return event.key === 'Escape' && !isImeKey(event);
}

/**
 * 下書きの入力欄でタブ文字を入れるキーか（修飾キーの無い Tab）。WebView の既定ではフォーカスが入力欄の外へ移り、
 * ボタンは Tab の順から外してあるので、戻る先が無く打てなくなる
 */
export function isTabKey(
	event: Pick<
		KeyboardEvent,
		'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'isComposing' | 'keyCode'
	>
): boolean {
	return event.key === 'Tab' && hasNoModifiers(event) && !isImeKey(event);
}

export type Platform = GeneratedPlatform;

/**
 * 文字の大きさのキー（Cmd（Windows・Linux は Ctrl）と +・=・-・0）か。変えられないキーで、設定の「キー操作」には出さない。
 * ADR: キーの位置（code）でなく打った文字（key）で見る。JIS 配列の「+」は Shift+; で、位置で見ると刻印どおりに効かないため。
 * Shift の有無は問わない（「+」は US では Shift+=）。Alt つきと IME の変換中は受けない
 */
export function fontSizeKeyFor(
	event: Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'isComposing' | 'keyCode'>,
	platform: Platform
): FontSizeChange | null {
	if (isImeKey(event) || event.altKey) return null;
	const command = platform === 'macos' ? event.metaKey : event.ctrlKey;
	const other = platform === 'macos' ? event.ctrlKey : event.metaKey;
	if (!command || other) return null;
	if (event.key === '+' || event.key === '=') return 'larger';
	if (event.key === '-') return 'smaller';
	if (event.key === '0') return 'reset';
	return null;
}

/** 文字の大きさのキーの表示（⌘+・Ctrl++ など）。「+」のキーは無いので、修飾キーの表示に打つ文字を足す */
export function fontSizeKeyLabel(change: FontSizeChange, platform: Platform): string {
	const [command] = keyLabels('CommandOrControl', platform);
	const key = { larger: '+', smaller: '-', reset: '0' }[change];
	return [command, key].join(platform === 'macos' ? '' : '+');
}

/** テキストウィンドウでキーで呼べる操作（Rust 側の draft_keys::DraftAction）。並びは、キーが重なったときに先の操作にキーを残す順 */
export const DRAFT_ACTIONS = CONSTANTS.DRAFT_ACTIONS satisfies readonly GeneratedDraftAction[];

/**
 * 設定画面に並べる順。テキストウィンドウのボタンの並び（上の行の履歴、下の列の左から右）に合わせる。
 * 重なったときの優先の順（DRAFT_ACTIONS）とは別に持つ
 */
export const DRAFT_ACTIONS_IN_SETTINGS = [
	'historyOlder',
	'historyNewer',
	'historySearch',
	'delete',
	'pin',
	'snippets',
	'settings',
	'new',
	'open',
	'save',
	'copy'
] as const satisfies readonly GeneratedDraftAction[];

export type DraftAction = GeneratedDraftAction;

/** 操作ごとのキー。ホットキーと同じ書き方で、空文字は割り当てなし。既定と重なりの決まりは Rust 側（crates/core/src/draft_keys.rs）が持つ */
export type DraftKeys = GeneratedDraftKeys;

/**
 * 押したキーに割り当てた操作。なければ null。
 * IME の変換中は、変換の確定や取り消しを横取りしないよう対象外にする
 */
export function draftActionFor(
	event: Pick<
		KeyboardEvent,
		'code' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'isComposing' | 'keyCode'
	>,
	keys: DraftKeys,
	platform: Platform
): DraftAction | null {
	if (isImeKey(event)) return null;
	const accelerator = toDraftKey(event, platform);
	if (!accelerator) return null;
	return DRAFT_ACTIONS.find((action) => keys[action] === accelerator) ?? null;
}

/**
 * 押したキーを、下書きの操作のキーの書き方にする。ホットキーの書き方と同じだが、テンキーの Enter は Enter とする
 * （Rust 側の draft_keys::normalize と同じ。コピーの Cmd+Enter はテンキーの Enter でも効いていたため）
 */
export function toDraftKey(event: KeyCombo, platform: Platform): string | null {
	return toAccelerator(event, platform)?.replace(/\+NumpadEnter$/, '+Enter') ?? null;
}

/** 設定画面に出す操作の名前 */
export function draftActionLabel(action: DraftAction): string {
	return {
		copy: m.settings_key_copy,
		settings: m.settings_key_settings,
		snippets: m.settings_key_snippets,
		historyOlder: m.settings_key_historyOlder,
		historyNewer: m.settings_key_historyNewer,
		historySearch: m.settings_key_historySearch,
		new: m.settings_key_new,
		delete: m.settings_key_delete,
		pin: m.settings_key_pin,
		open: m.settings_key_open,
		save: m.settings_key_save
	}[action]();
}

/** ボタンの説明に、割り当てたキーを添える。割り当てがなければ説明だけ */
export function keyHint(label: string, key: string, platform: Platform): string {
	return key ? m.key_hint({ label, keys: formatKeys(key, platform) }) : label;
}

/** キーを割り当てられなかった理由の符号か（draft_keys::Rejection::code） */
export function isKeyRejection(error: unknown): boolean {
	const code = errorCode(error);
	return (
		code === ERROR_CODES.KEYS_INVALID ||
		code === ERROR_CODES.KEYS_EDITING ||
		code === ERROR_CODES.KEYS_FONT_SIZE ||
		code === ERROR_CODES.KEYS_HOTKEY ||
		code.startsWith(ERROR_CODES.KEYS_ACTION_PREFIX)
	);
}

/**
 * キーを割り当てられなかった理由を、画面に出す文にする。Rust 側は理由を符号（draft_keys::Rejection::code）で返す。
 * 符号で判別できない失敗は、起きたことだけを出し、原文はログに残す
 */
export function keyRejectionMessage(error: unknown, key: string, platform: Platform): string {
	const code = errorCode(error);
	const keys = formatKeys(key, platform);
	if (code === ERROR_CODES.KEYS_EDITING) return m.settings_key_editing({ keys });
	if (code === ERROR_CODES.KEYS_FONT_SIZE) return m.settings_key_font_size({ keys });
	if (code === ERROR_CODES.KEYS_HOTKEY) return m.settings_key_used_by_hotkey({ keys });
	if (code === ERROR_CODES.KEYS_INVALID) return m.settings_key_invalid({ keys });
	const action = code.startsWith(ERROR_CODES.KEYS_ACTION_PREFIX)
		? code.slice(ERROR_CODES.KEYS_ACTION_PREFIX.length)
		: undefined;
	if (action && (DRAFT_ACTIONS as readonly string[]).includes(action)) {
		return m.settings_key_used_by_action({
			keys,
			action: draftActionLabel(action as DraftAction)
		});
	}
	return settingsFailure(error);
}

/** 記号と矢印のキーは、名前ではなく刻印と同じ見た目にする。記号の位置は配列で変わるが、US 配列の刻印で出す */
const COMMON_LABELS: Record<string, string> = {
	Comma: ',',
	Period: '.',
	Slash: '/',
	Backslash: '\\',
	Semicolon: ';',
	Quote: "'",
	Backquote: '`',
	BracketLeft: '[',
	BracketRight: ']',
	Minus: '-',
	Equal: '=',
	ArrowUp: '↑',
	ArrowDown: '↓',
	ArrowLeft: '←',
	ArrowRight: '→'
};

const LABELS: Record<Platform, Record<string, string>> = {
	macos: {
		...COMMON_LABELS,
		CommandOrControl: '⌘',
		Control: '⌃',
		Alt: '⌥',
		Shift: '⇧',
		Backspace: '⌫'
	},
	windows: {
		...COMMON_LABELS,
		CommandOrControl: 'Ctrl',
		Super: 'Win'
	},
	linux: {
		...COMMON_LABELS,
		CommandOrControl: 'Ctrl',
		Super: 'Super'
	}
};

/**
 * WebView のブラウザーとしてのキー。読み込み直す（F5・Ctrl+R）と書きかけが消え、
 * 印刷（Ctrl+P）・ページ内検索（Ctrl+F・Ctrl+G・F3）・キャレットブラウズ（F7）は、窓やバーを出して入力欄からフォーカスを奪う。
 * Shift や Ctrl を足したものも同じ。読み込み直す以外は WebView2 のキーで、macOS では Ctrl+F・Ctrl+P が入力欄のカーソル移動なので Windows だけ止める。
 * platform は設定が届く前は undefined で、そのときは読み込み直すキーだけを当てる
 */
export function isBrowserKey(
	event: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'altKey' | 'metaKey'>,
	platform: Platform | undefined
): boolean {
	if (event.altKey || event.metaKey) return false;
	if (event.key === 'F5' || (event.ctrlKey && event.code === 'KeyR')) return true;
	if (platform !== 'windows') return false;
	if (['F3', 'F7'].includes(event.key)) return true;
	return event.ctrlKey && ['KeyP', 'KeyF', 'KeyG'].includes(event.code);
}

/**
 * 設定・ライセンス・使い方のウィンドウを閉じるキーか。OS 標準の Cmd+W（Windows は Ctrl+W）と、このアプリで「閉じる」として
 * 定着している Esc の両方で閉じる。ホットキーの記録中の Esc は記録の中止なので、呼ぶ側で分ける
 */
export function isCloseWindowKey(
	event: Pick<
		KeyboardEvent,
		'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'isComposing' | 'keyCode'
	>,
	platform: Platform
): boolean {
	if (isImeKey(event)) return false;
	if (event.key === 'Escape') return hasNoModifiers(event);
	if (event.key.toLowerCase() !== 'w' || event.altKey || event.shiftKey) return false;
	return platform === 'macos' ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
}

/**
 * ウィンドウの URL の `?platform=` から OS を読む。設定と一緒に OS を受け取らないウィンドウ（ライセンス・使い方）に、
 * 開くときに Rust 側が付ける。読めなければ Windows とみなす
 */
export function platformFromUrl(url: URL): Platform {
	const platform = url.searchParams.get('platform');
	return platform === 'macos' || platform === 'linux' ? platform : 'windows';
}

/**
 * 修飾キーを表示する順。macOS は Apple の HIG「Keyboards」の Control・Option・Shift・Command の順（⇧⌘Space）。
 * Windows・Linux は、Microsoft のサポートの書き方の Windows ロゴ キーを先頭に、Ctrl・Alt・Shift と続ける（Ctrl+Shift+Space）。
 * ADR: 変えるのは表示だけで、設定に書く並び（Rust の draft_keys::MODIFIERS と toAccelerator）は変えない。
 * 変えると、今の利用者の設定ファイルの値と照らし合わせが合わなくなるため
 */
const MODIFIER_ORDER: Record<Platform, string[]> = {
	macos: ['Control', 'Alt', 'Shift', 'CommandOrControl', 'Super'],
	windows: ['Super', 'CommandOrControl', 'Control', 'Alt', 'Shift'],
	linux: ['Super', 'CommandOrControl', 'Control', 'Alt', 'Shift']
};

/** ホットキーの設定の文字列を、画面に並べるキーの表示に分ける。修飾キーはその OS の書き方の順に並べ替える */
export function keyLabels(accelerator: string, platform: Platform): string[] {
	const order = MODIFIER_ORDER[platform];
	const parts = accelerator.split('+');
	const modifiers = parts
		.filter((part) => order.includes(part))
		.sort((a, b) => order.indexOf(a) - order.indexOf(b));
	const keys = parts.filter((part) => !order.includes(part));
	// 英字と数字のキーは KeyK → K、Digit1 → 1 のように、キーボードの刻印と同じ見た目にする
	return [...modifiers, ...keys].map(
		(part) => LABELS[platform][part] ?? part.replace(/^(?:Key|Digit)(.)$/, '$1')
	);
}

/** キーの組み合わせを、文の中に書く形にする。macOS は記号を詰めて（⇧⌘Space）、Windows・Linux は + でつなぐ（Ctrl+Shift+Space） */
export function formatKeys(accelerator: string, platform: Platform): string {
	return keyLabels(accelerator, platform).join(platform === 'macos' ? '' : '+');
}

type KeyCombo = Pick<KeyboardEvent, 'code' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>;

const MODIFIER_CODES = new Set([
	'MetaLeft',
	'MetaRight',
	'ControlLeft',
	'ControlRight',
	'AltLeft',
	'AltRight',
	'ShiftLeft',
	'ShiftRight'
]);

/** ホットキーとして登録できる KeyboardEvent.code。Rust 側が生成した集合を使う */
const SUPPORTED_CODES = new Set<string>(CONSTANTS.SUPPORTED_CODES);

/**
 * キーの記録に使えないキーか（¥・変換・無変換など、ホットキーにもキー操作にも登録できないキー）。修飾キーは本体のキーを待つので含めない。
 * 押しても何も起きないと、ほかのアプリが使っているのと見分けが付かないので、画面は使えないことを出す
 */
export function isUnsupportedKey(event: Pick<KeyboardEvent, 'code'>): boolean {
	return !MODIFIER_CODES.has(event.code) && !SUPPORTED_CODES.has(event.code);
}

/** 押したキーの組み合わせを、ホットキーの設定に書く文字列（例: CommandOrControl+Shift+Space）にする */
export function toAccelerator(event: KeyCombo, platform: Platform): string | null {
	// 修飾キーを押し始めただけのときは、本体のキーが押されるのを待つ
	if (MODIFIER_CODES.has(event.code)) return null;
	if (!SUPPORTED_CODES.has(event.code)) return null;
	const parts: string[] = [];
	// Mac の ⌘ と Windows の Ctrl は、どちらの OS でも同じ意味になる CommandOrControl として書く
	if (platform === 'macos' ? event.metaKey : event.ctrlKey) parts.push('CommandOrControl');
	if (platform === 'macos' && event.ctrlKey) parts.push('Control');
	if (platform !== 'macos' && event.metaKey) parts.push('Super');
	if (event.altKey) parts.push('Alt');
	// Shift だけ（や修飾キーなし）では普段の文字の入力を奪うので、ほかの修飾キーを必須にする
	if (parts.length === 0) return null;
	if (event.shiftKey) parts.push('Shift');
	parts.push(event.code);
	return parts.join('+');
}
