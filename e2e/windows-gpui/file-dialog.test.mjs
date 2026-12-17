// テキストウィンドウの開く・保存のファイルの窓 (e2e/README.md「GPUI 版の Windows の確認」)。
// - Ctrl+S・Ctrl+O の窓がテキストウィンドウに結び付いて前に出る
// - 保存したファイルの行末が Windows の CRLF になる
// - 取り消すとテキストも残り、そのまま続けて打てる。窓を出している間はテキストウィンドウが隠れない

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { after, before, describe, test } from 'node:test';
import {
	closeFileDialogIfAny,
	enterFileName,
	waitFileDialog,
	waitFileDialogClosed
} from '../lib/file-dialog.mjs';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { getClipboard, getForegroundWindowHandle } from '../lib/os.mjs';
import { waitFor } from '../lib/wait.mjs';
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
	showDraft,
	stopMawok,
	typeText,
	waitDraftHidden,
	writeSettings
} from './lib.mjs';

describe('開く・保存のファイルの窓', () => {
	let pkg;
	let mark;
	let draft;
	const saved = path.join(os.tmpdir(), 'mawok-gpui-save.txt');

	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
		mark = await launch(pkg);
		fs.rmSync(saved, { force: true });
	});

	after(async () => {
		await closeFileDialogIfAny().catch(() => {});
		await stopMawok();
	});

	test('Ctrl+S の窓が前に出て、保存したファイルの行末が CRLF になる', async (t) => {
		await captureOnFailure(t, async () => {
			draft = await showDraft();
			await imeOff();
			await typeText('line one');
			await sendKeySequence([[VK.ENTER]]);
			await typeText('line two');
			await sendKeySequence([[VK.CONTROL, VK.S]]);
			const dialog = await waitFileDialog('Ctrl+S で保存の窓が出る');
			assert.equal(dialog.owner, draft, '保存の窓がテキストウィンドウに結び付く');
			await waitFor(getForegroundWindowHandle, (h) => h === dialog.hwnd, {
				label: '保存の窓が前面になる'
			});
			await screenshot('file-dialog-save');
			await expectDraftStays('保存の窓を出している間', 1000);
			await enterFileName(dialog.hwnd, saved);
			await sendKeySequence([[VK.ENTER]]);
			await waitFileDialogClosed('保存すると窓が閉じる');
			const bytes = await waitFor(
				() => (fs.existsSync(saved) ? fs.readFileSync(saved, 'utf8') : null),
				(text) => text !== null && text.length > 0,
				{ label: '保存したファイル' }
			);
			assert.equal(bytes, 'line one\r\nline two');
		});
	});

	test('Ctrl+O の窓を取り消すと、テキストもフォーカスも残って続けて打てる', async (t) => {
		await captureOnFailure(t, async () => {
			await sendKeySequence([[VK.CONTROL, VK.O]]);
			const dialog = await waitFileDialog('Ctrl+O で開く窓が出る');
			assert.equal(dialog.owner, draft, '開く窓がテキストウィンドウに結び付く');
			await waitFor(getForegroundWindowHandle, (h) => h === dialog.hwnd, {
				label: '開く窓が前面になる'
			});
			await sendKeySequence([[VK.ESCAPE]]);
			await waitFileDialogClosed('Esc で開く窓を閉じる');
			await waitFor(getForegroundWindowHandle, (h) => h === draft, {
				label: 'テキストウィンドウにフォーカスが戻る'
			});
			await typeText(' more');
			await pressCopy();
			await waitDraftHidden('コピーのキーで隠れる');
			const copied = (await getClipboard()).replace(/\r\n/g, '\n');
			assert.equal(copied, 'line one\nline two more');
		});
	});

	test('ファイルの窓のログに ERROR の行が無い', () => {
		assertNoErrorLog(pkg, mark, 'ファイルの窓');
	});
});
