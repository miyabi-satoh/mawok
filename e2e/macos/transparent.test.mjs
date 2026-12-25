import test from 'node:test';
import { execFile } from 'node:child_process';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';
import {
	changeTestConfig,
	hideDraft,
	resetTestState,
	relaunchWithTestConfig,
	quitMawok,
	showDraftWith
} from '../lib/macos.mjs';
import { checkInitiallyTransparent, checkOpacityChange } from '../lib/transparency.mjs';
import { sleep } from '../lib/wait.mjs';

const execFileAsync = promisify(execFile);

// テキストウィンドウの背景の透過を、画面を撮って画素で見る。OS が窓を背後と重ねて描いた結果は、実物でしか分からない。
// 設定のつまみ・保存・どこを塗るかは、UI テスト (crates/app/src/ui_tests) が見る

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

/** `theme` のまま不透明度の設定を替え、読み直されるまで待つ */
const setTransparent = (theme) => (transparent) =>
	changeTestConfig({ language: 'ja', theme, textWindowOpacity: transparent ? OPACITY : 100 });

test.describe('macOS: テキストウィンドウの背景の透過', () => {
	test.before(async () => {
		await resetTestState();
	});

	test.after(async () => {
		await quitMawok();
	});

	test('不透明度を下げると背後が透け、100% にすると不透明に戻る', async () => {
		await relaunchWithTestConfig({ language: 'ja', theme: 'light' });
		await showDraftWith('Transparent 123\n2行目の文字', { paste: true });
		await checkOpacityChange(
			{ shoot, setTransparent: setTransparent('light'), hideDraft },
			OPACITY / 100
		);
	});

	test('不透明度を下げて起動すると、初めから透ける', async () => {
		await relaunchWithTestConfig({
			language: 'ja',
			theme: 'dark',
			textWindowOpacity: OPACITY
		});
		await showDraftWith('Transparent 123\n2行目の文字', { paste: true });
		await checkInitiallyTransparent(
			{ shoot, setTransparent: setTransparent('dark'), hideDraft },
			OPACITY / 100
		);
	});
});
