import test from 'node:test';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { MANUAL_TITLE, TRAY_MENU_JA } from '../lib/app-conf.mjs';
import {
	ACTIVATION_POLICY,
	KEY,
	activationPolicy,
	hideDraft,
	resetTestState,
	closeSettings,
	keyCode,
	openSettings,
	pressAppMenuItem,
	pressInSettings,
	pressTrayMenuItem,
	relaunchWithTestConfig,
	quitMawok,
	showDraft,
	windowElements,
	waitFrontmost,
	waitFocusedWindow,
	waitActivationPolicy,
	isWindowOpen
} from '../lib/macos.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';

// 使い方のウィンドウを macOS で見る。メニューバーから開くと、常駐のアプリのまま窓を出すことになるので、
// 開いている間だけ Dock と Cmd+Tab に出し、設定とは別に閉じることを見る (activation policy の扱いは macOS だけの作り)

const isManualOpen = () => isWindowOpen(MANUAL_TITLE);

// 本文の段落。見出しは a11y.test.mjs で見る
const BODY_ROLE = 'AXStaticText';

/** 使い方のウィンドウが出て、本文が並び、前面になるまで待つ */
async function waitManualShown(label) {
	await waitFor(
		async () =>
			((await windowElements(MANUAL_TITLE)) ?? []).filter(({ role }) => role === BODY_ROLE).length,
		(count) => count > 5,
		{ timeout: 15_000, label: `${label}: 使い方の本文` }
	);
	await waitFocusedWindow(MANUAL_TITLE, `${label}: 使い方のウィンドウが前面になる`);
}

/** メニューバーのメニューから使い方の窓を開く。開いていれば前に出す */
async function openManual(label) {
	await pressTrayMenuItem(TRAY_MENU_JA.manual);
	await waitManualShown(label);
}

/** 前面の使い方の窓を Esc で閉じる */
async function closeManual() {
	await keyCode(KEY.escape);
	await waitFor(isManualOpen, (open) => !open, { label: 'Esc で閉じる' });
}

test.describe('macOS: 使い方', () => {
	test.before(async () => {
		await resetTestState();
		await relaunchWithTestConfig({ language: 'ja' });
	});

	test.after(async () => {
		await quitMawok();
	});

	test('メニューの「使い方」で窓が出て、開いている間だけ Dock に出て、Esc で閉じる', async () => {
		await openManual('メニューから開く');
		await waitActivationPolicy(ACTIVATION_POLICY.regular, '開いている間は Dock に出る');

		await closeManual();
		await waitActivationPolicy(ACTIVATION_POLICY.accessory, '閉じると Dock から外れる');
	});

	test('設定を開いている間に出るアプリのメニューの「使い方」で、窓が出る', async () => {
		await openSettings();
		await pressAppMenuItem('Mawok', '使い方');
		await waitManualShown('アプリのメニューから開く');
		await closeManual();
		await closeSettings();
	});

	test('使い方を開いたまま、ほかのアプリからテキストウィンドウを出して Esc で閉じると、使い方は残り、前のアプリへ戻る', async () => {
		await openManual('メニューから開く');
		// 前のアプリを Finder にしてから出す。アプリごと隠すと、使い方の窓まで消える
		await promisify(execFile)('osascript', ['-e', 'tell application "Finder" to activate']);
		await waitFrontmost('Finder', 'Finder が前面');
		await showDraft();
		await hideDraft('Esc で隠す');
		await waitFrontmost('Finder', '前のアプリへ戻る');
		await expectStays(isManualOpen, true, { label: 'テキストウィンドウを閉じても使い方は残る' });

		await openManual('前に出す');
		await closeManual();
	});

	test('設定の「使い方を表示」で開くと、設定を閉じても残り、Cmd+W で閉じると Dock から外れる', async () => {
		await openSettings('このアプリについて', '使い方を表示');
		await pressInSettings('AXButton', '使い方を表示');
		await waitManualShown('設定から開く');

		await closeSettings();
		await expectStays(isManualOpen, true, { label: '設定を閉じても使い方は残る' });
		await expectStays(activationPolicy, ACTIVATION_POLICY.regular, {
			label: '使い方が開いている間は Dock に出たまま'
		});

		await waitFocusedWindow(MANUAL_TITLE, '設定を閉じた後、使い方のウィンドウが前面');
		await keyCode(KEY.w, ['command down']);
		await waitFor(isManualOpen, (open) => !open, { label: 'Cmd+W で閉じる' });
		await waitActivationPolicy(ACTIVATION_POLICY.accessory, '閉じると Dock から外れる');
	});
});
