// 入れた MSIX 版の起動の入口 (e2e/README.md「Windows の確認」)。入れたての VM で最初に流す。
// - 配る形の実行ファイルだけで動く (VM には cargo のソースの場所が無い。シェーダーは実行ファイルに入り、窓のアイコンはリソース 1)
// - 初めての起動ではテキストウィンドウを出し、2回目からはスタートメニューから起動してもトレイに常駐するだけで、ホットキーで出る
// - 動いている間にもう一度起動すると、プロセスもトレイのアイコンも増えずにテキストウィンドウが出る
// - トレイのメニューの項目と、その動き (表示／非表示・設定…・使い方・終了)

import assert from 'node:assert/strict';
import fs from 'node:fs';
import { after, before, describe, test } from 'node:test';
import { TRAY_MENU_JA } from '../lib/app-conf.mjs';
import { runPowerShell } from '../lib/os.mjs';
import { clickTrayMenuItem, closeLeftoverTrayMenu, readTrayMenu } from '../lib/tray.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';
import { findVisibleMawokWindow } from '../lib/os.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	countMawokProcesses,
	dumpUia,
	getDraftWindowHandle,
	imeOff,
	isDraftWindowVisible,
	launch,
	logFile,
	mawokPid,
	OUT_DIR,
	pressCopy,
	readMawokParentName,
	requirePackage,
	screenshotWindow,
	sendGlobalHotkey,
	showDraft,
	stopMawok,
	typeText,
	waitDraftForeground,
	waitDraftHidden,
	writeSettings,
	countMawokTrayIcons,
	openMawokTrayMenu,
	openSettings
} from './lib.mjs';
import { getClipboard } from '../lib/os.mjs';
import { readLogSince } from '../lib/files.mjs';
import path from 'node:path';

const QUIT_REPEATS = 3;

/** 窓のアイコン (WM_GETICON の大きいアイコンか、窓のクラスのアイコン) があるか */
async function hasWindowIcon(hwnd) {
	const stdout = await runPowerShell(
		`
if (-not ([System.Management.Automation.PSTypeName]'GpuiCheckIcon').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class GpuiCheckIcon {
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] static extern IntPtr GetClassLongPtrW(IntPtr hWnd, int index);
    public static bool Has(IntPtr hWnd) {
        // WM_GETICON (0x7F) の ICON_BIG (1)・ICON_SMALL (0)、窓のクラスの GCLP_HICON (-14)・GCLP_HICONSM (-34)
        return SendMessageW(hWnd, 0x7F, (IntPtr)1, IntPtr.Zero) != IntPtr.Zero
            || SendMessageW(hWnd, 0x7F, IntPtr.Zero, IntPtr.Zero) != IntPtr.Zero
            || GetClassLongPtrW(hWnd, -14) != IntPtr.Zero
            || GetClassLongPtrW(hWnd, -34) != IntPtr.Zero;
    }
}
"@
}
[GpuiCheckIcon]::Has([IntPtr][long]$args[0])
`,
		[String(BigInt(hwnd))]
	);
	return stdout.trim() === 'True';
}

describe('入れた MSIX 版の起動', () => {
	let pkg;
	let mark;

	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
	});

	after(async () => {
		await closeLeftoverTrayMenu(await mawokPid().catch(() => null)).catch(() => {});
		await stopMawok();
	});

	test('初めての起動: 配る形の実行ファイルだけで動き、テキストウィンドウを出す', async (t) => {
		await captureOnFailure(t, async () => {
			// VM には cargo のソースの場所 (依存のフォルダー) が無いので、開発版のようにシェーダーをそこから読むと起動できない
			assert.equal(fs.existsSync(path.join(process.env.USERPROFILE, '.cargo')), false);
			mark = await launch(pkg);
			await waitFor(isDraftWindowVisible, (visible) => visible, {
				label: '初めての起動で出るテキストウィンドウ'
			});
			const hwnd = await getDraftWindowHandle();
			assert.equal(await hasWindowIcon(hwnd), true, 'テキストウィンドウにアイコンがある');
			assert.equal((await readMawokParentName()).toLowerCase(), 'explorer.exe');
			fs.writeFileSync(path.join(OUT_DIR, 'uia-draft.txt'), await dumpUia(hwnd));
			await screenshotWindow(hwnd, 'draft-first-launch');
			// 打てる (入力欄にフォーカスがある) ことを、コピーの中身で見る
			await imeOff();
			await typeText('first');
			await pressCopy();
			await waitDraftHidden('コピーのキーで隠れる');
			assert.equal(await getClipboard(), 'first');
		});
	});

	test('2回目の起動: スタートメニューから起動するとトレイに常駐し、ホットキーで出る', async (t) => {
		await captureOnFailure(t, async () => {
			await stopMawok();
			await launch(pkg);
			assert.equal((await readMawokParentName()).toLowerCase(), 'explorer.exe');
			await expectStays(isDraftWindowVisible, false, {
				label: 'スタートメニューから起動した後',
				duration: 2000
			});
			assert.equal(await countMawokTrayIcons(), 1, 'トレイのアイコンが1つ');
			await showDraft();
			await sendGlobalHotkey();
			await waitDraftHidden('ホットキーで隠れる');
		});
	});

	test('動いている間にもう一度起動すると、プロセスもトレイのアイコンも増えずにテキストウィンドウが出る', async (t) => {
		await captureOnFailure(t, async () => {
			const pid = await mawokPid();
			await runPowerShell('Start-Process ("shell:AppsFolder\\" + $args[0] + "!Mawok")', [
				pkg.familyName
			]);
			await waitFor(isDraftWindowVisible, (visible) => visible, {
				label: '2つ目の起動でテキストウィンドウが出る'
			});
			// 2つ目は1つ目に頼んで終わる。終わるまでの間は2つ数えることがある
			await waitFor(countMawokProcesses, (count) => count === 1, {
				label: 'mawok.exe が1つに戻る'
			});
			assert.equal(await mawokPid(), pid, '1つ目のプロセスのまま');
			await sendGlobalHotkey();
			await waitDraftHidden('ホットキーで隠れる');
			// Windows 11 では「非表示のアイコン」を開いて数えるので、フォーカスが外れてテキストウィンドウが隠れる。隠した後に数える
			assert.equal(await countMawokTrayIcons(), 1, 'トレイのアイコンが1つ');
		});
	});

	test('トレイのメニューの項目と、表示／非表示・設定…・使い方', async (t) => {
		await captureOnFailure(t, async () => {
			// フォーカスが外れると隠れる設定のままだと、アイコンを押した時点で隠れ、項目では出し直すことになる。
			// 動いている間に設定を替えると、読み直しでメニューが作り直され、開いたメニューが消えることがあるので、起動の前に書く
			await stopMawok();
			writeSettings(pkg, { ...BASE_SETTINGS, hide_text_window_on_blur: false });
			await launch(pkg);
			const pid = await mawokPid();
			let { hwnd } = await openMawokTrayMenu(pid);
			const read = await readTrayMenu(hwnd);
			const items = read.map((item) => item.text);
			fs.writeFileSync(
				path.join(OUT_DIR, 'tray-menu.txt'),
				read.map((item) => `${item.text}\t${item.accelerator}`).join('\n')
			);
			for (const label of Object.values(TRAY_MENU_JA)) {
				assert.ok(
					items.some((text) => text.startsWith(label)),
					`トレイのメニューに「${label}」がありません: ${items.join(', ')}`
				);
			}
			// 表示／非表示の右端に、今のホットキー
			const toggle = read.find((item) => item.text === TRAY_MENU_JA.toggleDraft);
			assert.match(toggle.accelerator, /Ctrl\+Shift\+Space/);

			await clickTrayMenuItem(hwnd, TRAY_MENU_JA.toggleDraft);
			await waitDraftForeground('トレイから出る');
			({ hwnd } = await openMawokTrayMenu(pid));
			await clickTrayMenuItem(hwnd, TRAY_MENU_JA.toggleDraft);
			await waitDraftHidden('トレイから隠れる');

			({ hwnd } = await openMawokTrayMenu(pid));
			await clickTrayMenuItem(hwnd, TRAY_MENU_JA.settings);
			const settings = await waitFor(
				() => findVisibleMawokWindow('設定'),
				(found) => found !== null,
				{ label: 'トレイの「設定…」で設定ウィンドウが出る' }
			);
			fs.writeFileSync(path.join(OUT_DIR, 'uia-settings.txt'), await dumpUia(settings));
			await screenshotWindow(settings, 'settings');

			({ hwnd } = await openMawokTrayMenu(pid));
			await clickTrayMenuItem(hwnd, TRAY_MENU_JA.manual);
			const manual = await waitFor(
				() => findVisibleMawokWindow(TRAY_MENU_JA.manual),
				(found) => found !== null,
				{ label: 'トレイの「使い方」で使い方の窓が出る' }
			);
			await screenshotWindow(manual, 'manual');
		});
	});

	test('トレイの「終了」で終わる。ここまでのログに ERROR の行が無い', async (t) => {
		await captureOnFailure(t, async () => {
			const pid = await mawokPid();
			const { hwnd } = await openMawokTrayMenu(pid);
			await clickTrayMenuItem(hwnd, TRAY_MENU_JA.quit);
			await waitFor(countMawokProcesses, (count) => count === 0, {
				label: 'トレイの「終了」で終わる'
			});
			assert.match(fs.readFileSync(logFile(pkg), 'utf8'), /\[INFO\] (\[[^\]]*\] )?exit$/m);
			assertNoErrorLog(pkg, mark, '起動からトレイの「終了」まで');
		});
	});

	// 窓を残したまま GPUI が終わると、後から届いた入力で ERROR を出すことがある (crates/app/src/windows.rs の quit)。
	// 毎回は起きなかったので、繰り返して見る
	test('設定ウィンドウと使い方を開いたままトレイの「終了」で終えても、ログに ERROR の行が無い', async (t) => {
		await captureOnFailure(t, async () => {
			for (let i = 1; i <= QUIT_REPEATS; i++) {
				const mark = await launch(pkg);
				await openSettings();
				const pid = await mawokPid();
				let { hwnd } = await openMawokTrayMenu(pid);
				await clickTrayMenuItem(hwnd, TRAY_MENU_JA.manual);
				await waitFor(
					() => findVisibleMawokWindow(TRAY_MENU_JA.manual),
					(found) => found !== null,
					{ label: `使い方の窓が出る (${i}回目)` }
				);
				({ hwnd } = await openMawokTrayMenu(pid));
				await clickTrayMenuItem(hwnd, TRAY_MENU_JA.quit);
				await waitFor(countMawokProcesses, (count) => count === 0, {
					label: `トレイの「終了」で終わる (${i}回目)`
				});
				const log = readLogSince(logFile(pkg), mark);
				assert.equal(log.match(/\] exit$/gm)?.length, 1, `終了の記録が1回 (${i}回目)`);
				assertNoErrorLog(pkg, mark, `窓を開いたままの終了 (${i}回目)`);
			}
		});
	});
});
