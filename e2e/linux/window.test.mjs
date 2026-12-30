import test from 'node:test';
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';
import { DRAFT_TITLE, SETTINGS_TITLE, TRAY_MENU_JA } from '../lib/app-conf.mjs';
import { markLog, SETTINGS_FILE } from '../lib/files.mjs';
import {
	clickPosition,
	clipboardText,
	CONFIG_DIR,
	desktopName,
	dragPosition,
	ensureSessionEnv,
	isDraftVisible,
	KEY,
	launchApp,
	launchDirect,
	LOG_PATH,
	mawokPids,
	mawokWindows,
	pressKeys,
	pressTrayItem,
	quitMawok,
	setClipboard,
	showDraft,
	trayItem,
	typeText,
	waitDraftFocused,
	waitDraftVisible,
	waitStarted,
	copyAndHide
} from '../lib/linux.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';

const execFileAsync = promisify(execFile);

// テキストウィンドウの出し入れを、配る形 (.deb) で見る。初めての起動で出る・トレイ・コピーして隠れる・Esc で隠れてクリップボードを変えない・書きかけが残る・もう一度の起動で出ること・既定のキーで履歴を移ることと、X11 の「常に最前面に表示」を見る。
// Wayland には窓を最前面に保つ口が無いので、「常に最前面に表示」は X11 のセッションでだけ見る (docs/platform.md)

/** 初めての起動の扱いにするため、設定とデバイスのファイルを消す。ログは、落ちたかを最後に数えるので残す (linux.mjs の countCrashes) */
async function clearProfile() {
	await fs.rm(CONFIG_DIR, { recursive: true, force: true });
	const logDir = path.dirname(LOG_PATH);
	const dataDir = path.dirname(logDir);
	for (const name of await fs.readdir(dataDir).catch(() => [])) {
		if (name !== path.basename(logDir))
			await fs.rm(path.join(dataDir, name), { recursive: true, force: true });
	}
}

/** X11 の窓で、題が `Mawok` のものの _NET_WM_STATE */
async function x11DraftState() {
	const { stdout: list } = await execFileAsync('xprop', ['-root', '_NET_CLIENT_LIST']);
	for (const id of list.match(/0x[0-9a-f]+/g) ?? []) {
		const { stdout } = await execFileAsync('xprop', [
			'-id',
			id,
			'WM_CLASS',
			'_NET_WM_NAME',
			'_NET_WM_STATE'
		]);
		if (/WM_CLASS.*"mawok"/.test(stdout) && /_NET_WM_NAME.*= "Mawok"/.test(stdout)) {
			return stdout.match(/_NET_WM_STATE\(ATOM\) = (.*)/)?.[1] ?? '';
		}
	}
	return null;
}

/**
 * 窓が1つ出て、デスクトップが置き終えた枠。GNOME は、出た直後の窓の枠を幅0・位置 (0, 0) で返すことがあり、その枠から押す所を
 * 決めると左上の「アクティビティ」を押して、アクティビティの画面を開いてしまう (ubuntu-2404・ubuntu-2604)。大きさが付き、
 * 続けて2回読んで変わらなくなるまで待つ
 */
async function placedWindow(title, label) {
	let previous;
	const [win] = await waitFor(
		() => mawokWindows(title),
		(windows) => {
			const frame = windows.length === 1 ? JSON.stringify(windows[0].frame) : undefined;
			const placed =
				frame !== undefined &&
				windows[0].frame[2] > 0 &&
				windows[0].frame[3] > 0 &&
				frame === previous;
			previous = frame;
			return placed;
		},
		{ interval: 200, label }
	);
	return win;
}

/** アプリがタイトルバーと枠を描くのは GNOME の Wayland だけなので、ほかでは飛ばして true を返す */
function skippedWithoutTitleBar(t) {
	if (desktopName() === 'gnome' && process.env.XDG_SESSION_TYPE === 'wayland') return false;
	t.skip('GNOME Wayland のクライアント装飾を確認する');
	return true;
}

/** テキストウィンドウを出し、置き終えた枠を返す。GNOME 46 は出た窓にフォーカスを渡さないことがあるので、フォーカスは待たない */
async function placedDraftFrame() {
	launchDirect(['--toggle']);
	await waitDraftVisible(true);
	return (await placedWindow(DRAFT_TITLE, 'テキストウィンドウ')).frame;
}

/** 窓をドラッグした後も出たままで、続けて書いてコピーできるのを確かめる */
async function expectStillWritable(label, text) {
	await expectStays(isDraftVisible, true, { label: `${label}も出ている`, duration: 1500 });
	await waitDraftFocused(`${label}のフォーカス`);
	await pressKeys(KEY.ctrl, KEY.a);
	await typeText(text);
	await copyAndHide(text);
}

test.describe('Linux: テキストウィンドウ', () => {
	test.before(async () => {
		await ensureSessionEnv();
		await quitMawok();
	});

	test.after(async () => {
		await quitMawok();
	});

	test('初めての起動で、テキストウィンドウを出し、トレイに常駐する', async () => {
		await clearProfile();
		const mark = markLog(LOG_PATH);
		launchDirect();
		await waitStarted(mark);
		await waitDraftVisible(true, '初めての起動でテキストウィンドウが出る');
		assert.notEqual(await trayItem(), null, 'トレイにアイコンがある');
	});

	test('Esc で隠すとクリップボードを変えず、書きかけは次に出したときに残っている', async () => {
		await launchApp();
		await setClipboard('before');
		await showDraft('mawok --toggle で出る');
		await typeText('keep me');
		await pressKeys(KEY.esc);
		await waitDraftVisible(false, 'Esc で隠れる');
		await expectStays(clipboardText, 'before', {
			label: 'Esc ではクリップボードを変えない',
			duration: 1000
		});
		await showDraft('もう一度出す');
		await copyAndHide('keep me', '残っていた書きかけをコピーする');
	});

	test('動いているときにもう一度起動すると、2つ目は起動せず、テキストウィンドウを出す', async () => {
		const [pid] = await mawokPids();
		assert.equal(await isDraftVisible(), false);
		launchDirect();
		await waitDraftVisible(true, 'もう一度の起動でテキストウィンドウが出る');
		await expectStays(async () => (await mawokPids()).join(','), String(pid), {
			label: 'プロセスは1つのまま',
			duration: 1000
		});
		await pressKeys(KEY.esc);
		await waitDraftVisible(false);
	});

	test('既定の Ctrl+PageUp・Ctrl+PageDown が、デスクトップに取られずに届き、履歴を移る', async () => {
		await launchApp();
		for (const text of ['older', 'newer']) {
			await showDraft();
			await pressKeys(KEY.ctrl, KEY.a);
			await typeText(text);
			await copyAndHide(text);
		}
		await showDraft();
		await pressKeys(KEY.ctrl, KEY.pageUp);
		await pressKeys(KEY.ctrl, KEY.pageUp);
		await pressKeys(KEY.ctrl, KEY.pageDown);
		// 新しい方へ戻るとカーソルは末尾に置かれるので、打った文字は後ろに付く
		await typeText('Z');
		await copyAndHide('newerZ', '2つ前へ移ってから1つ戻った履歴');
	});

	test('GNOME Wayland のタイトルバーで設定とテキストウィンドウを閉じる', async (t) => {
		if (skippedWithoutTitleBar(t)) return;
		await launchApp();
		await pressTrayItem(TRAY_MENU_JA.settings);
		const settings = await placedWindow(SETTINGS_TITLE, '設定の窓');
		// GNOME の frame はクライアント側の影を除いた矩形。Ubuntu の閉じるボタンは右端の幅 34px。
		const close = async ([x, y, width]) => {
			await clickPosition(x + width - 17, y + 17);
		};
		await close(settings.frame);
		await waitFor(
			() => mawokWindows(SETTINGS_TITLE),
			(w) => w.length === 0,
			{ label: '設定が閉じる' }
		);
		await close(await placedDraftFrame());
		await waitDraftVisible(false, 'タイトルバーで隠れる');
	});

	test('GNOME Wayland でテキストウィンドウをタイトルバーで動かしても隠れず、続けて書ける', async (t) => {
		if (skippedWithoutTitleBar(t)) return;
		await launchApp();
		const [x, y] = await placedDraftFrame();
		// 題の文字の上を押して、右下へ動かす (右端は窓の操作のボタン。GNOME 46 は窓を左上の隅に出すので、左と上へは動かない)。
		// GNOME 46 は直前のクリックの後に出た窓にフォーカスを渡さないことがあり、そのときは押したことで前面になってから動く
		await dragPosition(x + 80, y + 17, 120, 60);
		await waitFor(
			() => mawokWindows(DRAFT_TITLE),
			(w) => w.length === 1 && (w[0].frame[0] !== x || w[0].frame[1] !== y),
			{ label: '窓が動く' }
		);
		await expectStillWritable('動かした後', 'moved');
	});

	test('GNOME Wayland でテキストウィンドウの端を引いて大きさを変えても隠れず、続けて書ける', async (t) => {
		if (skippedWithoutTitleBar(t)) return;
		await launchApp();
		const [x, y, width, height] = await placedDraftFrame();
		await dragPosition(x + width + 1, y + height + 1, 60, 40);
		await waitFor(
			() => mawokWindows(DRAFT_TITLE),
			(w) => w.length === 1 && w[0].frame[2] > width && w[0].frame[3] > height,
			{ label: '窓が大きくなる' }
		);
		await expectStillWritable('大きさを変えた後', 'resized');
	});

	test('X11 では「常に最前面に表示」で窓を最前面に保ち、オフにすると外す', async (t) => {
		if (process.env.XDG_SESSION_TYPE !== 'x11') {
			t.skip('Wayland には窓を最前面に保つ口が無い');
			return;
		}
		await launchApp({ textWindowAlwaysOnTop: true });
		launchDirect(['--toggle']);
		await waitDraftVisible(true);
		await waitFor(x11DraftState, (s) => s?.includes('_NET_WM_STATE_ABOVE'), {
			label: '出した窓に _NET_WM_STATE_ABOVE が付く'
		});
		// 動いている間に設定のファイルで切り替える (ほかのデバイスやエディターで変えたときと同じ道)
		const file = path.join(CONFIG_DIR, SETTINGS_FILE);
		const text = await fs.readFile(file, 'utf8');
		await fs.writeFile(
			file,
			text.replace(/text_window_always_on_top = true/, 'text_window_always_on_top = false')
		);
		await waitFor(x11DraftState, (s) => s !== null && !s.includes('_NET_WM_STATE_ABOVE'), {
			label: 'オフにすると _NET_WM_STATE_ABOVE が外れる'
		});
	});
});
