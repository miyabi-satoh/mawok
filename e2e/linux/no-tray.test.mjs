import fs from 'node:fs/promises';
import path from 'node:path';
import test from 'node:test';
import { EXIT_LOG_LINE, HISTORY_DIR, readHistoryText } from '../lib/files.mjs';
import {
	CONFIG_DIR,
	desktopName,
	ensureSessionEnv,
	isDraftVisible,
	isMawokRunning,
	KEY,
	launchApp,
	launchDirect,
	logSince,
	pressKeys,
	quitMawok,
	showDraft,
	typeText,
	waitDraftVisible,
	waitMawokExited
} from '../lib/linux.mjs';
import { disableTray, elements, exposeElements, pressElement } from '../lib/linux-gnome.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';
import assert from 'node:assert/strict';

// トレイを出さないデスクトップ (拡張の入っていない素の GNOME) で、窓だけで終了できること。
// Ubuntu の GNOME に入っている AppIndicator の拡張を切って確かめる

test.describe('Linux: トレイの無いデスクトップ', () => {
	const restore = [];

	test.before(async () => {
		await ensureSessionEnv();
		await quitMawok();
		// 前の実行の書きかけを、この回に残ったものと取り違えない
		await fs.rm(path.join(CONFIG_DIR, HISTORY_DIR), { recursive: true, force: true });
	});

	test.after(async () => {
		try {
			await quitMawok();
		} finally {
			for (const undo of restore.reverse()) await undo();
		}
	});

	test('テキストウィンドウのメニューは、開いている間も Esc で閉じても窓を隠さず、開いたまま窓を隠しても落ちず、「Mawok を終了」で終わって書きかけが履歴に残る', async (t) => {
		if (desktopName() !== 'gnome') {
			t.skip('GNOME の拡張を切って確かめる');
			return;
		}
		restore.push(await disableTray());
		restore.push(await exposeElements());
		const { mark } = await launchApp();
		const quitItem = async () =>
			(await elements()).some((e) => e.role === 'menu item' && e.name === 'Mawok を終了');
		await showDraft();
		await typeText('hidden with menu open');
		await pressElement('button', 'メニュー');
		await waitFor(quitItem, Boolean, { label: '窓を隠す前に、メニューが出る' });
		launchDirect(['--toggle']);
		await waitDraftVisible(false, 'メニューを開いたまま、mawok --toggle で窓が隠れる');
		await expectStays(isMawokRunning, true, { label: 'メニューを開いたまま窓を隠した後の Mawok' });
		await showDraft('メニューを開いたまま隠した後に、テキストウィンドウを出す');
		await typeText('unfinished on quit');
		await pressElement('button', 'メニュー');
		await waitFor(quitItem, Boolean, { label: 'メニューに「Mawok を終了」が出る' });
		await expectStays(isDraftVisible, true, { label: 'メニューを開いている間' });
		await pressKeys(KEY.esc);
		await waitFor(quitItem, (shown) => !shown, { label: 'Esc でメニューが閉じる' });
		await expectStays(isDraftVisible, true, { label: 'Esc でメニューを閉じた後' });
		await pressElement('button', 'メニュー');
		await pressElement('menu item', 'Mawok を終了');
		await waitMawokExited('メニューの「Mawok を終了」で Mawok のプロセスが終わる', 10_000);
		assert.match(logSince(mark), EXIT_LOG_LINE, '終了の処理を通って終わる');
		// 終了の記録と履歴の保存は窓を捨てる前に済むので、その後の panic はログでしか分からない
		assert.doesNotMatch(logSince(mark), /panicked at/, 'panic せずに終わる');
		assert.match(await readHistoryText(CONFIG_DIR), /unfinished on quit/, '書きかけが履歴に残る');
	});
});
