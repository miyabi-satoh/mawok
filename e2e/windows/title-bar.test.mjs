// OS が描くタイトルバーの明暗 (e2e/README.md「Windows の確認」)。
// 設定の「テーマ」がライト・ダークなら OS のテーマによらずその明暗に、「システム」なら OS のテーマに合う。
// 開いたままの設定ウィンドウ・出し直したテキストウィンドウの、タイトルバーの画素で見る

import { after, before, describe, test } from 'node:test';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { runPowerShell } from '../lib/os.mjs';
import { waitFor } from '../lib/wait.mjs';
import { moveWindow, raiseWindow, readVisibleFrame } from '../lib/window.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	changeSettings,
	launch,
	openSettings,
	requirePackage,
	screenshotWindow,
	showDraft,
	stopMawok,
	waitDraftHidden,
	writeSettings
} from './lib.mjs';

/** OS の「アプリ モード」を替え、動いているアプリに知らせる (Windows の設定で替えたときと同じ値と知らせ) */
async function setSystemDark(dark) {
	await runPowerShell(
		`
if (-not ([System.Management.Automation.PSTypeName]'TitleBarCheckTheme').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class TitleBarCheckTheme {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr SendMessageTimeoutW(IntPtr hWnd, uint msg, IntPtr wParam, string lParam, uint flags, uint timeout, out IntPtr result);
    // HWND_BROADCAST へ WM_SETTINGCHANGE (0x1A) を送る。応えない窓は SMTO_ABORTIFHUNG で飛ばす
    public static void Broadcast() { IntPtr result; SendMessageTimeoutW((IntPtr)0xffff, 0x1A, IntPtr.Zero, "ImmersiveColorSet", 2, 2000, out result); }
}
"@
}
Set-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize' AppsUseLightTheme ([int]$args[0]) -Type DWord
[TitleBarCheckTheme]::Broadcast()
`,
		[dark ? 0 : 1]
	);
}

/** タイトルバーの明るさ (0〜255)。題名と閉じるボタンを避けた所の、縦1列の平均 */
async function titleBarBrightness(hwnd) {
	await raiseWindow(hwnd);
	const frame = await readVisibleFrame(hwnd);
	const stdout = await runPowerShell(
		`
Add-Type -AssemblyName System.Drawing
$bitmap = New-Object System.Drawing.Bitmap 1, 12
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen([int]$args[0], [int]$args[1], 0, 0, $bitmap.Size)
$graphics.Dispose()
$sum = 0
for ($y = 0; $y -lt 12; $y++) { $c = $bitmap.GetPixel(0, $y); $sum += ($c.R + $c.G + $c.B) / 3 }
$bitmap.Dispose()
[int]($sum / 12)
`,
		[Math.round(frame.x + frame.width * 0.6), Math.round(frame.y + 6)]
	);
	return Number(stdout.trim());
}

/** タイトルバーが `dark` の明暗になるまで待つ */
async function waitTitleBar(hwnd, dark, label) {
	await waitFor(
		() => titleBarBrightness(hwnd),
		(value) => (dark ? value < 90 : value > 165),
		{ label: `${label}: タイトルバーが${dark ? 'ダーク' : 'ライト'}`, timeout: 10000 }
	);
}

describe('タイトルバーの明暗', () => {
	let pkg;
	let mark;

	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		await setSystemDark(false);
		writeSettings(pkg, { ...BASE_SETTINGS, theme: 'light' });
		mark = await launch(pkg);
	});

	after(async () => {
		await setSystemDark(false);
		await stopMawok();
	});

	test('設定の「テーマ」に合い、OS のテーマを替えても変わらず、「システム」なら OS に合う', async (t) => {
		await captureOnFailure(t, async () => {
			const settings = await openSettings();
			await moveWindow(settings, { x: 80, y: 80, width: 900, height: 600 });
			await waitTitleBar(settings, false, 'OS ライト・テーマ ライト');
			// 開いたまま替えても、すぐ描き直される
			await changeSettings(pkg, { ...BASE_SETTINGS, theme: 'dark' });
			await waitTitleBar(settings, true, 'OS ライト・テーマ ダーク');
			await screenshotWindow(settings, 'title-bar-settings-dark');
			await setSystemDark(true);
			await changeSettings(pkg, { ...BASE_SETTINGS, theme: 'light' });
			await waitTitleBar(settings, false, 'OS ダーク・テーマ ライト');
			// OS のテーマが替わった知らせの後も、決めたテーマのまま
			await setSystemDark(false);
			await changeSettings(pkg, { ...BASE_SETTINGS, theme: 'dark' });
			await waitTitleBar(settings, true, 'OS ライトに戻す・テーマ ダーク');
			await setSystemDark(true);
			await setSystemDark(false);
			await waitTitleBar(settings, true, 'OS のテーマの知らせの後・テーマ ダーク');

			await changeSettings(pkg, { ...BASE_SETTINGS, theme: 'system' });
			await waitTitleBar(settings, false, 'OS ライト・テーマ システム');
			await setSystemDark(true);
			await waitTitleBar(settings, true, 'OS ダーク・テーマ システム');
			await setSystemDark(false);
			await waitTitleBar(settings, false, 'OS ライトに戻す・テーマ システム');
		});
	});

	test('テキストウィンドウのタイトルバーも、設定の「テーマ」に合う', async (t) => {
		await captureOnFailure(t, async () => {
			await stopMawok();
			writeSettings(pkg, { ...BASE_SETTINGS, theme: 'dark' });
			await launch(pkg);
			const draft = await showDraft();
			await waitTitleBar(draft, true, 'テキストウィンドウ・テーマ ダーク');
			await screenshotWindow(draft, 'title-bar-draft-dark');
			await sendKeySequence([[VK.ESCAPE]]);
			await waitDraftHidden('Esc で隠れる');
		});
	});

	test('テーマの切り替えのログに ERROR の行が無い', () =>
		assertNoErrorLog(pkg, mark, 'テーマの切り替え'));
});
