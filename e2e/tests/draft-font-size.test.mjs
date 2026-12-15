import test from 'node:test';
import assert from 'node:assert/strict';
import { createSuite } from '../lib/setup.mjs';
import { hideDraftWithoutCopy, showDraftAndWaitVisible, waitDraftHidden } from '../lib/app.mjs';
import { sendKeySequence, VK } from '../lib/input.mjs';
import { beginTestConfig, tryReadConfig } from '../lib/config.mjs';
import { waitFor } from '../lib/wait.mjs';

// テキストウィンドウの文字の大きさのキー。本物のキー入力 (SendInput) で Ctrl+「-」・Ctrl+「+」・Ctrl+「0」を押し、
// 入力欄の文字の大きさと settings.toml の text_font_size が変わることを見る。
// 画面は打った文字 (event.key) で判定するので、WebView2 が Ctrl を押したまま打った文字を渡すかを、ここで確かめる。
// 「+」は Shift+VK_OEM_PLUS で打つ (US 配列は Shift+=、JIS 配列は Shift+; で、どちらもこの仮想キー)。
// あわせて、WebView2 の拡大 (Ctrl+±) が動いていないことを、window.devicePixelRatio が変わらないことで見る。
// ほかの判定 (範囲の端・Alt・IME の変換中・ボタン) は画面のテスト (src/routes/page.svelte.test.ts) が見る

const suite = createSuite();

test.describe('テキストウィンドウの文字の大きさのキー', () => {
	let testConfig;
	let client;

	test.before(async () => {
		await suite.before();
		testConfig = await beginTestConfig({ language: 'ja', textFontSize: 16 });
	});
	test.after(async () => {
		try {
			await testConfig?.restore();
		} finally {
			await suite.after();
		}
	});

	test.beforeEach(async () => {
		client = await suite.newClient();
	});
	test.afterEach(async () => {
		await suite.closeClient(client);
	});

	/** 入力欄の文字の大きさ (px) と、画面の拡大率 */
	const readView = () =>
		client.execute(() => ({
			fontSize: parseFloat(getComputedStyle(document.querySelector('textarea')).fontSize),
			devicePixelRatio: window.devicePixelRatio
		}));

	async function pressAndExpect(combo, expected, label) {
		await sendKeySequence([combo]);
		await waitFor(readView, (view) => view.fontSize === expected, {
			label: `入力欄の文字の大きさ (${label} の後)`
		});
		await waitFor(tryReadConfig, (config) => config?.textFontSize === expected, {
			label: `settings.toml の text_font_size (${label} の後)`
		});
	}

	test('Ctrl+「-」・Ctrl+「+」・Ctrl+「0」で文字の大きさが変わって保存され、WebView の拡大は動かない', async () => {
		await showDraftAndWaitVisible();
		const before = await readView();
		assert.equal(before.fontSize, 16, '始めは設定の 16 px のはず');

		await pressAndExpect([VK.CONTROL, VK.OEM_MINUS], 15, 'Ctrl+-');
		assert.equal(
			(await readView()).devicePixelRatio,
			before.devicePixelRatio,
			'Ctrl+- で WebView が縮小していないはず'
		);

		await pressAndExpect([VK.CONTROL, VK.SHIFT, VK.OEM_PLUS], 16, 'Ctrl++');
		await pressAndExpect([VK.CONTROL, VK.SHIFT, VK.OEM_PLUS], 17, 'Ctrl++ (2回目)');
		assert.equal(
			(await readView()).devicePixelRatio,
			before.devicePixelRatio,
			'Ctrl++ で WebView が拡大していないはず'
		);

		await pressAndExpect([VK.CONTROL, VK.DIGIT0], 16, 'Ctrl+0');
		assert.equal((await readView()).devicePixelRatio, before.devicePixelRatio);

		await hideDraftWithoutCopy(client);
		await waitDraftHidden('テキストウィンドウの非表示 (Esc 後)');
	});
});
