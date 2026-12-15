import test from 'node:test';
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';
import { DRAFT_TITLE } from '../lib/app-conf.mjs';
import {
	hideDraft,
	holdUserState,
	keyCode,
	moveMouse,
	readConfig,
	relaunchWithTestConfig,
	restoreUserState,
	showDraftWith,
	windowFrame
} from '../lib/macos.mjs';
import { waitFor } from '../lib/wait.mjs';

const execFileAsync = promisify(execFile);

// テキストウィンドウの文字の大きさのキーを、本物のキー入力で押して見る。画面は event.key（打った文字）で判定するので、
// WKWebView が Cmd を押したまま打った文字を、修飾キーを外した文字（⌘⇧= なら「+」）で渡すかを、この OS で確かめる。
// 配列は、この Mac の入力ソース（ABC。US 配列）で打つ。ほかの判定と表示は画面のテスト（src/routes/page.svelte.test.ts）が見る

/** US 配列の仮想キーコード */
const KEY = { equal: 24, minus: 27, zero: 29 };

/** 撮った画面の置き場。ユーザーに見せるためのもので、リポジトリには入れない（e2e/screenshots は .gitignore） */
const SHOTS = path.resolve(import.meta.dirname, '..', 'screenshots', 'macos-font-size');

/** 設定のファイルの文字の大きさ。既定のままなら書かないので 16 */
async function savedSize() {
	return (await readConfig())?.text_font_size ?? 16;
}

function waitSavedSize(expected) {
	return waitFor(savedSize, (size) => size === expected, {
		label: `settings.toml の text_font_size が ${expected} になる`
	});
}

/** テキストウィンドウを撮る。窓の位置はアクセシビリティで読む（ポイント） */
async function shoot(name) {
	const frame = await windowFrame(DRAFT_TITLE);
	assert.ok(frame, 'テキストウィンドウが出ている');
	await mkdir(SHOTS, { recursive: true });
	const { x, y, width, height } = frame;
	await execFileAsync('screencapture', [
		'-x',
		`-R${x},${y},${width},${height}`,
		path.join(SHOTS, `${name}.png`)
	]);
}

test.describe('macOS: テキストウィンドウの文字の大きさのキー', () => {
	test.before(async () => {
		await holdUserState();
	});

	test.after(async () => {
		await restoreUserState();
	});

	test('⌘+（⌘⇧=）・⌘=・⌘-・⌘0 で、文字の大きさを変えて settings.toml に保存する', async () => {
		await relaunchWithTestConfig({ language: 'ja', textFontSize: 16 });
		await showDraftWith('Text size 123');

		await keyCode(KEY.equal, ['command down', 'shift down']);
		await waitSavedSize(17);
		await keyCode(KEY.equal, ['command down']);
		await waitSavedSize(18);
		await keyCode(KEY.minus, ['command down']);
		await waitSavedSize(17);
		await keyCode(KEY.zero, ['command down']);
		await waitSavedSize(16);
		await hideDraft();
	});

	for (const theme of ['light', 'dark']) {
		test(`${theme} の 10・16・32 px を撮る`, async () => {
			for (const size of [10, 16, 32]) {
				await relaunchWithTestConfig({ language: 'ja', theme, textFontSize: size });
				await showDraftWith('文字の大きさ Text size 123\n2行目の文字', { paste: true });
				// 撮るのは見た目の確認のため。文字の大きさが設定のとおりかは、上のテストと画面のテストが見る
				assert.equal(await savedSize(), size);
				await shoot(`${theme}-${size}`);
				// 文字の大きさのボタンは、窓の中でマウスを動かしたときだけ出る。出ている間 (2秒) に撮る
				const { x, y, width, height } = await windowFrame(DRAFT_TITLE);
				await moveMouse({ x: x + width / 2, y: y + height / 2 });
				await moveMouse({ x: x + width / 2 + 10, y: y + height / 2 + 10 });
				await shoot(`${theme}-${size}-buttons`);
				await hideDraft();
			}
		});
	}
});
