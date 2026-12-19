// 窓の形と位置 (e2e/README.md「Windows の確認」)。
// - テキストウィンドウ: 最小化・最大化のボタンがない、最小の大きさより小さくならない、タスクバーと Alt+Tab に出ない、
//   動かした位置と大きさが、隠して出し直しても起動し直しても残る
// - 設定ウィンドウ: 最小の大きさ、位置と大きさの保存、辞書のスクロール、タスクバーと Alt+Tab、アイコンの下地

import assert from 'node:assert/strict';
import { after, before, describe, test } from 'node:test';
import { DRAFT_MIN_SIZE, SETTINGS_MIN_SIZE, SETTINGS_TITLE } from '../lib/app-conf.mjs';
import { dragBottomRightCorner, sendKeySequence, VK } from '../lib/input.mjs';
import { runPowerShell } from '../lib/os.mjs';
import { waitFor } from '../lib/wait.mjs';
import { appearsInAltTab, moveWindow, near, readWindow, WINDOW_TYPE } from '../lib/window.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	launch,
	openSettings,
	closeSettings,
	writeReplacements,
	changeReplacements,
	readUiaElements,
	showSettingsCategory,
	requirePackage,
	showDraft,
	stopMawok,
	waitDraftHidden,
	writeSettings,
	LOCAL_REDIRECTED,
	readMawokTaskbarButtons,
	screenshot
} from './lib.mjs';

/**
 * タスクバーの、名前が `name` で始まるボタンを撮り、アイコンがアクセントの色の下地に載っているかを見る
 * (e2e/lib/msix.mjs の measureTaskbarIconPlate と同じ見方。下地に載ると13%ほど、下地なしでは0だった)
 */
async function measureTaskbarIconPlate(prefixes) {
	const buttons = await readMawokTaskbarButtons();
	const button = buttons.find((candidate) => prefixes.some((p) => candidate.name.startsWith(p)));
	if (!button) {
		throw new Error(
			`タスクバーに Mawok のボタンがありません: ${buttons.map((b) => b.name).join(', ')}`
		);
	}
	const { x, y, width, height } = button.rect;
	const stdout = await runPowerShell(
		`${WINDOW_TYPE}
Add-Type -AssemblyName System.Drawing
$x = [int]$args[0]; $y = [int]$args[1]; $width = [int]$args[2]; $height = [int]$args[3]
$bitmap = New-Object System.Drawing.Bitmap $width, $height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($x, $y, 0, 0, $bitmap.Size)
$graphics.Dispose()
$palette = (Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent').AccentPalette
$rows = [int]($height * 0.75)
$background = $bitmap.GetPixel([int]($width * 0.15), [int]($height * 0.15))
$accent = 0
for ($py = 0; $py -lt $rows; $py++) {
    for ($px = 0; $px -lt $width; $px++) {
        $c = $bitmap.GetPixel($px, $py)
        if ([math]::Abs($c.R - $background.R) + [math]::Abs($c.G - $background.G) + [math]::Abs($c.B - $background.B) -le 40) { continue }
        for ($i = 0; $i -lt 8; $i++) {
            if ([math]::Abs($c.R - $palette[$i * 4]) + [math]::Abs($c.G - $palette[$i * 4 + 1]) + [math]::Abs($c.B - $palette[$i * 4 + 2]) -lt 30) { $accent++; break }
        }
    }
}
$bitmap.Dispose()
ConvertTo-Json -Compress -InputObject @{ counted = $width * $rows; accent = $accent }
`,
		[x, y, width, height].map(String)
	);
	return { name: button.name, ...JSON.parse(stdout.trim()) };
}

describe('窓の形と位置', () => {
	let pkg;
	let mark;

	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
		writeReplacements(pkg, []);
		mark = await launch(pkg);
	});

	after(async () => {
		await stopMawok();
		writeReplacements(pkg, []);
	});

	test('テキストウィンドウ: 最小化・最大化のボタンがなく、タスクバーと Alt+Tab に出ず、最小の大きさより小さくならない', async (t) => {
		await captureOnFailure(t, async () => {
			const hwnd = await showDraft();
			const before = await readWindow(hwnd);
			assert.equal(before.minimizeBox, false, '最小化のボタンがない');
			assert.equal(before.maximizeBox, false, '最大化のボタンがない');
			assert.equal(appearsInAltTab(before), false, 'Alt+Tab に出ない');
			assert.equal(before.toolWindow, true, 'タスクバーに出ない (ツールウィンドウ)');
			// SetWindowPos は最小の大きさを通り抜けるので、本物のドラッグで縮める
			await dragBottomRightCorner(hwnd, -2000, -2000);
			const after = await waitFor(
				() => readWindow(hwnd),
				(w) => w.client.width < before.client.width,
				{ label: 'ドラッグで縮む' }
			);
			near(after.client.width, Math.round(DRAFT_MIN_SIZE.width * after.scale), '最小の幅');
			near(after.client.height, Math.round(DRAFT_MIN_SIZE.height * after.scale), '最小の高さ');
			// 次のテストのホットキーが、出したままの窓を隠してしまわないよう隠しておく
			await sendKeySequence([[VK.ESCAPE]]);
			await waitDraftHidden('Esc で隠れる');
		});
	});

	test('テキストウィンドウ: 動かした位置と大きさが、隠して出し直しても起動し直しても残る', async (t) => {
		await captureOnFailure(t, async () => {
			let hwnd = await showDraft();
			const placed = { x: 300, y: 200, width: 760, height: 460 };
			await moveWindow(hwnd, placed);
			await sendKeySequence([[VK.ESCAPE]]);
			await waitDraftHidden('Esc で隠れる');
			hwnd = await showDraft('出し直す');
			let shown = (await readWindow(hwnd)).window;
			for (const key of Object.keys(placed)) near(shown[key], placed[key], `出し直した ${key}`);
			await sendKeySequence([[VK.ESCAPE]]);
			await waitDraftHidden('Esc で隠れる');

			await stopMawok();
			await launch(pkg);
			hwnd = await showDraft('起動し直して出す');
			shown = (await readWindow(hwnd)).window;
			for (const key of Object.keys(placed)) near(shown[key], placed[key], `起動し直した ${key}`);
			await sendKeySequence([[VK.ESCAPE]]);
			await waitDraftHidden('Esc で隠れる');
		});
	});

	test('設定ウィンドウ: タスクバーと Alt+Tab に出て、最大化のボタンがなく、アイコンが下地に載らない', async (t) => {
		await captureOnFailure(
			t,
			async () => {
				const settings = await openSettings();
				const read = await readWindow(settings);
				assert.equal(appearsInAltTab(read), true, 'Alt+Tab に出る');
				assert.equal(read.maximizeBox, false, '最大化のボタンがない');
				if (!LOCAL_REDIRECTED) {
					// Windows 10 のタスクバーは UI Automation でボタンを引けなかった (VM の win10-22h2 で、根からもボタンの一覧の窓からも空)。
					// タスクバーに出ることは上のスタイル (Alt+Tab に出る窓) で見て、ボタンの下地は撮った画面を人が見る
					await screenshot('taskbar-settings');
					return;
				}
				const buttons = await waitFor(
					readMawokTaskbarButtons,
					(list) =>
						list.some((b) => b.name.startsWith('Mawok') || b.name.startsWith(SETTINGS_TITLE)),
					{ label: 'タスクバーに設定ウィンドウのボタンが出る' }
				);
				assert.ok(buttons.length > 0);
				const plate = await measureTaskbarIconPlate(['Mawok', SETTINGS_TITLE]);
				assert.ok(
					plate.accent / plate.counted < 0.02,
					`タスクバーのボタンにアクセントの色が多く出ています (下地に載っている見込み): ${JSON.stringify(plate)}`
				);
			},
			async () => {
				await closeSettings();
			}
		);
	});

	test('設定ウィンドウ: 最小の大きさより小さくならず、動かした位置と大きさが閉じて開き直しても起動し直しても残る', async (t) => {
		await captureOnFailure(
			t,
			async () => {
				let hwnd = await openSettings();
				await moveWindow(hwnd, { x: 200, y: 100, width: 900, height: 700 });
				await dragBottomRightCorner(hwnd, -2000, -2000);
				const shrunk = await waitFor(
					() => readWindow(hwnd),
					(w) => w.client.width < 700,
					{ label: '設定を縮める' }
				);
				near(
					shrunk.client.width,
					Math.round(SETTINGS_MIN_SIZE.width * shrunk.scale),
					'設定の最小の幅'
				);
				near(
					shrunk.client.height,
					Math.round(SETTINGS_MIN_SIZE.height * shrunk.scale),
					'設定の最小の高さ'
				);
				const placed = { x: 300, y: 200, width: 760, height: 600 };
				await moveWindow(hwnd, placed);
				await closeSettings();
				hwnd = await openSettings();
				for (const key of Object.keys(placed))
					near((await readWindow(hwnd)).window[key], placed[key], `開き直した ${key}`);
				await closeSettings();
				await stopMawok();
				await launch(pkg);
				hwnd = await openSettings();
				for (const key of Object.keys(placed))
					near((await readWindow(hwnd)).window[key], placed[key], `起動し直した ${key}`);
			},
			async () => {
				await closeSettings();
			}
		);
	});

	test('設定ウィンドウ: 置き換え辞書の行を増やしても大きさが変わらず、中でスクロールする', async (t) => {
		await captureOnFailure(
			t,
			async () => {
				await changeReplacements(pkg, [{ from: 'one', to: '一' }]);
				const hwnd = await openSettings();
				await showSettingsCategory(hwnd, 'コピーの整え');
				await waitFor(
					() => readUiaElements(hwnd, '置き換える前の文字列'),
					(rows) => rows.length === 1,
					{ label: '辞書の1行' }
				);
				const before = (await readWindow(hwnd)).window;
				await changeReplacements(
					pkg,
					Array.from({ length: 15 }, (_, i) => ({ from: `from${i}`, to: `to${i}` }))
				);
				const rows = await waitFor(
					() => readUiaElements(hwnd, '置き換える前の文字列'),
					(items) => items.length === 15,
					{ label: '辞書の15行' }
				);
				const after = (await readWindow(hwnd)).window;
				for (const key of ['x', 'y', 'width', 'height'])
					near(after[key], before[key], `辞書の変更後の ${key}`);
				assert.ok(
					rows.at(-1).rect.y + rows.at(-1).rect.height > after.y + after.height,
					'最後の行が窓の下にある'
				);
			},
			async () => {
				await closeSettings();
				writeReplacements(pkg, []);
			}
		);
	});

	test('窓の出し入れのログに ERROR の行が無い', () => {
		assertNoErrorLog(pkg, mark, '窓の形と位置');
	});
});
