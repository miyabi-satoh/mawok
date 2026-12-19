// 本物の Microsoft IME での変換 (e2e/README.md「Windows の確認」)。VM の日本語入力は Microsoft IME だけ (vm-checks の setup)。
// - 変換中の Esc・Enter は変換だけに効き、窓は隠れない
// - 変換候補の一覧を出しても隠れない
// - 変換中のコピーのキー (Ctrl+Enter) は変換の操作になり、コピーしない
// - 変換中にホットキーで隠すと、未確定の文字も含めてコピーし、隠した後に未確定の文字が入力欄へ戻らない
// テキストウィンドウに何が入ったかは、IME をオフにしてからコピーした中身で見る
// - 設定の辞書欄では、変換中の Esc と Ctrl+, で窓を閉じない

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { after, before, beforeEach, describe, test } from 'node:test';
import { markLog } from '../lib/files.mjs';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { findVisibleMawokWindow, getClipboard, setClipboard } from '../lib/os.mjs';
import { SETTINGS_TITLE } from '../lib/app-conf.mjs';
import { expectStays, sleep, waitFor } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	dataDirs,
	logFile,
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
	writeSettings,
	writeReplacements,
	openSettings,
	closeSettings,
	showSettingsCategory,
	turnImeOn,
	clickUia,
	readUiaElements,
	isDraftWindowVisible
} from './lib.mjs';

async function imeOn() {
	await sendKeySequence([[VK.IME_ON]]);
	// IME の切り替え完了は外から読めないので、キーの直後だけ待つ
	await sleep(300);
}

/** IME をオンにして「にほん」の読みを打つ (最後の n は確定せず「ｎ」のまま) */
async function startComposing() {
	await imeOn();
	await typeText('nihon');
	// IME がキー入力を処理し終えたかは外から読めない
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

describe('設定の欄での Microsoft IME の変換', () => {
	const FIELD = '置き換える前の文字列';
	let pkg;
	let mark;
	let settings;

	const readField = async () => (await readUiaElements(settings, FIELD))[0]?.value ?? '';
	const isJapanese = (value) => /^base.*[ぁ-んァ-ン一-龯]/u.test(value);

	before(async () => {
		pkg = await requirePackage();
		mark = markLog(logFile(pkg));
	});

	// 起動してから設定のファイルの見張りが始まるまでの間に書くと読み直されないので、辞書は起動の前に書く
	beforeEach(async () => {
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
		writeReplacements(pkg, [{ from: 'base', to: 'x' }]);
		await launch(pkg);
		settings = await openSettings();
		await showSettingsCategory(settings, 'コピーの整え');
		// 欄の真ん中は文字より右なので、カーソルは「base」の後ろに入る
		await clickUia(settings, 'Edit', FIELD);
		await waitFor(
			async () => (await readUiaElements(settings, FIELD))[0]?.focused ?? false,
			(focused) => focused,
			{ label: '押した欄にフォーカスが入る' }
		);
		await turnImeOn();
		await typeText('nihon');
		await waitFor(readField, isJapanese, { label: '変換中の日本語が欄に出る' });
	});

	after(async () => {
		await imeOff().catch(() => {});
		await stopMawok();
		writeReplacements(pkg, []);
	});

	const expectSettingsStays = (label) =>
		expectStays(() => findVisibleMawokWindow(SETTINGS_TITLE), settings, { label });

	test('変換中の Esc は変換を取り消すだけで設定は閉じず、変換していなければ閉じる', async (t) => {
		await captureOnFailure(t, async () => {
			await sendKeySequence([[VK.ESCAPE]]);
			await waitFor(readField, (value) => value === 'base', { label: '打つ前の値に戻る' });
			await expectSettingsStays('変換中の Esc');
			await imeOff();
			await closeSettings();
		});
	});

	test('変換中の Ctrl+, では設定が閉じず、テキストウィンドウも出ず、続けて確定できる', async (t) => {
		await captureOnFailure(t, async () => {
			await sendKeySequence([[VK.CONTROL, VK.COMMA]]);
			await expectSettingsStays('変換中の Ctrl+,');
			assert.equal(await isDraftWindowVisible(), false, 'テキストウィンドウが出ない');
			await sendKeySequence([[VK.ENTER]]);
			await expectSettingsStays('変換中の Enter');
			// 変換が続いていれば Esc は取り消しになって閉じないので、閉じて日本語が残ることで確定したと見る
			await closeSettings();
			assert.match(
				fs.readFileSync(path.join(dataDirs(pkg).roaming, 'replacements.toml'), 'utf8'),
				/from = "base[ぁ-んァ-ン一-龯]/u
			);
		});
	});

	test('設定の欄での IME の操作のログに ERROR の行が無い', () => {
		assertNoErrorLog(pkg, mark, '設定の欄の IME');
	});
});
