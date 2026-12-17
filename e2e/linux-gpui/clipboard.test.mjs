import test from 'node:test';
import assert from 'node:assert/strict';
import {
	activeWindow,
	bindHotkey,
	clipboardText,
	clipboardTypes,
	closeApp,
	ensureSessionEnv,
	KEY,
	launchApp,
	pressHotkey,
	pressKeys,
	typeText,
	unbindHotkey,
	waitDraftVisible
} from '../lib/linux.mjs';
import { waitFor } from '../lib/wait.mjs';

// Tauri 版の linux/clipboard.test.mjs と同じことを GPUI 版で見る。入力欄の中身は外から読めないので、打った文字が
// そのままコピーされることで、入力欄にフォーカスがあり文字が入ったことも見る。
// 履歴に残さない印は、KDE の慣習の形式 (x-kde-passwordManagerHint) を一緒に書く (docs/platform.md「クリップボードの履歴に残さない」)

const HINT = 'x-kde-passwordManagerHint';

test.describe('Linux (GPUI): クリップボード', () => {
	test.before(async () => {
		await ensureSessionEnv();
		await bindHotkey('toggle');
	});

	test.after(async () => {
		await closeApp(null);
		await unbindHotkey().catch(() => {});
	});

	async function copyTyped(text) {
		await pressHotkey();
		await waitDraftVisible(true);
		await waitFor(activeWindow, (w) => w?.app === 'mawok', {
			label: 'テキストウィンドウにフォーカス'
		});
		await typeText(`${text}  `);
		await pressKeys(KEY.ctrl, KEY.enter);
		await waitDraftVisible(false, 'Ctrl+Enter でコピーして隠れる');
		// 末尾の空白を落としてコピーする (「末尾の空白を取り除く」の既定)
		await waitFor(clipboardText, (t) => t === text, { label: '打った文字がコピーされる' });
	}

	test('Ctrl+Enter でコピーすると、窓を隠した後も wl-paste で読め、履歴に残さない印が付く', async () => {
		await launchApp(null);
		await copyTyped('linux-clip-1');
		assert.ok((await clipboardTypes()).includes(HINT), `${HINT} の形式がある`);
	});

	test('「クリップボードの履歴に残さない」をオフにすると、印を付けずにコピーする', async () => {
		await launchApp(null, { excludeFromClipboardHistory: false });
		await copyTyped('linux-clip-2');
		assert.ok(!(await clipboardTypes()).includes(HINT), `${HINT} の形式が無い`);
	});
});
