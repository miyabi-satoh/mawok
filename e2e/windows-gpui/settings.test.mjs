// 設定ウィンドウから OS に頼む所 (e2e/README.md「GPUI 版の Windows の確認」)。画面の部品は UI Automation (GPUI の accesskit) で押す。
// - 「ログイン時に起動」で StartupTask が有効・無効になる
// - 「スタートアップ アプリ」で切られている (DisabledByUser) と、Windows の設定が開き、設定画面とトレイの ⚠ に知らせが出る
// - 「設定の保存先をエクスプローラーで表示」「ログをエクスプローラーで表示」が、回された先 (LocalCache) の実物を選んで開く

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { after, before, describe, test } from 'node:test';
import { SETTINGS_TITLE } from '../lib/app-conf.mjs';
import { TRAY_MENU_JA } from '../lib/app-conf.mjs';
import { findVisibleMawokWindow } from '../lib/os.mjs';
import { clickTrayMenuItem, readTrayMenu } from '../lib/tray.mjs';
import { sleep, waitFor } from '../lib/wait.mjs';
import { markLog, readLogSince } from '../lib/files.mjs';
import { moveWindow } from '../lib/window.mjs';
import {
	BASE_SETTINGS,
	OUT_DIR,
	STARTUP_TASK_STATE,
	assertNoErrorLog,
	captureOnFailure,
	closeSystemSettings,
	dataDirs,
	describeForegroundWindow,
	dumpUia,
	invokeUia,
	launch,
	logFile,
	mawokPid,
	readStartupTaskState,
	requirePackage,
	revealAndRead,
	screenshotWindow,
	stopMawok,
	writeSettings,
	writeStartupTaskState,
	openMawokTrayMenu
} from './lib.mjs';

const AUTOSTART = 'ログイン時に起動';

describe('設定ウィンドウから OS に頼む所', () => {
	let pkg;
	let mark;
	let settings;

	/** 設定ウィンドウの、名前が `name` の部品を押す。見つからなければ、そのときの部品の一覧を記録に残して落とす */
	async function press(name) {
		const how = await invokeUia(settings, name);
		if (how === null || how === 'none') {
			fs.writeFileSync(
				path.join(OUT_DIR, `uia-settings-${Date.now()}.txt`),
				await dumpUia(settings)
			);
			assert.fail(`設定ウィンドウの「${name}」を押せません (${how})`);
		}
	}

	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
		mark = await launch(pkg);
		const { hwnd } = await openMawokTrayMenu(await mawokPid());
		await clickTrayMenuItem(hwnd, TRAY_MENU_JA.settings);
		settings = await waitFor(
			() => findVisibleMawokWindow(SETTINGS_TITLE),
			(found) => found !== null,
			{ label: '設定ウィンドウが出る' }
		);
	});

	after(async () => {
		await closeSystemSettings().catch(() => {});
		await stopMawok();
	});

	test('「ログイン時に起動」で StartupTask が有効・無効になる', async (t) => {
		await captureOnFailure(t, async () => {
			// スイッチの初めの値はデバイスの設定 (device.json) 次第なので、押して切り替わった値をログで読み、オフになったらもう一度押す
			const mark = markLog(logFile(pkg));
			await press(AUTOSTART);
			const first = await waitFor(
				() => readLogSince(logFile(pkg), mark).match(/set autostart: (true|false)/)?.[1] ?? null,
				(value) => value !== null,
				{ label: '「ログイン時に起動」を押した記録' }
			);
			if (first === 'false') {
				// 続けて押すと、描き直す前のスイッチの値でもう一度オフにする (45ms 後の2回目も false だった) ので、描き直しを待つ
				await sleep(800);
				await press(AUTOSTART);
			}
			await waitFor(
				() => readStartupTaskState(pkg),
				(state) => state === STARTUP_TASK_STATE.enabled,
				{ label: 'StartupTask が有効になる' }
			);
			await sleep(800);
			await press(AUTOSTART);
			await waitFor(
				() => readStartupTaskState(pkg),
				(state) => state === STARTUP_TASK_STATE.disabled,
				{ label: 'StartupTask が無効になる' }
			);
		});
	});

	test('「スタートアップ アプリ」で切られていると、Windows の設定が開き、設定画面とトレイの ⚠ に知らせが出る', async (t) => {
		await captureOnFailure(t, async () => {
			await writeStartupTaskState(pkg, STARTUP_TASK_STATE.disabledByUser);
			await sleep(800);
			await press(AUTOSTART);
			await waitFor(
				describeForegroundWindow,
				(text) => /title=(設定|Settings) process=ApplicationFrameHost/.test(text),
				{ label: 'Windows の設定が前面に開く', timeout: 15000 }
			);
			await closeSystemSettings();
			// 知らせの文は UI Automation に名前が出ない (Text の名前が空。報告に残した) ので、画面を撮って人が見る
			await screenshotWindow(settings, 'settings-autostart-problem');
			assert.equal(await readStartupTaskState(pkg), STARTUP_TASK_STATE.disabledByUser);
			const pid = await mawokPid();
			const { hwnd } = await openMawokTrayMenu(pid, 'Mawok ⚠');
			try {
				const items = (await readTrayMenu(hwnd)).map((item) => item.text);
				assert.ok(
					items.includes('⚠ ログイン時の起動を設定できません'),
					`トレイのメニュー: ${items.join(', ')}`
				);
			} finally {
				// Windows 10 では e2e/lib/tray.mjs の closeTrayMenu で閉じなかったので、開いている設定ウィンドウを出す項目を押して閉じる
				await clickTrayMenuItem(hwnd, TRAY_MENU_JA.settings);
			}
			await writeStartupTaskState(pkg, STARTUP_TASK_STATE.disabled);
		});
	});

	test('「設定の保存先をエクスプローラーで表示」が、回された先の settings.toml を選んで開く', async (t) => {
		await captureOnFailure(t, async () => {
			// ボタンは一般の画面の下のほうにあり、窓の外に隠れたままでは UI Automation から押しても効かなかったので、窓を縦に広げる
			await moveWindow(settings, { x: 80, y: 0, width: 900, height: 1040 });
			const opened = await revealAndRead(
				() => press('設定の保存先をエクスプローラーで表示'),
				'設定の保存先をエクスプローラーで表示'
			);
			assert.equal(opened.folder.toLowerCase(), dataDirs(pkg).roaming.toLowerCase());
			assert.deepEqual(
				opened.selected.map((p) => p.toLowerCase()),
				[path.join(dataDirs(pkg).roaming, 'settings.toml').toLowerCase()]
			);
		});
	});

	test('「ログをエクスプローラーで表示」が、回された先のログを選んで開く', async (t) => {
		await captureOnFailure(t, async () => {
			await press('このアプリについて');
			await screenshotWindow(settings, 'settings-about');
			const opened = await revealAndRead(
				() => press('ログをエクスプローラーで表示'),
				'ログをエクスプローラーで表示'
			);
			assert.equal(opened.folder.toLowerCase(), path.dirname(logFile(pkg)).toLowerCase());
			assert.deepEqual(
				opened.selected.map((p) => p.toLowerCase()),
				[logFile(pkg).toLowerCase()]
			);
		});
	});

	test('設定の操作のログに ERROR の行が無い', () => {
		assertNoErrorLog(pkg, mark, '設定ウィンドウ');
	});
});
