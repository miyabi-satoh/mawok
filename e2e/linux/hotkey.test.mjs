import test from 'node:test';
import assert from 'node:assert/strict';
import {
	bindHotkey,
	desktopName,
	ensureSessionEnv,
	hasGlobalShortcutsPortal,
	launchApp,
	launchOtherWindow,
	portalShortcutRegistered,
	pressHotkey,
	quitMawok,
	unbindHotkey,
	waitActiveApp,
	waitDraftVisible,
	waitLog,
	waitDraftFocused
} from '../lib/linux.mjs';

// Wayland ではアプリがキーを奪えないので、ホットキーは portal に登録するか (portal_hotkey.rs)、デスクトップのキー設定から
// `mawok --toggle` を呼んでもらう (toggle.rs)。どちらの道も、デスクトップの割り当てをその道に向け (linux.mjs の bindHotkey)、
// ydotool で本物のキーを押して見る。
// X11 では Mawok がキーを直に登録する (crates/app/src/hooks.rs) ので、デスクトップには何も割り当てずに押す

test.describe('Linux: ホットキー', () => {
	let app;
	let other;

	test.before(async () => {
		await ensureSessionEnv();
		other = await launchOtherWindow();
		app = await launchApp();
	});

	test.after(async () => {
		await quitMawok();
		await other?.close();
		await unbindHotkey().catch(() => {});
	});

	/** ホットキーで出して入力欄にフォーカスが入り、もう一度押すと隠れて前の窓にフォーカスが戻る */
	async function toggleTwice(label) {
		await other.focus();
		await waitActiveApp(other.app, 'ほかの窓にフォーカス');
		await pressHotkey();
		await waitDraftVisible(true, `${label}で下書きの窓が出る`);
		await waitActiveApp('mawok', `${label}で出した下書きの窓にフォーカスが移る`);
		await waitDraftFocused(`${label}で出した下書きの入力欄にフォーカスが入る`);
		await pressHotkey();
		await waitDraftVisible(false, `${label}をもう一度押して下書きの窓が隠れる`);
		await waitActiveApp(other.app, `${label}で隠した後、前の窓にフォーカスが戻る`);
	}

	test('portal にホットキーを登録し、デスクトップがそのキーを押したと知らせると、下書きの窓を出し入れする', async (t) => {
		// GlobalShortcuts の portal が無いデスクトップ (GNOME 47 まで) では登録できず、mawok --toggle の案内に落ちる
		if (!(await hasGlobalShortcutsPortal())) {
			t.skip(`${desktopName()} には GlobalShortcuts の portal が無い`);
			return;
		}
		await waitLog(app.mark, 'hotkey registered with the desktop portal', 'portal への登録');
		assert.notEqual(
			await portalShortcutRegistered(),
			false,
			'portal に登録したホットキーが、デスクトップの一覧にある'
		);
		await bindHotkey('portal');
		await toggleTwice('portal のホットキー');
	});

	test('X11 では Mawok がホットキーを登録し、割り当てが無くても下書きの窓を出し入れする', async (t) => {
		if (process.env.XDG_SESSION_TYPE !== 'x11') {
			t.skip('アプリがキーを登録できるのは X11 だけ');
			return;
		}
		await waitLog(app.mark, 'hotkey registered: CommandOrControl+Shift+Space', 'X11 への登録');
		await bindHotkey('app');
		await toggleTwice('X11 のホットキー');
		await waitLog(app.mark, 'hotkey pressed', 'Mawok の登録したキーが押される');
	});

	test('デスクトップのキー設定から mawok --toggle を呼ぶと、動いている Mawok が下書きの窓を出し入れする', async () => {
		await bindHotkey('toggle');
		await toggleTwice('mawok --toggle');
	});
});
