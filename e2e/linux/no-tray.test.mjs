import test from 'node:test';
import { SETTINGS_TITLE } from '../lib/app-conf.mjs';
import { EXIT_LOG_LINE } from '../lib/files.mjs';
import {
	desktopName,
	ensureSessionEnv,
	KEY,
	launchApp,
	logSince,
	mawokWindows,
	pressKeys,
	quitMawok,
	showDraft,
	waitMawokExited
} from '../lib/linux.mjs';
import { disableTray, exposeElements, pressElement } from '../lib/linux-gnome.mjs';
import { waitFor } from '../lib/wait.mjs';
import assert from 'node:assert/strict';

// トレイを出さないデスクトップ (拡張の入っていない素の GNOME) で、窓だけで終了できること。
// Ubuntu の GNOME に入っている AppIndicator の拡張を切って確かめる

test.describe('Linux: トレイの無いデスクトップ', () => {
	const restore = [];

	test.before(async () => {
		await ensureSessionEnv();
		await quitMawok();
	});

	test.after(async () => {
		try {
			await quitMawok();
		} finally {
			for (const undo of restore.reverse()) await undo();
		}
	});

	test('テキストウィンドウから設定を開き、「Mawok を終了」で終わる', async (t) => {
		if (desktopName() !== 'gnome') {
			t.skip('GNOME の拡張を切って確かめる');
			return;
		}
		restore.push(await disableTray());
		restore.push(await exposeElements());
		const { mark } = await launchApp();
		await showDraft();
		await pressKeys(KEY.ctrl, KEY.comma);
		await waitFor(
			() => mawokWindows(SETTINGS_TITLE),
			(w) => w.length === 1,
			{ timeout: 10_000, label: 'テキストウィンドウから開いた設定の窓' }
		);
		await pressElement('button', 'Mawok を終了');
		await waitMawokExited('設定の「Mawok を終了」で Mawok のプロセスが終わる', 10_000);
		assert.match(logSince(mark), EXIT_LOG_LINE, '終了の処理を通って終わる');
	});
});
