import test from 'node:test';
import assert from 'node:assert/strict';
import {
	ACTIVATION_POLICY,
	activationPolicy,
	hideDraft,
	resetTestState,
	isDraftVisible,
	isInDock,
	isSettingsVisible,
	KEY,
	keyCode,
	launchOtherApp,
	openSettings,
	pressDockIcon,
	pressDockMenuItem,
	relaunchWithTestConfig,
	requestTerminate,
	quitMawok,
	showDraft,
	showDraftWith,
	startSharedCase,
	watchLog,
	ensureLaunched,
	hideLeftoverDraft,
	waitFrontmost,
	waitActivationPolicy,
	waitMawokExited
} from '../lib/macos.mjs';
import { EXIT_LOG_LINE } from '../lib/files.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';

// 利用者がたどる起動と終了の入口を、macOS で通す。ほかの確認は `open` で起動し (Finder・Launchpad・Spotlight と同じ
// LaunchServices を通るが、起動の Apple event に起動の理由が付かない)、ここで Dock・ログイン項目からの起動と、
// Dock の「終了」・ログアウトなどの終了の要求を通す。代えている所と違いは、知識ベースの e2e-coverage.md に書く

/** 終了の要求を送った後、プロセスが終わり、終了の処理 (履歴を書き切る) を通ったことを見る */
async function waitExited(log, label) {
	await waitMawokExited(label);
	assert.match(log(), EXIT_LOG_LINE, `${label}: 終了の処理を通って終わる`);
}

test.describe('macOS: 起動と終了の入口', () => {
	let other;

	test.before(async () => {
		await resetTestState();
	});

	test.after(async () => {
		await other?.close();
		await quitMawok();
	});

	test('ログイン項目からの起動 (起動の理由 lgit) では、下書きを出さずに常駐し、ホットキーで出る', async () => {
		await relaunchWithTestConfig({ language: 'ja' }, { reason: 'lgit', activate: false });
		await expectStays(isDraftVisible, false, {
			label: 'ログイン項目から起動した後',
			duration: 2000
		});
		assert.equal(await activationPolicy(), ACTIVATION_POLICY.accessory, 'Dock に出ない');
		await showDraft();
		await hideDraft();
	});

	test('メニューバーにだけいるときに終了の要求 (ログアウト・再起動・更新) を受けると、終わる', async () => {
		await ensureLaunched({ language: 'ja' });
		await hideLeftoverDraft();
		assert.equal(await isDraftVisible(), false);
		const log = watchLog();
		await requestTerminate();
		await waitExited(log, '終了の要求で終わる');
	});

	test('Dock などの起動の理由 (svit) が付いた起動でも、下書きを出せて、書きかけがあっても終了の要求で終わる', async () => {
		// 経路ごとに付く理由は文書に無いので、ログイン項目のほかの理由として svit を付ける
		await relaunchWithTestConfig({ language: 'ja' }, { reason: 'svit' });
		await showDraftWith('unsent draft');
		const log = watchLog();
		await requestTerminate();
		await waitExited(log, '下書きを出したまま、終了の要求で終わる');
	});

	test('設定を開いている間は Dock に出て、Dock のアイコンで設定が前に戻り、Dock の「終了」で終わる', async () => {
		await relaunchWithTestConfig({ language: 'ja' });
		await openSettings();
		// 利用者が Dock に置いていれば、開く前から出ているので、Dock に出す作り (activation policy) が切り替わるのを待つ
		await waitActivationPolicy(ACTIVATION_POLICY.regular, '設定を開くと Dock に出す');
		await waitFor(isInDock, Boolean, { label: 'Dock にアイコンが出る' });

		// ほかのアプリに移ってから Dock のアイコンを押すと、出ている設定が前に戻り、下書きは出さない (crates/app/src/lib.rs の on_reopen)
		other = await launchOtherApp();
		await waitFrontmost(other.name, 'ほかのアプリに移る');
		await pressDockIcon();
		await waitFrontmost('mawok', 'Dock のアイコンで前に出る');
		assert.equal(await isSettingsVisible(), true, '設定は出たまま');
		await expectStays(isDraftVisible, false, {
			label: 'Dock のアイコンを押した後',
			duration: 1500
		});

		const log = watchLog();
		await pressDockMenuItem(['終了', 'Quit']);
		await waitExited(log, 'Dock の「終了」で終わる');
	});

	test('テキストウィンドウでは、Cmd+Q を押しても終わらず、隠れない', async () => {
		await startSharedCase({ language: 'ja' });
		await showDraft();
		await keyCode(KEY.q, ['command down']);
		await expectStays(isDraftVisible, true, { label: 'Cmd+Q を押した後', duration: 1500 });
		await hideDraft();
	});

	test('設定が前面にあるとき、Cmd+Q で終わる', async () => {
		await relaunchWithTestConfig({ language: 'ja' });
		await openSettings();
		const log = watchLog();
		await keyCode(KEY.q, ['command down']);
		await waitExited(log, 'Cmd+Q で終わる');
	});
});
