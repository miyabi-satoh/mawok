import test from 'node:test';
import assert from 'node:assert/strict';
import { DRAFT_TITLE, SETTINGS_MIN_SIZE, SETTINGS_TITLE, TRAY_MENU_JA } from '../lib/app-conf.mjs';
import { EXIT_LOG_LINE, markLog, readLogSince, readHistoryText } from '../lib/files.mjs';
import {
	TITLE_BAR_HEIGHT,
	DATA_DIR,
	KEY,
	LOG_PATH,
	closeSettings,
	draftWindowLayer,
	elementFrames,
	hideDraft,
	isDraftVisible,
	isSettingsVisible,
	getClipboard,
	resetTestState,
	keyCode,
	keystroke,
	launchOtherApp,
	openSettings,
	pressInSettings,
	pressHotkey,
	pressTrayMenuItem,
	pressWindowElement,
	relaunchWithTestConfig,
	quitMawok,
	setClipboard,
	setWindowFrame,
	showDraftWith,
	waitDraftFocused,
	waitDraftHidden,
	waitMawokExited,
	waitSettingsFocused,
	waitSettingsWindow,
	windowFrame,
	startSharedCase,
	waitFrontmost,
	closeSettingsWithKey,
	focusedElement,
	switchToRoman
} from '../lib/macos.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';

// 設定ウィンドウを開け閉めしたときの、下書きウィンドウとフォーカスの動きを macOS で見る。
// 隠し方とフォーカスの戻し方が OS ごとに別の作りなので、Windows の E2E とは別に見る。
// メニューの項目の名前で押すので、日本語で起動する

/** 下書きに書いて、Cmd+, で設定を開く。書くのは英数で (日本語入力のままだと、Cmd+, も変換中の操作になる) */
async function openSettingsFromDraft(text) {
	await showDraftWith(text);
	await keyCode(KEY.comma, ['command down']);
	await waitSettingsFocused();
}

/** 下書きの右上のメニューを開く。項目は、開いた後に描かれてから押せるようになる */
async function openDraftMenu(item) {
	await pressWindowElement(DRAFT_TITLE, 'AXButton', 'メニュー');
	await waitFor(
		() => elementFrames(DRAFT_TITLE, 'AXMenuItem', item),
		(frames) => frames.length === 1,
		{ label: `下書きのメニューに「${item}」が出る` }
	);
}

test.describe('macOS: 設定ウィンドウ', () => {
	let other;

	test.before(async () => {
		other = await launchOtherApp();
		await resetTestState();
		await relaunchWithTestConfig({ language: 'ja' });
	});

	// 起動は共有する。前のケースが途中で落ちていても、動いていて下書きが隠れた所から始める
	test.beforeEach(async () => {
		await startSharedCase({ language: 'ja' });
	});

	test.after(async () => {
		await other?.close();
		await quitMawok();
	});

	test('4. の 1.・2.: 下書きに書いて Cmd+, を押すと、下書きウィンドウを出したまま設定が前に開き、クリップボードは変わらない。設定を Esc で閉じても Cmd+W で閉じても、下書きは書きかけのまま、入力欄にフォーカスが戻る', async () => {
		await setClipboard('before-settings');
		await openSettingsFromDraft('kakikake');
		await expectStays(isDraftVisible, true, { label: '設定を開いた後' });
		assert.equal(await getClipboard(), 'before-settings');

		await keyCode(KEY.escape);
		await waitSettingsWindow(false);
		const afterEscape = await waitDraftFocused('Esc で設定を閉じると、下書きにフォーカスが戻る');
		assert.equal(afterEscape.value, 'kakikake');

		await keyCode(KEY.comma, ['command down']);
		await waitSettingsFocused();
		await closeSettingsWithKey();
		const shown = await waitDraftFocused('Cmd+W で設定を閉じると、下書きにフォーカスが戻る');
		assert.equal(shown.value, 'kakikake');
		await hideDraft();
	});

	test('4. の 3.: 下書きウィンドウを隠したままメニューから設定を開いて閉じると、下書きは出ず、前のアプリに戻る', async () => {
		assert.equal(await isDraftVisible(), false, '下書きウィンドウが隠れた状態から始める');
		await other.activate();
		await openSettings();
		await closeSettingsWithKey();
		await expectStays(isDraftVisible, false, { label: '設定を閉じた後' });
		await waitFrontmost(other.name, `前のアプリ (${other.name}) が前面に戻る`);
	});

	test('4. の 4.: 設定を開いた後にホットキーで下書きを出し、設定を閉じても、下書きは出たまま', async () => {
		await openSettings();
		await pressHotkey();
		await waitDraftFocused('設定を開いたまま、ホットキーで下書きが出る');
		await closeSettings();
		await waitDraftFocused('設定を閉じた後も、下書きにフォーカスが戻る');
		await expectStays(isDraftVisible, true, { label: '設定を閉じた後' });
		await hideDraft();
	});

	test('4. の 4.: 設定を閉じて下書きに戻った後、ほかのアプリの窓をクリックすると、下書きは隠れる', async () => {
		await openSettings();
		await pressHotkey();
		await waitDraftFocused('設定を開いたまま、ホットキーで下書きが出る');
		await closeSettings();
		await waitDraftFocused('設定を閉じた後も、下書きにフォーカスが戻る');
		await other.clickWindow();
		await waitDraftHidden('ほかのアプリへ移ると、下書きが隠れる');
	});

	test('設定を開いている間は、ほかのアプリへ移っても下書きは出たままで、設定を閉じた後は隠れる', async () => {
		await openSettingsFromDraft('kakikake');
		assert.equal(await draftWindowLayer(), 0, '設定を開いている間は最前面でない');
		// 下書きにフォーカスがある所から移る。設定から移っただけでは、下書きのフォーカスは外れない
		await pressHotkey();
		await waitDraftFocused('ホットキーで下書きが前に出る');
		await other.activate();
		await expectStays(isDraftVisible, true, { label: 'ほかのアプリへ移った後' });
		await pressTrayMenuItem(TRAY_MENU_JA.settings);
		// 設定は開いたままなので、前に出る前に閉じると、後から届いた「設定…」がもう一度開く
		await waitSettingsFocused();
		await closeSettings();
		await waitDraftFocused('設定を閉じると、下書きにフォーカスが戻る');
		assert.ok((await draftWindowLayer()) > 0, '設定を閉じると最前面に戻る');
		await other.clickWindow();
		await waitDraftHidden('ほかのアプリへ移ると、下書きが隠れる');
	});

	test('4. の 5.: 設定を開いたまま下書きで Cmd+, を押すと設定が閉じ、メニューの「設定…」は前に出すだけで閉じない', async () => {
		await openSettings();
		await pressTrayMenuItem(TRAY_MENU_JA.settings);
		await expectStays(isSettingsVisible, true, { label: 'もう一度メニューの「設定…」を押した後' });
		await pressHotkey();
		await waitDraftFocused('設定を開いたまま、ホットキーで下書きが出る');
		await switchToRoman();
		await keyCode(KEY.comma, ['command down']);
		await waitSettingsWindow(false, '下書きの Cmd+, で設定ウィンドウが閉じる');
		await waitDraftFocused('設定が閉じた後も、下書きの入力欄にフォーカスが残る');
		await hideDraft();
	});

	test('4. の 6.: 最小より小さくならず、閉じて開き直すと同じ位置と大きさで出る', async () => {
		await openSettings();
		const opened = await windowFrame(SETTINGS_TITLE);

		// macOS では、最小の大きさで枠 (タイトルバーを含む) が止まる (実機で読んだ値)。
		// アプリは中身 (タイトルバーの下) の最小の大きさなので、枠はタイトルバーの分だけ高い
		await setWindowFrame(SETTINGS_TITLE, { ...opened, width: 200, height: 150 });
		const shrunk = await waitFor(
			() => windowFrame(SETTINGS_TITLE),
			(f) => f.width < opened.width && f.width !== 200,
			{ label: '縮む' }
		);
		assert.deepEqual(
			{ width: shrunk.width, height: shrunk.height },
			{ width: SETTINGS_MIN_SIZE.width, height: SETTINGS_MIN_SIZE.height + TITLE_BAR_HEIGHT },
			'縮めると、最小の大きさで止まる'
		);

		// 位置は覚えられて次に開くときに引き継がれるので、同じ向きに動かし続けると画面の端へ寄る。左に寄っているときだけ右へ、ほかは左へ動かす。
		// 縦は、下の端が画面に収まらないと高さが縮められるので、VM の低い画面 (1024x768) でも収まる高さより上に置く
		const moved = {
			x: opened.x < 200 ? opened.x + 40 : opened.x - 40,
			y: opened.y < 100 ? opened.y + 30 : Math.min(opened.y - 30, 160),
			width: 700,
			height: 520
		};
		await setWindowFrame(SETTINGS_TITLE, moved);
		await waitFor(
			() => windowFrame(SETTINGS_TITLE),
			(f) => f.width === moved.width && f.height === moved.height,
			{ label: '大きさが変わる' }
		);
		const before = await windowFrame(SETTINGS_TITLE);
		await closeSettingsWithKey();

		await openSettings();
		assert.deepEqual(await windowFrame(SETTINGS_TITLE), before, '閉じる前と同じ位置と大きさ');
		await closeSettingsWithKey();
	});

	test('設定を開いたまま下書きのメニューの「設定...」を選ぶと、設定は閉じずに前に出る', async () => {
		await openSettings();
		await pressHotkey();
		await waitDraftFocused('設定を開いたまま、ホットキーで下書きが出る');
		await openDraftMenu('設定...');
		await pressWindowElement(DRAFT_TITLE, 'AXMenuItem', '設定...');
		await waitSettingsFocused();
		await expectStays(isSettingsVisible, true, { label: 'メニューの「設定...」を選んだ後' });
		await closeSettingsWithKey();
		await waitDraftFocused('設定を閉じると、下書きにフォーカスが戻る');
		await hideDraft();
	});

	// 行を足した設定は、片付けで控えた設定に戻る
	test('置き換え辞書の行を増やしても、ウィンドウは伸びず、右の区画がスクロールする', async () => {
		await openSettings('コピーの整え', '追加');
		const before = await windowFrame(SETTINGS_TITLE);
		// 空の行が残っていると「追加」は新しく足さないので、足すたびに1文字書く。英数で打つ
		await switchToRoman();
		// 描き直しの途中に読むと、読んでいる要素が無くなって投げることがある
		const focusedField = () => focusedElement().catch(() => null);
		let firstTop;
		for (let i = 0; i < 15; i++) {
			await pressInSettings('AXButton', '追加');
			await waitFor(focusedField, (e) => e?.role === 'AXTextField' && !e.value, {
				label: `${i + 1} 行目の空の欄にフォーカスが入る`
			});
			await keystroke('r');
			await waitFor(focusedField, (e) => e?.value === 'r', {
				label: `${i + 1} 行目に書いた文字が入る`
			});
			if (i === 0) {
				const [first] = await waitFor(
					() => elementFrames(SETTINGS_TITLE, 'AXTextField', '置き換える前の文字列'),
					(frames) => frames.length >= 1,
					{ label: '置き換え辞書の行ができる' }
				);
				firstTop = first.y;
			}
		}
		const rows = await waitFor(
			() => elementFrames(SETTINGS_TITLE, 'AXTextField', '置き換える前の文字列'),
			(frames) => frames.length >= 15,
			{ label: '置き換え辞書の行が増える' }
		);
		assert.deepEqual(
			await windowFrame(SETTINGS_TITLE),
			before,
			'ウィンドウの位置と大きさは変わらない'
		);
		// 書いている欄は見える所へスクロールされるので、窓が伸びずに最初の行が上へずれていれば、
		// 区画の中でスクロールして見る形になっている。
		// ページごとのスクロールにならないことは、どの OS にも共通の画面のコードなので Windows の確認 (e2e/windows/window.test.mjs) で見る
		assert.ok(
			rows[0].y < firstTop,
			`最初の行が上へずれている (行の上端 ${firstTop} → ${rows[0].y})`
		);
		await closeSettingsWithKey();
	});

	test('下書きのメニューは、開いている間も Esc で閉じても下書きを隠さず、「Mawok を終了」で終わって書きかけが履歴に残る', async () => {
		await showDraftWith('unfinished on quit');
		await openDraftMenu('Mawok を終了');
		await expectStays(isDraftVisible, true, { label: 'メニューを開いている間' });
		await keyCode(KEY.escape);
		await waitFor(
			() => elementFrames(DRAFT_TITLE, 'AXMenuItem', 'Mawok を終了'),
			(frames) => frames.length === 0,
			{ label: 'Esc でメニューが閉じる' }
		);
		await expectStays(isDraftVisible, true, { label: 'Esc でメニューを閉じた後' });
		await openDraftMenu('Mawok を終了');
		const mark = markLog(LOG_PATH);
		// 押した答えが返る前にアプリが終わることがあるので、押せたかは終わったことで見る
		await pressWindowElement(DRAFT_TITLE, 'AXMenuItem', 'Mawok を終了').catch(() => {});
		await waitMawokExited('下書きのメニューの「Mawok を終了」で終了する', 10_000);
		assert.match(readLogSince(LOG_PATH, mark), EXIT_LOG_LINE, '終了の処理を通って終わる');
		assert.match(await readHistoryText(DATA_DIR), /unfinished on quit/, '書きかけが履歴に残る');
	});
});
