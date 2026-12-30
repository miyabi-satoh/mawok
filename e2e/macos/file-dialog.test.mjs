import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { DRAFT_TITLE } from '../lib/app-conf.mjs';
import { waitFileText } from '../lib/files.mjs';
import {
	FILE_DIALOG_STEP,
	KEY,
	confirmFileDialog,
	draftState,
	draftTexts,
	fileDialogAboveDraft,
	goToInFileDialog,
	resetTestState,
	isDraftVisible,
	isFileDialogOpen,
	keyCode,
	keystroke,
	pressWindowElement,
	relaunchWithTestConfig,
	quitMawok,
	setClipboard,
	showDraftWith,
	waitClipboard,
	waitDraftFocused,
	waitDraftValue,
	waitFileDialogClosed,
	waitFileDialogFocused,
	waitFileDialogState
} from '../lib/macos.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';

// 「開く」「保存」のファイルの窓は、macOS ではテキストウィンドウのシートでなく別の窓で出し、出ている間はフォーカスが
// 外れてもテキストウィンドウを隠さない (crates/core/src/draft_window.rs の BlurCheck.file_dialog_open)。
// 隠れないか・閉じた後に入力欄へフォーカスが戻るかは、OS の窓の扱いで決まるので macOS で見る。
// 場所は「フォルダーへ移動」(Shift+Cmd+G) にパスを打って選ぶ。打つ文字は ASCII にする (System Events の keystroke のため)

test.describe('macOS: ファイルを開く・保存', () => {
	let dir;

	test.before(async () => {
		// サンドボックスの版でも、窓で選んだファイルは読み書きできる
		dir = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'mawok-file-dialog-')));
		await resetTestState();
		await relaunchWithTestConfig();
	});

	test.after(async () => {
		await quitMawok();
		if (dir) await fs.rm(dir, { recursive: true, force: true });
	});

	/** ファイルの窓が出てフォーカスを受け、出ている間テキストウィンドウが隠れないのを確かめる */
	async function expectDialogShown() {
		// 起動した後に初めて出すときは、OS がファイルの窓を用意するのに時間がかかり、混んだ VM では 34 秒かかった
		await waitFor(isFileDialogOpen, Boolean, { timeout: 60_000, label: 'ファイルの窓が出る' });
		// ファイルの窓はシートでなく別の窓なので、常に最前面のテキストウィンドウに覆われていないことも見る
		await waitFor(fileDialogAboveDraft, (above) => above === true, {
			label: 'ファイルの窓がテキストウィンドウより手前に出る'
		});
		await expectStays(isDraftVisible, true, {
			label: 'ファイルの窓が出ている間、テキストウィンドウが隠れない',
			duration: 1500
		});
		await waitFileDialogFocused();
	}

	const inNameField = (state) => state.focused?.id === 'saveAsNameTextField';

	/** ファイルの窓が閉じ、テキストウィンドウが出たまま入力欄にフォーカスが戻るのを確かめる */
	async function expectDialogClosed() {
		await waitFileDialogClosed();
		await waitDraftFocused('閉じた後、テキストウィンドウが出たまま入力欄にフォーカスが戻る');
	}

	/** 打った文字が入力欄に入る (カーソルは末尾に置いてから打つ) */
	async function expectCanType(before) {
		await keyCode(KEY.down, ['command down']);
		await keystroke('Z');
		await waitDraftValue(`${before}Z`);
	}

	test('Cmd+O で開く窓が出て、選んだファイルの中身が入り、入力欄で続けて打てる', async () => {
		const file = path.join(dir, 'open-me.txt');
		await fs.writeFile(file, 'from-file');
		await showDraftWith('before-open');
		await keyCode(KEY.o, ['command down']);
		await expectDialogShown();
		await goToInFileDialog(file, (state) => state.selected === file);
		await confirmFileDialog();
		await expectDialogClosed();
		await waitDraftValue('from-file');
		await expectCanType('from-file');
	});

	test('「開く...」のボタンで開く窓が出て、取り消すとテキストウィンドウが残り、続けて打てる', async () => {
		await showDraftWith('keep-open');
		await pressWindowElement(DRAFT_TITLE, 'AXButton', '開く...');
		await expectDialogShown();
		await keyCode(KEY.escape);
		await expectDialogClosed();
		assert.equal((await draftState()).value, 'keep-open');
		await expectCanType('keep-open');
	});

	test('Cmd+S で保存の窓が出て、保存すると知らせが出て、続けて打てる', async () => {
		const file = path.join(dir, 'saved.txt');
		await showDraftWith('to-save');
		await keyCode(KEY.s, ['command down']);
		await expectDialogShown();
		await waitFileDialogState(
			(state) => inNameField(state) && state.focused.value === 'to-save.txt',
			'名前の欄にフォーカスがあり、最初の行から作った名前が入っている'
		);
		// 出たときに拡張子の前までが選ばれているので、打つとそこだけが替わる
		await keystroke('saved');
		await waitFileDialogState(
			(state) => inNameField(state) && state.focused.value === 'saved.txt',
			'名前の欄に、打った名前が拡張子の前に入る'
		);
		await goToInFileDialog(dir, (state) => state.place === path.basename(dir));
		// 知らせは3秒で消えるので、決める前から待ち、ほかの確認は後にする
		const notice = waitFor(draftTexts, (texts) => texts.includes('「saved.txt」に保存しました。'), {
			// 窓が閉じるのを待つ上限より長くする
			timeout: 30_000,
			label: '保存の知らせ'
		});
		// 決める操作が終わってから下で受け取る。その前に落ちても、受け手のない失敗にしない
		notice.catch(() => {});
		await confirmFileDialog();
		await notice;
		await expectDialogClosed();
		await waitFileText(file, 'to-save', '保存したファイルの中身');
		await expectCanType('to-save');
	});

	test('保存の窓の名前の欄で、すべて選択・コピー・カット・ペースト・取り消し・やり直しのキーが効き、テキストは変わらない', async () => {
		await showDraftWith('edit-keys');
		await keyCode(KEY.s, ['command down']);
		await expectDialogShown();
		const waitName = (name, label) =>
			waitFileDialogState(
				(state) => inNameField(state) && (state.focused.value ?? '') === name,
				label
			);
		await waitName('edit-keys.txt', '最初の行から作った名前が入っている');

		await keyCode(KEY.a, ['command down']);
		await keystroke('renamed');
		await waitName('renamed', 'Cmd+A の後に打つと、拡張子も含めてすべて替わる');

		await setClipboard('before-copy');
		await keyCode(KEY.a, ['command down']);
		await keyCode(KEY.c, ['command down']);
		await waitClipboard('renamed', 'Cmd+C で名前がコピーされる', { timeout: FILE_DIALOG_STEP });
		await setClipboard('before-cut');
		await keyCode(KEY.x, ['command down']);
		await waitName('', 'Cmd+X で名前が消える');
		await waitClipboard('renamed', 'Cmd+X で名前がクリップボードに入る', {
			timeout: FILE_DIALOG_STEP
		});
		await setClipboard('pasted');
		await keyCode(KEY.v, ['command down']);
		await waitName('pasted', 'Cmd+V で貼り付く');

		await keyCode(KEY.z, ['command down']);
		await waitName('', 'Cmd+Z で貼り付けを取り消す');
		await keyCode(KEY.z, ['command down', 'shift down']);
		await waitName('pasted', 'Shift+Cmd+Z でやり直す');

		await keyCode(KEY.escape);
		await expectDialogClosed();
		assert.equal((await draftState()).value, 'edit-keys', '後ろのテキストは変わらない');
		await expectCanType('edit-keys');
	});

	test('「保存...」のボタンで保存の窓が出て、取り消すとテキストウィンドウが残り、続けて打てる', async () => {
		await showDraftWith('keep-save');
		await pressWindowElement(DRAFT_TITLE, 'AXButton', '保存...');
		await expectDialogShown();
		await keyCode(KEY.escape);
		await expectDialogClosed();
		assert.equal((await draftState()).value, 'keep-save');
		await expectCanType('keep-save');
	});
});
