// テキストウィンドウの開く・保存のファイルの窓 (e2e/README.md「Windows の確認」)。
// - Ctrl+S・Ctrl+O の窓がテキストウィンドウに結び付いて前に出る
// - 入っている名前のまま保存すると、最初の行に .txt の付いたファイルになり、行末が Windows の CRLF になる
// - 取り消すとテキストも残り、そのまま続けて打てる。窓を出している間はテキストウィンドウが隠れない

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import {
	closeFileDialogIfAny,
	waitFileDialog,
	waitFileDialogClosed,
	waitFileName
} from '../lib/file-dialog.mjs';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { getClipboard, waitForegroundWindow } from '../lib/os.mjs';
import { waitFor } from '../lib/wait.mjs';
import {
	assertNoErrorLog,
	expectDraftStays,
	imeOff,
	launch,
	preparePackage,
	pressCopy,
	screenshot,
	showDraft,
	stopMawok,
	typeText,
	waitDraftHidden
} from './lib.mjs';

test.describe('開く・保存のファイルの窓', () => {
	let pkg;
	let mark;
	let draft;
	// 保存の窓はドキュメントを開く
	const saved = path.join(os.homedir(), 'Documents', 'line one.txt');
	/** 拡張子の付かなかったファイルも消す。残ると、実行し直したときに上書きの確認が出る */
	const removeSaved = () => {
		for (const file of [saved, saved.replace(/\.txt$/, '')]) fs.rmSync(file, { force: true });
	};

	test.before(async () => {
		pkg = await preparePackage();
		mark = await launch(pkg);
		removeSaved();
	});

	test.after(async () => {
		await closeFileDialogIfAny().catch(() => {});
		await stopMawok();
		removeSaved();
	});

	test('Ctrl+S の窓に入っている名前のまま保存すると、最初の行に .txt の付いた、行末が CRLF のファイルになる', async () => {
		draft = await showDraft();
		await imeOff();
		await typeText('line one');
		await sendKeySequence([[VK.ENTER]]);
		await typeText('line two');
		await sendKeySequence([[VK.CONTROL, VK.S]]);
		const dialog = await waitFileDialog('Ctrl+S で保存の窓が出る');
		assert.equal(dialog.owner, draft, '保存の窓がテキストウィンドウに結び付く');
		await waitForegroundWindow(dialog.hwnd, '保存の窓が前面になる');
		await waitFileName(dialog.hwnd, 'line one.txt', '最初の行から作った名前が入っている');
		await screenshot('file-dialog-save');
		await expectDraftStays('保存の窓を出している間', 1000);
		await sendKeySequence([[VK.ENTER]]);
		await waitFileDialogClosed('保存すると窓が閉じる');
		const bytes = await waitFor(
			() => (fs.existsSync(saved) ? fs.readFileSync(saved, 'utf8') : null),
			(text) => text !== null && text.length > 0,
			{ label: '保存したファイル' }
		);
		assert.equal(bytes, 'line one\r\nline two');
		await waitForegroundWindow(draft, 'テキストウィンドウにフォーカスが戻る');
	});

	test('Ctrl+O の窓を取り消すと、テキストもフォーカスも残って続けて打てる', async () => {
		await sendKeySequence([[VK.CONTROL, VK.O]]);
		const dialog = await waitFileDialog('Ctrl+O で開く窓が出る');
		assert.equal(dialog.owner, draft, '開く窓がテキストウィンドウに結び付く');
		await waitForegroundWindow(dialog.hwnd, '開く窓が前面になる');
		await sendKeySequence([[VK.ESCAPE]]);
		await waitFileDialogClosed('Esc で開く窓を閉じる');
		await waitForegroundWindow(draft, 'テキストウィンドウにフォーカスが戻る');
		await typeText(' more');
		await pressCopy();
		await waitDraftHidden('コピーのキーで隠れる');
		const copied = (await getClipboard()).replace(/\r\n/g, '\n');
		assert.equal(copied, 'line one\nline two more');
	});

	test('ファイルの窓のログに ERROR の行が無い', () => {
		assertNoErrorLog(pkg, mark, 'ファイルの窓');
	});
});
