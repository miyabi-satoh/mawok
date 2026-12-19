// 設定の保存先が無い状態からの復帰 (e2e/README.md「Windows の確認」)。
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { after, before, describe, test } from 'node:test';
import { TRAY_MENU_JA } from '../lib/app-conf.mjs';
import { markLog, readLogSince } from '../lib/files.mjs';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { clickTrayMenuItem, readTrayMenu } from '../lib/tray.mjs';
import { waitFor } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	assertNoErrorLog,
	captureOnFailure,
	closeSettings,
	dataDirs,
	launch,
	logFile,
	mawokPid,
	openMawokTrayMenu,
	requirePackage,
	stopMawok,
	waitDraftForeground,
	waitDraftHidden,
	writeSettings
} from './lib.mjs';

describe('設定の保存先の復帰', () => {
	let pkg, mark, device, original, root, folder;
	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
		device = path.join(dataDirs(pkg).local, 'device.json');
		original = fs.existsSync(device) ? fs.readFileSync(device) : null;
		root = fs.mkdtempSync(path.join(process.env.USERPROFILE, 'mawok-e2e-'));
		folder = path.join(root, 'settings');
		fs.mkdirSync(path.dirname(device), { recursive: true });
		const value = original ? JSON.parse(original.toString('utf8')) : {};
		fs.writeFileSync(device, JSON.stringify({ ...value, settings_dir: folder }));
		mark = await launch(pkg);
	});
	after(async () => {
		await stopMawok();
		// before が途中で失敗したときは、戻すものが無い
		if (original === null) fs.rmSync(device, { force: true });
		else if (original !== undefined) fs.writeFileSync(device, original);
		if (root) fs.rmSync(root, { recursive: true, force: true });
	});
	test('設定の保存先のフォルダーが無いまま起動するとトレイに知らせ、フォルダーが戻ると知らせが消えて設定を読み直す', async (t) => {
		let menu;
		await captureOnFailure(
			t,
			async () => {
				menu = (await openMawokTrayMenu(await mawokPid(), 'Mawok ⚠')).hwnd;
				assert.ok(
					(await readTrayMenu(menu)).some((item) => item.text === '⚠ 設定を保存できません')
				);
				await clickTrayMenuItem(menu, TRAY_MENU_JA.settings);
				menu = null;
				await closeSettings();
				const pending = path.join(root, 'pending');
				fs.mkdirSync(pending);
				fs.writeFileSync(
					path.join(pending, 'settings.toml'),
					'language = "ja"\n[hotkey]\nwindows = "CommandOrControl+Shift+KeyJ"\n'
				);
				const before = markLog(logFile(pkg));
				fs.renameSync(pending, folder);
				await waitFor(
					() => readLogSince(logFile(pkg), before),
					(text) =>
						text.includes('the settings folder is available again') &&
						text.includes('reloaded the settings changed outside the app'),
					{ label: '保存先の復帰', timeout: 20000 }
				);
				// ログの後にトレイのメニューを作り直すので、読み直しが済んだことをホットキーで見てからメニューを開く
				await sendKeySequence([[VK.CONTROL, VK.SHIFT, VK.J]]);
				await waitDraftForeground('読み直したホットキーで出る');
				await sendKeySequence([[VK.ESCAPE]]);
				await waitDraftHidden('Esc で隠れる');
				menu = (await openMawokTrayMenu(await mawokPid(), 'Mawok')).hwnd;
				assert.ok(
					!(await readTrayMenu(menu)).some((item) => item.text === '⚠ 設定を保存できません')
				);
				await clickTrayMenuItem(menu, TRAY_MENU_JA.settings);
				menu = null;
				await closeSettings();
			},
			async () => {
				if (menu) await clickTrayMenuItem(menu, TRAY_MENU_JA.settings);
				await closeSettings();
			}
		);
	});
	test('設定の保存先の復帰のログに ERROR の行が無い', () =>
		assertNoErrorLog(pkg, mark, '設定の保存先'));
});
