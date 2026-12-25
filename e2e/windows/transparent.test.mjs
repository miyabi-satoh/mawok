// テキストウィンドウの背景の透過を、画面を撮って画素で見る (e2e/README.md「Windows の確認」)。
// OS が窓を背後と重ねて描いた結果は、実物でしか分からない。設定のつまみ・保存・どこを塗るかは、UI テストが見る
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import test from 'node:test';
import { powerShellArgs } from '../lib/os.mjs';
import { checkInitiallyTransparent, checkOpacityChange } from '../lib/transparency.mjs';
import { sleep } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	changeSettings,
	hideDraft,
	imeOff,
	launch,
	preparePackage,
	screenshot,
	showDraft,
	stopMawok,
	typeText,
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

test.describe('テキストウィンドウの背景の透過', () => {
	let pkg, mark, backdrop;
	test.before(async () => {
		pkg = await preparePackage({ ...BASE_SETTINGS, theme: 'light' });
		mark = await launch(pkg);
		backdrop = await openBackdrop();
	});
	test.after(async () => {
		backdrop?.kill();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
	});

	/** 窓の出し入れの動きが終わるのを待って撮る */
	const shoot = async (name) => {
		await sleep(1000);
		return screenshot(`transparent-${name}`);
	};

	/** `theme` のまま不透明度の設定を替え、読み直されるまで待つ */
	const setTransparent = (theme) => (transparent) =>
		changeSettings(pkg, {
			...BASE_SETTINGS,
			theme,
			text_window_opacity: transparent ? OPACITY : 100
		});

	test('不透明度を下げると背後が透け、100% にすると不透明に戻る', async (t) => {
		await captureOnFailure(t, async () => {
			await showDraft();
			// 文字の見え方を、人が画面で見るために入れる。書きかけは残るので、ダークの画面にも写る
			await imeOff();
			await typeText('transparent background');
			await checkOpacityChange(
				{ shoot, setTransparent: setTransparent('light'), hideDraft },
				OPACITY / 100
			);
		});
	});

	test('不透明度を下げておくと、出した時から透ける', async (t) => {
		await captureOnFailure(t, async () => {
			await changeSettings(pkg, {
				...BASE_SETTINGS,
				theme: 'dark',
				text_window_opacity: OPACITY
			});
			await showDraft();
			await checkInitiallyTransparent(
				{ shoot, setTransparent: setTransparent('dark'), hideDraft },
				OPACITY / 100
			);
		});
		assertNoErrorLog(pkg, mark, '不透明度を変えた後');
	});
});
