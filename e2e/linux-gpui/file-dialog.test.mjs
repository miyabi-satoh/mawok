import test from 'node:test';
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import {
	activeWindow,
	bindHotkey,
	clipboardText,
	closeApp,
	ensureSessionEnv,
	isDraftVisible,
	KEY,
	launchApp,
	pressHotkey,
	pressKeys,
	typeText,
	unbindHotkey,
	waitDraftVisible
} from '../lib/linux.mjs';
import { promisify } from 'node:util';
import { expectStays, sleep, waitFor } from '../lib/wait.mjs';

const execFileAsync = promisify(execFile);

// Tauri 版の linux/file-dialog.test.mjs と同じことを GPUI 版で見る。GPUI 版のファイルの窓は、デスクトップの portal
// (FileChooser) が出すので、Mawok でない窓として出る。入力欄の中身は外から読めないので、Ctrl+Enter でコピーした結果で見る。
// 「開く...」「保存...」のボタンは、キーと同じ操作を呼ぶことを画面のテスト (crates/app/src/ui_tests) が見るので、ここではキーで開く

test.describe('Linux (GPUI): ファイルを開く・保存', () => {
	let dir;
	const cleanup = [];

	test.before(async () => {
		await ensureSessionEnv();
		await bindHotkey('toggle');
		dir = await fs.mkdtemp(path.join(os.tmpdir(), 'mawok-file-dialog-'));
		await launchApp(null);
	});

	test.after(async () => {
		await closeApp(null);
		await unbindHotkey().catch(() => {});
		if (dir) await fs.rm(dir, { recursive: true, force: true });
		for (const file of cleanup) await fs.rm(file, { force: true });
	});

	/** テキストウィンドウを出し、入力欄を `text` にする */
	async function showDraftWith(text) {
		if (!(await isDraftVisible())) {
			await pressHotkey();
			await waitDraftVisible(true);
		}
		await waitFor(activeWindow, (w) => w?.app === 'mawok', {
			label: 'テキストウィンドウにフォーカス'
		});
		await pressKeys(KEY.ctrl, KEY.a);
		await typeText(text);
	}

	/** ファイルの窓 (テキストウィンドウでない窓) が手前に出て、テキストウィンドウも出たままなのを確かめる */
	async function expectDialogInFront() {
		await waitFor(activeWindow, (w) => w !== null && !(w.app === 'mawok' && w.title === 'Mawok'), {
			timeout: 10_000,
			label: 'ファイルの窓が出て、フォーカスがある'
		});
		await expectStays(isDraftVisible, true, {
			label: 'ファイルの窓が出ている間、テキストウィンドウが隠れない',
			duration: 1500
		});
	}

	async function expectDialogClosed() {
		await waitFor(activeWindow, (w) => w?.app === 'mawok' && w?.title === 'Mawok', {
			timeout: 5_000,
			label: 'ファイルの窓が閉じ、テキストウィンドウにフォーカスが戻る'
		});
	}

	/** 続けて打ち、コピーして中身を見る (コピーするとテキストウィンドウは隠れる) */
	async function expectTextAfterTyping(expected) {
		await typeText('Z');
		await pressKeys(KEY.ctrl, KEY.enter);
		await waitDraftVisible(false, 'コピーして隠れる');
		await waitFor(clipboardText, (t) => t === expected, { label: '入力欄の中身' });
	}

	/** 開く窓で、場所の欄 (Ctrl+L) にパスを打って決める */
	async function openPath(file) {
		await pressKeys(KEY.ctrl, KEY.l);
		await typeText(file);
		// 打ち終えてすぐの Enter は、GTK が場所の欄の補完を作り直している間に落ちて決まらない
		await sleep(500);
		await pressKeys(KEY.enter);
		// GNOME 50 の portal (Nautilus) は、1回目の Enter でファイルを選ぶだけなので、窓が残っていればもう一度押す
		const closed = await waitFor(activeWindow, (w) => w?.app === 'mawok', { timeout: 2_000 }).then(
			() => true,
			() => false
		);
		if (!closed) await pressKeys(KEY.enter);
	}

	/**
	 * 保存の窓で、名前の欄に名前を打って決める。Nautilus の名前の欄は絶対パスを受け付けないので、
	 * 名前だけを打ち、Mawok が渡す既定の場所 (ドキュメントのフォルダー。無ければホーム) に保存させる
	 */
	async function saveAs(name) {
		await pressKeys(KEY.ctrl, KEY.a);
		await typeText(name);
		await sleep(500);
		await pressKeys(KEY.enter);
	}

	async function saveFolder() {
		const documents = await execFileAsync('xdg-user-dir', ['DOCUMENTS']).then(
			(r) => r.stdout.trim(),
			() => ''
		);
		const exists = await fs.stat(documents).then(
			(st) => st.isDirectory(),
			() => false
		);
		return documents && documents !== os.homedir() && exists ? documents : os.homedir();
	}

	test('Ctrl+O で開く窓が手前に出て、選んだファイルの中身が入り、入力欄で続けて打てる', async () => {
		const file = path.join(dir, 'open-me.txt');
		await fs.writeFile(file, 'from-file');
		await showDraftWith('before-open');
		await pressKeys(KEY.ctrl, KEY.o);
		await expectDialogInFront();
		await openPath(file);
		await expectDialogClosed();
		await pressKeys(KEY.ctrl, KEY.end);
		await expectTextAfterTyping('from-fileZ');
	});

	test('開く窓を取り消すと、テキストウィンドウが残り、続けて打てる', async () => {
		await showDraftWith('keep-open');
		await pressKeys(KEY.ctrl, KEY.o);
		await expectDialogInFront();
		await pressKeys(KEY.esc);
		await expectDialogClosed();
		await expectTextAfterTyping('keep-openZ');
	});

	test('Ctrl+S で保存の窓が手前に出て、保存したファイルに中身が入り、続けて打てる', async () => {
		const name = `mawok-e2e-saved-${process.pid}.txt`;
		const file = path.join(await saveFolder(), name);
		await fs.rm(file, { force: true });
		cleanup.push(file);
		await showDraftWith('to-save');
		await pressKeys(KEY.ctrl, KEY.s);
		await expectDialogInFront();
		await saveAs(name);
		await expectDialogClosed();
		await waitFor(
			() => fs.readFile(file, 'utf8').catch(() => null),
			(v) => v === 'to-save',
			{ label: '保存したファイルの中身' }
		);
		await expectTextAfterTyping('to-saveZ');
	});

	test('保存の窓を取り消すと、テキストウィンドウが残り、続けて打てる', async () => {
		await showDraftWith('keep-save');
		await pressKeys(KEY.ctrl, KEY.s);
		await expectDialogInFront();
		await pressKeys(KEY.esc);
		await expectDialogClosed();
		await expectTextAfterTyping('keep-saveZ');
	});
});
