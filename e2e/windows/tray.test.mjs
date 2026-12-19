// トレイから出した窓を隠した後のフォーカス (e2e/README.md「Windows の確認」)。
import { after, before, describe, test } from 'node:test';
import { TRAY_MENU_JA } from '../lib/app-conf.mjs';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { launchPasteTarget } from '../lib/paste-target.mjs';
import { clickTrayMenuItem } from '../lib/tray.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	launch,
	mawokPid,
	openMawokTrayMenu,
	requirePackage,
	stopMawok,
	waitDraftForeground,
	waitDraftHidden,
	writeSettings
} from './lib.mjs';

describe('トレイからの表示', () => {
	let pkg, mark, target;
	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
		mark = await launch(pkg);
		target = await launchPasteTarget();
	});
	after(async () => {
		await target?.close();
		await stopMawok();
	});
	test('ほかのアプリの上でトレイから出して Esc で隠すと、そのアプリへ戻る', async (t) => {
		await captureOnFailure(
			t,
			async () => {
				await target.activate();
				const { hwnd } = await openMawokTrayMenu(await mawokPid());
				await clickTrayMenuItem(hwnd, TRAY_MENU_JA.toggleDraft);
				await waitDraftForeground('トレイから窓が出る');
				await sendKeySequence([[VK.ESCAPE]]);
				await waitDraftHidden('Esc で隠れる');
				await target.waitForeground();
			},
			async () => {
				await stopMawok();
			}
		);
	});
	test('トレイの操作のログに ERROR の行が無い', () => assertNoErrorLog(pkg, mark, 'トレイ'));
});
