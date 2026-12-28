// 設定画面で記録したホットキーと、テキストウィンドウのキー (e2e/README.md「Windows の確認」)。
import test from 'node:test';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { getClipboard, setClipboard } from '../lib/os.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	withCleanup,
	clickUia,
	closeSettings,
	hideDraft,
	imeOff,
	isDraftWindowVisible,
	launch,
	openSettings,
	preparePackage,
	sendGlobalHotkey,
	showDraft,
	showSettingsCategory,
	stopMawok,
	typeText,
	waitDraftForeground,
	waitDraftHidden,
	waitUiaElements,
	writeSettings
} from './lib.mjs';

const NEW = [VK.CONTROL, VK.SHIFT, VK.J];
const SHIFT_DIGIT = [VK.CONTROL, VK.SHIFT, VK.DIGIT7];
const HOTKEY = 'ホットキーを変更';

/** 設定の `button` (「〜を変更」) のキーの記録を始め、`keys` を本物のキー入力で送って `next` になるまで待つ */
async function record(hwnd, button, current, keys, next) {
	// 下のほうの行は、ウィンドウの見える所まで送らないと押せない
	await clickUia(hwnd, 'Button', `${button} (今は ${current})`);
	await waitUiaElements(hwnd, 'キーを押してください', 'キーの記録');
	await sendKeySequence([keys]);
	await waitUiaElements(hwnd, `${button} (今は ${next})`, '記録したキー');
}

/** 設定ウィンドウを開き、「キー操作」の分類を出す */
async function openKeySettings() {
	const hwnd = await openSettings();
	await showSettingsCategory(hwnd, 'キー操作');
	return hwnd;
}

test.describe('ホットキーの変更', () => {
	let pkg, mark;
	// 変えたキーを、設定を書き直して起動し直すことで元に戻す
	const resetSettings = async () => {
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
		await launch(pkg);
	};
	test.before(async () => {
		pkg = await preparePackage();
		mark = await launch(pkg);
	});
	test.after(async () => {
		await stopMawok();
	});
	test('本物のキーでホットキーを変えると、新しいキーで出て元のキーでは出ず、既定に戻せる', async (t) => {
		await withCleanup(
			t,
			async () => {
				let hwnd = await openKeySettings();
				await record(hwnd, HOTKEY, 'Ctrl+Shift+Space', NEW, 'Ctrl+Shift+J');
				// 設定を閉じるときにも登録し直すので、記録での登録は閉じる前に見る
				await sendKeySequence([NEW]);
				await waitDraftForeground('設定を閉じる前に新しいキーで出る');
				await hideDraft();
				await closeSettings();
				await sendGlobalHotkey();
				await expectStays(isDraftWindowVisible, false, { label: '元のキーでは出ない' });
				await sendKeySequence([NEW]);
				await waitDraftForeground('新しいキーで出る');
				await hideDraft();
				hwnd = await openKeySettings();
				await record(
					hwnd,
					HOTKEY,
					'Ctrl+Shift+J',
					[VK.CONTROL, VK.SHIFT, VK.SPACE],
					'Ctrl+Shift+Space'
				);
				await closeSettings();
				await sendGlobalHotkey();
				await waitDraftForeground('既定のキーで出る');
				await hideDraft();
			},
			resetSettings
		);
	});
	// GPUI は、Shift で記号になるキーから Shift を外して渡すので、アプリが OS から Shift を読む (crates/app/src/keys.rs)
	test('「コピーして閉じる」のキーを Shift と数字の組み合わせにすると、そのキーでコピーして閉じる', async (t) => {
		await withCleanup(
			t,
			async () => {
				const hwnd = await openKeySettings();
				await record(
					hwnd,
					'「コピーして閉じる」のキーを変更',
					'Ctrl+Enter',
					SHIFT_DIGIT,
					'Ctrl+Shift+7'
				);
				await closeSettings();
				await setClipboard('before-shift-digit');
				await showDraft();
				await imeOff();
				await typeText('shifted');
				await sendKeySequence([SHIFT_DIGIT]);
				await waitDraftHidden('Shift と数字のキーでコピーして閉じる');
				await waitFor(getClipboard, (text) => text === 'shifted', { label: 'コピーした中身' });
			},
			resetSettings
		);
	});
	test('ホットキーの変更のログに ERROR の行が無い', () =>
		assertNoErrorLog(pkg, mark, 'ホットキー'));
});
