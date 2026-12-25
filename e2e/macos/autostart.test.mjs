import test from 'node:test';
import assert from 'node:assert/strict';
import {
	APP_BUNDLE_NAME,
	resetTestState,
	loginItemsAtLogin,
	relaunchWithConfig,
	quitMawok,
	waitDraftFocused,
	openAutostartSetting,
	toggleAutostart
} from '../lib/macos.mjs';

// ログイン時の起動を macOS で見る。登録は OS ごとに別の作り (macOS はログイン項目、Windows は StartupTask) なので、
// Windows の E2E とは別に見る。ログインし直して本当に起動するかは見られないので、手での確認に残す。
// 利用者のログイン項目の登録を書き換えるので、すべてのファイルを流し終えたら、macos-run.mjs が `restoreUserState` で利用者の状態に戻す

test.describe('macOS: ログイン時の起動', () => {
	test.before(async () => {
		await resetTestState();
		await relaunchWithConfig({ language: 'ja', autostart: false });
	});

	test.after(async () => {
		await quitMawok();
	});

	test('設定の「ログイン時に起動」をオンにするとシステム設定の「ログイン時に開く」に出て、オフにすると消える', async () => {
		assert.ok(
			!(await loginItemsAtLogin()).includes(APP_BUNDLE_NAME),
			'オフの設定で起動した後は、ログイン項目に無い'
		);

		await openAutostartSetting();

		await toggleAutostart(1);
		assert.ok(
			(await loginItemsAtLogin()).includes(APP_BUNDLE_NAME),
			'オンにすると、ログイン項目に出る'
		);

		await toggleAutostart(0);
		assert.ok(
			!(await loginItemsAtLogin()).includes(APP_BUNDLE_NAME),
			'オフに戻すと、ログイン項目から消える'
		);
	});

	// Mac App Store は、利用者の同意なしにログイン時に起動する設定を認めない (App Review Guidelines 2.4.5(iii))
	test('初めての起動では、ログイン項目に登録しない', async () => {
		await relaunchWithConfig(null);
		// 登録をそろえる処理は、初めての起動で下書きウィンドウを出すより前に済む (crates/app/src/autostart.rs の settle)
		await waitDraftFocused('初めての起動で、下書きウィンドウが出る');
		assert.ok(
			!(await loginItemsAtLogin()).includes(APP_BUNDLE_NAME),
			'初めての起動の後も、ログイン項目に無い'
		);
	});
});
