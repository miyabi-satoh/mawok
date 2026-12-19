// JIS 配列の文字の大きさのキー (e2e/README.md「Windows の確認」)。
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { after, before, describe, test } from 'node:test';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { runPowerShell } from '../lib/os.mjs';
import { waitFor } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	dataDirs,
	launch,
	requirePackage,
	showDraft,
	stopMawok,
	waitDraftHidden,
	writeSettings
} from './lib.mjs';

async function keyboard(hwnd) {
	const stdout = await runPowerShell(
		`
if (-not ([System.Management.Automation.PSTypeName]'E2EKeyboardLayout').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class E2EKeyboardLayout {
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint thread);
    [DllImport("user32.dll")] public static extern uint MapVirtualKeyExW(uint code, uint map, IntPtr layout);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int ToUnicodeEx(uint vk, uint scan, byte[] state, StringBuilder text, int length, uint flags, IntPtr layout);
}
"@
}
$procId = 0
$thread = [E2EKeyboardLayout]::GetWindowThreadProcessId([IntPtr][long]$args[0], [ref]$procId)
$layout = [E2EKeyboardLayout]::GetKeyboardLayout($thread)
$vk = [E2EKeyboardLayout]::MapVirtualKeyExW(0x27, 1, $layout)
$state = New-Object byte[] 256; $state[0x10] = 0x80
$text = New-Object System.Text.StringBuilder 16
$count = [E2EKeyboardLayout]::ToUnicodeEx($vk, 0x27, $state, $text, 16, 0, $layout)
ConvertTo-Json -Compress -InputObject @{ vk = $vk; count = $count; text = $text.ToString() }
`,
		[hwnd]
	);
	return JSON.parse(stdout.trim());
}

describe('文字の大きさのキー', () => {
	let pkg, mark;
	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
		mark = await launch(pkg);
	});
	after(async () => {
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
	});
	test('JIS 配列の Ctrl+Shift+; で文字が大きくなって保存される', async (t) => {
		await captureOnFailure(
			t,
			async () => {
				const hwnd = await showDraft();
				const layout = await keyboard(hwnd);
				assert.ok(
					layout.vk === VK.OEM_PLUS && layout.count === 1 && layout.text === '+',
					`VM のキーボードの配列が JIS でない: ${JSON.stringify(layout)}`
				);
				// 既定 (16) に戻すと、項目ごと消える
				const read = async () => {
					const toml = fs.readFileSync(path.join(dataDirs(pkg).roaming, 'settings.toml'), 'utf8');
					return Number(toml.match(/^text_font_size = (\d+)/m)?.[1] ?? 16);
				};
				// 走査コードも入れて送るので、JIS の配列では「;」のキーを押したのと同じになる
				await sendKeySequence([[VK.CONTROL, VK.SHIFT, VK.OEM_PLUS]]);
				await waitFor(read, (size) => size === 17, { label: '文字の大きさが 17 に保存される' });
				await sendKeySequence([[VK.CONTROL, VK.DIGIT0]]);
				await waitFor(read, (size) => size === 16, { label: '文字の大きさが既定に戻る' });
			},
			async () => {
				await sendKeySequence([[VK.ESCAPE]]);
				await waitDraftHidden('Esc で隠れる');
			}
		);
	});
	test('文字の大きさの操作のログに ERROR の行が無い', () =>
		assertNoErrorLog(pkg, mark, '文字の大きさ'));
});
