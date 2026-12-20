// テキストウィンドウの背景の透過を、画面を撮って画素で見る (e2e/README.md「Windows の確認」)。
// OS が窓を背後と重ねて描いた結果は、実物でしか分からない。切り替えの操作・保存・どこを塗るかは、UI テストが見る
import fs from 'node:fs';
import path from 'node:path';
import { after, before, describe, test } from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { assertOpaque, assertTransparent } from '../lib/transparency.mjs';
import { waitFor } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	changeSettings,
	dataDirs,
	launch,
	requirePackage,
	screenshot,
	showDraft,
	stopMawok,
	waitDraftHidden,
	writeSettings
} from './lib.mjs';

const OPACITY = 40;

describe('テキストウィンドウの背景の透過', () => {
	let pkg, mark;
	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, { ...BASE_SETTINGS, theme: 'light', text_window_opacity: OPACITY });
		mark = await launch(pkg);
	});
	after(async () => {
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
	});

	/** 窓の出し入れの動きが終わるのを待って撮る */
	const shoot = async (name) => {
		await sleep(1000);
		return screenshot(`transparent-${name}`);
	};

	/** 透過を切り替えるキーを押し、保存されるまで待つ */
	const toggle = async (expected) => {
		await sendKeySequence([[VK.CONTROL, VK.SHIFT, 'O'.charCodeAt(0)]]);
		await waitFor(
			() =>
				/^text_window_transparent = true/m.test(
					fs.readFileSync(path.join(dataDirs(pkg).roaming, 'settings.toml'), 'utf8')
				),
			(value) => value === expected,
			{ label: `text_window_transparent が ${expected} になる` }
		);
	};

	const hide = async () => {
		await sendKeySequence([[VK.ESCAPE]]);
		await waitDraftHidden('Esc で隠れる');
	};

	test('Ctrl+Shift+O で背後が透け、もう一度押すと不透明に戻る', async (t) => {
		await captureOnFailure(t, async () => {
			await showDraft();
			const opaque = await shoot('light-opaque');
			await toggle(true);
			const transparent = await shoot('light-on');
			await toggle(false);
			const back = await shoot('light-back');
			await hide();
			const hidden = await shoot('light-hidden');
			assertTransparent({ opaque, transparent, hidden }, OPACITY / 100);
			assertOpaque({ opaque, transparent: back, hidden });
		});
	});

	test('透過がオンなら、出した時から透ける', async (t) => {
		await captureOnFailure(t, async () => {
			await changeSettings(pkg, {
				...BASE_SETTINGS,
				theme: 'dark',
				text_window_transparent: true,
				text_window_opacity: OPACITY
			});
			await showDraft();
			const transparent = await shoot('dark-on');
			await toggle(false);
			const opaque = await shoot('dark-opaque');
			await hide();
			const hidden = await shoot('dark-hidden');
			assertTransparent({ opaque, transparent, hidden }, OPACITY / 100);
		});
		assertNoErrorLog(pkg, mark, '透過の切り替えの後');
	});
});
