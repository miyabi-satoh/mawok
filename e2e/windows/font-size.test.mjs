// JIS 配列の文字の大きさのキー (e2e/README.md「Windows の確認」)。
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { DEFAULT_FONT_SIZE, fontSizeOf } from '../lib/files.mjs';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { runPowerShell } from '../lib/os.mjs';
import { waitFor } from '../lib/wait.mjs';
import {
	assertNoErrorLog,
	hideDraft,
	launch,
	preparePackage,
	settingsFile,
	showDraft,
	stopMawok,
	withCleanup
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

test.describe('文字の大きさのキー', () => {
	let pkg, mark;
	test.before(async () => {
		pkg = await preparePackage();
		mark = await launch(pkg);
	});
	test.after(async () => {
		await stopMawok();
	});
	test('JIS 配列の Ctrl+Shift+; で文字が大きくなって保存される', async (t) => {
		await withCleanup(
			t,
			async () => {
				const hwnd = await showDraft();
				const layout = await keyboard(hwnd);
				assert.ok(
					layout.vk === VK.OEM_PLUS && layout.count === 1 && layout.text === '+',
					`VM のキーボードの配列が JIS でない: ${JSON.stringify(layout)}`
				);
				const read = async () => fontSizeOf(fs.readFileSync(settingsFile(pkg), 'utf8'));
				// 走査コードも入れて送るので、JIS の配列では「;」のキーを押したのと同じになる
				await sendKeySequence([[VK.CONTROL, VK.SHIFT, VK.OEM_PLUS]]);
				await waitFor(read, (size) => size === 17, { label: '文字の大きさが 17 に保存される' });
				await sendKeySequence([[VK.CONTROL, VK.DIGIT0]]);
				await waitFor(read, (size) => size === DEFAULT_FONT_SIZE, {
					label: '文字の大きさが既定に戻る'
				});
			},
			async () => {
				await hideDraft();
			}
		);
	});
	test('文字の大きさの操作のログに ERROR の行が無い', () =>
		assertNoErrorLog(pkg, mark, '文字の大きさ'));
});
