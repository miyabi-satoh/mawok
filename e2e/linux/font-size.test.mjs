import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';
import {
	activeWindow,
	clipboardText,
	CONFIG_DIR,
	ensureSessionEnv,
	KEY,
	launchApp,
	launchDirect,
	pressKeys,
	quitMawok,
	setKeyboardLayout,
	waitDraftVisible
} from '../lib/linux.mjs';
import { waitFor } from '../lib/wait.mjs';

// JIS 配列の文字の大きさのキー。Mawok は打った文字で見る (crates/core/src/ui/keys.rs の font_size_key_for) ので、
// 「+」が Shift+; にある JIS 配列でも Ctrl+Shift+; で大きくなることを、デスクトップの配列を jp にして見る。
// 打った文字は、デスクトップの配列 (xkb) から GPUI が作るので、Linux の実物でしか分からない。
// 配列は、Hyprland は設定の値、GNOME (Wayland と Xorg) は入力ソースの一覧で替え、終わったら戻す

const DEFAULT_SIZE = 16;

/** 保存された文字の大きさ。既定 (16) は項目ごと書かない */
async function savedFontSize() {
	const toml = await fs.readFile(path.join(CONFIG_DIR, 'settings.toml'), 'utf8');
	return Number(toml.match(/^text_font_size = (\d+)/m)?.[1] ?? DEFAULT_SIZE);
}

async function showDraft() {
	launchDirect(['--toggle']);
	await waitDraftVisible(true, 'mawok --toggle で出る');
	await waitFor(activeWindow, (w) => w?.app === 'mawok' && w?.title === 'Mawok', {
		label: 'テキストウィンドウにフォーカス'
	});
}

/** テキストウィンドウに Shift+; を打ってコピーし、打てた文字を返す */
async function typedShiftSemicolon() {
	await showDraft();
	await pressKeys(KEY.ctrl, KEY.a);
	await pressKeys(KEY.shift, KEY.semicolon);
	await pressKeys(KEY.ctrl, KEY.enter);
	await waitDraftVisible(false, 'コピーして隠れる');
	return clipboardText();
}

test.describe('Linux: 文字の大きさのキー', () => {
	let restoreLayout;

	test.before(async () => {
		await ensureSessionEnv();
		await launchApp();
		restoreLayout = await setKeyboardLayout('jp');
	});

	test.after(async () => {
		try {
			await quitMawok();
		} finally {
			await restoreLayout?.();
		}
	});

	test('JIS 配列の Ctrl+Shift+; で文字が大きくなって保存され、Ctrl+0 で既定に戻る', async () => {
		// GNOME は配列が替わったことを外から読めないので、Shift+; で「+」が打てるまで待つ (Hyprland は替わるまで待ってある)
		await waitFor(typedShiftSemicolon, (text) => text === '+', {
			timeout: 15_000,
			interval: 500,
			label: 'JIS 配列で Shift+; が「+」を打つ'
		});
		assert.equal(await savedFontSize(), DEFAULT_SIZE, '始めは既定の大きさ');
		await showDraft();
		await pressKeys(KEY.ctrl, KEY.shift, KEY.semicolon);
		await waitFor(savedFontSize, (size) => size === DEFAULT_SIZE + 1, {
			label: `文字の大きさが ${DEFAULT_SIZE + 1} に保存される`
		});
		await pressKeys(KEY.ctrl, KEY.digit0);
		await waitFor(savedFontSize, (size) => size === DEFAULT_SIZE, {
			label: '文字の大きさが既定に戻る'
		});
		await pressKeys(KEY.esc);
		await waitDraftVisible(false, 'Esc で隠れる');
	});
});
