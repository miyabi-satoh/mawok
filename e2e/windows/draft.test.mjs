// テキストウィンドウの出し入れとコピー (e2e/README.md「Windows の確認」)。OS で結果が変わる所を、入れた MSIX 版で見る。
// - ホットキーで出て、入力欄にフォーカスが入る (打てる)
// - コピーのキーで、戻り先のアプリにフォーカスが戻り、貼り付け先に末尾の改行なしで届く
// - 置き換え辞書とコピーのボタンが、本物の貼り付け先に届く
// - クリップボードの履歴に残さない印 (ExcludeClipboardContentFromMonitorProcessing) が付き、設定がオフなら付かない
// - ツールウィンドウのアプリにも、フォーカスが戻る
// - Esc は書きかけを残して隠す
// - 既定のキー (Ctrl+PageUp・Ctrl+PageDown) で履歴を移る
// - ほかのアプリをクリックすると隠れる (設定がオフなら隠れない)
// - 常に最前面 (WS_EX_TOPMOST) が設定に従う

import assert from 'node:assert/strict';
import test from 'node:test';
import { clickWindow, sendKeySequence, VK } from '../lib/input.mjs';
import { getClipboard, getClipboardFormats, setClipboard } from '../lib/os.mjs';
import { waitFor } from '../lib/wait.mjs';
import { expectPasted, launchPasteTarget } from '../lib/paste-target.mjs';
import { readWindow } from '../lib/window.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	withCleanup,
	changeSettings,
	changeReplacements,
	preparePackage,
	writeReplacements,
	clickUia,
	expectDraftStays,
	hideDraft,
	imeOff,
	launch,
	pressCopy,
	screenshotWindow,
	showDraft,
	stopMawok,
	typeText,
	waitDraftHidden
} from './lib.mjs';

const EXCLUDE_FORMAT = 'ExcludeClipboardContentFromMonitorProcessing';

test.describe('テキストウィンドウの出し入れとコピー', () => {
	let pkg;
	let mark;
	let target;

	test.before(async () => {
		pkg = await preparePackage();
		writeReplacements(pkg, []);
		mark = await launch(pkg);
		target = await launchPasteTarget();
	});

	test.after(async () => {
		await target?.close();
		await stopMawok();
		writeReplacements(pkg, []);
	});

	test('ホットキーで出て入力欄にフォーカスが入り、コピーのキーで戻り先へ戻って、貼り付け先に末尾の改行なしで届く', async () => {
		await target.activate();
		await showDraft();
		await imeOff();
		await typeText('hello world');
		await pressCopy();
		await waitDraftHidden('コピーのキーで隠れる');
		await expectPasted(target, 'hello world');
		assert.ok((await getClipboardFormats()).includes(EXCLUDE_FORMAT), '履歴に残さない印が付く');
	});

	test('ツールウィンドウのアプリの上で出しても、隠すとそのウィンドウへ戻る', async (t) => {
		const tool = await launchPasteTarget({ toolWindow: true });
		await withCleanup(
			t,
			async () => {
				assert.equal((await readWindow(tool.hwnd)).toolWindow, true, 'ツールウィンドウで出る');
				// 戻り先を重なりの順で選ぶと、こちらが選ばれる
				await target.activate();
				await tool.activate();
				await showDraft();
				await hideDraft();
				await tool.waitForeground('ツールウィンドウへのフォーカスの戻り');
			},
			() => tool.close()
		);
	});

	test('「クリップボードの履歴に残さない」がオフなら、印を付けない', async () => {
		await changeSettings(pkg, { ...BASE_SETTINGS, exclude_from_clipboard_history: false });
		// 空の文字列は Set-Clipboard が受け付けないので、目印を置く
		await setClipboard('-');
		await target.activate();
		await showDraft();
		await typeText('plain');
		await pressCopy();
		await waitDraftHidden('コピーのキーで隠れる');
		await target.waitForeground();
		await waitFor(getClipboard, (text) => text === 'plain', { label: 'コピーした中身' });
		assert.ok(!(await getClipboardFormats()).includes(EXCLUDE_FORMAT), '印を付けない');
		await changeSettings(pkg, BASE_SETTINGS);
	});

	test('Esc は書きかけを残して隠し、戻り先へ戻る', async () => {
		await target.activate();
		await showDraft();
		await typeText('keep');
		await hideDraft();
		await target.waitForeground('Esc の後の戻り先');
		await showDraft('出し直す');
		await typeText(' me');
		await pressCopy();
		await waitDraftHidden('コピーのキーで隠れる');
		await target.waitForeground();
		await waitFor(getClipboard, (text) => text === 'keep me', {
			label: '残した書きかけに続けて打った中身'
		});
	});

	test('既定の Ctrl+PageUp・Ctrl+PageDown で履歴を移る', async () => {
		for (const text of ['older', 'newer']) {
			await showDraft();
			await typeText(text);
			await pressCopy();
			await waitDraftHidden('コピーのキーで隠れる');
		}
		await showDraft();
		await sendKeySequence([
			[VK.CONTROL, VK.PAGE_UP],
			[VK.CONTROL, VK.PAGE_UP],
			[VK.CONTROL, VK.PAGE_DOWN]
		]);
		// 新しい方へ戻るとカーソルは末尾に置かれるので、打った文字は後ろに付く
		await typeText('z');
		await pressCopy();
		await waitDraftHidden('コピーのキーで隠れる');
		await waitFor(getClipboard, (text) => text === 'newerz', {
			label: '2つ前へ移ってから1つ戻った履歴'
		});
	});

	test('ほかのアプリをクリックすると隠れ、設定がオフなら隠れない', async () => {
		await showDraft();
		await clickWindow(target.hwnd);
		await waitDraftHidden('ほかのアプリのクリックで隠れる');

		await changeSettings(pkg, { ...BASE_SETTINGS, hide_text_window_on_blur: false });
		await showDraft();
		await clickWindow(target.hwnd);
		await target.waitForeground('クリックした貼り付け先が前面になる');
		await expectDraftStays('設定がオフならクリックしても隠れない');
		await changeSettings(pkg, BASE_SETTINGS);
		// 残った書きかけは、次のテストの前に Esc で隠す
		await showDraft();
		await hideDraft();
	});

	test('常に最前面が設定に従う (WS_EX_TOPMOST)', async () => {
		let hwnd = await showDraft();
		assert.equal((await readWindow(hwnd)).topmost, true, '既定はオン');
		await screenshotWindow(hwnd, 'draft-light');
		await hideDraft();

		await changeSettings(pkg, { ...BASE_SETTINGS, text_window_always_on_top: false });
		hwnd = await showDraft();
		assert.equal((await readWindow(hwnd)).topmost, false, 'オフにすると外れる');
		await hideDraft();

		// 暗いテーマの見た目も撮る
		await changeSettings(pkg, { ...BASE_SETTINGS, theme: 'dark' });
		hwnd = await showDraft();
		await screenshotWindow(hwnd, 'draft-dark');
		await hideDraft();
		await changeSettings(pkg, BASE_SETTINGS);
	});

	test('置き換え辞書で置き換えた文字列が、貼り付け先に届く', async (t) => {
		await withCleanup(
			t,
			async () => {
				await changeReplacements(pkg, [{ from: 'mae', to: 'あと' }]);
				await target.activate();
				await sendKeySequence([[VK.CONTROL, VK.A]]);
				await showDraft();
				await imeOff();
				await typeText('mae desu');
				await pressCopy();
				await waitDraftHidden('コピーで隠れる');
				await expectPasted(target, 'あと desu');
			},
			async () => {
				await stopMawok();
				writeReplacements(pkg, []);
				await launch(pkg);
			}
		);
	});

	test('「コピー」を本物のクリックで押すと、隠れて戻り先へ戻り、貼り付け先に届く', async (t) => {
		await withCleanup(
			t,
			async () => {
				await target.activate();
				await sendKeySequence([[VK.CONTROL, VK.A]]);
				const hwnd = await showDraft();
				await imeOff();
				await typeText('clicked');
				await clickUia(hwnd, 'Button', 'コピー');
				await waitDraftHidden('クリックで隠れる');
				await expectPasted(target, 'clicked');
			},
			async () => {
				await stopMawok();
				await launch(pkg);
			}
		);
	});

	test('隠す・出すのログに ERROR の行が無い', () => {
		assertNoErrorLog(pkg, mark, 'テキストウィンドウの出し入れ');
	});
});
