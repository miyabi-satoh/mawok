// 本物の Microsoft IME での変換 (e2e/README.md「GPUI 版の Windows の確認」)。VM の日本語入力は Microsoft IME だけ (vm-checks の setup)。
// - 変換中の Esc・Enter は変換だけに効き、窓は隠れない
// - 変換候補の一覧を出しても隠れない
// - 変換中のコピーのキー (Ctrl+Enter) は変換の操作になり、コピーしない
// - 変換中にホットキーで隠すと、未確定の文字も含めてコピーし、隠した後に未確定の文字が入力欄へ戻らない
// 何が入ったかは、IME をオフにしてからコピーした中身で見る (GPUI の入力欄の中身は UI Automation で読めない)

import assert from 'node:assert/strict';
import { after, before, describe, test } from 'node:test';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { getClipboard, setClipboard } from '../lib/os.mjs';
import { sleep, waitFor } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	expectDraftStays,
	imeOff,
	launch,
	pressCopy,
	requirePackage,
	screenshot,
	sendGlobalHotkey,
	showDraft,
	stopMawok,
	typeText,
	waitDraftHidden,
	writeSettings
} from './lib.mjs';

async function imeOn() {
	await sendKeySequence([[VK.IME_ON]]);
	await sleep(300);
}

/** IME をオンにして「にほん」の読みを打つ (最後の n は確定せず「ｎ」のまま) */
async function startComposing() {
	await imeOn();
	await typeText('nihon');
	await sleep(300);
}

/** コピーの前にクリップボードへ置く目印 (空の文字列は Set-Clipboard が受け付けない) */
const MARK = '-';

/** IME をオフにしてからコピーし、クリップボードの中身を返す */
async function copyAll() {
	await imeOff();
	await setClipboard(MARK);
	await pressCopy();
	await waitDraftHidden('コピーのキーで隠れる');
	return waitFor(getClipboard, (text) => text !== MARK, { label: 'コピーした中身' });
}

describe('Microsoft IME での変換', () => {
	let pkg;
	let mark;

	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
		mark = await launch(pkg);
	});

	after(async () => {
		await imeOff().catch(() => {});
		await stopMawok();
	});

	test('変換中の Esc は変換を取り消すだけで、窓は隠れない', async (t) => {
		await captureOnFailure(t, async () => {
			await showDraft();
			await imeOff();
			await typeText('a');
			await startComposing();
			await sendKeySequence([[VK.ESCAPE]]);
			await expectDraftStays('変換中の Esc');
			// 取り消した読みは入らず、前に打った a だけが残る
			assert.equal(await copyAll(), 'a');
		});
	});

	test('変換候補の一覧を出しても隠れず、Enter は確定だけに効く', async (t) => {
		await captureOnFailure(t, async () => {
			await showDraft();
			await startComposing();
			// 1回目の Space で変換し、2回目で候補の一覧を出す
			await sendKeySequence([[VK.SPACE]]);
			await sleep(300);
			await sendKeySequence([[VK.SPACE]]);
			await sleep(500);
			await screenshot('ime-candidates');
			await expectDraftStays('候補の一覧を出している間');
			// 一覧を閉じて第一候補に戻してから確定する (IME に別の候補を覚えさせない)
			await sendKeySequence([[VK.ESCAPE]]);
			await sleep(300);
			await sendKeySequence([[VK.SPACE]]);
			await sleep(300);
			await sendKeySequence([[VK.ENTER]]);
			await expectDraftStays('変換中の Enter');
			const copied = await copyAll();
			assert.ok(
				!/^[a-z]*$/i.test(copied) && copied.length > 0,
				`確定した文字: ${JSON.stringify(copied)}`
			);
			assert.ok(!copied.includes('\n'), `Enter で改行が入らない: ${JSON.stringify(copied)}`);
		});
	});

	test('変換中のコピーのキーは変換の操作になり、コピーしない', async (t) => {
		await captureOnFailure(t, async () => {
			await showDraft();
			await startComposing();
			await setClipboard('before');
			await pressCopy();
			await expectDraftStays('変換中のコピーのキー');
			assert.equal(await getClipboard(), 'before');
			// 残りは確定してから空にする
			await sendKeySequence([[VK.ENTER]]);
			await copyAll();
		});
	});

	test('変換中にホットキーで隠すと、未確定の文字も含めてコピーし、隠した後に入力欄へ戻らない', async (t) => {
		await captureOnFailure(t, async () => {
			await showDraft();
			await imeOff();
			await typeText('x');
			await startComposing();
			await setClipboard(MARK);
			await sendGlobalHotkey();
			await waitDraftHidden('変換中のホットキーで隠れる');
			const copied = await waitFor(getClipboard, (text) => text !== MARK, {
				label: 'コピーした中身'
			});
			assert.ok(copied.startsWith('xにほ'), `未確定の文字も含む: ${JSON.stringify(copied)}`);
			// 出し直した入力欄は空 (変換を取り消してから隠すので、IME が残りを確定して書き戻さない)
			await showDraft('出し直す');
			await imeOff();
			await typeText('y');
			assert.equal(await copyAll(), 'y');
		});
	});

	test('IME の操作のログに ERROR の行が無い', () => {
		assertNoErrorLog(pkg, mark, 'IME の確認');
	});
});
