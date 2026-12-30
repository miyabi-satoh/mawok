// macOS の自動の確認 (`just macos-check-vm`) の土台。
// `osascript` の JXA で動かして読む。キーとウィンドウの操作は System Events、ウィンドウの様子と画面の中の要素は
// アクセシビリティの API (AXUIElement)、マウスは CGEvent、ウィンドウの重なりはウィンドウサーバーの一覧 (CGWindowList) を使う。
// Terminal.app に必要な許可を付けて回す (→ e2e/README.md「macOS の確認」)。
//
// macos-run.mjs が今のビルドに入れ替えた /Applications/Mawok.app を動かす。設定・履歴・位置の記録・クリップボードは、
// macos-run.mjs がすべてのテストファイルの前に1回だけ控えて、最後に戻す (`holdUserState`・`restoreUserState`)。
// 各テストファイルは、始めに `resetTestState` で控えたときの状態に戻す
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';
import {
	APP_IDENTIFIER,
	PROFILE,
	PROFILE_ENV,
	PROFILE_IDENTIFIER,
	DRAFT_TITLE,
	SETTINGS_TITLE,
	SETTINGS_TITLES,
	TRAY_MENU_JA
} from './app-conf.mjs';
import { INSTALLED_APP } from './macos-install.mjs';
import { runScript } from './jxa-server.mjs';
import { createFailureRecorder, failureCapture, recordFailure } from './failure-record.mjs';
import {
	changeAndWaitReload,
	DEVICE_FILE,
	fileExists,
	HISTORY_DIR,
	markLog,
	readLogSince,
	recordPath,
	SETTINGS_FILE,
	writeJsonAtomic
} from './files.mjs';
import {
	isMawokRunning,
	PROCESS_NAME,
	processPids,
	waitMawokExited,
	waitProcessesGone
} from './posix.mjs';
import {
	readSettings,
	removeConfigFiles,
	restoreConfigDir,
	snapshotConfigDir,
	writeSettings
} from './settings-files.mjs';
import { timed } from './timings.mjs';
import { expectStays, sleep, waitFor } from './wait.mjs';

const execFileAsync = promisify(execFile);

/** 戻らないことがあるコマンドを待つ上限。混んでいる mac の VM でふつうにかかる時間より長くする */
const CALL_LIMIT = 60_000;

/**
 * 画面 (WindowServer) やほかのアプリの答えを待つコマンドを、上限を付けて動かす。相手が止まると、上限が無ければ戻らない。
 * 過ぎたら強制終了して、何が戻らなかったかの分かる文で落とす (`error.killed` は true のまま)
 */
export async function execLimited(command, args, { timeout = CALL_LIMIT, ...options } = {}) {
	try {
		return await timed(['execLimited', 'runFreshJxa'], () =>
			execFileAsync(command, args, { ...options, timeout, killSignal: 'SIGKILL' })
		);
	} catch (error) {
		if (error.killed) error.message = `${command} が ${timeout / 1000} 秒たっても戻りません`;
		throw error;
	}
}

/** ウィンドウのタイトルバーの高さ (実物で読んだ値)。macOS 26 (Darwin 25) から高くなった */
export const TITLE_BAR_HEIGHT = Number.parseInt(os.release(), 10) >= 25 ? 32 : 28;

const APP_BUNDLE = INSTALLED_APP;
/** 動かす Mawok の .app の名前。ログイン項目にはこの名前で出る */
export const APP_BUNDLE_NAME = path.basename(APP_BUNDLE);

// サンドボックスで動くので、~/Library はアプリのコンテナの中に回される (docs/platform.md「macOS のサンドボックス」)。
// コンテナは署名の識別子で決まり、プロファイルを付けても常用の版と同じコンテナになる
const LIBRARY = path.join(os.homedir(), 'Library', 'Containers', APP_IDENTIFIER, 'Data', 'Library');
export const DATA_DIR = path.join(LIBRARY, 'Application Support', PROFILE_IDENTIFIER);
// `open` は自分の環境変数を渡さないので、起動のたびに渡す。
// MAWOK_LOG_SUBVIEWS は、ビューの子の一覧の変更を (crates/app/src/view_log.rs)、MAWOK_LOG_KEYS は、キーを受け取ってから
// 文字を入れるまでの呼び出しを (crates/app/src/key_log.rs)、アプリのログに残す
const APP_ENV = { [PROFILE_ENV]: PROFILE, MAWOK_LOG_SUBVIEWS: '1', MAWOK_LOG_KEYS: '1' };
const OPEN_APP = [
	...Object.entries(APP_ENV).flatMap(([name, value]) => ['--env', `${name}=${value}`]),
	APP_BUNDLE
];
// テストは置き場を選ばずに回すので、設定のファイルと履歴 (history フォルダー) も DATA_DIR に置かれる (settings-files.mjs)
const REGULAR_DATA_DIR = path.join(LIBRARY, 'Application Support', APP_IDENTIFIER);
export const REGULAR_LOG_PATH = path.join(LIBRARY, 'Logs', APP_IDENTIFIER, 'Mawok.log');
export const LOG_PATH = path.join(LIBRARY, 'Logs', PROFILE_IDENTIFIER, 'Mawok.log');

// 控えのフォルダー。次に回したときに残っていれば、先に戻す
const BACKUP_DIR = recordPath('.macos-backup');

// key code (Carbon の kVK_*)
export const KEY = {
	a: 0,
	c: 8,
	v: 9,
	x: 7,
	z: 6,
	return: 36,
	escape: 53,
	tab: 48,
	space: 49,
	delete: 51,
	comma: 43,
	g: 5,
	j: 38,
	o: 31,
	q: 12,
	s: 1,
	w: 13,
	/** 最上段の「7」 */
	digit7: 26,
	left: 123,
	right: 124,
	down: 125,
	up: 126,
	pageUp: 116,
	pageDown: 121,
	eisu: 102,
	kana: 104
};

// 部品 (gpui-fast の accesskit) は、支援の道具が来たと知るまでアクセシビリティに出ない。
// アプリの要素に AXManualAccessibility を立てて知らせる (haruka の docs/platform.md「実物の入力での確認（macOS）」)。
// 起動し直すと消えるので、JXA を動かすたびに立てる
const MANUAL_ACCESSIBILITY = `
	if (axMawok !== null) {
		$.AXUIElementSetAttributeValue(axMawok, $('AXManualAccessibility'), $.NSNumber.numberWithBool(true));
	}
`;

// アクセシビリティの API で直に読む前置き。
// ADR: 窓とその中の要素は、System Events でなくこちらで読む。System Events は1つ聞くごとに時間がかかり、状態を1回読むのに 0.3 秒ほど、
// 数千の要素があるウィンドウ (ライセンスの一覧) では数分かかる
const AX_BASE = `
	ObjC.import('ApplicationServices');
	const axGet = (el, name) => {
		if (el === null || el === undefined) return null;
		const ref = Ref();
		return $.AXUIElementCopyAttributeValue(el, $(name), ref) === 0 ? ObjC.castRefToObject(ref[0]) : null;
	};
	const axPlain = (el, name) => {
		const v = axGet(el, name);
		return v !== null && (v.isKindOfClass($.NSString) || v.isKindOfClass($.NSNumber)) ? v.js : null;
	};
	const axItems = (list) => {
		const out = [];
		for (let i = 0; list !== null && i < list.count; i++) out.push(list.objectAtIndex(i));
		return out;
	};
	const axList = (el, name) => axItems(axGet(el, name));
`;

/**
 * JXA を動かし、戻り値を JSON で受け取る。`body` は関数の本体で、`args` を読める。
 * System Events (`se`)・Mawok のプロセス (`mawok()`)・動いているか (`mawokExists()`)・前面のアプリのプロセス名 (`front()`)・名前でウィンドウを探す
 * `findWindow(プロセス, 名前)` と `win(名前)` (Mawok のもの)・閉じるボタンを押す `pressClose(ウィンドウ)` と、アクセシビリティの API で直に読む
 * `AX_BASE` と Mawok の要素 (`axMawok`。動いていなければ null)・その窓 (`axWindows()`)・前面が Mawok か (`mawokFront()`) を前置きで用意する
 */
async function jxa(body, args = {}, { timeout = 30_000 } = {}) {
	const script = `
ObjC.import('AppKit');
ObjC.import('CoreGraphics');
function run(argv) {
	const args = JSON.parse(argv[0]);
	const se = Application('System Events');
	const mawok = () => se.processes.byName(${JSON.stringify(PROCESS_NAME)});
	// 動いているかは、先に NSWorkspace で見る。動いていない名前を System Events の exists() で聞くと、VM では1回に8秒ほどかかり、
	// 起動や終了を待つ間と、Mawok を起動する前の操作がすべて遅くなる
	const running = ObjC.unwrap($.NSWorkspace.sharedWorkspace.runningApplications).find(
		(app) => !app.executableURL.isNil() && app.executableURL.lastPathComponent.js === ${JSON.stringify(PROCESS_NAME)}
	);
	const mawokExists = () => running !== undefined && mawok().exists();
	${AX_BASE}
	// アクセシビリティで読む Mawok。動いていなければ null
	const axMawok = running === undefined ? null : $.AXUIElementCreateApplication(running.processIdentifier);
	${MANUAL_ACCESSIBILITY}
	// Mawok の窓の要素。起動や終了の途中と、忙しい間は読めないことがある。窓が無いのと取り違えないよう、動いている間は読めるまで待つ
	const axWindows = () => {
		if (axMawok === null) throw new Error('Mawok が動いていません');
		const pid = running.processIdentifier;
		const deadline = Date.now() + 20000;
		for (;;) {
			const ref = Ref();
			const code = $.AXUIElementCopyAttributeValue(axMawok, $('AXWindows'), ref);
			if (code === 0) return axItems(ObjC.castRefToObject(ref[0]));
			if ($.NSRunningApplication.runningApplicationWithProcessIdentifier(pid).isNil()) return [];
			if (Date.now() > deadline) throw new Error('Mawok の窓の一覧を読めません (AXError ' + code + ')');
			delay(0.1);
		}
	};
	// 前面のアプリのプロセス名。キー入力が Mawok に入るなら Mawok とする。
	// 下書きはアプリを前面にしないパネルで出すので、NSWorkspace でも System Events の frontmost でも前のアプリのままになる。
	// そのときもアクセシビリティの AXFrontmost は true になる。設定を開いたときなど、アプリごと前面になったときは NSWorkspace で読む。
	// NSWorkspace のほうは、アプリを終了した後などに古い値 (loginwindow) を返し続けることがあるので、ほかのアプリは System Events で読む
	const mawokFront = () =>
		Boolean(axPlain(axMawok, 'AXFrontmost')) ||
		$.NSWorkspace.sharedWorkspace.frontmostApplication.executableURL.lastPathComponent.js === ${JSON.stringify(PROCESS_NAME)};
	const front = () => {
		if (mawokFront()) return ${JSON.stringify(PROCESS_NAME)};
		// アプリを終了・起動した直後は、前面のプロセスが一瞬無いことがある
		const procs = se.processes.whose({ frontmost: true });
		return procs.length > 0 ? procs[0].name() : null;
	};
	// 名前は1回の問い合わせでまとめて読む。窓ごとに読むと、読んでいる間に閉じた窓で投げる (-1728・-1719)
	const findWindow = (p, title) => (p.windows.name().includes(title) ? p.windows.byName(title) : undefined);
	const win = (title) => findWindow(mawok(), title);
	// アプリのメニューも別の1本として並ぶので、メニューバーのアイコンは種類で見分ける
	const trayIcon = () =>
		mawok().menuBars().flatMap((bar) => bar.menuBarItems()).find((item) => item.subrole() === 'AXMenuExtra');
	const pressClose = (w) => w.buttons().find((b) => b.subrole() === 'AXCloseButton').actions.byName('AXPress').perform();
	const result = (() => { ${body} })();
	return JSON.stringify(result === undefined ? null : result);
}`;
	return runJxa(script, args, timeout);
}

/** 前置きなしの JXA (`run(argv)` を持つスクリプト全体) を、起動したままの `osascript` で動かし、戻り値を JSON で受け取る */
async function runJxa(script, args, timeout) {
	const result = await timed(['jxa', 'runJxa'], () => runScript(script, args, timeout));
	return JSON.parse(result.trim() || 'null');
}

/**
 * `runJxa` と同じものを、新しい `osascript` で動かす。画面や Mawok が答えないときの様子を読むものに使い、
 * それまでの操作で使った `osascript` の状態に左右されないようにする
 */
async function runFreshJxa(script, args, timeout) {
	const { stdout } = await execLimited(
		'osascript',
		['-l', 'JavaScript', '-e', script, JSON.stringify(args)],
		// ライセンスの一覧の条文のように、読んだ中身が大きくなることがある
		{ timeout, maxBuffer: 64 * 1024 * 1024 }
	);
	return JSON.parse(stdout.trim() || 'null');
}

/** 前面のアプリのプロセス名 */
export function frontmostApp() {
	return jxa('return front();');
}

/** 前面のアプリが `name` (プロセス名) になるまで待つ */
export function waitFrontmost(name, label) {
	return waitFor(frontmostApp, (front) => front === name, { label });
}

/** 画面を `file` に PNG で撮る。`region` (`x`・`y`・`width`・`height`。ポイント) を渡すとその範囲、無ければ主のディスプレイの全体 */
export function captureScreen(file, { region, timeout } = {}) {
	const area = region ? `-R${region.x},${region.y},${region.width},${region.height}` : '-m';
	return execLimited('screencapture', ['-x', area, file], { timeout });
}

/** 落ちた時点の記録の置き場と、入口が各テストファイルの `node` に渡す引数 */
export const { dir: FAILURE_DIR, args: FAILURE_CAPTURE_ARGS } = failureCapture('macos');

/** 子プロセスのエラーの短い説明。`message` には渡したスクリプトの全文が入るので、標準エラーだけを使う */
function commandErrorText(error) {
	if (error?.killed) return '時間内に終わらないので打ち切りました';
	return error?.stderr?.trim() || String(error?.message ?? error);
}

/** `read` の結果。読めなければ、投げずに `{ error }` を返す (読めなかったことも記録に残す) */
function readOrError(read) {
	return read().catch((error) => ({ error: commandErrorText(error) }));
}

/**
 * ウィンドウサーバーの一覧にある窓を、手前から順に返す。`pids` を渡すと、そのプロセスの窓を、画面に出ていないものも含めて返す。
 * 渡さなければ、画面に出ているふつうの層の窓を返す。System Events が答えないときも読めるよう、`jxa` の前置きを通さない
 */
function serverWindows(pids = null) {
	return runFreshJxa(
		`
ObjC.import('CoreGraphics');
function run(argv) {
	const { pids } = JSON.parse(argv[0]);
	const option = pids === null
		? $.kCGWindowListOptionOnScreenOnly | $.kCGWindowListExcludeDesktopElements
		: $.kCGWindowListOptionAll;
	const ref = $.CGWindowListCopyWindowInfo(option, $.kCGNullWindowID);
	const windows = ObjC.deepUnwrap(ObjC.castRefToObject(ref))
		.filter((w) => (pids === null ? w.kCGWindowLayer === 0 : pids.includes(w.kCGWindowOwnerPID)))
		.map((w) => ({
			app: w.kCGWindowOwnerName,
			title: w.kCGWindowName ?? null,
			bounds: w.kCGWindowBounds,
			...(pids === null ? {} : { pid: w.kCGWindowOwnerPID, layer: w.kCGWindowLayer, onScreen: Boolean(w.kCGWindowIsOnscreen), alpha: w.kCGWindowAlpha })
		}));
	return JSON.stringify(windows);
}`,
		{ pids },
		30_000
	);
}

/** 名前のアプリの様子。起動していないのか、窓を出していないのか、System Events から読めないのかを見分けられるようにする */
async function appState(name, pids) {
	return {
		name,
		pids,
		processes:
			pids.length === 0
				? []
				: await readOrError(async () => {
						const { stdout } = await execFileAsync('ps', [
							...['-o', 'pid=,stat=,etime=,command=', '-p'],
							pids.join(',')
						]);
						return stdout.trim().split('\n');
					}),
		serverWindows: await readOrError(() => serverWindows(pids)),
		systemEvents: await readOrError(() =>
			jxa(
				`
	const p = se.processes.byName(args.name);
	if (!p.exists()) return { exists: false };
	const windows = p.windows.name();
	return { exists: true, visible: p.visible(), frontmost: p.frontmost(), windowCount: windows.length, windows };
`,
				{ name }
			)
		)
	};
}

/**
 * 落ちた時点の画面 (主のディスプレイ) と、画面に出ている窓の一覧を `FAILURE_DIR` に置き、置いた先を返す。
 * 窓の一覧は手前から順で、クリックがどの窓に落ちたかや、前面がどこかを後から読めるようにする。
 * `app` (プロセス名) を渡すと、そのアプリの様子・スタック・直前からの OS のログも置く。`error` の文も残す (片付けも落ちると、
 * テストの結果には片付けのエラーだけが出ることがある)
 */
async function captureFailure(name, { app, error } = {}) {
	const since = Math.floor(Date.now() / 1000) - 120;
	const pids = app === undefined ? [] : await processPids(app).catch(() => []);
	return recordFailure({
		dir: FAILURE_DIR,
		name,
		tag: 'macos-check',
		// 許可の確認などで止まっても、残りのテストが固まらないよう打ち切る
		screenshot: (file) => captureScreen(file, { timeout: 30_000 }),
		state: async () => ({
			...(error === undefined ? {} : { error: commandErrorText(error) }),
			windows: await readOrError(() => serverWindows()),
			front: await readOrError(frontmostApp),
			...(app === undefined ? {} : { app: await appState(app, pids) })
		}),
		extras:
			app === undefined
				? []
				: [
						...pids.map((pid) => ({
							suffix: `.sample-${pid}.txt`,
							label: `${app} のスタック`,
							write: (file) =>
								execFileAsync('sample', [String(pid), '1', '-file', file], { timeout: 30_000 })
						})),
						{
							suffix: '.log',
							label: `${app} の OS のログ`,
							// 起動を頼まれた側 (launchd など) の行も残す。アプリが起動していなければ、自分の行は無い
							write: async (file) => {
								const { stdout } = await execFileAsync(
									'/usr/bin/log',
									[
										...['show', '--start', `@${since}`, '--style', 'compact', '--predicate'],
										`process == "${app}" OR eventMessage CONTAINS[c] "${app}"`
									],
									{ timeout: 60_000, maxBuffer: 64 * 1024 * 1024 }
								);
								await fs.writeFile(file, stdout);
							}
						}
					]
	});
}

/** `options` の `app` には、開くのを待つほかのアプリのプロセス名を渡す */
export const { recordError, recordBeforeCleanup } = createFailureRecorder(captureFailure);

/** 文字を打つ。`modifiers` は `['command down', 'shift down']` の形 */
export function keystroke(text, modifiers = []) {
	return jxa('se.keystroke(args.text, { using: args.modifiers });', { text, modifiers });
}

export function keyCode(code, modifiers = []) {
	return jxa('se.keyCode(args.code, { using: args.modifiers });', { code, modifiers });
}

/** 既定のホットキー (Shift+Cmd+Space) を送る */
export function pressHotkey() {
	return keystroke(' ', ['command down', 'shift down']);
}

/**
 * テキストウィンドウの外の入力欄 (設定の欄) に `focusWindowElement` で入れたフォーカスの先。`draftState` は、
 * テキストウィンドウが出ていない間、その窓が前面ならこの欄を読む
 */
let focusedField = null;

/**
 * 下書きウィンドウの様子。出ているか、前面か、フォーカスのある要素の役割と値と、選んだ範囲 (`caret`)。
 * 隠れた (orderOut した) ウィンドウは、アクセシビリティのウィンドウの一覧に出ない。
 * 入力欄にフォーカスがあるかは、下書きの窓がアプリの前面の窓で、キー入力が Mawok に入る (AXFrontmost) かで見立てる。
 * アプリは窓を出したときに入力欄へフォーカスを入れる (crates/app/src/draft.rs)。キーが入力欄に届くことは、打った文字が値に出ることで見る。
 * OS に出るフォーカスのある要素そのものは `focusedElement` で読む。選んだ範囲は AXValue の説明の文 (`location:3 length:0`) から読む
 */
export function draftState() {
	return jxa(
		`${AX_PRELUDE}
	if (axMawok === null) return { visible: false, frontmost: false };
	const w = axWindow(args.title);
	const frontmost = mawokFront();
	let field = null;
	if (w !== null) axWalk(w, (el) => { if (axPlain(el, 'AXRole') === 'AXTextArea') { field = el; return true; } return false; });
	const focusedWindow = axPlain(axGet(axMawok, 'AXFocusedWindow'), 'AXTitle');
	let fieldRole = 'AXTextArea';
	if (w === null && args.field !== null && focusedWindow === args.field.title) {
		const other = axWindow(args.field.title);
		if (other !== null) axWalk(other, (el) => {
			const name = axName(el);
			if (axPlain(el, 'AXRole') === args.field.role && String(name).startsWith(args.field.prefix)) { field = el; return true; }
			return false;
		});
		fieldRole = args.field.role;
	}
	let focusedRole = null, value = null, caret = null;
	if (field !== null) {
		value = axPlain(field, 'AXValue');
		value = value === null ? '' : String(value);
		const range = axGet(field, 'AXSelectedTextRange');
		const m = range === null ? null : /location:(\\d+) length:(\\d+)/.exec(ObjC.unwrap(range.description));
		if (m) caret = [Number(m[1]), Number(m[1]) + Number(m[2])];
	}
	if (frontmost) focusedRole = field !== null && (focusedWindow === args.title || w === null) ? fieldRole : 'AXWindow';
	return { visible: w !== null, frontmost, focusedRole, value, caret };
`,
		{ title: DRAFT_TITLE, field: focusedField }
	);
}

/** Mawok の出ているウィンドウの名前 (隠れたウィンドウはアクセシビリティの一覧に出ない) */
export function windowNames() {
	return jxa("return axMawok === null ? [] : axWindows().map((w) => axPlain(w, 'AXTitle'));");
}

/** 名前のウィンドウが出ているか */
export async function isWindowOpen(title) {
	return (await windowNames()).includes(title);
}

/** 画面に出ているすべての窓を、ウィンドウサーバーの一覧 (CGWindowList) から読む (`windowList`) JXA の前置き */
const WINDOW_LIST_PRELUDE = `
	ObjC.bindFunction('CFBridgingRelease', ['id', ['void *']]);
	const windowList = () => ObjC.deepUnwrap($.CFBridgingRelease($.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, 0)));
`;

/**
 * 画面に出ている Mawok の窓を、ウィンドウサーバーの一覧 (CGWindowList) から読む (`screenWindows`) JXA の前置き。
 * 窓ごとに kCGWindowName・kCGWindowLayer などを持つ。アクセシビリティでは読めない重なりの層を見るのに使う
 */
const SCREEN_WINDOWS_PRELUDE = `${WINDOW_LIST_PRELUDE}
	const screenWindows = () => {
		if (running === undefined) return [];
		return windowList().filter((w) => w.kCGWindowOwnerPID === running.processIdentifier);
	};
`;

/**
 * メニューバーのアイコンのメニューを開いて項目を返す (`openMenu`) のと、閉じるのを待つ (`waitMenuClosed`) のと、開いているかを読む (`menuOpen`) JXA の前置き。
 * VoiceOver の押す操作と同じ AXPress で開く (crates/app/src/tray_press.rs)。メニューの要素は開いている間だけ読める。
 * 開いているかは、画面に出ている Mawok のポップアップメニューの層 (kCGPopUpMenuWindowLevel) の窓で見る
 */
const TRAY_MENU_PRELUDE = `${SCREEN_WINDOWS_PRELUDE}
	const menuOpen = () => screenWindows().some((w) => w.kCGWindowLayer === 101);
	const openMenu = () => {
		const icon = axList(axGet(axMawok, 'AXExtrasMenuBar'), 'AXChildren')[0];
		if (icon === undefined) throw new Error('メニューバーのアイコンがありません');
		// 窓を隠して前のアプリへ戻る途中に押すと、メニューは開いてすぐ閉じる (遅い VM では、戻り終えるのが hideDraft の待ちに
		// 間に合わないことがある)。開いていなければ押し直す
		for (let press = 0; press < 3; press++) {
			if (!menuOpen()) {
				// メニューを開いている間、アプリは押した答えを返さない。答えを待つと時間切れまで 1.5 秒かかるので、短く切り上げて、開いたかは窓で見る
				$.AXUIElementSetMessagingTimeout(icon, 0.2);
				$.AXUIElementPerformAction(icon, $('AXPress'));
				$.AXUIElementSetMessagingTimeout(icon, 0);
			}
			for (let i = 0; i < 25 && !menuOpen(); i++) delay(0.1);
			// 開いてすぐ閉じたメニューを、開いたと数えない
			delay(0.3);
			const items = menuOpen() ? axList(axList(icon, 'AXChildren')[0], 'AXChildren') : [];
			if (items.length > 0) return items;
		}
		throw new Error('メニューバーのアイコンのメニューが開きません');
	};
	// 閉じ終わるまでは、キーがメニューに届き、ホットキーも効かない (crates/app/src/menu_tracking.rs)
	const waitMenuClosed = () => {
		for (let i = 0; i < 60 && menuOpen(); i++) delay(0.05);
		if (menuOpen()) throw new Error('メニューバーのアイコンのメニューが閉じません');
	};
`;

/** メニューバーのアイコンのメニューを開いて項目の名前 (区切りは null) を読み、Esc で閉じる */
export function readTrayMenu() {
	return jxa(`${TRAY_MENU_PRELUDE}
	const names = openMenu().map((m) => axPlain(m, 'AXTitle') || null);
	se.keyCode(${KEY.escape});
	waitMenuClosed();
	return names;
`);
}

/**
 * 開いているメニューバーのアイコンのメニューの、項目の名前と添えたキー。メニューの要素は開いている間だけ読める。
 * `key` はキーの文字 (無ければ null)、`modifiers` は AXMenuItemCmdModifiers の値
 * (Command を前提に、1 が Shift・2 が Option・4 が Control、8 は Command なし)
 */
export function trayMenuKeys() {
	return jxa(`
	const read = (item, name) => item.attributes.byName(name).value();
	return trayIcon().menus()[0].menuItems().map((m) => ({
		name: m.name(),
		key: read(m, 'AXMenuItemCmdChar'),
		modifiers: read(m, 'AXMenuItemCmdModifiers')
	}));
`);
}

/** アプリのメニュー (設定などを開いている間、メニューバーの左に出る) の、見出し `menu` の項目 `name` を押す */
export function pressAppMenuItem(menu, name) {
	return jxa(
		`
	const heading = axList(axGet(axMawok, 'AXMenuBar'), 'AXChildren').find((el) => axPlain(el, 'AXTitle') === args.menu);
	if (heading === undefined) throw new Error('アプリのメニューに見出しがありません: ' + args.menu);
	const item = axList(axList(heading, 'AXChildren')[0], 'AXChildren').find((el) => axPlain(el, 'AXTitle') === args.name);
	if (item === undefined) throw new Error('アプリのメニューに項目がありません: ' + args.name);
	const code = $.AXUIElementPerformAction(item, $('AXPress'));
	if (code !== 0) throw new Error('アプリのメニューの項目を押せません: ' + args.name + ' (AXError ' + code + ')');
`,
		{ menu, name }
	);
}

/** メニューバーのアイコンのメニューを開いたままにする */
export function openTrayMenu() {
	return jxa(`${TRAY_MENU_PRELUDE} openMenu();`);
}

/** メニューバーのアイコンのメニューが開いているか */
export function isTrayMenuOpen() {
	return jxa(`${TRAY_MENU_PRELUDE} return menuOpen();`);
}

/** メニューバーのアイコンのメニューを開き、名前の項目を押す */
export function pressTrayMenuItem(name) {
	return jxa(
		`
	${TRAY_MENU_PRELUDE}
	const item = openMenu().find((m) => axPlain(m, 'AXTitle') === args.name);
	if (!item) throw new Error('メニューに項目がありません: ' + args.name);
	const code = $.AXUIElementPerformAction(item, $('AXPress'));
	// 「終了」のように、答える前にアプリが忙しくなるか終わると、答えが届かない (kAXErrorCannotComplete)
	if (code !== 0 && code !== -25204) throw new Error('メニューの項目を押せません: ' + args.name + ' (AXError ' + code + ')');
	waitMenuClosed();
`,
		{ name }
	);
}

// 窓の中の要素を読む前置き (`AX_BASE` に足す)
const AX_PRELUDE = `
	// 要素の名前。タイトルが無ければ説明を使う。aria-label はタイトルでなく説明に出るので、
	// アイコンだけのボタンや入力欄の名前は説明から読む
	const axName = (el) => axPlain(el, 'AXTitle') || axPlain(el, 'AXDescription') || '';
	const axWindow = (title) => axWindows().find((w) => axPlain(w, 'AXTitle') === title) ?? null;
	// 名前が titles に無い窓。フォルダーの窓は、窓の名前が OS の言語で変わるので、これで見分ける
	const axOtherWindows = (titles) => axWindows().filter((w) => !titles.includes(axPlain(w, 'AXTitle')));
	// 木の順にたどり、visit が true を返したらそこで止める
	const axWalk = (el, visit) => {
		if (visit(el)) return true;
		const children = axGet(el, 'AXChildren');
		for (let i = 0; children !== null && i < children.count; i++) {
			if (axWalk(children.objectAtIndex(i), visit)) return true;
		}
		return false;
	};
	// 窓の中の要素を、木の順に平らに並べる
	const axElements = (w) => {
		const out = [];
		axWalk(w, (el) => {
			// スイッチの値は、accesskit が false・true で出す。0・1 にそろえる
			const value = axPlain(el, 'AXValue');
			out.push({ role: axPlain(el, 'AXRole'), name: axName(el), value: typeof value === 'boolean' ? Number(value) : value });
		});
		return out;
	};
	const axPair = (el, name, a, b) => {
		const v = axGet(el, name);
		const m = v === null ? null : v.description.js.match(new RegExp(a + ':([-0-9.]+) ' + b + ':([-0-9.]+)'));
		if (m === null) throw new Error('位置か大きさが読めません: ' + name + ' ' + axName(el) + ' ' + (v && v.description.js));
		return [Number(m[1]), Number(m[2])];
	};
	const axFrame = (el) => {
		const [x, y] = axPair(el, 'AXPosition', 'x', 'y');
		const [width, height] = axPair(el, 'AXSize', 'w', 'h');
		return { x, y, width, height };
	};
`;

/**
 * 名前のウィンドウの中の要素を、木の順に平らに並べる ({ role, name, value })。出ていなければ null。
 * 画面の中のタブは AXRadioButton、ボタンは AXButton で、名前は `aria-label` か見える文字になる
 */
export function windowElements(title) {
	return jxa(
		`${AX_PRELUDE}
	const w = axWindow(args.title);
	return w === null ? null : axElements(w);
`,
		{ title }
	);
}

/**
 * `windowElements` と同じ読み方で、名前のウィンドウの中の、役割が `role` で名前が `prefix` で始まる最初の要素に
 * `act` をして true を返す。見つからなければ投げる。`act` は JXA の式で、見つけた要素を `el` で読める
 */
function actOnWindowElement(title, role, prefix, act) {
	return jxa(
		`${AX_PRELUDE}
	const w = axWindow(args.title);
	const found = w !== null && axWalk(w, (el) => {
		if (axPlain(el, 'AXRole') !== args.role || !axName(el).startsWith(args.prefix)) return false;
		${act};
		return true;
	});
	if (!found) throw new Error('要素がありません: ' + args.role + ' ' + args.prefix);
	return true;
`,
		{ title, role, prefix }
	);
}

/**
 * アプリの、フォーカスのある要素 ({ role, name, value, frame })。VoiceOver が読む所と同じ、アプリの AXFocusedUIElement を読む。
 * 読めなければ null
 */
export function focusedElement() {
	return jxa(`${AX_PRELUDE}
	if (axMawok === null) throw new Error('Mawok が動いていません');
	const el = axGet(axMawok, 'AXFocusedUIElement');
	if (el === null) return null;
	return { role: axPlain(el, 'AXRole'), name: axName(el), value: axPlain(el, 'AXValue'), frame: axFrame(el) };
`);
}

/** 名前のウィンドウの中の、役割が `role` で名前が `prefix` で始まる要素へ、VoiceOver のカーソルと同じくフォーカスを移す */
export function focusByAccessibility(title, role, prefix) {
	return actOnWindowElement(
		title,
		role,
		prefix,
		"$.AXUIElementSetAttributeValue(el, $('AXFocused'), $.NSNumber.numberWithBool(true))"
	);
}

/** 名前のウィンドウの中の、役割が `role` で名前が `prefix` で始まる要素を押す */
export function pressWindowElement(title, role, prefix) {
	return actOnWindowElement(title, role, prefix, "$.AXUIElementPerformAction(el, $('AXPress'))");
}

/** 名前のウィンドウの中の、役割が `role` で名前が `prefix` で始まる要素にフォーカスを入れる */
export async function focusWindowElement(title, role, prefix) {
	await scrollIntoWindow(title, role, prefix);
	const [frame] = await elementFrames(title, role, prefix);
	if (!frame) throw new Error(`要素がありません: ${role} ${prefix}`);
	await click(frameCenter(frame));
	focusedField = { title, role, prefix };
}

/** 名前のウィンドウの中で、役割が `role` で名前が `prefix` で始まる最初の要素の名前 (無ければ null) */
export async function elementName(title, role, prefix) {
	const found = ((await windowElements(title)) ?? []).find(
		(e) => e.role === role && e.name.startsWith(prefix)
	);
	return found?.name ?? null;
}

/** 下書きウィンドウに出ている文 (入力欄の下の知らせ・失敗の帯・一覧の行など)。出ていなければ空 */
export async function draftTexts() {
	return ((await windowElements(DRAFT_TITLE)) ?? [])
		.filter(({ role, value }) => role === 'AXStaticText' && value)
		.map(({ value }) => value);
}

// ── 日本語入力 ──

// このプロセスから最後に切り替えた先が英数か。始めと、かなに替えた後は false
let roman = false;

/**
 * 英数の入力に切り替える。
 * ADR: 切り替えが入力欄に届いたかは外から読めず、届く前に打つと前の入力のまま入るので、替わりうるときだけ少し待つ
 */
export async function switchToRoman() {
	await keyCode(KEY.eisu);
	if (!roman) await sleep(700);
	roman = true;
}

/** 日本語入力に切り替える。待つ理由は `switchToRoman` と同じ */
async function switchToKana() {
	roman = false;
	await keyCode(KEY.kana);
	await sleep(700);
}

// 打つ読み。`nihongo` は最後まで仮名になる (`nihon` だと末尾の n が未確定のまま残る)
const ROMAJI = 'nihongo';

/**
 * 日本語入力に切り替えて読みを打ち、`before` の後ろに未確定の文が出るまで待って、入力欄の値を返す。
 * ライブ変換がオンだと読みでなく漢字で出るので、ローマ字が残っていないことだけを見る
 */
export async function typeReading(before = '') {
	await switchToKana();
	await keystroke(ROMAJI);
	const { value } = await waitFor(
		draftState,
		(s) =>
			typeof s.value === 'string' &&
			s.value.startsWith(before) &&
			s.value.length > before.length &&
			!/[a-z]/.test(s.value.slice(before.length)),
		{ label: `${JSON.stringify(before)} の後ろに未確定の文が出る` }
	);
	return value;
}

/**
 * 変換中の文を Esc で取り消して英数に戻す。変換した後とライブ変換の文は、1回目の Esc で読みに戻るだけのことがあるので、
 * 入力欄が `before` に戻るまで送る。そのあいだ、窓 (`isOpen`) は閉じないこと
 */
export async function escapeComposition(before, isOpen) {
	for (let i = 1; i <= 3; i++) {
		await keyCode(KEY.escape);
		await expectStays(isOpen, true, { label: `変換中の Esc (${i} 回目) の後、窓が出ているか` });
		if ((await draftState()).value === before) {
			await switchToRoman();
			return;
		}
	}
	throw new Error(`Esc を3回送っても、入力欄が ${JSON.stringify(before)} に戻らない`);
}

/** Mawok の中で前面にあるウィンドウの名前 (無ければ null) */
function focusedWindowName() {
	return jxa("return axPlain(axGet(axMawok, 'AXFocusedWindow'), 'AXTitle');");
}

/** 名前のウィンドウを、Mawok の中で前面に出す */
export function raiseWindow(title) {
	return jxa("win(args.title).actions.byName('AXRaise').perform();", { title });
}

/** 名前のウィンドウの位置と大きさ (タイトルバーを含む、画面の座標)。出ていなければ null */
export function windowFrame(title) {
	return jxa(
		`${AX_PRELUDE}
	const w = axWindow(args.title);
	return w === null ? null : axFrame(w);
`,
		{ title }
	);
}

/** 名前のウィンドウの位置と大きさを、アクセシビリティで変える (端をドラッグするのと同じく、最小の大きさで止まる) */
export function setWindowFrame(title, { x, y, width, height }) {
	return jxa(
		`
	const w = win(args.title);
	w.position = [args.x, args.y];
	w.size = [args.width, args.height];
`,
		{ title, x, y, width, height }
	);
}

/** 名前のウィンドウを `opened` (今の位置と大きさ) から最小の大きさより小さくしようとし、止まった後の位置と大きさを返す */
export async function shrinkWindow(title, opened) {
	const asked = { ...opened, width: 200, height: 150 };
	await setWindowFrame(title, asked);
	return waitFor(
		() => windowFrame(title),
		(f) => f.width < opened.width && f.width !== asked.width,
		{ label: '縮む' }
	);
}

/** 名前のウィンドウのタイトルバーの、最小化と拡大のボタンが押せるか */
export function windowButtonsEnabled(title) {
	return jxa(
		`
	const w = win(args.title);
	const enabled = (name) => w.attributes.byName(name).value().enabled();
	return { minimize: enabled('AXMinimizeButton'), zoom: enabled('AXZoomButton') };
`,
		{ title }
	);
}

/**
 * 名前のウィンドウの中の、役割が `role` で名前が `prefix` で始まる要素の位置と大きさ (画面の座標) を、木の順に並べる。
 * System Events の position() は、画面の中の要素では、同じ形の要素がみな同じ位置を返すことがある (実機で読んだ) ので、
 * アクセシビリティの API で直に読む。値は AXValue で、JXA からは中身を取り出せないので、説明の文字列から読む
 */
export function elementFrames(title, role, prefix) {
	return jxa(
		`${AX_PRELUDE}
	const w = axWindow(args.title);
	const out = [];
	if (w === null) return out;
	axWalk(w, (el) => {
		if (axPlain(el, 'AXRole') !== args.role || !axName(el).startsWith(args.prefix)) return false;
		out.push(axFrame(el));
		return false;
	});
	return out;
`,
		{ title, role, prefix }
	);
}

/** 位置と大きさ (`elementFrames` の1つ) の真ん中 */
function frameCenter({ x, y, width, height }) {
	return { x: x + width / 2, y: y + height / 2 };
}

/** 名前のウィンドウの中で、役割が `role` で名前が `prefix` で始まる最初の要素の真ん中 (画面の座標。無ければ null) */
export async function elementCenter(title, role, prefix) {
	const [frame] = await elementFrames(title, role, prefix);
	return frame ? frameCenter(frame) : null;
}

/**
 * 設定ウィンドウの要素を押す。開いた直後や描き直しの途中は、要素がまだアクセシビリティに出ていないことがあるので、
 * 押せるまでやり直す
 */
export function pressInSettings(role, prefix) {
	return waitFor(
		async () => {
			await scrollIntoWindow(SETTINGS_TITLE, role, prefix);
			return pressWindowElement(SETTINGS_TITLE, role, prefix).catch(() => null);
		},
		Boolean,
		{
			timeout: 10_000,
			interval: 300,
			label: `「${prefix}」を押す`
		}
	);
}

/**
 * 開いている設定ウィンドウで、分類 `category` を出す。画面を読み込み終える前に押すと、押せても分類が切り替わらないので、
 * その分類にだけあるボタン `ready` が出るまで押し直す
 */
export function openSettingsCategory(category, ready) {
	return waitFor(
		async () => {
			// 分類はタブとして出る
			await pressWindowElement(SETTINGS_TITLE, 'AXRadioButton', category).catch(() => null);
			return elementName(SETTINGS_TITLE, 'AXButton', ready);
		},
		Boolean,
		{ timeout: 15_000, interval: 500, label: `「${category}」の分類が出る` }
	);
}

/**
 * 「開く」「保存」のファイルの窓が出ているか。テキストウィンドウとは別の窓で出るので、テキストウィンドウでない Mawok の窓を見る。
 * テキストウィンドウのシートとして出ても拾う
 */
export function isFileDialogOpen() {
	return jxa(
		`${AX_PRELUDE}
	if (axMawok === null) return false;
	// 閉じている最中の窓は名前を読めず、まだ出ていると数える
	if (axOtherWindows([args.title]).length > 0) return true;
	return axList(axWindow(args.title), 'AXChildren').some((el) => axPlain(el, 'AXRole') === 'AXSheet');`,
		{ title: DRAFT_TITLE }
	);
}

/**
 * 「開く」「保存」の窓の様子。キーを打つ前と後に、窓がどこまで進んだかを見分けるために読む。窓の中身は別のプロセス
 * (openAndSavePanelService) が描くので、忙しい間は読めないことがある。「無い」と取り違えないよう、読めなければ `unreadable` に理由を入れる。
 * `at` はフォーカスのある窓 (移動の欄が出ている間は `other`)、`focused` はフォーカスのある要素の識別子と値、`suggestion` は移動の欄の候補のうち
 * 選ばれているものの場所 (Return で移る先)、`goingTo` は移動の欄が残っているか、`place` は「場所」の名前、`selected` は一覧で選ばれているもののパス、
 * `canConfirm` は「開く」「保存」を押せるか
 */
function fileDialogState() {
	return jxa(`
	const read = (el, name) => {
		const ref = Ref();
		const code = $.AXUIElementCopyAttributeValue(el, $(name), ref);
		if (code === 0) return ObjC.castRefToObject(ref[0]);
		// 値が無い (kAXErrorNoValue) か、その要素には無い属性 (kAXErrorAttributeUnsupported)
		if (code === -25212 || code === -25205) return null;
		throw new Error(name + ' を読めません (AXError ' + code + ')');
	};
	const plain = (el, name) => {
		const v = read(el, name);
		return v !== null && (v.isKindOfClass($.NSString) || v.isKindOfClass($.NSNumber)) ? v.js : null;
	};
	const children = (els, role) =>
		els.flatMap((el) => axItems(read(el, 'AXChildren'))).filter((el) => role === undefined || plain(el, 'AXRole') === role);
	const id = (el) => plain(el, 'AXIdentifier');
	if (axMawok === null) return { unreadable: 'Mawok が動いていません' };
	try {
		const state = { frontmost: mawokFront() };
		const focused = read(axMawok, 'AXFocusedUIElement');
		state.focused = focused === null ? null : { id: id(focused), value: plain(focused, 'AXValue') };
		const w = read(axMawok, 'AXFocusedWindow');
		if (w === null) return { ...state, at: null };
		if (!['open-panel', 'save-panel'].includes(id(w))) {
			const row = children(children(children([w], 'AXScrollArea'), 'AXTable'), 'AXRow').find((el) => plain(el, 'AXSelected'));
			const item = row === undefined ? undefined : children(children([row]), 'AXList')[0];
			return { ...state, at: 'other', suggestion: item === undefined ? null : id(item) };
		}
		state.at = id(w);
		state.goingTo = children([w], 'AXSheet').length > 0;
		const top = children([w]);
		const parts = [...top, ...children(top)];
		const part = (name) => parts.find((el) => id(el) === name);
		const place = part('where popup');
		state.place = place === undefined ? null : plain(place, 'AXValue');
		const button = part('OKButton');
		state.canConfirm = button !== undefined && Boolean(plain(button, 'AXEnabled'));
		state.selected = null;
		const browser = [...parts, ...children(parts)].find((el) => id(el) === 'ColumnView');
		if (browser !== undefined) {
			// 選ばれている項目は、親のフォルダーの列にもある。いちばん深い列のものが「開く」で決まる
			const columns = children(children([browser], 'AXScrollArea'), 'AXScrollArea');
			for (const column of columns.reverse()) {
				const item = children(children(children([column], 'AXList')), 'AXTextField').find((el) => plain(el, 'AXSelected'));
				if (item === undefined) continue;
				state.selected = read(item, 'AXURL').path.js;
				break;
			}
		}
		return state;
	} catch (error) {
		return { unreadable: String(error) };
	}
`);
}

/** 忙しい窓が次の様子になるまでの上限。混んだ VM では、1つの段に 10 秒近くかかることがある */
export const FILE_DIALOG_STEP = 20_000;

/** 「開く」「保存」の窓の様子が `ready` を満たすまで待つ。過ぎたら、最後に読めた様子を添えて落とす */
export function waitFileDialogState(ready, label) {
	return waitFor(fileDialogState, (state) => state.unreadable === undefined && ready(state), {
		timeout: FILE_DIALOG_STEP,
		label
	});
}

/** 「開く」「保存」の窓がキーを受ける (フォーカスがある) まで待つ */
export function waitFileDialogFocused() {
	return waitFileDialogState(
		(s) => s.frontmost && (s.at === 'open-panel' || s.at === 'save-panel'),
		'ファイルの窓にフォーカスがある'
	);
}

/**
 * 「開く」「保存」の窓で、「フォルダーへ移動」(Shift+Cmd+G) に `target` を打って移る。`arrived` は、移り終えた様子か。
 * 窓が忙しいと、打ったキーが落ちたり、前の段のものとして使われたりするので、時間でなく様子を見てから次のキーを打つ
 */
export async function goToInFileDialog(target, arrived) {
	await waitFileDialogFocused();
	await keystroke('g', ['command down', 'shift down']);
	await waitFileDialogState((s) => s.focused?.id === 'PathTextField', '移動の欄にフォーカスが入る');
	await keystroke(target);
	// 候補は欄より遅れて替わる。Return で移る先は候補のほうなので、両方を見る
	await waitFileDialogState(
		(s) =>
			s.focused?.id === 'PathTextField' && s.focused.value === target && s.suggestion === target,
		'移動の欄と候補に、打った場所がすべて入る'
	);
	await keyCode(KEY.return);
	await waitFileDialogState(
		(s) => s.goingTo === false && s.canConfirm && arrived(s),
		'移動の欄が閉じ、打った場所へ移る'
	);
}

/** 「開く」「保存」の窓で Return を1回だけ打って決め、窓が閉じるまで待つ。閉じる途中に余分に打つと、テキストウィンドウに入る */
export async function confirmFileDialog() {
	await keyCode(KEY.return);
	await waitFileDialogClosed();
}

/** 「開く」「保存」の窓が閉じるまで待つ。過ぎたら、窓の様子を添えて落とす */
export function waitFileDialogClosed() {
	return waitFor(isFileDialogOpen, (open) => !open, {
		timeout: FILE_DIALOG_STEP,
		onTimeout: async () => {
			throw new Error(
				`ファイルの窓が閉じません (窓の様子: ${JSON.stringify(await fileDialogState())})`
			);
		}
	});
}

/**
 * 設定・テキストウィンドウでない Mawok の窓 (フォルダーの窓) の要素を `windowElements` と同じ形で並べる。
 * 出ていなければ null。サンドボックスの版でも、フォルダーの窓はアプリの窓としてアクセシビリティに出る
 */
export function folderPanelElements() {
	return jxa(
		`${AX_PRELUDE}
	const [w] = axOtherWindows(args.skip);
	return w === undefined ? null : axElements(w);
`,
		{ skip: [SETTINGS_TITLE, DRAFT_TITLE] }
	);
}

/** フォルダーの窓の、名前が `name` のボタンを押す */
export function pressFolderPanelButton(name) {
	return jxa(
		`${AX_PRELUDE}
	const pressed = axOtherWindows(args.skip).some((w) => axWalk(w, (el) => {
		if (axPlain(el, 'AXRole') !== 'AXButton' || axName(el) !== args.name) return false;
		$.AXUIElementPerformAction(el, $('AXPress'));
		return true;
	}));
	if (!pressed) throw new Error('フォルダーの窓のボタンがありません: ' + args.name);
	return true;
`,
		{ skip: [SETTINGS_TITLE, DRAFT_TITLE], name }
	);
}

/** 下書きウィンドウが出ているか */
export async function isDraftVisible() {
	return (await draftState()).visible;
}

/** 設定ウィンドウが出ているか (日本語・英語のどちらのタイトルでも) */
export async function isSettingsVisible() {
	return (await windowNames()).some((name) => SETTINGS_TITLES.includes(name));
}

/** 設定ウィンドウが出る (`visible` が false なら閉じる) まで待つ */
export function waitSettingsWindow(
	visible,
	label = visible ? '設定ウィンドウが出る' : '設定ウィンドウが閉じる'
) {
	return waitFor(isSettingsVisible, (v) => v === visible, { timeout: 10_000, label });
}

/** 名前のウィンドウが、キーを受け取る窓になるまで待つ */
export function waitFocusedWindow(title, label) {
	return waitFor(focusedWindowName, (name) => name === title, { label });
}

/** 設定ウィンドウが、キーを受け取る窓になるまで待つ。下書きを出したまま開くので、窓が出ただけではキーが下書きに届くことがある */
export async function waitSettingsFocused() {
	await waitSettingsWindow(true);
	await waitFor(focusedWindowName, (name) => SETTINGS_TITLES.includes(name), {
		timeout: 10_000,
		label: '設定ウィンドウが前に出る'
	});
	await waitFrontmost(PROCESS_NAME, '設定ウィンドウにキーが届く');
}

/** メニューから設定を開き、`category` を渡せばその分類を出す (`ready` は `openSettingsCategory` と同じ) */
export async function openSettings(category, ready) {
	await pressTrayMenuItem(TRAY_MENU_JA.settings);
	await waitSettingsFocused();
	if (category !== undefined) await openSettingsCategory(category, ready);
}

/** 設定ウィンドウを閉じるボタンで閉じる */
export async function closeSettings() {
	await pressCloseButton(SETTINGS_TITLE);
	await waitSettingsWindow(false);
}

/** 前面の設定ウィンドウを Cmd+W で閉じる */
export async function closeSettingsWithKey() {
	await keyCode(KEY.w, ['command down']);
	await waitSettingsWindow(false);
}

/** 下書きウィンドウが前面に出て、入力欄にフォーカスが入るまで待つ */
export function waitDraftFocused(label = '下書きウィンドウが出て、入力欄にフォーカスが入る') {
	return waitFor(draftState, (s) => s.visible && s.frontmost && s.focusedRole === 'AXTextArea', {
		// 起動した後に初めて読むときは、アプリがアクセシビリティを有効にするまで入力欄が出ない。混んだ VM では、押してから 12 秒かかった
		timeout: 30_000,
		label
	});
}

/** ホットキーで出し、入力欄にフォーカスが入るまで待つ */
export async function showDraft() {
	await pressHotkey();
	await waitDraftFocused();
	// 利用者が日本語入力のまま回し始めると、打った英字が仮名になるので、英数の入力で始める
	await switchToRoman();
	return draftState();
}

/**
 * 下書きが隠れるまで待つ。
 * アプリは、窓を隠した後にアプリを隠して (NSApp.hide) 前のアプリへ戻す。隠す前にホットキーを押すと、出したばかりの下書きまで隠れるので、
 * ほかの窓が無ければ、アプリが隠れるまで待つ。ほかのアプリへ移って隠れたときのように、アプリは隠さないこともあるので、短く待って先へ進む
 */
export async function waitDraftHidden(label = '下書きウィンドウが隠れる') {
	await waitFor(draftState, (s) => !s.visible, { timeout: 10_000, label });
	await waitFor(
		() =>
			jxa(`
	if (axMawok === null || axWindows().length > 0) return true;
	return Boolean(ObjC.unwrap(running.valueForKey('hidden')));
`),
		Boolean,
		{ timeout: 1000, label: '隠した後にアプリが隠れる' }
	).catch(() => {});
}

/** 下書きを Esc で隠す */
export async function hideDraft(label) {
	await keyCode(KEY.escape);
	await waitDraftHidden(label);
	// 前のアプリへ戻り終える前にメニューバーのアイコンを押すと、メニューが開いてすぐ閉じるので、ほかの窓が無ければ前面から外れるまで待つ
	await waitFor(
		async () => (await frontmostApp()) !== PROCESS_NAME || (await windowNames()).length > 0,
		Boolean,
		{ timeout: 3000, label: '隠した後に前のアプリへ戻る' }
	).catch(() => {});
}

/** クリップボードが `expected` になるまで待つ */
export function waitClipboard(expected, label = 'クリップボード', { timeout } = {}) {
	return waitFor(getClipboard, (text) => text === expected, { label, timeout });
}

/** 下書きを Cmd+Enter でコピーして隠し、クリップボードが `expected` になるまで待つ */
export async function copyAndHide(expected) {
	await keyCode(KEY.return, ['command down']);
	await waitDraftHidden();
	await waitClipboard(expected);
}

/** 入力欄の値が `expected` になるまで待つ (打った文字は少し遅れて値に出る) */
export function waitDraftValue(expected) {
	return waitFor(draftState, (s) => s.value === expected, {
		label: `入力欄の値が ${JSON.stringify(expected)} になるの`
	});
}

/**
 * 下書きを出して (出ていればそのまま) 英数の入力にし、中身を `text` に書き直す。Esc で隠しても書きかけが残るので、
 * 前の確認の文を消してから書く。`paste` なら打たずに貼り付ける (日本語や改行は打てない。クリップボードは書き換わる)
 */
export async function showDraftWith(text, { paste = false } = {}) {
	// 出ているときにホットキーを送ると隠れる
	if (await isDraftVisible()) await switchToRoman();
	else await showDraft();
	await keystroke('a', ['command down']);
	await keyCode(KEY.delete);
	await waitDraftValue('');
	if (!text) return;
	if (paste) {
		await setClipboard(text);
		await keystroke('v', ['command down']);
	} else {
		await keystroke(text);
	}
	await waitDraftValue(text);
}

/**
 * 名前のウィンドウの閉じるボタンを押す。System Events で探して押すと、その間に窓の順が入れ替わったときに、
 * 別の窓のボタンが押されたことがある。アクセシビリティの API で、見つけた窓そのもののボタンを押す
 */
export function pressCloseButton(title) {
	return jxa(
		`${AX_PRELUDE}
	const w = axWindow(args.title);
	const button = w === null ? null : axGet(w, 'AXCloseButton');
	if (button === null) throw new Error('閉じるボタンがありません: ' + args.title);
	$.AXUIElementPerformAction(button, $('AXPress'));
`,
		{ title }
	);
}

/** ほかのアプリ (Finder など) を前面にする */
async function activateApp(name) {
	await jxa('se.processes.byName(args.name).frontmost = true;', { name });
	await waitFrontmost(name, `${name} の前面`);
}

/** 下書きウィンドウの、入力欄の真ん中とタイトルバーの位置 (画面の座標) */
export function draftPoints() {
	return jxa(
		`
	const w = win(args.title);
	const [x, y] = w.position();
	const [width] = w.size();
	const f = mawok().attributes.byName('AXFocusedUIElement').value();
	const [fx, fy] = f.position();
	const [fw, fh] = f.size();
	return { title: { x: x + width / 2, y: y + 12 }, input: { x: fx + fw / 2, y: fy + fh / 2 } };
`,
		{ title: DRAFT_TITLE }
	);
}

/**
 * Finder の、名前のウィンドウで選ばれている項目の名前 (ウィンドウが無ければ null)。Finder を AppleScript で操る
 * 許可は使わず、アクセシビリティで読む (選ばれた行の、名前の欄の値)
 */
export function finderSelection(name) {
	return jxa(
		`${AX_PRELUDE}
	const [finder] = $.NSRunningApplication.runningApplicationsWithBundleIdentifier('com.apple.finder').js;
	const windows = finder === undefined ? [] : axList($.AXUIElementCreateApplication(finder.processIdentifier), 'AXWindows');
	const w = windows.find((el) => axPlain(el, 'AXTitle') === args.name);
	if (w === undefined) return null;
	const selected = [];
	axWalk(w, (el) => {
		if (axPlain(el, 'AXRole') === 'AXTextField' && axPlain(el, 'AXSelected')) selected.push(String(axPlain(el, 'AXValue')));
		return false;
	});
	return selected;
`,
		{ name }
	);
}

/** Finder の、名前のウィンドウを閉じる */
export function closeFinderWindow(name) {
	return jxa(
		`
	const w = findWindow(se.processes.byName('Finder'), args.name);
	if (w) pressClose(w);
`,
		{ name }
	);
}

/** Finder の出ているウィンドウの名前 */
export function finderWindowNames() {
	return jxa("return se.processes.byName('Finder').windows.name();");
}

/** 画面の座標 `point` の上で、本物のホイールを `lines` 行回す (CGEvent。正で上へ、負で下へ) */
export function scrollWheel({ x, y }, lines) {
	return jxa(
		`
	const move = $.CGEventCreateMouseEvent($(), $.kCGEventMouseMoved, $.CGPointMake(args.x, args.y), $.kCGMouseButtonLeft);
	$.CGEventPost($.kCGHIDEventTap, move);
	delay(0.05);
	const event = $.CGEventCreateScrollWheelEvent2($(), $.kCGScrollEventUnitLine, 1, args.lines, 0, 0);
	$.CGEventSetLocation(event, $.CGPointMake(args.x, args.y));
	$.CGEventPost($.kCGHIDEventTap, event);
	delay(0.15);
`,
		{ x, y, lines }
	);
}

/**
 * ウィンドウの中の要素がスクロールの外にあれば、見える所までホイールで回す。アプリは、ウィンドウの外に
 * はみ出た要素への AXPress を受けない
 */
async function scrollIntoWindow(title, role, prefix) {
	// スクロールの途中の位置で判断しないよう、続けて2回同じ位置になるまで読む
	const settledFrame = async () => {
		let [before] = await elementFrames(title, role, prefix);
		for (let i = 0; i < 10; i++) {
			const [frame] = await elementFrames(title, role, prefix);
			if (frame?.y === before?.y) return frame;
			before = frame;
		}
		return before;
	};
	// 向きはシステム設定の「ナチュラルなスクロール」で逆になるので、要素が遠ざかったら逆に回す
	let sign = -1;
	let last = null;
	for (let i = 0; i < 40; i++) {
		const frame = await settledFrame();
		const win = await windowFrame(title);
		if (!frame || !win) return;
		const top = win.y + 40;
		const bottom = win.y + win.height - 8;
		if (frame.y >= top && frame.y + frame.height <= bottom) return;
		// 下にはみ出ていれば上へ寄せたい (y を減らしたい)
		const below = frame.y + frame.height > bottom;
		if (last !== null && (below ? frame.y > last : frame.y < last)) sign = -sign;
		last = frame.y;
		await scrollWheel(
			{ x: win.x + win.width * 0.65, y: win.y + win.height / 2 },
			3 * sign * (below ? 1 : -1)
		);
	}
}

/**
 * JIS 配列のキーボードで打ったキーとして、key code を押して離す (CGEvent)。`flags` は `command`・`shift` の並び。
 * macOS の配列の JIS・US は入力ソースでなくキーボードの種類で決まるので、イベントの出どころの種類を JIS (42) にして送る。
 * System Events の `key code` は、つないであるキーボードの種類で打つので使えない
 */
export function keyCodeJis(code, flags = []) {
	return jxa(
		`
	const source = $.CGEventSourceCreate($.kCGEventSourceStateHIDSystemState);
	$.CGEventSourceSetKeyboardType(source, 42);
	let mask = 0;
	if (args.flags.includes('command')) mask |= $.kCGEventFlagMaskCommand;
	if (args.flags.includes('shift')) mask |= $.kCGEventFlagMaskShift;
	for (const down of [true, false]) {
		const event = $.CGEventCreateKeyboardEvent(source, args.code, down);
		$.CGEventSetFlags(event, mask);
		$.CGEventPost($.kCGHIDEventTap, event);
		delay(0.05);
	}
`,
		{ code, flags }
	);
}

/** 画面の座標を、本物のマウスで1回クリックする (CGEvent) */
export function click({ x, y }) {
	return jxa(
		`
	const point = $.CGPointMake(args.x, args.y);
	for (const type of [$.kCGEventLeftMouseDown, $.kCGEventLeftMouseUp]) {
		const event = $.CGEventCreateMouseEvent($(), type, point, $.kCGMouseButtonLeft);
		$.CGEventPost($.kCGHIDEventTap, event);
		delay(0.05);
	}
`,
		{ x, y }
	);
}

/** 本物のマウスを、画面の座標 `point` へ動かす (CGEvent)。押さないので、動かしたことだけが窓に届く */
export function moveMouse({ x, y }) {
	return jxa(
		`
	const event = $.CGEventCreateMouseEvent($(), $.kCGEventMouseMoved, $.CGPointMake(args.x, args.y), $.kCGMouseButtonLeft);
	$.CGEventPost($.kCGHIDEventTap, event);
`,
		{ x, y }
	);
}

// ── ログイン項目 ──

const SYSTEM_SETTINGS = 'System Settings';

async function quitSystemSettings() {
	await execFileAsync('osascript', ['-e', `tell application "${SYSTEM_SETTINGS}" to quit`], {
		timeout: 30_000
	});
	await waitProcessesGone(SYSTEM_SETTINGS, { label: 'システム設定が終了する' });
}

/**
 * システム設定の「ログイン項目と機能拡張」の「ログイン時に開く」の節に出ている文 (`Mawok.app` などの名前と、その種類)。
 * 登録の一覧はほかのアプリからは読めず、`sfltool dumpbtm` は管理者のパスワードを求めるので、システム設定の画面を読む。
 * 開いていたシステム設定では読み込み直されるか分からないので、開いていれば始めずに落とし、開いたものは読んだら終了する
 */
export async function loginItemsAtLogin() {
	// 画面は、節の見出しを出した後で項目を並べることがある。続けて同じに読めるまで待つ
	let previous = null;
	if ((await processPids(SYSTEM_SETTINGS)).length > 0) {
		throw new Error(
			'システム設定が開いています。ログイン項目を読み直すのに使うので、終了してから回してください'
		);
	}
	let passed = false;
	try {
		const items = await recordBeforeCleanup(
			'システム設定のログイン項目を読む',
			async () => {
				await execFileAsync(
					'open',
					['x-apple.systempreferences:com.apple.LoginItems-Settings.extension'],
					{ timeout: 30_000 }
				);
				return waitFor(
					async () => {
						const [pid] = await processPids(SYSTEM_SETTINGS);
						if (pid === undefined) return null;
						const texts = await jxa(
							`${AX_PRELUDE}
	const windows = axGet($.AXUIElementCreateApplication(args.pid), 'AXWindows');
	// count は数値で返らず、=== 0 では空を見分けられない
	if (windows === null || Number(windows.count) === 0) return null;
	// 節の説明の文と、次の節 (バックグラウンドでの実行) の説明の文のあいだが、ログイン時に開く項目。
	// 次の節まで出ていなければ、まだ並べ終えていない。その後に続く機能拡張の長い一覧は読まない
	const start = '以下の項目がログイン時に自動的に開きます';
	// 次の節の説明の文は、前のものが macOS 26 まで、後のものが 27 から
	const next = ['アプリは閉じたあともバックグラウンドで動作し', 'これらのアプリは、データの同期'];
	let texts = null;
	const complete = axWalk(windows.objectAtIndex(0), (el) => {
		if (axPlain(el, 'AXRole') !== 'AXStaticText') return false;
		const text = String(axPlain(el, 'AXValue') ?? '');
		if (texts === null) {
			if (text.startsWith(start)) texts = [];
			return false;
		}
		if (next.some((head) => text.startsWith(head))) return true;
		texts.push(text);
		return false;
	});
	return complete ? texts : null;
`,
							{ pid }
						);
						const settled = texts !== null && JSON.stringify(texts) === JSON.stringify(previous);
						previous = texts;
						return settled ? texts : null;
					},
					(texts) => texts !== null,
					{ timeout: 30_000, interval: 1000, label: 'システム設定のログイン項目' }
				);
			},
			{ app: SYSTEM_SETTINGS }
		);
		passed = true;
		return items;
	} finally {
		await quitSystemSettings().catch((error) => {
			// 先に落ちた理由を、終了できなかったことで隠さない
			if (passed) throw error;
			console.warn(`[macos-check] システム設定を終了できませんでした: ${commandErrorText(error)}`);
		});
	}
}

// ── クリップボード ──

/** クリップボードの文字列 (無ければ null) */
export function getClipboard() {
	return jxa(`
	const s = $.NSPasteboard.generalPasteboard.stringForType($.NSPasteboardTypeString);
	return s.isNil() ? null : s.js;
`);
}

export function setClipboard(text) {
	return jxa(
		`
	const pb = $.NSPasteboard.generalPasteboard;
	pb.clearContents;
	pb.setStringForType($(args.text), $.NSPasteboardTypeString);
`,
		{ text }
	);
}

/** クリップボードに載っている形式の一覧 */
export function pasteboardTypes() {
	return jxa(`
	const types = $.NSPasteboard.generalPasteboard.types;
	const out = [];
	for (let i = 0; i < types.count; i++) out.push(types.objectAtIndex(i).js);
	return out;
`);
}

/**
 * クリップボードの項目を、形式ごとの中身まで `dir` の下のファイルに控え、形式とファイル名の一覧を返す。
 * 画像などは大きいので、中身は標準出力や引数ではなくファイルで受け渡す
 */
function readPasteboard(dir) {
	return jxa(
		`
	const items = $.NSPasteboard.generalPasteboard.pasteboardItems;
	const out = [];
	for (let i = 0; i < items.count; i++) {
		const item = items.objectAtIndex(i);
		const types = item.types;
		const entry = [];
		for (let j = 0; j < types.count; j++) {
			const type = types.objectAtIndex(j);
			const data = item.dataForType(type);
			if (data.isNil()) continue;
			const file = args.dir + '/' + i + '-' + j + '.bin';
			if (!data.writeToFileAtomically($(file), true)) throw new Error('クリップボードを控えられませんでした: ' + file);
			entry.push({ type: type.js, file });
		}
		out.push(entry);
	}
	return out;
`,
		{ dir }
	);
}

/** `readPasteboard` で控えた項目を、クリップボードに書き戻す */
function writePasteboard(items) {
	return jxa(
		`
	const pb = $.NSPasteboard.generalPasteboard;
	pb.clearContents;
	const objects = $.NSMutableArray.array;
	for (const entry of args.items) {
		const item = $.NSPasteboardItem.alloc.init;
		for (const { type, file } of entry) {
			item.setDataForType($.NSData.dataWithContentsOfFile($(file)), $(type));
		}
		objects.addObject(item);
	}
	if (objects.count > 0) pb.writeObjects(objects);
`,
		{ items }
	);
}

// ── Mawok の起動と終了 ──

export { mawokPids, waitMawokExited } from './posix.mjs';

/**
 * Dock の「終了」・ログアウト・再起動・App Store の更新と同じく、終了の Apple event を送る (`terminate:` の道)。
 * osascript の `tell application` と違い、ほかのアプリを操作する許可の確認を出さない
 */
export function requestTerminate() {
	return jxa(
		`
	const apps = $.NSRunningApplication.runningApplicationsWithBundleIdentifier(args.identifier).js;
	for (const app of apps) app.terminate;
	return apps.length;
`,
		{ identifier: APP_IDENTIFIER }
	);
}

/**
 * Mawok を終了し、終わるまで待つ。利用者が終了するときと同じ終了の要求で止め、終わらなければ合図で止める
 * (終了の要求で通る道も確かめるため。合図で止めると、その道を通らない)
 */
export async function quitMawok() {
	if (!(await isMawokRunning())) return;
	await requestTerminate().catch(() => {});
	const ended = await waitMawokExited('終了の要求での Mawok の終了', 10_000).then(
		() => true,
		() => false
	);
	if (ended) return;
	console.warn('[macos-check] 終了の要求で Mawok が終わらなかったので、合図で止めます');
	// 止めると、終わらなかった理由を調べられなくなる
	const saved = await captureFailure('終了の要求で Mawok が終わらない', { app: PROCESS_NAME });
	if (saved.length > 0) console.warn(`[macos-check] 止める前の記録: ${saved.join(', ')}`);
	await execFileAsync('pkill', ['-x', PROCESS_NAME]).catch(() => {});
	await waitMawokExited('Mawok の終了', 10_000);
}

/**
 * LaunchServices で Mawok を開く。`reason` (4文字の列挙値) を渡すと、Dock やログイン項目から開いたときと同じく、
 * 起動の Apple event の keyAEPropData (`prdt`) に載せて開く (`open` は載せない)。ログイン項目からの起動は `lgit`。
 * `activate` が false なら前面に出さずに開く
 */
async function openApp({ regular = false, reason, activate = true } = {}) {
	if (reason === undefined) {
		await execLimited('open', [
			...(activate ? [] : ['-g']),
			...(regular ? [APP_BUNDLE] : OPEN_APP)
		]);
		return;
	}
	const error = await jxa(
		`
	const code = (s) => [...s].reduce((n, c) => n * 256 + c.charCodeAt(0), 0);
	const event = $.NSAppleEventDescriptor.appleEventWithEventClassEventIDTargetDescriptorReturnIDTransactionID(
		code('aevt'), code('oapp'), $.NSAppleEventDescriptor.nullDescriptor, -1, 0);
	event.setParamDescriptorForKeyword($.NSAppleEventDescriptor.descriptorWithEnumCode(code(args.reason)), code('prdt'));
	const config = $.NSWorkspaceOpenConfiguration.configuration;
	config.appleEvent = event;
	config.activates = args.activate;
	if (args.env) config.environment = $(args.env);
	let done = false;
	let failure = null;
	$.NSWorkspace.sharedWorkspace.openApplicationAtURLConfigurationCompletionHandler(
		$.NSURL.fileURLWithPath(args.app), config, (app, error) => {
			if (error && !error.isNil()) failure = error.localizedDescription.js;
			done = true;
		});
	for (let i = 0; !done && i < 100; i++) $.NSRunLoop.currentRunLoop.runUntilDate($.NSDate.dateWithTimeIntervalSinceNow(0.1));
	return done ? failure : 'timed out';
`,
		{
			reason,
			activate,
			app: APP_BUNDLE,
			env: regular ? null : APP_ENV
		}
	);
	if (error) throw new Error(`Mawok を開けません: ${error}`);
}

/**
 * Finder から開くのと同じく LaunchServices で起動し、メニューバーのアイコンが出るまで待つ。
 * `regular` なら、プロファイルを分けずに常用の Mawok として起動する (ログイン時の起動が効いているかを読むとき)。
 * `reason`・`activate` は `openApp` と同じで、Dock やログイン項目からの起動にするときに渡す。
 * 読み取りを拒否され続けたら起動し直す (`openAppWindow` の FIX)。`canRestart` が false なら起動し直さない。
 * 起動できなければ、呼んだ側が終了する前に、Mawok の様子を残す
 */
export function launchMawok(options) {
	return recordBeforeCleanup('Mawok の起動', () => launchAndWait(options), { app: PROCESS_NAME });
}

/**
 * メニューバーのアイコンが、アクセシビリティの API と System Events の両方で読めるか (`shown`)。許すかは読みに来た相手ごとに決まるので
 * (`openAppWindow`)、両方で読む。読めなければ `error` に理由を入れる。System Events は、拒否されても何も無いと答えることがあるので、
 * 直に読めるアイコンが System Events で読めないのも `error` にする
 */
function readTrayIcon() {
	return readOrError(() =>
		jxa(`
	if (axMawok === null) return { shown: false };
	const ref = Ref();
	const code = $.AXUIElementCopyAttributeValue(axMawok, $('AXExtrasMenuBar'), ref);
	if (code !== 0) return { shown: false, error: 'AXError (' + code + ')' };
	if (axList(ObjC.castRefToObject(ref[0]), 'AXChildren').length === 0) return { shown: false };
	if (mawokExists() && trayIcon() !== undefined) return { shown: true };
	return { shown: false, error: ${JSON.stringify(SYSTEM_EVENTS_BLIND)} };
`)
	);
}

async function launchAndWait({ regular = false, reason, activate, canRestart = true } = {}) {
	let mark;
	for (let restarts = 0; ; restarts++) {
		mark = markLog(LOG_PATH);
		// 終了した直後は、LaunchServices がまだ前のプロセスを抱えていて -609 で失敗することがあるので、少し置いてやり直す
		await waitFor(
			() => openApp({ regular, reason, activate }).then(() => true, commandErrorText),
			(result) => result === true,
			{ timeout: 10_000, interval: 500, label: 'LaunchServices での起動' }
		);
		const keepsDenying = watchDenied(canRestart && restarts < DENIED_RELAUNCHES);
		const state = await waitFor(readTrayIcon, (value) => value.shown || keepsDenying(value), {
			timeout: 20_000,
			interval: 300,
			label: 'Mawok の起動 (メニューバーのアイコン)'
		});
		if (state.shown) break;
		console.warn(
			`[macos-check] Mawok が読み取りを拒否し続けるので、起動し直します: ${state.error}`
		);
		await quitMawok();
	}
	// プロファイルを知らない前の版は、常用の置き場で動いて利用者の設定を書き換える。動かす前に止める
	if (regular) return;
	const sawProfile = await waitFor(() => readLogSince(LOG_PATH, mark) !== '', Boolean, {
		timeout: 5_000,
		interval: 200,
		label: 'プロファイルのログ'
	}).catch(() => false);
	if (!sawProfile) {
		const error = new Error(
			`${APP_BUNDLE} が ${PROFILE_ENV} を見ていません。プロファイルを知らない版が入っているか、プロファイルの読み方 (docs/platform.md「プロファイル」) が壊れています`
		);
		await recordError(error, 'プロファイルのログが出ない', { app: PROCESS_NAME });
		await quitMawok();
		throw error;
	}
	// 起動のログまで待つ
	const ready = ' started (macos ';
	await waitFor(() => readLogSince(LOG_PATH, mark).includes(ready), Boolean, {
		timeout: 15_000,
		interval: 200,
		label: 'Mawok の起動'
	});
}

/**
 * 設定の置き場を書き換えて起動し直す。`settings` は camelCase の名前で書いた設定 (settings-files.mjs) で、置き場をそっくり置き換える。
 * null なら設定のファイルと device.json を消して (初めての起動として) 起動する。省くと、置き場はそのままで起動し直す。`clearHistory` なら、下書きの履歴を消して起動する。
 * ほかのオプション (`reason`・`activate`) は `launchMawok` に渡す
 */
export async function relaunchWithConfig(settings, { clearHistory = false, ...launch } = {}) {
	await quitMawok();
	if (settings === null) {
		await removeConfigFiles(DATA_DIR);
	} else if (settings !== undefined) {
		await writeSettings(DATA_DIR, settings);
	}
	// 置き場は writeSettings が既定に戻すので、消すのは既定の置き場の履歴だけ
	if (clearHistory) await fs.rm(path.join(DATA_DIR, HISTORY_DIR), { recursive: true, force: true });
	// 起動し直すと、初めての起動でなくなる
	await launchMawok({ canRestart: settings !== null, ...launch });
}

/** 設定のファイル (settings.toml) をそのままの中身で書き換える (TOML として読めないファイルを試すとき用)。Mawok を止めてから呼ぶ */
export async function writeConfigBytes(bytes) {
	await fs.writeFile(path.join(DATA_DIR, SETTINGS_FILE), bytes);
}

/** 今の置き場の項目 (camelCase の名前。ファイルに書いてある値だけ。どのファイルも無ければ null) */
export function readConfig() {
	return readSettings(DATA_DIR);
}

/**
 * 主のディスプレイの左上の寄りに、名前のアプリの前の窓を動かす。
 * ADR: 押す先のアプリの窓は主のディスプレイに置く。この Mac (mac-mini-2020) では、主でないディスプレイの上の合成のクリックが
 * ほかのアプリを前面にしないことがある (2026-12-09。同じ回の主のディスプレイでは効いた)。TextEdit と計算機は前に開いた窓の
 * 位置を覚えていて、主でないディスプレイに開くことがある
 */
function moveWindowToMainDisplay(name, x = 160) {
	return jxa('se.processes.byName(args.name).windows[0].position = [args.x, 160];', { name, x });
}

/** 起動した直後の拒否が許可に変わるのを待つ時間。変わるときは 0.4〜3 秒で変わった */
const DENIED_GRACE_MS = 6000;
/** 拒否され続けるアプリを起動し直す回数 */
const DENIED_RELAUNCHES = 2;
/** アクセシビリティの API で読めるアイコンが、System Events では読めないときの理由 */
const SYSTEM_EVENTS_BLIND = 'System Events だけがメニューバーのアイコンを読めません';

/**
 * 読んだ値 (読めなければ `{ error }`) を順に渡すと、拒否が `DENIED_GRACE_MS` を超えて続いているかを返す関数。`enabled` が false なら、いつも false。
 * 拒否のエラーの番号は、読み方で -25211 か -1728 になるので、文でも見分ける
 */
function watchDenied(enabled) {
	let deniedAt = null;
	return (value) => {
		const error = value?.error ?? '';
		const denied =
			error === SYSTEM_EVENTS_BLIND || /-25211|not allowed assistive access/.test(error);
		deniedAt = denied ? (deniedAt ?? Date.now()) : null;
		return enabled && denied && Date.now() - deniedAt > DENIED_GRACE_MS;
	};
}

/**
 * `open` で名前のアプリを開き、ウィンドウが出るまで待つ。読む値は、ウィンドウの数か、プロセスが無ければ null、読めなければ `{ error }`。
 * FIX: macOS 27 では、読まれるアプリのプロセスが、System Events に読ませるかを判定して覚える (OS のログの
 * com.apple.accessibility.per-app-access)。起動した直後の判定はまれに拒否になり、ふつうは数秒で許可に変わるが、変わらないまま
 * -25211 を返し続けることがある。判定は新しいプロセスでやり直されるので、終了して開き直す。`canRestart` が false なら開き直さない
 */
async function openAppWindow(name, open, { canRestart = true } = {}) {
	for (let restarts = 0; ; restarts++) {
		if (restarts === 0) await open();
		// 終了した直後は、LaunchServices が前のプロセスをまだ覚えていて失敗することがある (launchAndWait と同じ)
		else {
			await waitFor(
				() => readOrError(() => open().then(() => true)),
				(opened) => opened === true,
				{ timeout: 10_000, interval: 500, label: `${name} を開き直す` }
			);
		}
		const keepsDenying = watchDenied(canRestart && restarts < DENIED_RELAUNCHES);
		const count = await waitFor(
			() =>
				readOrError(() =>
					jxa(
						'const p = se.processes.byName(args.name); return p.exists() ? p.windows().length : null;',
						{ name }
					)
				),
			(value) => (typeof value === 'number' && value > 0) || keepsDenying(value),
			{ timeout: 15_000, interval: 300, label: `${name} のウィンドウ` }
		);
		if (typeof count === 'number') return;
		console.warn(
			`[macos-check] ${name} が System Events の読み取りを拒否し続けるので、開き直します`
		);
		await execFileAsync('pkill', ['-x', name]).catch(() => {});
		await waitProcessesGone(name, { label: `${name} の終了` });
	}
}

/** 動いている Mawok を、Finder から開くのと同じく `open` で開き直す。`newInstance` なら `open -n` で2つ目を立てる */
export function openAgain({ newInstance = false } = {}) {
	return execLimited('open', newInstance ? ['-n', ...OPEN_APP] : OPEN_APP);
}

// Dock の Mawok のアイコン。Dock に出ている (動いている) アプリのアイコンのうち、名前が Mawok で始まるもの
// (「Mawok 2.app」のように名前を変えて入っていても拾う)。利用者が Dock に置いた常用の Mawok は、確認の間は
// 止めてあって動いていないので、取り違えない。アプリのパスの AXURL は、System Events が値に変換できずに読めない
const DOCK_TILE_PRELUDE = `
	const tiles = () => se.processes.byName('Dock').lists[0].uiElements().filter((e) => {
		try {
			return String(e.name()).startsWith(args.name) && e.attributes.byName('AXIsApplicationRunning').value() === true;
		} catch (error) {
			return false;
		}
	});
	const tile = () => {
		const found = tiles();
		if (found.length !== 1) throw new Error('Dock に動いている ' + args.name + ' のアイコンが ' + found.length + ' 個あります');
		return found[0];
	};
`;
const dockArgs = () => ({ name: 'Mawok' });

/** Dock に Mawok のアイコンが出ているか */
export function isInDock() {
	return jxa(`${DOCK_TILE_PRELUDE} return tiles().length > 0;`, dockArgs());
}

/** Dock の Mawok のアイコンを押す (クリックと同じく、Dock が Mawok を開き直す) */
export function pressDockIcon() {
	return jxa(`${DOCK_TILE_PRELUDE} tile().actions.byName('AXPress').perform();`, dockArgs());
}

/** Dock の Mawok のアイコンのメニュー (右クリックで出るもの) を開き、`names` のどれかの名前の項目を押す */
export function pressDockMenuItem(names) {
	return jxa(
		`${DOCK_TILE_PRELUDE}
	const icon = tile();
	icon.actions.byName('AXShowMenu').perform();
	for (let i = 0; i < 30; i++) {
		const menus = icon.menus();
		if (menus.length > 0) {
			const item = menus[0].menuItems().find((m) => args.items.includes(m.name()));
			if (item) {
				item.actions.byName('AXPress').perform();
				return true;
			}
		}
		delay(0.1);
	}
	se.keyCode(${KEY.escape});
	throw new Error('Dock のメニューに ' + args.items.join('・') + ' がありません');
`,
		{ ...dockArgs(), items: names }
	);
}

/** 今からの Mawok のログを読む関数を返す (呼んだ時点より後に書かれた分) */
export function watchLog() {
	const mark = markLog(LOG_PATH);
	return () => readLogSince(LOG_PATH, mark);
}

// NSApplicationActivationPolicy の値
export const ACTIVATION_POLICY = { regular: 0, accessory: 1 };

/** Mawok の activation policy。Regular なら Dock と Cmd+Tab に出て、Accessory なら出ない */
export function activationPolicy() {
	return jxa(
		`
	const app = $.NSWorkspace.sharedWorkspace.runningApplications.js.find(
		(a) => a.bundleIdentifier.js === args.identifier
	);
	return app ? Number(app.activationPolicy) : null;
`,
		{ identifier: APP_IDENTIFIER }
	);
}

/** activation policy が `policy` (ACTIVATION_POLICY) になるまで待つ */
export function waitActivationPolicy(policy, label) {
	return waitFor(activationPolicy, (current) => current === policy, { label });
}

/**
 * 下書きウィンドウの重なりの層 (`kCGWindowLayer`)。ふつうのウィンドウは 0 で、常に最前面にすると 0 より上になる。
 * アクセシビリティでは層を読めないので、ウィンドウサーバーの一覧から読む。ほかのアプリのウィンドウの名前は、
 * 画面収録の許可が無いと一覧に出ない (見つからず null になる)。名前を使わずに探すと、0 より上の層にあるメニューバーのアイコンを拾ってしまう
 */
export function draftWindowLayer() {
	return jxa(
		`${SCREEN_WINDOWS_PRELUDE}
	const w = screenWindows().find((w) => w.kCGWindowName === args.title);
	return w ? w.kCGWindowLayer : null;
`,
		{ title: DRAFT_TITLE }
	);
}

/**
 * ファイルの窓 (テキストウィンドウでない Mawok の名前つきの窓) が、テキストウィンドウより手前に重なっているか。
 * ウィンドウサーバーの一覧は手前から順に並ぶ。どちらかが見つからなければ null
 */
export function fileDialogAboveDraft() {
	return jxa(
		`${SCREEN_WINDOWS_PRELUDE}
	const list = screenWindows().filter((w) => w.kCGWindowLayer < 100 && w.kCGWindowName);
	const draft = list.findIndex((w) => w.kCGWindowName === args.title);
	const dialog = list.findIndex((w) => w.kCGWindowName !== args.title);
	return draft < 0 || dialog < 0 ? null : dialog < draft;
`,
		{ title: DRAFT_TITLE }
	);
}

// ── 常用の状態の控え ──

/**
 * 利用者の設定のまま一度起動し、ログイン時の起動が効いているかを読む。
 * 設定がオンでも、ログイン項目が有効でない (システム設定で切った、登録が無い) と、起動したときに Mawok が設定をオフにそろえ、
 * そのことをログに書く (crates/app/src/autostart.rs)。ログイン項目の登録の状態は、
 * ほかのアプリからは読めない (SMAppService の mainAppService は、呼んだアプリ自身のもの) ので、これで見分ける
 */
async function readAutostartOn() {
	// ログイン項目は OS の上で1つで、プロファイルでは分かれない。利用者の状態は、常用の設定と常用の起動で読む
	const config = await readSettings(REGULAR_DATA_DIR);
	// macOS の既定はオフ (crates/core/src/config.rs の DEFAULT_AUTOSTART) なので、オンにしていなければ効いていない
	if (config?.autostart !== true) return false;
	const mark = markLog(REGULAR_LOG_PATH);
	await launchMawok({ regular: true });
	await quitMawok();
	return !readLogSince(REGULAR_LOG_PATH, mark).includes(
		'launch at login was turned off outside Mawok'
	);
}

/**
 * ログインした画面のセッション (launchd の Aqua) で動いているかを確かめる。herdr のサーバーのように launchd から
 * 直に立った処理の下 (Background) では、NSWorkspace と LaunchServices に常用のアプリが見えず、前面のアプリ・Dock に
 * 出ているか・アプリの終了が読めないので、関係の無い所で落ちる
 */
export async function assertGuiSession() {
	const { stdout } = await execFileAsync('launchctl', ['managername']);
	if (stdout.trim() !== 'Aqua')
		throw new Error(
			`ログインした画面のセッションで動いていません (${stdout.trim()})。Terminal などの端末の新しいウィンドウから回してください`
		);
}

/**
 * 画面がロックされていれば、始める前に落とす。ロックの間はウィンドウが出ず、どの確認も時間切れで落ちるので、原因が分からない
 */
export async function assertScreenUnlocked() {
	const { stdout } = await execFileAsync('ioreg', ['-n', 'Root', '-d1', '-a']);
	if (/<key>CGSSessionScreenIsLocked<\/key>\s*<true\/>/.test(stdout))
		throw new Error('画面がロックされています。ロックを解いてから回してください');
}

/**
 * 許可を求めずに必要な許可を確かめ、無ければ始める前に落とす。許可は実行を始めたアプリに付き、Terminal.app なら更新後も保たれる。
 * フルディスクアクセスは Mawok のサンドボックスのコンテナを外から読み書きするために要る。無いと macOS はプロセスごとに「ほかのアプリのデータへのアクセス」を尋ねる。
 */
export async function assertPermissions() {
	const { accessibility, screenCapture } = await jxa(`
	ObjC.import('ApplicationServices');
	// JXA の CoreGraphics の読み込みには入っていないので、自分で結ぶ
	ObjC.bindFunction('CGPreflightScreenCaptureAccess', ['bool', []]);
	return { accessibility: $.AXIsProcessTrusted(), screenCapture: $.CGPreflightScreenCaptureAccess() };
`);
	let fullDiskAccess = true;
	try {
		const handle = await fs.open(
			// 利用者ごとの TCC.db は、許可を一度も尋ねていない環境 (作ったばかりの VM) には無いので、システムのほうを見る
			'/Library/Application Support/com.apple.TCC/TCC.db',
			'r'
		);
		await handle.close();
	} catch (error) {
		if (error.code !== 'EPERM' && error.code !== 'EACCES') throw error;
		fullDiskAccess = false;
	}
	await execLimited('open', ['-g', '-j', '-b', 'com.apple.systemevents']).catch(() => {});
	const automationPermission = (ask) =>
		jxa(
			`
	ObjC.import('CoreServices');
	ObjC.bindFunction('AEDeterminePermissionToAutomateTarget', ['int', ['void *', 'unsigned int', 'unsigned int', 'bool']]);
	const desc = $.NSAppleEventDescriptor.descriptorWithBundleIdentifier('com.apple.systemevents').aeDesc;
	return $.AEDeterminePermissionToAutomateTarget(desc, 0x2a2a2a2a, 0x2a2a2a2a, args.ask);
`,
			{ ask },
			// 尋ねるときは、利用者が答えるまで返らない
			{ timeout: ask ? 300_000 : undefined }
		);
	let automation = await automationPermission(false);
	if (automation === -600) {
		await sleep(500);
		automation = await automationPermission(false);
	}
	// まだ一度も尋ねていないと、システム設定の「オートメーション」に項目が無く、オンにできない。ここで一度だけ尋ねる
	if (automation === -1744) {
		console.error(
			'[macos-check] System Events を操作してよいかの確認が出ます。「許可」を押してください (初回だけ)'
		);
		automation = await automationPermission(true).catch((error) => {
			if (error.killed)
				throw new Error(
					'System Events を操作してよいかの確認に、5分のうちに答えがありませんでした'
				);
			throw error;
		});
	}
	if (![0, -1744, -1743].includes(automation))
		throw new Error(
			`System Events のオートメーションの許可を確認できません (コード: ${automation})`
		);
	const missing = [
		...(accessibility ? [] : ['「アクセシビリティ」']),
		...(screenCapture ? [] : ['「画面収録とシステムオーディオ録音」']),
		...(fullDiskAccess ? [] : ['「フルディスクアクセス」']),
		...(automation === 0 ? [] : ['「オートメーション」の「System Events」'])
	];
	if (missing.length > 0) {
		throw new Error(
			`許可がありません: ${missing.join('、')}。システム設定 >「プライバシーとセキュリティ」で Terminal.app の許可をオンにし、Terminal.app から回してください (e2e/README.md「macOS の確認」)`
		);
	}
}

// macOS の許可・同意の確認を出すプロセス。人の返事を待つため、見逃すとテストが時間切れまで止まる。
// この一覧は実際に見たもので Apple は公開していないので、失敗の記録に新しいものが出たら加える。
const SYSTEM_DIALOG_OWNERS = [
	'UserNotificationCenter',
	'SecurityAgent',
	'universalAccessAuthWarn',
	'CoreServicesUIAgent',
	'AutomationModeUI',
	'coreautha'
];

/**
 * システムの確認のダイアログを見張り、出たら `onFound` に渡す。窓の一覧の問い合わせが上限を過ぎても戻らなければ、
 * 画面 (WindowServer) が止まっているので、`onStalled` を1回呼んで見張りをやめる
 */
export function watchSystemDialogs(onFound, onStalled) {
	let seen = new Set();
	let stopped = false;
	let pending = null;
	const poll = async () => {
		if (stopped) return;
		try {
			// 戻らないことを画面が止まった合図に使うので、System Events や Mawok の答えを待つ `jxa` の前置きを通さない
			const windows = await runFreshJxa(
				`
ObjC.import('CoreGraphics');
function run(argv) {
	const args = JSON.parse(argv[0]);
	${WINDOW_LIST_PRELUDE}
	return JSON.stringify(windowList().filter((w) => args.owners.includes(w.kCGWindowOwnerName)).map((w) => ({ owner: w.kCGWindowOwnerName, name: w.kCGWindowName || '', layer: w.kCGWindowLayer })));
}`,
				{ owners: SYSTEM_DIALOG_OWNERS },
				CALL_LIMIT
			);
			if (stopped) return;
			const current = new Set();
			const found = windows.filter((window) => {
				const key = JSON.stringify([window.owner, window.name]);
				const isNew = !seen.has(key) && !current.has(key);
				current.add(key);
				return isNew;
			});
			seen = current;
			if (found.length) onFound(found);
		} catch (error) {
			// 一時的に一覧を読めなくても次の回で再び確かめる。
			if (stopped || !error.killed) return;
			stopped = true;
			clearInterval(timer);
			onStalled();
		}
	};
	// 前の回が終わっていなければ、その回は飛ばす (osascript が遅いときに、読みが溜まらないように)
	const timer = setInterval(() => {
		if (pending) return;
		pending = poll().finally(() => {
			pending = null;
		});
	}, 1500);
	return async () => {
		stopped = true;
		clearInterval(timer);
		await pending;
	};
}

// テキストウィンドウの位置と大きさは、AppKit が NSUserDefaults に記録する。バンドル ID で決まるので、常用とプロファイル e2e で共通
const DRAFT_FRAME_KEY = 'NSWindow Frame main';

/** 記録されたテキストウィンドウの位置と大きさ。記録が無ければ null */
async function readDraftFrame() {
	try {
		const { stdout } = await execFileAsync('defaults', ['read', APP_IDENTIFIER, DRAFT_FRAME_KEY]);
		return stdout.replace(/\n$/, '');
	} catch (error) {
		// 記録が無いと 1 で終わる。無いことの文は macOS の版で変わる (26 は does not exist、27 は not found・Could not find key)
		if (error.code === 1) return null;
		throw error;
	}
}

/** テキストウィンドウの位置と大きさの記録を書く。null なら消して、次は画面の中央に出させる */
async function writeDraftFrame(frame) {
	if (frame !== null)
		await execFileAsync('defaults', ['write', APP_IDENTIFIER, DRAFT_FRAME_KEY, '-string', frame]);
	else if ((await readDraftFrame()) !== null)
		await execFileAsync('defaults', ['delete', APP_IDENTIFIER, DRAFT_FRAME_KEY]);
}

/**
 * 常用の Mawok を終了し、設定・履歴・位置の記録・クリップボードと、ログイン時の起動が効いているかを控える。
 * 前に中断されて控えが残っていれば、先にそれを戻す
 */
export async function holdUserState() {
	if (await fileExists(BACKUP_DIR)) {
		console.warn('[macos-check] 前に中断された控えが残っていたので、先に戻します');
		await restoreUserState();
	}
	await fs.mkdir(path.join(BACKUP_DIR, 'clipboard'), { recursive: true });
	await quitMawok();
	await fs.mkdir(DATA_DIR, { recursive: true });
	await writeJsonAtomic(path.join(BACKUP_DIR, 'files.json'), await snapshotConfigDir(DATA_DIR));
	const clipboard = await readPasteboard(path.join(BACKUP_DIR, 'clipboard'));
	const autostartOn = await readAutostartOn();
	const draftFrame = await readDraftFrame();
	// 記録は最後に書く。これがあることを、控えが揃った印にする
	await writeJsonAtomic(path.join(BACKUP_DIR, 'state.json'), {
		clipboard,
		autostartOn,
		draftFrame
	});
	// ADR: 記録を消してから回す。記録された位置が貼り付け先のクリックする点に重なると、クリックが Mawok に当たって落ちるため
	await writeDraftFrame(null);
}

/**
 * 控えた状態に戻す。Mawok を終了してからファイルを戻す。控えたときに動いていても、常用の Mawok は起動し直さない
 * (ほかの確かめが動いている間に起動すると、ウィンドウのフォーカスを奪うため。利用者が要るときに起動する)。
 * 控えがあれば true、無ければ false を返す
 */
export async function restoreUserState() {
	if (!(await fileExists(BACKUP_DIR))) return false;
	const stateFile = path.join(BACKUP_DIR, 'state.json');
	if (!(await fileExists(stateFile))) {
		// 控えを取り終える前か、戻し終えた後に止まった。どちらも戻すものはないので、控えを捨てる
		await fs.rm(BACKUP_DIR, { recursive: true, force: true });
		return true;
	}
	const state = JSON.parse(await fs.readFile(stateFile, 'utf8'));
	await quitMawok();
	// ログイン項目の登録を、利用者の状態に戻す。ログイン時の起動の確認は登録を書き換えるので、設定画面のスイッチで戻す。
	// 登録を変えるのは、利用者がスイッチを押したときだけのため
	// (設定がオンで登録が無いと、起動しても登録せず、設定をオフにそろえる。crates/core/src/launch.rs の autostart_at_launch)
	await fs.mkdir(DATA_DIR, { recursive: true });
	await writeSettings(DATA_DIR, { language: 'ja', autostart: false });
	// 起動できなくても (プロファイルを見ない版を指していたなど)、控えたファイルとクリップボードは戻す
	await recordBeforeCleanup(
		'ログイン項目を戻す',
		async () => {
			await launchMawok();
			await setAutostart(state.autostartOn ? 1 : 0);
		},
		{ app: PROCESS_NAME }
	).catch((error) =>
		console.warn(
			`[macos-check] ログイン項目を戻せませんでした: ${error.message}${state.autostartOn ? '\n設定の「ログイン時に起動」をオンにし直してください' : '\n設定の「ログイン時に起動」をオフにし直してください'}`
		)
	);
	await quitMawok();
	await restoreConfigDir(DATA_DIR, await heldFiles());
	// 位置を控える前の版の控えには、この項目が無い
	if (state.draftFrame !== undefined) await writeDraftFrame(state.draftFrame);
	await writePasteboard(state.clipboard);
	// 戻し終えた印を先に消す。この後で止まっても、次の回は控えを捨てるだけで、その間に利用者が変えた設定や履歴を古い控えで上書きしない
	await fs.rm(stateFile, { force: true });
	await fs.rm(BACKUP_DIR, { recursive: true, force: true });
	return true;
}

const AUTOSTART_SWITCH = 'ログイン時に起動';

/** 設定の「ログイン時に起動」のスイッチの値 (1 か 0)。設定の画面を読み込み終えるまでは null */
async function autostartSwitch() {
	const elements = (await windowElements(SETTINGS_TITLE)) ?? [];
	return (
		elements.find(({ role, name }) => role === 'AXCheckBox' && name === AUTOSTART_SWITCH)?.value ??
		null
	);
}

/**
 * 設定を開き、「ログイン時に起動」を `wanted` (1 か 0) にする。前の確認の登録が残っていれば、オフの設定で起動してもオンで出る。
 * スイッチは名前で探すので、表示言語は日本語で起動しておく
 */
export async function setAutostart(wanted) {
	await openSettings();
	const now = await waitFor(autostartSwitch, (value) => value !== null, {
		label: `「${AUTOSTART_SWITCH}」が出る`
	});
	if (now !== wanted) await toggleAutostart(wanted);
}

/** 開いている設定の「ログイン時に起動」を押して、スイッチが `expected` (1 か 0) になるまで待つ */
export async function toggleAutostart(expected) {
	await raiseWindow(SETTINGS_TITLE);
	await pressWindowElement(SETTINGS_TITLE, 'AXCheckBox', AUTOSTART_SWITCH);
	await waitFor(autostartSwitch, (value) => value === expected, {
		label: `「${AUTOSTART_SWITCH}」が ${expected} になる`
	});
}

/** `holdUserState` が控えたファイル (`{ 相対パス: 中身 }`) */
async function heldFiles() {
	return JSON.parse(await fs.readFile(path.join(BACKUP_DIR, 'files.json'), 'utf8'));
}

/** 控えた設定から、テストで使う設定を作る。ログイン時の起動だけは、利用者の値を引き継ぐ */
async function testConfig(extra = {}) {
	const held = await heldFiles();
	const device = held[DEVICE_FILE] ? JSON.parse(held[DEVICE_FILE]) : {};
	// 控えた値のまま起動する。起動したアプリは、登録に設定を合わせる
	return { autostart: device.autostart ?? undefined, ...extra };
}

/** `testConfig(extra)` の設定で起動し直す。`extra` は camelCase の名前で書く。`opts` は `relaunchWithConfig` と同じ */
export async function relaunchWithTestConfig(extra = {}, opts) {
	await relaunchWithConfig(await testConfig(extra), opts);
}

/** `testConfig(extra)` の設定を書くだけで、起動しない。Mawok を止めてから呼ぶ */
export async function writeTestConfig(extra = {}) {
	await writeSettings(DATA_DIR, await testConfig(extra));
}

/**
 * 動いている Mawok の設定を `testConfig(extra)` に書き換え、読み直したログが出るまで待つ (crates/core/src/settings_watch.rs)。
 * 使うたびに設定を読む項目は、起動し直すより軽いこちらで替える。起動や、窓を作るときにだけ読む所を見るテストは起動し直す。
 * アプリは中身が変わったときだけログを出すので、今と違う設定を渡すこと
 */
export async function changeTestConfig(extra = {}) {
	await changeAndWaitReload(LOG_PATH, () => writeTestConfig(extra), { interval: 200 });
}

/** 設定を `extra` に替えている間だけ `run` を動かし、落ちても `base` に戻す (後のケースに設定を残さない) */
export async function withTestConfig(base, extra, run) {
	let passed = false;
	try {
		await recordBeforeCleanup('設定を替えている間', async () => {
			await changeTestConfig({ ...base, ...extra });
			await run();
		});
		passed = true;
	} finally {
		await changeTestConfig(base).catch((error) => {
			// 先に落ちた理由を、戻せなかったことで隠さない
			if (passed) throw error;
			console.warn(`[macos-check] 替えた設定を戻せませんでした: ${error.message}`);
		});
	}
}

/**
 * 各テストファイルの始めに呼ぶ。Mawok を止め、設定・履歴・位置の記録を、控えたときの状態に戻す。前のファイルが途中で落ちて
 * 何を残していても、ここで消える。ログイン項目は戻らない (次の起動は、設定のほうを OS の状態に合わせる)
 */
export async function resetTestState() {
	await quitMawok();
	await restoreConfigDir(DATA_DIR, await heldFiles());
	await writeDraftFrame(null);
}

/** 動いていなければ起動する。終了を見るケースの後でも前でも、次のケースを始められるようにする */
export async function ensureLaunched(extra = {}) {
	if (!(await isMawokRunning())) await relaunchWithTestConfig(extra);
}

/** 前のケースが途中で落ちて残した下書きウィンドウを隠す */
export async function hideLeftoverDraft() {
	const { visible, frontmost } = await draftState();
	if (!visible) return;
	// 出たままほかのアプリに移っていると、Esc が届かない。ホットキーで前に戻してから隠す
	if (!frontmost) {
		await pressHotkey();
		await waitDraftFocused();
	}
	await hideDraft();
}

/**
 * 起動を共有するケースの始めに呼び、Mawok が動いていて、下書きも設定も出ていない所から始める。前のケースが途中で落ちて
 * 設定が残っていれば起動し直す (閉じるだけだと、記録中の状態が残る)
 */
export async function startSharedCase(extra = {}) {
	if (await isSettingsVisible()) await quitMawok();
	await ensureLaunched(extra);
	await hideLeftoverDraft();
}

// ── 前のアプリ ──

/**
 * `name` のアプリを `open` で開き、ウィンドウを主のディスプレイへ移して前面にする。落ちたら `close` で閉じてから投げる
 * (返す前に落ちると、呼んだ側は片付けられない)。`canRestart` は `openAppWindow`、`x` は `moveWindowToMainDisplay` に渡す
 */
async function openForTest(name, open, close, { canRestart, x } = {}) {
	try {
		await recordBeforeCleanup(
			`${name} を開く`,
			async () => {
				await openAppWindow(name, open, { canRestart });
				await moveWindowToMainDisplay(name, x);
				await activateApp(name);
			},
			{ app: name }
		);
	} catch (error) {
		await close();
		throw error;
	}
}

const OTHER_APP = 'Calculator';

/**
 * 下書きや設定を閉じた後に戻る先として、計算機を開いて前面にする。Finder は、アプリが非アクティブになったときに
 * macOS が前面を渡す先にもなるので、戻し先として見分けられない。動いていなければ開き、片付けで終了する
 */
export async function launchOtherApp() {
	const wasRunning = (await processPids(OTHER_APP)).length > 0;
	const close = async () => {
		if (!wasRunning) await execFileAsync('pkill', ['-x', OTHER_APP]).catch(() => {});
	};
	await openForTest(
		OTHER_APP,
		() => execFileAsync('open', ['-a', OTHER_APP], { timeout: 30_000 }),
		close,
		{ canRestart: !wasRunning }
	);
	// 下書きはアプリを前面にしないパネルで出すので、出す前から前面にいた計算機は前面のままになる。
	// そこで activate しても何も変わらず、キー入力は下書きに残る。利用者と同じく、窓をクリックして移る
	const clickWindow = async () => {
		// 下書きは計算機の窓の上に重なって出ることがある。重なった所を押すと下書きに落ちて前面が移らないので、
		// 計算機のタイトルバーのうち下書きに隠れていない所を押す。全部隠れていれば、計算機の窓を下書きの横へ動かす
		const draft = await windowFrame(DRAFT_TITLE);
		const point = await jxa(
			`
	const w = se.processes.byName(args.name).windows[0];
	const titleBar = () => {
		const [x, y] = w.position();
		const [width] = w.size();
		return { x, y: y + 12, width };
	};
	const d = args.draft;
	const covered = (p) => d !== null && p.x >= d.x && p.x <= d.x + d.width && p.y >= d.y && p.y <= d.y + d.height;
	const pick = () => {
		const bar = titleBar();
		// 左上の閉じる・しまう・広げるボタンに当てないよう、真ん中から左右へ、ボタンより右の所だけを探す
		for (const ratio of [0.5, 0.65, 0.35, 0.8]) {
			const p = { x: Math.round(bar.x + bar.width * ratio), y: bar.y };
			if (!covered(p)) return p;
		}
		return null;
	};
	let point = pick();
	if (point === null) {
		const [width] = w.size();
		// 下書きのあるディスプレイの範囲 (左上が原点の画面の座標)。NSScreen は主のディスプレイの左下が原点なので直す
		const mainHeight = $.NSScreen.screens.objectAtIndex(0).frame.size.height;
		const screens = ObjC.unwrap($.NSScreen.screens).map((s) => {
			const f = s.frame;
			return { x: f.origin.x, y: mainHeight - f.origin.y - f.size.height, width: f.size.width, height: f.size.height };
		});
		const screen = screens.find((s) => d.x >= s.x && d.x < s.x + s.width && d.y >= s.y && d.y < s.y + s.height) ?? screens[0];
		const left = d.x - width - 20;
		const right = d.x + d.width + 20;
		w.position = [left >= screen.x ? left : Math.min(right, screen.x + screen.width - width), d.y];
		delay(0.3);
		point = pick();
	}
	return point;
`,
			{ name: OTHER_APP, draft }
		);
		if (point === null)
			throw new Error(`${OTHER_APP} の窓が下書きに隠れていて、押せる所がありません`);
		await click(point);
		await waitFrontmost(
			OTHER_APP,
			`${OTHER_APP} の前面 (クリック ${JSON.stringify(point)}・下書き ${JSON.stringify(draft)})`
		);
	};
	return { name: OTHER_APP, activate: () => activateApp(OTHER_APP), clickWindow, close };
}

// ── 貼り付け先 (TextEdit) ──

const PASTE_TARGET = 'TextEdit';

/**
 * 空のテキストファイルを TextEdit で開いて前面にする。利用者が使っている TextEdit を
 * 巻き込まないよう、動いていれば始めずに落ちる
 */
export async function launchPasteTarget() {
	if ((await processPids(PASTE_TARGET)).length > 0) {
		throw new Error('TextEdit が動いています。貼り付け先に使うので、終了してから回してください');
	}
	const file = path.join(os.tmpdir(), `mawok-macos-check-${process.pid}.txt`);
	const close = async () => {
		await execFileAsync('pkill', ['-x', PASTE_TARGET]).catch(() => {});
		await fs.rm(file, { force: true });
	};
	await fs.writeFile(file, '');
	await openForTest(
		PASTE_TARGET,
		// -F: 前に開いていたウィンドウを復元しない
		() => execFileAsync('open', ['-F', '-a', PASTE_TARGET, file], { timeout: 30_000 }),
		close,
		{ x: 10 }
	);
	return { name: PASTE_TARGET, activate: () => activateApp(PASTE_TARGET), close };
}

/** 貼り付け先の本文 */
function pasteTargetText() {
	return jxa(
		'return String(se.processes.byName(args.name).windows[0].scrollAreas[0].textAreas[0].value());',
		{ name: PASTE_TARGET }
	);
}

/**
 * 貼り付け先の本文の左の端の近く (画面の座標)。狭い画面 (VM は 1024x768) では、画面の中央に出る下書きが本文の真ん中に重なり、
 * クリックが下書きに落ちるので、左の端に寄せた窓 (launchPasteTarget) の、下書きの届かない所を返す
 */
export function pasteTargetPoint() {
	return jxa(
		`
	const area = se.processes.byName(args.name).windows[0].scrollAreas[0];
	const [x, y] = area.position();
	const [, h] = area.size();
	return { x: x + 20, y: y + h / 2 };
`,
		{ name: PASTE_TARGET }
	);
}

/** 貼り付け先の本文を全部選んでから貼り付ける (本文がクリップボードの中身に置き換わる) */
async function pasteIntoTarget() {
	await keystroke('a', ['command down']);
	await keystroke('v', ['command down']);
}

/** 貼り付け先に貼り付けて (`pasteIntoTarget`)、本文が `expected` になるまで待つ */
export async function expectPasted(expected, label = '貼り付け先の本文') {
	// 前面に戻ったばかりの貼り付け先には、キーが届かないことがある。何度貼り付けても同じ中身になるので、貼り付け直す
	for (let left = 4; ; left--) {
		await pasteIntoTarget();
		try {
			await waitFor(pasteTargetText, (text) => text === expected, { label, timeout: 2500 });
			return;
		} catch (error) {
			if (left === 0) throw error;
		}
	}
}
