// サインアウト・シャットダウンの終了の知らせ (e2e/README.md「Windows の確認」)。
// Restart Manager (RmShutdown、強制の終了なし) で WM_QUERYENDSESSION・WM_ENDSESSION を送り、終了の処理 (ログの exit) を通って終わることを見る。
// 本物のサインアウトとの違いは lParam (ENDSESSION_CLOSEAPP) で、Mawok は読まない

import assert from 'node:assert/strict';
import test from 'node:test';
import { countExitLines, markLog, readLogSince, readHistoryText } from '../lib/files.mjs';
import { mawokPid } from '../lib/os.mjs';
import { waitMawokExited } from '../lib/windows-exit.mjs';
import {
	dataDirs,
	imeOff,
	isDraftWindowVisible,
	launch,
	logFile,
	preparePackage,
	requestSessionEnd,
	showDraft,
	stopMawok,
	typeInDraft
} from './lib.mjs';

test.describe('サインアウト・シャットダウンの終了の知らせ', () => {
	let pkg;

	/** 終了の知らせを送り、プロセスが終わって、終了の処理のログ (exit) が1回だけ出ることを見る */
	async function endSessionAndWaitExited(label) {
		const mark = markLog(logFile(pkg));
		await requestSessionEnd(await mawokPid());
		await waitMawokExited(label, 10000);
		const log = readLogSince(logFile(pkg), mark);
		assert.equal(countExitLines(log), 1, `${label}: 終了の処理を通る (ログ: ${log})`);
		assert.ok(!log.includes('[ERROR]'), `${label}: ERROR の行が無い (ログ: ${log})`);
	}

	test.before(async () => {
		pkg = await preparePackage();
	});

	test.after(async () => {
		await stopMawok();
	});

	test('トレイにだけいるときに終了の知らせを受けると、終了の処理を通って終わる', async () => {
		await launch(pkg);
		assert.equal(await isDraftWindowVisible(), false);
		await endSessionAndWaitExited('トレイにだけいるときの終了の知らせ');
	});

	test('テキストウィンドウに書きかけがあっても、終了の知らせで終わり、書きかけが履歴に残る', async () => {
		await launch(pkg);
		const draft = await showDraft();
		await imeOff();
		await typeInDraft(draft, 'unfinished at sign out');
		await endSessionAndWaitExited('書きかけがあるときの終了の知らせ');
		assert.match(
			await readHistoryText(dataDirs(pkg).roaming),
			/unfinished at sign out/,
			'書きかけが履歴に残る'
		);
	});
});
