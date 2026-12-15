import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/plugin-log', () => ({ error: vi.fn().mockResolvedValue(undefined) }));
import { m } from '#lib/paraglide/messages.js';
import { DEFAULT_DRAFT_KEYS } from '#lib/test-support/settings-view.ts';
import {
	DRAFT_ACTIONS,
	DRAFT_ACTIONS_IN_SETTINGS,
	draftActionFor,
	fontSizeKeyFor,
	fontSizeKeyLabel,
	isBrowserKey,
	isCloseWindowKey,
	isDismissKey,
	isTabKey,
	isUnsupportedKey,
	keyHint,
	keyLabels,
	isKeyRejection,
	keyRejectionMessage,
	platformFromUrl,
	toAccelerator
} from '#lib/keys.ts';

describe('fontSizeKeyFor', () => {
	const mac = {
		key: '+',
		metaKey: true,
		ctrlKey: false,
		altKey: false,
		isComposing: false,
		keyCode: 0
	};
	const win = { ...mac, metaKey: false, ctrlKey: true };

	it('打った文字で、大きく・小さく・戻すを決める（テンキーも同じ文字で届く）', () => {
		for (const [key, change] of [
			['+', 'larger'],
			['=', 'larger'],
			['-', 'smaller'],
			['0', 'reset']
		] as const) {
			expect(fontSizeKeyFor({ ...mac, key }, 'macos')).toBe(change);
			expect(fontSizeKeyFor({ ...win, key }, 'windows')).toBe(change);
			expect(fontSizeKeyFor({ ...win, key }, 'linux')).toBe(change);
		}
	});

	it('Shift の有無を問わない（US の Shift+= と JIS の Shift+; は「+」、JIS の Shift+- は「=」で届く）', () => {
		// shiftKey は見ないので、event.key だけで決まる
		expect(fontSizeKeyFor({ ...mac, key: '+' }, 'macos')).toBe('larger');
		expect(fontSizeKeyFor({ ...win, key: '=' }, 'windows')).toBe('larger');
	});

	it('その OS の Cmd・Ctrl でなければ受けない', () => {
		expect(fontSizeKeyFor(mac, 'windows')).toBeNull();
		expect(fontSizeKeyFor(win, 'macos')).toBeNull();
		expect(fontSizeKeyFor({ ...mac, ctrlKey: true }, 'macos')).toBeNull();
		expect(fontSizeKeyFor({ ...win, metaKey: true }, 'linux')).toBeNull();
		expect(fontSizeKeyFor({ ...mac, metaKey: false }, 'macos')).toBeNull();
	});

	it('Alt つきと IME の変換中は受けない', () => {
		expect(fontSizeKeyFor({ ...mac, altKey: true }, 'macos')).toBeNull();
		expect(fontSizeKeyFor({ ...mac, isComposing: true }, 'macos')).toBeNull();
		expect(fontSizeKeyFor({ ...win, keyCode: 229 }, 'windows')).toBeNull();
	});

	it('ほかの文字は受けない', () => {
		expect(fontSizeKeyFor({ ...mac, key: 'k' }, 'macos')).toBeNull();
		expect(fontSizeKeyFor({ ...mac, key: ';' }, 'macos')).toBeNull();
	});
});

it('文字の大きさのキーを、OS の書き方で表す', () => {
	expect(fontSizeKeyLabel('larger', 'macos')).toBe('⌘+');
	expect(fontSizeKeyLabel('smaller', 'macos')).toBe('⌘-');
	expect(fontSizeKeyLabel('reset', 'windows')).toBe('Ctrl+0');
	expect(fontSizeKeyLabel('larger', 'linux')).toBe('Ctrl++');
});

describe('DRAFT_ACTIONS_IN_SETTINGS', () => {
	it('設定画面に、どの操作も1回ずつ並ぶ', () => {
		expect([...DRAFT_ACTIONS_IN_SETTINGS].sort()).toEqual([...DRAFT_ACTIONS].sort());
	});
});

describe('keyLabels', () => {
	it('Mac では CommandOrControl+Shift+Space を ⇧ ⌘ Space に分けて表示する', () => {
		expect(keyLabels('CommandOrControl+Shift+Space', 'macos')).toEqual(['⇧', '⌘', 'Space']);
	});

	it('Windows では CommandOrControl を Ctrl と表示する', () => {
		expect(keyLabels('CommandOrControl+Shift+Space', 'windows')).toEqual([
			'Ctrl',
			'Shift',
			'Space'
		]);
	});

	it('Mac では Control を ⌃、Alt を ⌥ と表示する', () => {
		expect(keyLabels('Control+Alt+Space', 'macos')).toEqual(['⌃', '⌥', 'Space']);
	});

	it('Windows では Super を Win と表示する', () => {
		expect(keyLabels('Super+Alt+Space', 'windows')).toEqual(['Win', 'Alt', 'Space']);
	});

	it('修飾キーを、その OS の書き方の順に並べる', () => {
		expect(keyLabels('CommandOrControl+Shift+KeyN', 'macos')).toEqual(['⇧', '⌘', 'N']);
		expect(keyLabels('CommandOrControl+Alt+ArrowUp', 'macos')).toEqual(['⌥', '⌘', '↑']);
		expect(keyLabels('CommandOrControl+Alt+Shift+KeyJ', 'macos')).toEqual(['⌥', '⇧', '⌘', 'J']);
		expect(keyLabels('CommandOrControl+Control+Alt+Shift+KeyK', 'macos')).toEqual([
			'⌃',
			'⌥',
			'⇧',
			'⌘',
			'K'
		]);
		expect(keyLabels('CommandOrControl+Alt+Shift+KeyJ', 'windows')).toEqual([
			'Ctrl',
			'Alt',
			'Shift',
			'J'
		]);
		expect(keyLabels('CommandOrControl+Super+Alt+Shift+KeyK', 'windows')).toEqual([
			'Win',
			'Ctrl',
			'Alt',
			'Shift',
			'K'
		]);
		expect(keyLabels('CommandOrControl+Super+Shift+KeyK', 'linux')).toEqual([
			'Super',
			'Ctrl',
			'Shift',
			'K'
		]);
	});

	it('英字と数字のキーは Key と Digit を外して表示する', () => {
		expect(keyLabels('CommandOrControl+KeyK', 'windows')).toEqual(['Ctrl', 'K']);
		expect(keyLabels('CommandOrControl+Digit1', 'macos')).toEqual(['⌘', '1']);
	});

	it('記号と矢印のキーは刻印と同じ見た目にし、Mac の Backspace は ⌫ にする', () => {
		expect(keyLabels('CommandOrControl+Comma', 'macos')).toEqual(['⌘', ',']);
		expect(keyLabels('CommandOrControl+Alt+ArrowUp', 'windows')).toEqual(['Ctrl', 'Alt', '↑']);
		expect(keyLabels('CommandOrControl+Shift+Backspace', 'macos')).toEqual(['⇧', '⌘', '⌫']);
		expect(keyLabels('CommandOrControl+Shift+Backspace', 'windows')).toEqual([
			'Ctrl',
			'Shift',
			'Backspace'
		]);
	});
});

const keydown = (
	code: string,
	mods: { meta?: boolean; ctrl?: boolean; alt?: boolean; shift?: boolean } = {}
) => ({
	code,
	metaKey: mods.meta ?? false,
	ctrlKey: mods.ctrl ?? false,
	altKey: mods.alt ?? false,
	shiftKey: mods.shift ?? false
});

describe('toAccelerator', () => {
	it('Mac で ⇧⌘K を押すと CommandOrControl+Shift+KeyK になる', () => {
		expect(toAccelerator(keydown('KeyK', { meta: true, shift: true }), 'macos')).toBe(
			'CommandOrControl+Shift+KeyK'
		);
	});

	it('Windows で Ctrl+Shift+K を押すと CommandOrControl+Shift+KeyK になる', () => {
		expect(toAccelerator(keydown('KeyK', { ctrl: true, shift: true }), 'windows')).toBe(
			'CommandOrControl+Shift+KeyK'
		);
	});

	it('Mac の ⌃ と ⌥ は Control と Alt になり、修飾キーは決まった順に並ぶ', () => {
		expect(
			toAccelerator(keydown('Space', { meta: true, ctrl: true, alt: true, shift: true }), 'macos')
		).toBe('CommandOrControl+Control+Alt+Shift+Space');
	});

	it('Windows の Win キーは Super になる', () => {
		expect(toAccelerator(keydown('KeyD', { meta: true, alt: true }), 'windows')).toBe(
			'Super+Alt+KeyD'
		);
	});

	it('修飾キーなしや Shift だけでは、普段の文字の入力を奪うので受け付けない', () => {
		expect(toAccelerator(keydown('KeyK'), 'macos')).toBeNull();
		expect(toAccelerator(keydown('KeyK', { shift: true }), 'macos')).toBeNull();
	});

	it('修飾キーを押し始めただけでは、本体のキーを待つので受け付けない', () => {
		expect(toAccelerator(keydown('MetaLeft', { meta: true }), 'macos')).toBeNull();
	});

	it('ホットキーとして登録できないキー（JIS キーボードの ¥ など）は受け付けない', () => {
		expect(toAccelerator(keydown('IntlYen', { meta: true }), 'macos')).toBeNull();
	});
});

describe('isDismissKey', () => {
	it('変換中でない Esc で隠す', () => {
		expect(isDismissKey({ key: 'Escape', isComposing: false, keyCode: 27 })).toBe(true);
	});

	it('変換中の Esc では隠さない', () => {
		expect(isDismissKey({ key: 'Escape', isComposing: true, keyCode: 27 })).toBe(false);
	});

	it('IME が処理した Esc（keyCode 229）では隠さない', () => {
		expect(isDismissKey({ key: 'Escape', isComposing: false, keyCode: 229 })).toBe(false);
	});

	it('Esc 以外のキーでは隠さない', () => {
		expect(isDismissKey({ key: 'Enter', isComposing: false, keyCode: 13 })).toBe(false);
	});
});

const noModifiers = { metaKey: false, ctrlKey: false, altKey: false, shiftKey: false };

describe('isUnsupportedKey', () => {
	it('登録できないキーを見分け、修飾キーと登録できるキーは含めない', () => {
		expect(isUnsupportedKey({ code: 'IntlYen' })).toBe(true);
		expect(isUnsupportedKey({ code: 'Convert' })).toBe(true);
		expect(isUnsupportedKey({ code: 'ShiftLeft' })).toBe(false);
		expect(isUnsupportedKey({ code: 'KeyA' })).toBe(false);
	});
});

describe('isTabKey', () => {
	it('修飾キーの無い Tab でタブ文字を入れる', () => {
		expect(isTabKey({ key: 'Tab', ...noModifiers, isComposing: false, keyCode: 9 })).toBe(true);
	});

	it('Shift+Tab・Ctrl+Tab と、変換中の Tab では入れない', () => {
		expect(
			isTabKey({ key: 'Tab', ...noModifiers, shiftKey: true, isComposing: false, keyCode: 9 })
		).toBe(false);
		expect(
			isTabKey({ key: 'Tab', ...noModifiers, ctrlKey: true, isComposing: false, keyCode: 9 })
		).toBe(false);
		expect(isTabKey({ key: 'Tab', ...noModifiers, isComposing: true, keyCode: 229 })).toBe(false);
	});
});

describe('draftActionFor', () => {
	const press = (
		code: string,
		mods: { meta?: boolean; ctrl?: boolean; alt?: boolean; shift?: boolean } = {},
		ime: { isComposing?: boolean; keyCode?: number } = {}
	) => ({
		...keydown(code, mods),
		isComposing: ime.isComposing ?? false,
		keyCode: ime.keyCode ?? 0
	});

	it('Mac では ⌘Enter でコピー。Shift を足したキーは別のキーとして扱う', () => {
		expect(draftActionFor(press('Enter', { meta: true }), DEFAULT_DRAFT_KEYS, 'macos')).toBe(
			'copy'
		);
		expect(
			draftActionFor(press('Enter', { meta: true, shift: true }), DEFAULT_DRAFT_KEYS, 'macos')
		).toBeNull();
	});

	it('Windows では Ctrl で同じ操作になり、Mac の ⌘ に当たる Win キーでは呼ばない', () => {
		expect(draftActionFor(press('KeyK', { ctrl: true }), DEFAULT_DRAFT_KEYS, 'windows')).toBe(
			'snippets'
		);
		expect(draftActionFor(press('KeyK', { meta: true }), DEFAULT_DRAFT_KEYS, 'windows')).toBeNull();
	});

	it('Mac の ⌃ は ⌘ と別のキーとして扱う（⌃K は行末まで消す操作）', () => {
		expect(draftActionFor(press('KeyK', { ctrl: true }), DEFAULT_DRAFT_KEYS, 'macos')).toBeNull();
	});

	it('修飾キーのないキーや、割り当てのないキーでは呼ばない', () => {
		expect(draftActionFor(press('Enter'), DEFAULT_DRAFT_KEYS, 'macos')).toBeNull();
		expect(draftActionFor(press('KeyM', { meta: true }), DEFAULT_DRAFT_KEYS, 'macos')).toBeNull();
	});

	it('設定で変えたキーで呼び、元のキーでは呼ばない', () => {
		const keys = { ...DEFAULT_DRAFT_KEYS, copy: 'CommandOrControl+KeyJ', snippets: '' };
		expect(draftActionFor(press('KeyJ', { meta: true }), keys, 'macos')).toBe('copy');
		expect(draftActionFor(press('Enter', { meta: true }), keys, 'macos')).toBeNull();
	});

	it('テンキーの Enter は Enter として扱う', () => {
		expect(
			draftActionFor(press('NumpadEnter', { ctrl: true }), DEFAULT_DRAFT_KEYS, 'windows')
		).toBe('copy');
	});

	it('割り当てを外した操作は呼ばない', () => {
		const keys = { ...DEFAULT_DRAFT_KEYS, settings: '' };
		expect(draftActionFor(press('Comma', { meta: true }), keys, 'macos')).toBeNull();
	});

	it('変換中は呼ばない', () => {
		expect(
			draftActionFor(
				press('Enter', { meta: true }, { isComposing: true }),
				DEFAULT_DRAFT_KEYS,
				'macos'
			)
		).toBeNull();
		expect(
			draftActionFor(
				press('Enter', { ctrl: true }, { keyCode: 229 }),
				DEFAULT_DRAFT_KEYS,
				'windows'
			)
		).toBeNull();
	});
});

describe('keyHint', () => {
	it('キーがあれば説明に添え、なければ説明だけにする', () => {
		expect(keyHint('設定を開く', 'CommandOrControl+Comma', 'macos')).toBe(
			m.key_hint({ label: '設定を開く', keys: '⌘,' })
		);
		expect(keyHint('設定を開く', '', 'macos')).toBe('設定を開く');
	});
});

describe('isKeyRejection', () => {
	it('キーを割り当てられない理由の符号だけを見分ける', () => {
		expect(isKeyRejection('keys.hotkey')).toBe(true);
		expect(isKeyRejection('keys.action.snippets')).toBe(true);
		expect(isKeyRejection('keys.unknown')).toBe(false);
		expect(isKeyRejection('the shortcut is already registered')).toBe(false);
	});
});

describe('keyRejectionMessage', () => {
	it('理由の符号を、キーと重なっている相手を書いた文にする', () => {
		expect(keyRejectionMessage('keys.action.snippets', 'CommandOrControl+KeyJ', 'macos')).toBe(
			m.settings_key_used_by_action({ keys: '⌘J', action: m.settings_key_snippets() })
		);
		expect(keyRejectionMessage('keys.hotkey', 'CommandOrControl+Shift+Space', 'windows')).toBe(
			m.settings_key_used_by_hotkey({ keys: 'Ctrl+Shift+Space' })
		);
		expect(keyRejectionMessage('keys.editing', 'CommandOrControl+KeyV', 'macos')).toBe(
			m.settings_key_editing({ keys: '⌘V' })
		);
		expect(keyRejectionMessage('keys.invalid', 'Alt+KeyV', 'macos')).toBe(
			m.settings_key_invalid({ keys: '⌥V' })
		);
	});

	it('符号で判別できなければ、起きたことだけを出す', () => {
		expect(keyRejectionMessage('keys.action.unknown', 'Alt+KeyV', 'macos')).toBe(
			m.settings_failed()
		);
		expect(keyRejectionMessage('saving failed', 'Alt+KeyV', 'macos')).toBe(m.settings_failed());
	});
});

describe('isBrowserKey', () => {
	const key = (key: string, code: string, overrides: Partial<KeyboardEvent> = {}) => ({
		key,
		code,
		ctrlKey: false,
		altKey: false,
		metaKey: false,
		...overrides
	});

	it('読み込み直すキー（F5・Ctrl+R）は、どの OS でも、設定が届く前でも当たる', () => {
		for (const platform of ['macos', 'windows', 'linux', undefined] as const) {
			expect(isBrowserKey(key('F5', 'F5'), platform)).toBe(true);
			expect(isBrowserKey(key('r', 'KeyR', { ctrlKey: true }), platform)).toBe(true);
		}
	});

	it('Shift を足しても当たる', () => {
		expect(isBrowserKey(key('R', 'KeyR', { ctrlKey: true, shiftKey: true }), 'macos')).toBe(true);
		expect(isBrowserKey(key('F', 'KeyF', { ctrlKey: true, shiftKey: true }), 'windows')).toBe(true);
	});

	it('印刷・ページ内検索・キャレットブラウズのキーは Windows だけで当たる', () => {
		const keys = [
			key('F3', 'F3'),
			key('F7', 'F7'),
			key('p', 'KeyP', { ctrlKey: true }),
			key('f', 'KeyF', { ctrlKey: true }),
			key('g', 'KeyG', { ctrlKey: true })
		];
		for (const event of keys) {
			expect(isBrowserKey(event, 'windows')).toBe(true);
			expect(isBrowserKey(event, 'macos')).toBe(false);
			expect(isBrowserKey(event, 'linux')).toBe(false);
			expect(isBrowserKey(event, undefined)).toBe(false);
		}
	});

	it('Alt や Meta を押していれば当たらない', () => {
		expect(isBrowserKey(key('F5', 'F5', { altKey: true }), 'windows')).toBe(false);
		expect(isBrowserKey(key('r', 'KeyR', { ctrlKey: true, metaKey: true }), 'windows')).toBe(false);
		expect(isBrowserKey(key('p', 'KeyP', { ctrlKey: true, altKey: true }), 'windows')).toBe(false);
	});

	it('Ctrl の無い文字キーは当たらない', () => {
		expect(isBrowserKey(key('r', 'KeyR'), 'windows')).toBe(false);
		expect(isBrowserKey(key('p', 'KeyP'), 'windows')).toBe(false);
	});
});

describe('isCloseWindowKey', () => {
	const key = (key: string, overrides: Partial<KeyboardEvent> = {}) => ({
		key,
		metaKey: false,
		ctrlKey: false,
		altKey: false,
		shiftKey: false,
		isComposing: false,
		keyCode: 0,
		...overrides
	});

	it('Esc で閉じる', () => {
		expect(isCloseWindowKey(key('Escape'), 'macos')).toBe(true);
		expect(isCloseWindowKey(key('Escape'), 'windows')).toBe(true);
	});

	it('Mac では Cmd+W で閉じる', () => {
		expect(isCloseWindowKey(key('w', { metaKey: true }), 'macos')).toBe(true);
	});

	it('Windows では Ctrl+W で閉じる', () => {
		expect(isCloseWindowKey(key('w', { ctrlKey: true }), 'windows')).toBe(true);
	});

	it('Shift を押していて大文字で届く W でも閉じる', () => {
		expect(isCloseWindowKey(key('W', { metaKey: true }), 'macos')).toBe(true);
	});

	it('修飾キーなしの W では閉じない（入力欄に文字を打てなくなるため）', () => {
		expect(isCloseWindowKey(key('w'), 'macos')).toBe(false);
	});

	it('別の OS の組み合わせでは閉じない', () => {
		expect(isCloseWindowKey(key('w', { ctrlKey: true }), 'macos')).toBe(false);
		expect(isCloseWindowKey(key('w', { metaKey: true }), 'windows')).toBe(false);
	});

	it('修飾キー付きの Esc では閉じない', () => {
		expect(isCloseWindowKey(key('Escape', { metaKey: true }), 'macos')).toBe(false);
	});

	it('変換中は閉じない（変換の取り消しを横取りしない）', () => {
		expect(isCloseWindowKey(key('Escape', { isComposing: true }), 'macos')).toBe(false);
	});

	it('IME が処理したキー（keyCode 229）では閉じない', () => {
		expect(isCloseWindowKey(key('Escape', { keyCode: 229 }), 'macos')).toBe(false);
	});

	it('関係のないキーでは閉じない', () => {
		expect(isCloseWindowKey(key('Enter'), 'macos')).toBe(false);
	});
});

describe('platformFromUrl', () => {
	it('?platform=macos なら macOS', () => {
		expect(platformFromUrl(new URL('http://localhost/manual?platform=macos'))).toBe('macos');
	});

	it('windows・無い・知らない値は Windows', () => {
		expect(platformFromUrl(new URL('http://localhost/manual?platform=windows'))).toBe('windows');
		expect(platformFromUrl(new URL('http://localhost/manual'))).toBe('windows');
		expect(platformFromUrl(new URL('http://localhost/manual?platform=freebsd'))).toBe('windows');
	});

	it('linux は Linux', () => {
		expect(platformFromUrl(new URL('http://localhost/manual?platform=linux'))).toBe('linux');
	});
});
