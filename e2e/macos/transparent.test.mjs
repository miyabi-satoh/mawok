import test from 'node:test';
import { execFile } from 'node:child_process';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { promisify } from 'node:util';
import {
	hideDraft,
	holdUserState,
	KEY,
	keyCode,
	readConfig,
	relaunchWithTestConfig,
	restoreUserState,
	showDraftWith
} from '../lib/macos.mjs';
import { assertOpaque, assertTransparent } from '../lib/transparency.mjs';
import { waitFor } from '../lib/wait.mjs';

const execFileAsync = promisify(execFile);

// テキストウィンドウの背景の透過を、画面を撮って画素で見る。OS が窓を背後と重ねて描いた結果は、実物でしか分からない。
// 切り替えの操作・保存・どこを塗るかは、UI テスト (crates/app/src/ui_tests/text_window.rs) が見る

/** 撮った画面の置き場。ユーザーに見せるためにも使う（e2e/screenshots は .gitignore） */
const SHOTS = path.resolve(import.meta.dirname, '..', 'screenshots', 'macos-transparent');
const OPACITY = 40;

async function shoot(name) {
	await mkdir(SHOTS, { recursive: true });
	const file = path.join(SHOTS, `${name}.png`);
	// 窓の出し入れの動きが終わるのを待つ
	await sleep(1000);
	await execFileAsync('screencapture', ['-x', '-m', file]);
	return file;
}

/** 透過を切り替えるキーを押し、保存されるまで待つ */
async function toggle(expected) {
	await keyCode(KEY.o, ['command down', 'shift down']);
	await waitFor(
		async () => (await readConfig())?.textWindowTransparent ?? false,
		(value) => value === expected,
		{ label: `text_window_transparent が ${expected} になる` }
	);
}

test.describe('macOS: テキストウィンドウの背景の透過', () => {
	test.before(async () => {
		await holdUserState();
	});

	test.after(async () => {
		await restoreUserState();
	});

	test('⌘⇧O で背後が透け、もう一度押すと不透明に戻る', async () => {
		await relaunchWithTestConfig({ language: 'ja', theme: 'light', textWindowOpacity: OPACITY });
		await showDraftWith('Transparent 123\n2行目の文字', { paste: true });
		const opaque = await shoot('light-opaque');
		await toggle(true);
		const transparent = await shoot('light-transparent');
		await toggle(false);
		const back = await shoot('light-back');
		await hideDraft();
		const hidden = await shoot('light-hidden');
		assertTransparent({ opaque, transparent, hidden }, OPACITY / 100);
		assertOpaque({ opaque, transparent: back, hidden });
	});

	test('透過をオンにして起動すると、初めから透ける', async () => {
		await relaunchWithTestConfig({
			language: 'ja',
			theme: 'dark',
			textWindowTransparent: true,
			textWindowOpacity: OPACITY
		});
		await showDraftWith('Transparent 123\n2行目の文字', { paste: true });
		const transparent = await shoot('dark-transparent');
		await toggle(false);
		const opaque = await shoot('dark-opaque');
		await hideDraft();
		const hidden = await shoot('dark-hidden');
		assertTransparent({ opaque, transparent, hidden }, OPACITY / 100);
	});
});
