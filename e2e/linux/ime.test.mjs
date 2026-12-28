import test from 'node:test';
import assert from 'node:assert/strict';
import { assertCommitted } from '../lib/ime.mjs';
import {
	bindHotkey,
	clipboardText,
	endIme,
	ensureSessionEnv,
	hotkeyWorksWhileComposing,
	imeIsEnglish,
	isDraftVisible,
	KEY,
	launchApp,
	launchDirect,
	logSince,
	prepareIme,
	pressHotkey,
	pressKeys,
	quitMawok,
	restartImeInEnglish,
	setClipboard,
	setIme,
	showDraft,
	typeText,
	unbindHotkey,
	waitDraftVisible
} from '../lib/linux.mjs';
import { expectStays, sleep, waitFor } from '../lib/wait.mjs';

// 日本語入力の変換中のキーを、Linux の日本語入力 (GNOME は IBus の Mozc、Hyprland は fcitx5 の Mozc) で見る
// (e2e/windows/ime.test.mjs・e2e/macos/ime.test.mjs と同じ項目)。Wayland では、変換中のキーは日本語入力が受け、
// アプリには text-input の変換中の文字と確定した文字だけが届く。Xorg では XIM で届く。どちらも OS と日本語入力しだいで、
// 実物でしか分からない。日本語入力は scripts/linux-vm-check.sh が VM に入れる。
// 入力欄の中身は外から読めないので、日本語入力を切ってからコピーした中身で見る。
// GNOME の Wayland では、クリップボードを読み書きする wl-paste・wl-copy が一瞬フォーカスを取り、変換を消すので、
// クリップボードの目印は窓を出す前に置き、中身は窓を隠してから読む

/** コピーの前にクリップボードへ置く目印 */
const MARK = '-';

const reason = await ensureSessionEnv().then(() => prepareIme());

test.describe('Linux: 日本語入力の変換中のキー', { skip: reason ?? false }, () => {
	let app;

	test.before(async () => {
		app = await launchApp();
		await bindHotkey('toggle');
	});

	test.after(async () => {
		await quitMawok();
		await unbindHotkey().catch(() => {});
		await endIme();
	});

	/** 日本語入力を入れて「にほん」の読みを打つ (最後の n は確定せず「ｎ」のまま) */
	async function startComposing() {
		await setIme(true);
		await typeText('nihon');
		// 日本語入力がキーを処理し終えたかは外から読めない
		await sleep(300);
	}

	async function press(...codes) {
		await pressKeys(...codes);
		await sleep(300);
	}

	const expectDraftStays = (label) => expectStays(isDraftVisible, true, { label });

	/** 日本語入力を切ってからコピーし、クリップボードの中身を返す。目印 (MARK) は窓を出す前に置いておく */
	async function copyAll() {
		await setIme(false);
		await pressKeys(KEY.ctrl, KEY.enter);
		await waitDraftVisible(false, 'コピーのキーで隠れる');
		return waitFor(clipboardText, (text) => text !== MARK, { label: 'コピーした中身' });
	}

	const commits = () => (logSince(app.mark).match(/\] commit$/gm) ?? []).length;

	test('変換中の Esc は変換を取り消すだけで、窓は隠れない', async () => {
		await setClipboard(MARK);
		await showDraft();
		await setIme(false);
		await typeText('a');
		await startComposing();
		await press(KEY.esc);
		await expectDraftStays('変換中の Esc の後、テキストウィンドウが出ているか');
		// 取り消した読みは入らず、前に打った a だけが残る
		assert.equal(await copyAll(), 'a');
	});

	test('変換候補の一覧を出しても隠れず、Enter は確定だけに効く', async () => {
		await setClipboard(MARK);
		await showDraft();
		await startComposing();
		// 1回目の Space で変換し、2回目で候補の一覧を出す
		await press(KEY.space);
		await press(KEY.space);
		await expectDraftStays('候補の一覧を出している間、テキストウィンドウが出ているか');
		// 一覧を閉じて第一候補に戻してから確定する (日本語入力に別の候補を覚えさせない)
		await press(KEY.esc);
		await press(KEY.space);
		await press(KEY.enter);
		await expectDraftStays('変換中の Enter の後、テキストウィンドウが出ているか');
		assertCommitted(await copyAll());
	});

	test('変換中のコピーのキーは変換の操作になり、コピーしない', async () => {
		await setClipboard(MARK);
		await showDraft();
		await startComposing();
		const before = commits();
		await press(KEY.ctrl, KEY.enter);
		await expectDraftStays('変換中に Ctrl+Enter を押した後、テキストウィンドウが出ているか');
		assert.equal(commits(), before, '変換中の Ctrl+Enter でコピーしない');
		// Mozc は Ctrl+Enter で読みを確定する。確定した読みをコピーして空にする
		assert.match(await copyAll(), /^にほ/);
	});

	test('日本語入力を入れていても、変換していなければホットキーで隠れる', async () => {
		// GNOME の Wayland でも、Mozc が受けないキーなら届く (GNOME のテストのホットキーは Ctrl+Alt+M)。既定の
		// Ctrl+Shift+Space は、Mozc がひらがなのとき全角スペースの入力に使うので届かない (docs/platform.md「Linux のそのほか」)
		await showDraft();
		await setIme(true);
		await pressHotkey();
		await waitDraftVisible(false, '日本語入力を入れたまま、ホットキーで隠れる');
	});

	test('変換中にホットキーで隠すと、未確定の文字も含めてコピーし、隠した後に入力欄へ戻らない', async () => {
		await setClipboard(MARK);
		await showDraft();
		await setIme(false);
		await typeText('x');
		await startComposing();
		if (hotkeyWorksWhileComposing()) await pressHotkey();
		// GNOME の Wayland では、Mozc で変換している間、デスクトップのキーの割り当てが効かない
		// (linux-gnome.mjs の hotkeyWorksWhileComposing)。割り当てが呼ぶのと同じ `mawok --toggle` で隠す
		else launchDirect(['--toggle']);
		await waitDraftVisible(false, '変換中のホットキーで隠れる');
		const copied = await waitFor(clipboardText, (text) => text !== MARK, {
			label: 'コピーした中身'
		});
		assert.ok(copied.startsWith('xにほ'), `未確定の文字も含む: ${JSON.stringify(copied)}`);
		// 出し直した入力欄は空 (日本語入力が残りを確定して書き戻さない)
		await setClipboard(MARK);
		await showDraft('出し直す');
		await setIme(false);
		await typeText('y');
		assert.equal(await copyAll(), 'y');
	});

	test('変換中の文字を半角カタカナにして確定しても落ちず、そのまま入る', async () => {
		// Xorg の XIM は、変換中の文字と確定した文字を COMPOUND_TEXT で受ける。半角カタカナは JIS X 0201 の片仮名の
		// 指定で届き、xim-ctext 0.3.0 が読めずに落ちていた (vendor/xim-ctext/README.md)
		await setClipboard(MARK);
		await showDraft();
		await setIme(true);
		await typeText('nihonn');
		await sleep(300);
		// Mozc の F8 は、読みを半角カタカナにする
		await press(KEY.f8);
		await expectDraftStays('半角カタカナにした後、テキストウィンドウが出ているか');
		await press(KEY.enter);
		assert.equal(await copyAll(), 'ﾆﾎﾝ');
	});

	test('日本語入力で打った「〜」が、別の字にならずに入る', async () => {
		// Xorg の XIM では JIS X 0208 の符号で届く。Xlib の表で戻さないと「～」(U+FF5E) になる (vendor/xim-ctext/README.md)
		await setClipboard(MARK);
		await showDraft();
		await setIme(true);
		// Mozc は、ひらがなの入力で ~ を 〜 (U+301C) にする
		await typeText('~');
		await sleep(300);
		await press(KEY.enter);
		assert.equal(await copyAll(), '\u301C');
	});

	test('変換候補を出している間の ↑ は候補を選ぶだけで、履歴は出ない', async () => {
		const entry = 'history-entry';
		await setClipboard(MARK);
		await showDraft();
		await setIme(false);
		await typeText(entry);
		assert.equal(await copyAll(), entry);

		await setClipboard(MARK);
		await showDraft('履歴を残してから出す');
		await startComposing();
		await press(KEY.space);
		await press(KEY.space);
		// 入力欄の ↑ は、カーソルが先頭に無ければ先頭へ動かすだけで、履歴は2回目から出るので、何回か送る
		for (let i = 1; i <= 3; i++) {
			await press(KEY.up);
			await expectDraftStays(
				`候補を出している間に ↑ を ${i} 回押した後、テキストウィンドウが出ているか`
			);
		}
		await press(KEY.enter);
		const copied = await copyAll();
		assert.ok(
			copied.length > 0 && !copied.includes(entry),
			`選んだ候補だけが入り、履歴の文は入らない: ${JSON.stringify(copied)}`
		);
	});

	test('日本語入力の操作のログに ERROR の行が無い', () => {
		assert.doesNotMatch(logSince(app.mark), /\[ERROR\]/);
	});

	// IBus を起動し直すので、最後に置く
	test('英語のロケールの IBus から確定した ” が、化けずに入る', async (t) => {
		if (process.env.XDG_SESSION_TYPE !== 'x11') {
			t.skip('XIM で届くのは Xorg のセッションだけ');
			return;
		}
		// 英語などの UTF-8 のロケールの Xlib は、” を ISO 8859-13 の指定で COMPOUND_TEXT にする (vendor/xim-ctext/README.md)
		await quitMawok();
		await restartImeInEnglish();
		app = await launchApp();
		await setClipboard(MARK);
		await showDraft();
		await setIme(true);
		// GNOME が IBus を元のロケールで起動し直すと、日本語の符号で届き、この確認にならない
		assert.ok(await imeIsEnglish(), 'ibus-x11 が英語のロケールのまま');
		// Mozc は、ひらがなの入力で " を ” にする
		await typeText('"');
		await sleep(300);
		await press(KEY.enter);
		assert.equal(await copyAll(), '”');
		assert.doesNotMatch(logSince(app.mark), /\[ERROR\]/);
	});
});
