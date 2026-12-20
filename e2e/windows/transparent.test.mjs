// テキストウィンドウの背景の透過を、画面を撮って画素で見る (e2e/README.md「Windows の確認」)。
// OS が窓を背後と重ねて描いた結果は、実物でしか分からない。切り替えの操作・保存・どこを塗るかは、UI テストが見る
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import fs from 'node:fs';
import path from 'node:path';
import { after, before, describe, test } from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { powerShellArgs } from '../lib/os.mjs';
import { assertOpaque, assertTransparent } from '../lib/transparency.mjs';
import { waitFor } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	changeSettings,
	dataDirs,
	imeOff,
	launch,
	requirePackage,
	screenshot,
	showDraft,
	stopMawok,
	typeText,
	waitDraftHidden,
	writeSettings
} from './lib.mjs';

const OPACITY = 40;

/**
 * 画面の全体を、ライトの背景ともダークの背景とも見分けられる2色で塗った窓を、背後に出す。
 * 確認を流すコンソールの黒い窓はダークの背景と色が近く、壁紙は回ごとに変わるため
 */
async function openBackdrop() {
	const script = `
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = 'None'
$form.WindowState = 'Maximized'
$form.ShowInTaskbar = $false
$form.TopMost = $true
$form.BackColor = [System.Drawing.Color]::FromArgb(30, 110, 200)
$right = New-Object System.Windows.Forms.Panel
$right.Dock = 'Right'
$right.Width = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width / 2
$right.BackColor = [System.Drawing.Color]::FromArgb(200, 110, 40)
$form.Controls.Add($right)
# ほかの窓より前に出してから最前面をやめ、テキストウィンドウの背後に残す
$form.Add_Shown({ $form.TopMost = $false; [Console]::Out.WriteLine('shown'); [Console]::Out.Flush() })
[System.Windows.Forms.Application]::Run($form)
`;
	const child = spawn('powershell', powerShellArgs(script), {
		stdio: ['ignore', 'pipe', 'inherit']
	});
	await Promise.race([
		once(child.stdout, 'data'),
		once(child, 'exit').then(() => {
			throw new Error('背後の窓を出せません');
		})
	]);
	return child;
}

describe('テキストウィンドウの背景の透過', () => {
	let pkg, mark, backdrop;
	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, { ...BASE_SETTINGS, theme: 'light', text_window_opacity: OPACITY });
		mark = await launch(pkg);
		backdrop = await openBackdrop();
	});
	after(async () => {
		backdrop?.kill();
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
			// 文字の見え方を、人が画面で見るために入れる。書きかけは残るので、ダークの画面にも写る
			await imeOff();
			await typeText('transparent background');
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
