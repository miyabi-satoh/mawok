import test from 'node:test';
import assert from 'node:assert/strict';
import { markLog, readLogSince } from '../lib/files.mjs';
import {
	activeWindow,
	bindHotkey,
	clipboardText,
	DESKTOP_FILE,
	ensureSessionEnv,
	isDraftVisible,
	KEY,
	launchFromAppList,
	launchOtherWindow,
	LOG_PATH,
	mawokPids,
	pressHotkey,
	pressKeys,
	processCgroup,
	processEnv,
	quitMawok,
	stopUnitOf,
	trayItem,
	typeText,
	unbindHotkey,
	waitDraftVisible,
	waitStarted,
	writeTestSettings
} from '../lib/linux.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';

// 利用者がたどる起動と終了の入口を、Linux で通す。ほかの確認は WebDriver (tauri-driver) が実行ファイルを直に起動するので、
// ここで、アプリの一覧 (.desktop) からの起動・動いていないときの `mawok --toggle`・ログアウトでの終了を通す。
// 代えている所と違いは、知識ベースの e2e-coverage.md「起動と終了の入口」に書く。
// ADR: ログアウトは、GNOME (gnome-session) も uwsm (Omarchy の Hyprland) も、アプリの入った systemd の scope を止めて
// SIGTERM を送る。本物のログアウトはセッションごと切れて続きを回せないので、起動した scope を `systemctl --user stop` で止める

// 終了まで書き切ったことを、RunEvent::Exit で書くログの行で見る
const EXIT_LINE = /\[INFO\] exit$/m;
const SIGTERM_LINE = /\[INFO\] received signal 15: exit$/m;

/** 終わらせた後、プロセスが終わり、SIGTERM から終了の処理 (履歴を書き切る) を通ったことを見る */
async function waitExited(mark, label) {
	await waitFor(mawokPids, (pids) => pids.length === 0, { timeout: 10_000, label });
	const log = readLogSince(LOG_PATH, mark);
	assert.match(log, SIGTERM_LINE, `${label}: SIGTERM を受けて終わる (ログ: ${log})`);
	assert.match(log, EXIT_LINE, `${label}: 終了の処理を通って終わる`);
}

async function onlyPid() {
	const pids = await mawokPids();
	assert.equal(pids.length, 1, `Mawok のプロセスが1つ (${pids.join(', ')})`);
	return pids[0];
}

test.describe('Linux: 起動と終了の入口', () => {
	let other;

	test.before(async () => {
		await ensureSessionEnv();
		await quitMawok();
		// 設定を置いて、初めての起動の扱い (下書きを一度出す) にしない
		await writeTestSettings();
		other = await launchOtherWindow();
		await bindHotkey('toggle');
	});

	test.after(async () => {
		await quitMawok();
		await other?.close();
		await unbindHotkey().catch(() => {});
	});

	test('アプリの一覧 (.desktop) から起動すると、下書きを出さずにトレイに常駐し、mawok --toggle で出し入れできる', async () => {
		const mark = markLog(LOG_PATH);
		launchFromAppList();
		await waitStarted(mark);
		const pid = await onlyPid();
		assert.equal(
			(await processEnv(pid)).GIO_LAUNCHED_DESKTOP_FILE,
			DESKTOP_FILE,
			'.desktop の Exec から起動している (GDesktopAppInfo が印を付ける)'
		);
		assert.match(
			await processCgroup(pid),
			/\/app(-graphical)?\.slice\/app-[^/]+\.scope$/,
			'デスクトップがアプリを入れる systemd の scope の中で動いている'
		);
		await expectStays(isDraftVisible, false, {
			label: 'アプリの一覧から起動した後',
			duration: 2000
		});
		assert.notEqual(await trayItem(), null, 'トレイにアイコンがある');

		await other.focus();
		await pressHotkey();
		await waitDraftVisible(true, 'mawok --toggle で下書きの窓が出る');
		await pressHotkey();
		await waitDraftVisible(false, 'もう一度の mawok --toggle で下書きの窓が隠れる');
	});

	test('トレイにだけいるときにログアウトで scope を止められると (SIGTERM)、終了の処理を通って終わる', async () => {
		const pid = await onlyPid();
		assert.equal(await isDraftVisible(), false);
		const mark = markLog(LOG_PATH);
		await stopUnitOf(pid);
		await waitExited(mark, 'scope を止めて終わる');
	});

	test('動いていないときに mawok --toggle を呼ぶと、起動して下書きを出し、入力欄で打てる', async () => {
		assert.deepEqual(await mawokPids(), [], 'Mawok が動いていない');
		await other.focus();
		await waitFor(activeWindow, (w) => w?.app === other.app, { label: 'ほかの窓にフォーカス' });
		const mark = markLog(LOG_PATH);
		await pressHotkey();
		await waitStarted(mark);
		await waitDraftVisible(true, '起動して下書きの窓が出る');
		await waitFor(activeWindow, (w) => w?.app === 'mawok', {
			label: '起動して出した下書きの窓にフォーカスが移る'
		});
		await onlyPid();
		// 入力欄にフォーカスがあることを、打った文字がコピーされることで見る (WebDriver の外で起動しているため)
		await typeText('cold toggle');
		await pressKeys(KEY.ctrl, KEY.enter);
		await waitDraftVisible(false, 'コピーして下書きの窓が隠れる');
		assert.equal(
			await waitFor(clipboardText, (text) => text === 'cold toggle', {
				label: '打った文字がコピーされる'
			}),
			'cold toggle'
		);
	});

	test('書きかけを出したまま SIGTERM を受けても、終了の処理を通って終わる', async () => {
		// 前のテストで、デスクトップのキー設定から起動した (scope はデスクトップしだいなので、同じ SIGTERM を直に送る)
		const pid = await onlyPid();
		await pressHotkey();
		await waitDraftVisible(true, '下書きの窓が出る');
		await waitFor(activeWindow, (w) => w?.app === 'mawok', { label: '下書きの窓にフォーカス' });
		await typeText('unsent draft');
		const mark = markLog(LOG_PATH);
		process.kill(pid, 'SIGTERM');
		await waitExited(mark, '書きかけを出したまま終わる');
	});
});
