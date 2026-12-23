// 設定画面で記録したホットキーの登録 (e2e/README.md「Windows の確認」)。
import { after, before, describe, test } from 'node:test';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { expectStays } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	closeSettings,
	hideDraft,
	invokeUia,
	isDraftWindowVisible,
	launch,
	openSettings,
	preparePackage,
	sendGlobalHotkey,
	showSettingsCategory,
	stopMawok,
	waitDraftForeground,
	waitUiaElements,
	writeSettings
} from './lib.mjs';

const NEW = [VK.CONTROL, VK.SHIFT, VK.J];

/** 設定のホットキーの欄で記録を始め、`keys` を本物のキー入力で送って `next` になるまで待つ */
async function record(hwnd, current, keys, next) {
	await waitUiaElements(hwnd, `ホットキーを変更 (今は ${current})`, 'ホットキーのボタン');
	await invokeUia(hwnd, `ホットキーを変更 (今は ${current})`);
	await waitUiaElements(hwnd, 'キーを押してください', 'キーの記録');
	await sendKeySequence([keys]);
	await waitUiaElements(hwnd, `ホットキーを変更 (今は ${next})`, '記録したホットキー');
}

describe('ホットキーの変更', () => {
	let pkg, mark;
	before(async () => {
		pkg = await preparePackage();
		mark = await launch(pkg);
	});
	after(async () => {
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
	});
	test('本物のキーでホットキーを変えると、新しいキーで出て元のキーでは出ず、既定に戻せる', async (t) => {
		await captureOnFailure(
			t,
			async () => {
				let hwnd = await openSettings();
				await showSettingsCategory(hwnd, 'キー操作');
				await record(hwnd, 'Ctrl+Shift+Space', NEW, 'Ctrl+Shift+J');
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
				hwnd = await openSettings();
				await showSettingsCategory(hwnd, 'キー操作');
				await record(hwnd, 'Ctrl+Shift+J', [VK.CONTROL, VK.SHIFT, VK.SPACE], 'Ctrl+Shift+Space');
				await closeSettings();
				await sendGlobalHotkey();
				await waitDraftForeground('既定のキーで出る');
				await hideDraft();
			},
			async () => {
				await stopMawok();
				writeSettings(pkg, BASE_SETTINGS);
				await launch(pkg);
			}
		);
	});
	test('ホットキーの変更のログに ERROR の行が無い', () =>
		assertNoErrorLog(pkg, mark, 'ホットキー'));
});
