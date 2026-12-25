// 設定ウィンドウから OS に頼む所 (e2e/README.md「Windows の確認」)。画面の部品は UI Automation (accesskit) で押す。
// - 「ログイン時に起動」で StartupTask が有効・無効になる
// - 「スタートアップ アプリ」で切られている (DisabledByUser) と、Windows の設定が開き、設定画面とトレイの ⚠ に知らせが出る
// - 「Mawok を終了」で、終了の処理を通って終わる
// - 「設定の保存先をエクスプローラーで表示」「ログをエクスプローラーで表示」が、回された先 (LocalCache) の実物を選んで開く

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { TRAY_MENU_JA } from '../lib/app-conf.mjs';
import { clickTrayMenuItem, readTrayMenu } from '../lib/tray.mjs';
import { sleep, waitFor } from '../lib/wait.mjs';
import { countExitLines, markLog, readLogSince } from '../lib/files.mjs';
import { mawokPid, waitMawokExited } from '../lib/os.mjs';
import { moveWindow } from '../lib/window.mjs';
import { recordBeforeCleanup } from '../lib/windows-failure.mjs';
import {
	OUT_DIR,
	STARTUP_TASK_STATE,
	assertNoErrorLog,
	clickUia,
	closeSystemSettings,
	dataDirs,
	describeForegroundWindow,
	dumpUia,
	invokeUia,
	isSystemSettings,
	launch,
	logFile,
	preparePackage,
	readStartupTaskState,
	revealAndRead,
	screenshotWindow,
	settingsFile,
	stopMawok,
	waitUiaElements,
	writeStartupTaskState,
	openMawokTrayMenu,
	openSettings
} from './lib.mjs';

const AUTOSTART = 'ログイン時に起動';
const QUIT = 'Mawok を終了';
/** crates/core/src/messages.rs の SettingsAutostartFailedReason に、i18n.rs の autostart_turned_off_in_windows を入れた文 */
const AUTOSTART_PROBLEM =
	'ログイン時の起動を設定できません。Windows の設定の「スタートアップ アプリ」でオフになっています。そこでオンにしてください。';

test.describe('設定ウィンドウから OS に頼む所', () => {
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

	test.before(async () => {
		pkg = await preparePackage();
		mark = await launch(pkg);
		settings = await openSettings();
	});

	test.after(async () => {
		await closeSystemSettings().catch(() => {});
		await stopMawok();
	});

	test('「ログイン時に起動」で StartupTask が有効・無効になる', async () => {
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

	test('「スタートアップ アプリ」で切られていると、Windows の設定が開き、設定画面とトレイの ⚠ に知らせが出る', async (t) => {
		await writeStartupTaskState(pkg, STARTUP_TASK_STATE.disabledByUser);
		await sleep(800);
		await press(AUTOSTART);
		await waitFor(describeForegroundWindow, isSystemSettings, {
			label: 'Windows の設定が前面に開く',
			timeout: 15000
		});
		await closeSystemSettings();
		await waitUiaElements(
			settings,
			AUTOSTART_PROBLEM,
			'設定画面の知らせの文が UI Automation の名前に出る'
		);
		await screenshotWindow(settings, 'settings-autostart-problem');
		assert.equal(await readStartupTaskState(pkg), STARTUP_TASK_STATE.disabledByUser);
		const pid = await mawokPid();
		const { hwnd } = await openMawokTrayMenu(pid, 'Mawok ⚠');
		try {
			await recordBeforeCleanup(t.fullName, async () => {
				const items = (await readTrayMenu(hwnd)).map((item) => item.text);
				assert.ok(
					items.includes('⚠ ログイン時の起動を設定できません'),
					`トレイのメニュー: ${items.join(', ')}`
				);
			});
		} finally {
			// Windows 10 では e2e/lib/tray.mjs の closeTrayMenu で閉じなかったので、開いている設定ウィンドウを出す項目を押して閉じる
			await clickTrayMenuItem(hwnd, TRAY_MENU_JA.settings);
		}
		await writeStartupTaskState(pkg, STARTUP_TASK_STATE.disabled);
	});

	test('「設定の保存先をエクスプローラーで表示」が、回された先の settings.toml を選んで開く', async () => {
		// ボタンは一般の画面の下のほうにあり、窓の外に隠れたままでは UI Automation から押しても効かないので、見える所まで送ってマウスで押す
		await moveWindow(settings, { x: 80, y: 0, width: 900, height: 1040 });
		const opened = await revealAndRead(
			() => clickUia(settings, 'Button', '設定の保存先をエクスプローラーで表示'),
			'設定の保存先をエクスプローラーで表示'
		);
		assert.equal(opened.folder.toLowerCase(), dataDirs(pkg).roaming.toLowerCase());
		assert.deepEqual(
			opened.selected.map((p) => p.toLowerCase()),
			[settingsFile(pkg).toLowerCase()]
		);
	});

	test('「ログをエクスプローラーで表示」が、回された先のログを選んで開く', async () => {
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

	test('「Mawok を終了」で終わる。ここまでのログに ERROR の行が無い', async () => {
		await press('一般');
		await waitUiaElements(settings, QUIT, '「一般」に終了のボタンが出る');
		// 押した答えが返る前にアプリが終わることがあるので、押せたかは終わったことで見る
		await invokeUia(settings, QUIT).catch(() => {});
		await waitMawokExited('設定の「Mawok を終了」で終わる');
		assert.equal(countExitLines(readLogSince(logFile(pkg), mark)), 1, '終了の記録が1回');
		assertNoErrorLog(pkg, mark, '設定ウィンドウの操作から終了まで');
	});
});
