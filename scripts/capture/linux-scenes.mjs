// 紹介のページ (amiiby-site) の画像と Microsoft Store 風の画面写真の場面を、Linux (GNOME の Wayland) の VM で撮る
// (DEVELOPMENT.md「紹介とストアの画面を撮る」)。scripts/capture-linux-vm.sh が、vm-checks の撮影の VM の中で ssh から流す。
// 撮るのは VM の外 (vm.sh screenshot --window) なので、撮るところで標準出力に `shot <名前> <窓の題>` の行を出し、
// 撮り終えた知らせ (標準入力の1行) を待つ。引数は場面の名前 (intro・store。省くと両方)。
// 窓の大きさは外から決められない (GNOME の Wayland) ので、アプリの既定の大きさのまま撮る。日本語の文字は ydotool で
// 打てない (us の配列) ので、クリップボードに置いて Ctrl+V で貼る。
// 窓の操作と入力は、GPUI 版の Linux の確認 (e2e/linux-gpui) の補助を使い回す。

import { execFile, spawn } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';
import { promisify } from 'node:util';
import { INTRO, STORE } from './scene-data.mjs';
import { markLog } from '../../e2e/lib/files.mjs';
import {
	CONFIG_DIR,
	ensureSessionEnv,
	holdUserState,
	isDraftVisible,
	KEY,
	launchDirect,
	LOG_PATH,
	pressKeys,
	quitMawok,
	typeText,
	waitDraftVisible,
	waitStarted
} from '../../e2e/lib/linux.mjs';
import { deviceFileOf, writeSettings } from '../../e2e/lib/settings-files.mjs';
import { sleep, waitFor } from '../../e2e/lib/wait.mjs';

const execFileAsync = promisify(execFile);

// linux/input-event-codes.h のうち、linux.mjs の KEY に無いもの
const K = { ...KEY, tab: 15, r: 19, k: 37, v: 47, comma: 51, del: 111 };

// --- 撮る (VM の外のスクリプトに頼む) ---

const lines = readline.createInterface({ input: process.stdin })[Symbol.asyncIterator]();

/** 窓の題 `title` を含む窓を、shots/<name>.png に撮ってもらう */
async function shot(name, title) {
	await parkPointer();
	await sleep(800);
	console.log(`shot ${name} ${title}`);
	const { value, done } = await lines.next();
	if (done || value !== 'ok') throw new Error(`${name} を撮れませんでした`);
}

// --- 入力 ---

function ydotool(args) {
	return execFileAsync('ydotool', args, { env: process.env });
}

/** ポインターを画面の右下の隅へ逃がす (窓の上にあると、ホバーの色が写る) */
async function parkPointer() {
	await ydotool(['mousemove', '-x', '10000', '-y', '10000']);
}

/**
 * ポインターを画面の中央 (窓は中央に開く) に置き、ホイールを下へまわす。ydotool の移動は相対なので、右下の隅 (論理の
 * 1920x1080) から戻す。加速で移動の量が変わらないよう、ポインターの加速は切ってある (prepareDesktop)
 */
async function scrollDown(notches = 40) {
	await parkPointer();
	await ydotool(['mousemove', '-x', '-960', '-y', '-540']);
	await sleep(300);
	for (let i = 0; i < notches; i++) await ydotool(['mousemove', '--wheel', '-x', '0', '-y', '-1']);
	await sleep(800);
}

/**
 * クリップボードに文字を置く。GNOME には data-control が無く、wl-copy は自分の窓を一瞬出してフォーカスを取るので、
 * テキストウィンドウが開いている間でも置けるよう、Xwayland の側 (xclip) に置く (GNOME が Wayland の側へ渡す)
 */
async function setClipboard(text) {
	await new Promise((resolve, reject) => {
		const child = spawn('xclip', ['-selection', 'clipboard', '-i'], {
			stdio: ['pipe', 'ignore', 'ignore']
		});
		child.once('error', reject);
		child.once('exit', (code) => (code === 0 ? resolve() : reject(new Error(`xclip: ${code}`))));
		child.stdin.end(text);
	});
	await sleep(300);
}

/** 前面の入力欄へ文字を入れる。ASCII だけなら打ち、ほかはクリップボードから貼る */
async function enterText(text) {
	if (/^[\x20-\x7e]*$/.test(text)) await typeText(text);
	else {
		await setClipboard(text);
		await pressKeys(K.ctrl, K.v);
	}
	await sleep(500);
}

async function prepareDesktop() {
	await ensureSessionEnv();
	await holdUserState();
	await execFileAsync('gsettings', [
		'set',
		'org.gnome.desktop.peripherals.mouse',
		'accel-profile',
		'flat'
	]);
}

// --- Mawok ---

const replacementRows = (rows) => rows.map(([from, to]) => ({ enabled: true, from, to }));
const snippetRows = (rows) => rows.map(([name, body]) => ({ body, enabled: true, name }));

/** Mawok を起動し直す。前のテキストが残っていれば消して隠す */
async function relaunch() {
	await quitMawok();
	const mark = markLog(LOG_PATH);
	launchDirect();
	await waitStarted(mark);
	await sleep(1000);
	await showDraft();
	await pressKeys(K.ctrl, K.a);
	await pressKeys(K.del);
	await pressKeys(K.esc);
	await waitDraftVisible(false, 'テキストを消して隠す');
}

/** テキストウィンドウを出す (`mawok --toggle`。出ていれば何もしない) */
async function showDraft() {
	if (!(await isDraftVisible())) {
		launchDirect(['--toggle']);
		await waitDraftVisible(true);
	}
	await sleep(1000);
}

/**
 * テキストウィンドウからキー (既定の Ctrl+,) で設定の窓を開き、分類の `index` 番目 (0 から) を選ぶ
 */
async function openSettings(title, index) {
	await showDraft();
	await pressKeys(K.ctrl, K.comma);
	await waitFor(async () => (await shellWindows()).find((w) => w.title === title), Boolean, {
		label: '設定の窓が出る',
		timeout: 10_000
	});
	await sleep(1500);
	await selectCategory(title, index);
}

/**
 * 設定の窓の分類の `index` 番目 (0 から) を、マウスで押して選ぶ。Tab と Enter で選ぶと、分類にフォーカスリングが写る。
 * 分類の行は、窓の枠の左上から (60, 25 + 34 × index) にある (論理の座標)
 */
async function selectCategory(title, index) {
	const win = (await shellWindows()).find((w) => w.title === title);
	const [x, y] = win.frame;
	const [width, height] = win.stage;
	await parkPointer();
	await ydotool([
		'mousemove',
		'-x',
		String(x + 60 - width),
		'-y',
		String(y + 25 + 34 * index - height)
	]);
	await sleep(300);
	await ydotool(['click', '0xC0']);
	await sleep(800);
}

/** 見えている窓の題と枠 (論理の座標)。vm-checks の GNOME の拡張に聞く */
async function shellWindows() {
	const { stdout } = await execFileAsync('busctl', [
		'--user',
		'--json=short',
		'call',
		'org.yorozuya.VmChecks',
		'/org/yorozuya/VmChecks',
		'org.yorozuya.VmChecks',
		'Windows'
	]);
	const { stage, windows } = JSON.parse(JSON.parse(stdout).data[0]);
	return windows.map((w) => ({ title: w.title, frame: w.frame, stage }));
}

// 分類の並び (crates/app/src/settings_window/mod.rs の Category::ALL)
const CATEGORY = { general: 0, keys: 1, copy: 3 };

// --- 紹介のページ ---

async function intro() {
	await writeSettingsDir(CONFIG_DIR, INTRO.settings, { replacements: INTRO.replacements });
	await relaunch();

	// draft.png: テキストウィンドウに3行
	await setClipboard(INTRO.draftText);
	await showDraft();
	await pressKeys(K.ctrl, K.v);
	await shot('draft', 'Mawok');
	await pressKeys(K.ctrl, K.a);
	await pressKeys(K.del);

	// settings-keys.png: 設定の「キー操作」
	await openSettings('設定', CATEGORY.keys);
	await shot('settings-keys', '設定');
	await quitMawok();
}

// --- ストア ---

/** 設定の保存先にする、ユーザー名の入らないクラウドストレージ風のフォルダー (VM のユーザー e2e は確認用のアカウント) */
const STORE_DIR = path.join(os.homedir(), 'OneDrive', 'Mawok');

/** 設定・置き換え辞書・定型文のファイルを、設定の保存先 `dir` に書く */
async function writeSettingsDir(dir, settings, { replacements = [], snippets = [] } = {}) {
	await writeSettings(dir, {
		autostart: false,
		...settings,
		replacements: replacementRows(replacements),
		snippets: snippetRows(snippets)
	});
}

/**
 * `lang` のストアの設定・置き換え辞書・定型文を STORE_DIR に書き、device.json の保存先をそこへ向ける。前の言語の履歴は消す
 */
async function useStoreDir(lang) {
	const d = STORE[lang];
	await fs.rm(STORE_DIR, { recursive: true, force: true });
	await writeSettingsDir(
		STORE_DIR,
		{
			language: lang,
			theme: 'light',
			show_text_window_buttons: true,
			hide_text_window_on_blur: false
		},
		{ replacements: d.replacements, snippets: d.snippets }
	);
	// writeSettings は、フォルダー名を識別子とみなした所 (~/.local/share/Mawok) にも device.json を書くので消す
	await fs.rm(path.dirname(deviceFileOf(STORE_DIR)), { recursive: true, force: true });
	const file = deviceFileOf(CONFIG_DIR);
	await fs.mkdir(path.dirname(file), { recursive: true });
	const device = JSON.parse(await fs.readFile(file, 'utf8').catch(() => '{}'));
	await fs.writeFile(file, JSON.stringify({ ...device, settings_dir: STORE_DIR }, null, 2));
}

async function store() {
	console.log(`settings folder ${STORE_DIR}`);
	for (const lang of ['ja', 'en']) {
		const d = STORE[lang];
		const settingsTitle = lang === 'ja' ? '設定' : 'Settings';
		await quitMawok();
		await useStoreDir(lang);
		await relaunch();

		// 履歴は、テキストウィンドウで書いてコピーして作る
		for (const text of d.history) {
			await setClipboard(text);
			await showDraft();
			await pressKeys(K.ctrl, K.v);
			await sleep(300);
			await pressKeys(K.ctrl, K.enter);
			await waitDraftVisible(false, 'コピーで隠れる');
		}

		// 1: テキストウィンドウ (置き換え辞書のハイライト)
		await setClipboard(d.text);
		await showDraft();
		await pressKeys(K.ctrl, K.v);
		await shot(`store-${lang}-1-text`, 'Mawok');

		// 2: 履歴の検索 (Ctrl+R)
		await pressKeys(K.ctrl, K.r);
		await sleep(600);
		await enterText(d.historyFilter);
		await shot(`store-${lang}-2-history`, 'Mawok');
		await pressKeys(K.esc);
		await sleep(500);

		// 3: 定型文の一覧 (Ctrl+K)
		await pressKeys(K.ctrl, K.k);
		await sleep(600);
		await enterText(d.snippetFilter);
		await shot(`store-${lang}-3-snippets`, 'Mawok');
		await pressKeys(K.esc);
		await sleep(500);

		// 4: 設定の「コピーの整え」を下まで送る
		await openSettings(settingsTitle, CATEGORY.copy);
		await scrollDown();
		await shot(`store-${lang}-4-copy`, settingsTitle);

		// 5: 設定の「一般」を下まで送り、「設定の保存先」を見せる
		await selectCategory(settingsTitle, CATEGORY.general);
		await scrollDown();
		await shot(`store-${lang}-5-settings-folder`, settingsTitle);
		await quitMawok();
	}
}

const requested = process.argv.slice(2);
const scenes = requested.length > 0 ? requested : ['intro', 'store'];
for (const scene of scenes) {
	if (!['intro', 'store'].includes(scene))
		throw new Error(`場面がありません: ${scene} (あるもの: intro・store)`);
}
try {
	await prepareDesktop();
	if (scenes.includes('intro')) await intro();
	if (scenes.includes('store')) await store();
} finally {
	await quitMawok().catch(() => {});
}
process.exit(0);
