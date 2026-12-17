// サインアウト・シャットダウンの終了の知らせ (e2e/README.md「GPUI 版の Windows の確認」)。
// Restart Manager (RmShutdown、強制の終了なし) で WM_QUERYENDSESSION・WM_ENDSESSION を送り、終了の処理 (ログの exit) を通って終わることを見る。
// 本物のサインアウトとの違いは lParam (ENDSESSION_CLOSEAPP) で、Mawok は読まない (e2e/lib/msix.mjs の requestSessionEnd と同じ)

import assert from 'node:assert/strict';
import { after, before, describe, test } from 'node:test';
import { markLog, readLogSince } from '../lib/files.mjs';
import { isMawokRunning } from '../lib/os.mjs';
import { waitFor } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	captureOnFailure,
	imeOff,
	isDraftWindowVisible,
	launch,
	logFile,
	mawokPid,
	requestSessionEnd,
	requirePackage,
	showDraft,
	stopMawok,
	typeText,
	writeSettings
} from './lib.mjs';

describe('サインアウト・シャットダウンの終了の知らせ', () => {
	let pkg;

	/** 終了の知らせを送り、プロセスが終わって、終了の処理のログ (exit) が1回だけ出ることを見る */
	async function endSessionAndWaitExited(label) {
		const mark = markLog(logFile(pkg));
		await requestSessionEnd(await mawokPid());
		await waitFor(isMawokRunning, (running) => !running, { label, timeout: 10000 });
		const log = readLogSince(logFile(pkg), mark);
		assert.equal(
			(log.match(/\[INFO\] (\[[^\]]*\] )?exit$/gm) ?? []).length,
			1,
			`${label}: 終了の処理を通る (ログ: ${log})`
		);
		assert.ok(!log.includes('[ERROR]'), `${label}: ERROR の行が無い (ログ: ${log})`);
	}

	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
	});

	after(async () => {
		await stopMawok();
	});

	test('トレイにだけいるときに終了の知らせを受けると、終了の処理を通って終わる', async (t) => {
		await captureOnFailure(t, async () => {
			await launch(pkg);
			assert.equal(await isDraftWindowVisible(), false);
			await endSessionAndWaitExited('トレイにだけいるときの終了の知らせ');
		});
	});

	test('テキストウィンドウに書きかけがあっても、終了の知らせで終わる', async (t) => {
		await captureOnFailure(t, async () => {
			await launch(pkg);
			await showDraft();
			await imeOff();
			await typeText('xz');
			await endSessionAndWaitExited('書きかけがあるときの終了の知らせ');
		});
	});
});
