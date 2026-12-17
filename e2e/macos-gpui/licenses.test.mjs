import test from 'node:test';
import assert from 'node:assert/strict';
import { LICENSES_TITLE, SETTINGS_TITLE } from '../lib/app-conf.mjs';
import {
	ACTIVATION_POLICY,
	KEY,
	activationPolicy,
	closeSettings,
	focusedWindowName,
	holdUserState,
	keyCode,
	openSettings,
	pressInSettings,
	raiseWindow,
	relaunchWithTestConfig,
	restoreUserState,
	windowElements,
	windowNames
} from '../lib/macos.mjs';
import { waitFor } from '../lib/wait.mjs';

// GPUI 版の第三者のソフトウェアのウィンドウの、OS で決まる所 (前面に出る・閉じるキー・設定と一緒に閉じる・
// 開いている間の Dock) を見る。一覧と条文の中身は crates/app/src/ui_tests/info.rs が見る。
// Tauri 版の e2e/macos/licenses.test.mjs は、画面の部品 (見出し・開閉の三角) で中身まで読むので使い回さない

const UNAVAILABLE = '一覧を読み込めませんでした。';

const isLicensesOpen = async () => (await windowNames()).includes(LICENSES_TITLE);

/**
 * 設定の「ライセンスを表示」を押し、窓が出るまで待って、窓の中の要素を返す。一覧の行は GPUI 版ではアクセシビリティに
 * 出ないので、窓が出たことだけを見る (一覧は crates/app/build.rs がビルドに埋め込むので、束による違いは無い)
 */
async function openLicenses() {
	await pressInSettings('AXButton', 'ライセンスを表示');
	return waitFor(
		() => windowElements(LICENSES_TITLE),
		(elements) => elements !== null && elements.length > 0,
		{ timeout: 15_000, label: '第三者のソフトウェアのウィンドウが出る' }
	);
}

test.describe('macOS (GPUI): 第三者のソフトウェア', () => {
	test.before(async () => {
		await holdUserState();
		await relaunchWithTestConfig({ language: 'ja' });
		await openSettings('このアプリについて', 'ライセンスを表示');
	});

	test.after(async () => {
		await restoreUserState();
	});

	test('「ライセンスを表示」で一覧が出て、もう一度押すと2つ目は出ずに前面に出る。開いている間は Dock に出る', async () => {
		const elements = await openLicenses();
		assert.ok(
			!elements.some(({ value }) => value === UNAVAILABLE),
			'一覧を読み込めなかった旨が出ない (束に一覧が入っている)'
		);
		assert.equal(await activationPolicy(), ACTIVATION_POLICY.regular, '開いている間は Dock に出る');

		await raiseWindow(SETTINGS_TITLE);
		await waitFor(focusedWindowName, (name) => name === SETTINGS_TITLE, {
			label: '設定を前面に出す'
		});
		await pressInSettings('AXButton', 'ライセンスを表示');
		await waitFor(focusedWindowName, (name) => name === LICENSES_TITLE, {
			label: 'ライセンスのウィンドウが前面に出る'
		});
		assert.equal(
			(await windowNames()).filter((name) => name === LICENSES_TITLE).length,
			1,
			'2つ目は出ない'
		);
	});

	test('Esc でも Cmd+W でも閉じ、開いたまま設定を閉じると一緒に閉じて、Dock から外れる', async () => {
		for (const [key, modifiers, label] of [
			[KEY.escape, [], 'Esc'],
			[KEY.w, ['command down'], 'Cmd+W']
		]) {
			await openLicenses();
			await waitFor(focusedWindowName, (name) => name === LICENSES_TITLE, {
				label: `${label} の前に、ライセンスのウィンドウが前面`
			});
			await keyCode(key, modifiers);
			await waitFor(isLicensesOpen, (open) => !open, { label: `${label} で閉じる` });
			assert.ok((await windowNames()).includes(SETTINGS_TITLE), `${label} で設定は閉じない`);
		}

		await openLicenses();
		await closeSettings();
		await waitFor(isLicensesOpen, (open) => !open, { label: '設定と一緒に閉じる' });
		await waitFor(activationPolicy, (policy) => policy === ACTIVATION_POLICY.accessory, {
			label: '閉じると Dock から外れる'
		});
	});
});
