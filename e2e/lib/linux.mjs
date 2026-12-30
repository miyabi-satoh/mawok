// Linux の確認 (`just linux-check-vm`) で使う、Hyprland・GNOME の上で Mawok を動かして読む道具。
//
// キーは ydotool (uinput)、トレイは D-Bus (dbusmenu)、
// クリップボードは wl-clipboard で扱う。窓とフォーカス・ホットキーの割り当てはデスクトップごとに違うので、
// linux-hyprland.mjs (hyprctl) と linux-gnome.mjs (GNOME 拡張と gsettings) に分けてある。入れ方は e2e/README.md「Linux の確認」
import { execFile, spawn } from 'node:child_process';
import { appendFileSync, mkdirSync } from 'node:fs';
import fs from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';
import { DRAFT_TITLE, PROFILE, PROFILE_ENV, PROFILE_IDENTIFIER } from './app-conf.mjs';
import {
	createFailureRecorder,
	errorText,
	failureCapture,
	recordFailure
} from './failure-record.mjs';
import {
	changeAndWaitReload,
	fileExists,
	markLog,
	readLogSince,
	recordPath,
	waitLog as waitFileLog,
	writeJsonAtomic
} from './files.mjs';
import * as gnome from './linux-gnome.mjs';
import * as hyprland from './linux-hyprland.mjs';
import {
	isMawokRunning,
	mawokPids,
	PROCESS_NAME,
	spawnDetached,
	waitMawokExited,
	XDG_CONFIG_HOME,
	XDG_DATA_HOME
} from './posix.mjs';
import { writeSettings } from './settings-files.mjs';
import { sleep, waitFor } from './wait.mjs';

const execFileAsync = promisify(execFile);

/** 回す Mawok。ビルドはせず、入れてある版で回す */
export const APP_PATH = '/usr/bin/mawok';
/** プロファイルを分けた Mawok の設定のフォルダー */
export const CONFIG_DIR = path.join(XDG_CONFIG_HOME, PROFILE_IDENTIFIER);
const DATA_DIR = path.join(XDG_DATA_HOME, PROFILE_IDENTIFIER);
export const LOG_PATH = path.join(DATA_DIR, 'logs', 'Mawok.log');
/** ログイン時の起動の .desktop。名前はアプリ名で、プロファイルでは分かれない (docs/platform.md「プロファイル」) */
export const AUTOSTART_FILE = path.join(XDG_CONFIG_HOME, 'autostart', 'Mawok.desktop');
// portal は、名乗ったアプリ ID の .desktop が無いと登録を断る (`App info not found`)。常用の版はパッケージが入れるが、
// プロファイルを分けた ID には無いので、回している間だけ置く。アプリの一覧からの起動 (launchFromAppList) もこれを使う
const DESKTOP_ID = PROFILE_IDENTIFIER;
export const DESKTOP_FILE = path.join(XDG_DATA_HOME, 'applications', `${DESKTOP_ID}.desktop`);
/** パッケージが入れる .desktop (packaging/linux/com.amiiby.mawok.desktop) */
const PACKAGED_DESKTOP_FILE = path.resolve(
	import.meta.dirname,
	'..',
	'..',
	'packaging',
	'linux',
	'com.amiiby.mawok.desktop'
);

const BACKUP_DIR = recordPath('.linux-backup');
/** 落ちた時点の記録の置き場と、入口が各テストファイルの `node` に渡す引数 */
export const { dir: FAILURE_DIR, args: FAILURE_CAPTURE_ARGS } = failureCapture('linux');

const YDOTOOL_SOCKET =
	process.env.YDOTOOL_SOCKET ?? `/run/user/${process.getuid()}/.ydotool_socket`;

/** Linux の入力のキーコード (linux/input-event-codes.h) */
export const KEY = {
	esc: 1,
	enter: 28,
	ctrl: 29,
	comma: 51,
	shift: 42,
	alt: 56,
	space: 57,
	a: 30,
	l: 38,
	m: 50,
	o: 24,
	s: 31,
	semicolon: 39,
	digit0: 11,
	f8: 66,
	up: 103,
	pageUp: 104,
	end: 107,
	pageDown: 109
};

// ── 環境 ──

/** 回しているデスクトップの扱い (linux-hyprland.mjs・linux-gnome.mjs)。ensureSessionEnv で決まる */
let desktop;

/**
 * 回しているデスクトップを見分け、その扱いを選ぶ。エージェントや ssh から回すと、Wayland などの環境変数が無いことがあるので、
 * ログインした画面のものを足す。どちらでもなければ投げる
 */
export async function ensureSessionEnv() {
	if (desktop) return desktop;
	const runtime = process.env.XDG_RUNTIME_DIR ?? `/run/user/${process.getuid()}`;
	process.env.XDG_RUNTIME_DIR = runtime;
	await importSessionEnv();
	for (const candidate of [hyprland, gnome]) {
		if (await candidate.detect(runtime)) {
			desktop = candidate;
			break;
		}
	}
	if (!desktop) throw new Error('Hyprland か GNOME の上で回してください (どちらも動いていません)');
	process.env.YDOTOOL_SOCKET = YDOTOOL_SOCKET;
	return desktop;
}

// ログインした画面のセッションが systemd に渡している環境変数のうち、Mawok が要るもの。DISPLAY が無いと、
// data-control の無いデスクトップ (GNOME) で arboard が X11 (Xwayland) のクリップボードに切り替えられず、コピーが失敗する
const SESSION_ENV = [
	'WAYLAND_DISPLAY',
	'DISPLAY',
	'XAUTHORITY',
	'XDG_CURRENT_DESKTOP',
	'XDG_SESSION_TYPE',
	'DBUS_SESSION_BUS_ADDRESS',
	// Xorg のセッションで、GPUI が XIM で日本語入力 (IBus) につなぐ先
	'XMODIFIERS'
];

/** ssh などから回すときに、無い環境変数をセッションのものから足す */
async function importSessionEnv() {
	const { stdout } = await execFileAsync('systemctl', ['--user', 'show-environment']).catch(() => ({
		stdout: ''
	}));
	const session = new Map(
		stdout
			.split('\n')
			.filter((line) => line.indexOf('=') > 0)
			.map((line) => [line.slice(0, line.indexOf('=')), line.slice(line.indexOf('=') + 1)])
	);
	// systemd のユーザーの環境は、ログインし直しても前のセッションの値が残る。Xorg のセッションでは Wayland の値を足さない
	const x11 = (process.env.XDG_SESSION_TYPE ?? session.get('XDG_SESSION_TYPE')) === 'x11';
	for (const [name, value] of session) {
		if (x11 && name === 'WAYLAND_DISPLAY') continue;
		if (SESSION_ENV.includes(name) && !process.env[name]) process.env[name] = value;
	}
}

/** 回しているデスクトップの名前 (`hyprland`・`gnome`) */
export function desktopName() {
	return desktop?.name;
}

/** 回す前に、要る道具と状態を確かめる。足りなければ、直し方を書いて投げる */
export async function preflight() {
	await ensureSessionEnv();
	const missing = [];
	for (const [command, how] of [
		['ydotool', 'ydotool のパッケージを入れる'],
		onX11()
			? ['xclip', 'xclip のパッケージを入れる']
			: ['wl-paste', 'wl-clipboard のパッケージを入れる'],
		['busctl', 'systemd に含まれる'],
		['gtk-launch', 'Arch は gtk3、Ubuntu は libgtk-3-bin のパッケージ'],
		...desktop.tools
	]) {
		if (!(await which(command))) missing.push(`${command} (${how})`);
	}
	if (!(await fileExists(APP_PATH))) missing.push(`${APP_PATH} (常用の Mawok を入れる)`);
	if (missing.length > 0) throw new Error(`道具が足りません: ${missing.join('、')}`);
	if (!(await fileExists(YDOTOOL_SOCKET))) {
		throw new Error(
			`ydotoold が動いていません (${YDOTOOL_SOCKET} がありません)。別の端末で ` +
				`sudo ydotoold --socket-path=${YDOTOOL_SOCKET} --socket-own=$(id -u):$(id -g) を動かしてください`
		);
	}
	await desktop.preflight({ ydotool });
}

/** PATH から実行ファイルを探す (`which` が入っていない環境があるので自分で探す)。無ければ null */
async function which(command) {
	for (const dir of (process.env.PATH ?? '').split(path.delimiter)) {
		const file = path.join(dir, command);
		if (
			await fs.access(file, fs.constants.X_OK).then(
				() => true,
				() => false
			)
		)
			return file;
	}
	return null;
}

// ── 窓とフォーカス・ホットキーの割り当て (デスクトップごと) ──

/** Mawok の窓 (見えているもの)。`title` で絞れる */
export async function mawokWindows(title) {
	return (await desktop.windows()).filter(
		(w) => w.app === 'mawok' && (title === undefined || w.title === title)
	);
}

/** フォーカスのある窓 (`{ app, title }`)。無ければ null */
export function activeWindow() {
	return desktop.activeWindow();
}

/**
 * デスクトップの portal に GlobalShortcuts があるか (GNOME 47 までは無い)。Mawok のログの「登録できなかった」は、
 * portal が無いときにも登録が失敗したときにも出るので、こちらで見分ける
 */
export async function hasGlobalShortcutsPortal() {
	return (
		await busctl([
			'introspect',
			'org.freedesktop.portal.Desktop',
			'/org/freedesktop/portal/desktop'
		])
	).includes('org.freedesktop.portal.GlobalShortcuts');
}

/** portal に登録できたホットキーがデスクトップの一覧にあるか。読めないデスクトップでは null */
export function portalShortcutRegistered() {
	return desktop.portalShortcutRegistered();
}

/** 押すと下書きを出し入れするキーの組み合わせ (bindHotkey で決まる) */
let hotkeyChord = ['ctrl', 'shift', 'space'];

/** ホットキーを、確かめる道に向ける。`portal` は portal の登録へ、`app` は X11 での Mawok の登録へ、`toggle` は `mawok --toggle` へ */
export async function bindHotkey(mode) {
	hotkeyChord = await desktop.bindHotkey(mode, APP_PATH);
}

export function unbindHotkey() {
	return desktop.unbindHotkey();
}

// ── 日本語入力 ──

/** 日本語入力 (GNOME は IBus の Mozc、Hyprland は fcitx5 の Mozc) を使えるようにする。使えなければ、理由を返す */
export function prepareIme() {
	return desktop.prepareIme();
}

/** 日本語入力を入れる (`true`)・切る (`false`)。替わるまで待つ */
export function setIme(on) {
	return desktop.setIme(on);
}

/** (GNOME の Xorg) 日本語入力を英語のロケールで起動し直す。アプリはこの後に起動し直す */
export function restartImeInEnglish() {
	return desktop.restartImeInEnglish();
}

/** (GNOME の Xorg) 日本語入力が英語のロケールで動いているか */
export function imeIsEnglish() {
	return desktop.imeIsEnglish();
}

/** prepareIme が始めたものを片付ける */
export function endIme() {
	return desktop.endIme();
}

/** 日本語入力で変換している間に、デスクトップのキーの割り当て (ホットキー) が効くか */
export function hotkeyWorksWhileComposing() {
	return desktop.hotkeyWorksWhileComposing();
}

// ── キーボードの配列 ──

/**
 * キーボードの配列を替え (`jp` など。xkb の配列の名前。ydotool の仮想の装置にも効く)、戻す関数を返す。
 * 中断されても、restoreUserState がデスクトップの控えから戻す
 */
export function setKeyboardLayout(layout) {
	return desktop.setKeyboardLayout(layout);
}

// ── ydotool ──

/** 画面の座標 (GNOME は拡張の返す frame と同じ論理の座標) を左クリックする */
export async function clickPosition(x, y) {
	await movePointer(x, y);
	await ydotool(['click', '0xC0']);
}

/**
 * ポインターを画面の座標へ動かし、押せる状態になるまで待つ。ydotool の絶対の移動は左上の隅を通るので、GNOME のホットコーナーが
 * 効いていると、アクティビティの画面が開いてクリックを吸う (ubuntu-2604。ホットコーナーを切った直後でも、反映の前だと開く)。
 * 開いていたら閉じて、動かし直す
 */
async function movePointer(x, y) {
	await desktop.preparePointer?.();
	for (let attempt = 1; ; attempt++) {
		await ydotool(['mousemove', '--absolute', '-x', String(x), '-y', String(y)]);
		// 動かした直後に押すと、GNOME のタイトルバーの閉じるボタンが押しを取らなかった (ubuntu-2604。間を置くと閉じる)
		await sleep(500);
		if (!(await desktop.closeOverview?.())) return;
		console.warn(
			`[linux-check] ポインターを (${x}, ${y}) へ動かすと、アクティビティの画面が開いていたので閉じました`
		);
		if (attempt === 3) throw new Error('ポインターを動かすたびに、アクティビティの画面が開きます');
	}
}

/** 左ボタンを押したまま、(x, y) から (dx, dy) だけ少しずつ動かして離す (窓のタイトルバーのドラッグ) */
export async function dragPosition(x, y, dx, dy) {
	await movePointer(x, y);
	await ydotool(['click', '0x40']);
	await sleep(300);
	const steps = 10;
	// ydotool は整数しか受けないので、端数は次の歩に回す
	for (let i = 1; i <= steps; i++) {
		const stepX = Math.round((dx * i) / steps) - Math.round((dx * (i - 1)) / steps);
		const stepY = Math.round((dy * i) / steps) - Math.round((dy * (i - 1)) / steps);
		await ydotool(['mousemove', '-x', String(stepX), '-y', String(stepY)]);
		await sleep(50);
	}
	await sleep(300);
	await ydotool(['click', '0x80']);
}

export function ydotool(args) {
	return execFileAsync('ydotool', args, { env: { ...process.env, YDOTOOL_SOCKET } });
}

/** キーを押して離す。`codes` は同時に押す組み合わせ (押した逆の順に離す) */
export async function pressKeys(...codes) {
	const down = codes.map((code) => `${code}:1`);
	const up = [...codes].reverse().map((code) => `${code}:0`);
	await ydotool(['key', '--key-delay', '30', ...down, ...up]);
}

export async function pressHotkey() {
	await pressKeys(...hotkeyChord.map((name) => KEY[name]));
}

/** ASCII の文字を打つ */
export async function typeText(text) {
	await ydotool(['type', '--key-delay', '20', text]);
}

// ── クリップボード ──

// Xorg のセッション (X11 の確認) では wl-clipboard が使えないので、クリップボードは xclip で読み書きする
const onX11 = () => !process.env.WAYLAND_DISPLAY;
const XCLIP = ['-selection', 'clipboard'];

export async function clipboardText() {
	try {
		if (onX11())
			return (await execFileAsync('xclip', [...XCLIP, '-o', '-t', 'UTF8_STRING'])).stdout;
		return (await execFileAsync('wl-paste', ['-n', '-t', 'text/plain;charset=utf-8'])).stdout;
	} catch {
		return null;
	}
}

export async function clipboardTypes() {
	try {
		if (onX11()) {
			return (await execFileAsync('xclip', [...XCLIP, '-o', '-t', 'TARGETS'])).stdout
				.trim()
				.split('\n');
		}
		return (await execFileAsync('wl-paste', ['--list-types'])).stdout.trim().split('\n');
	} catch {
		return [];
	}
}

/** クリップボードに置く。`type` を省けば文字として置く */
export async function setClipboard(data, type) {
	const [command, args] = onX11()
		? ['xclip', [...XCLIP, '-i', ...(type ? ['-t', type] : [])]]
		: ['wl-copy', type ? ['-t', type] : []];
	await feedClipboard(command, args, data);
}

/**
 * クリップボードに置くコマンドに `data` を渡し、終わるまで待つ。wl-copy は中身を配るために裏で残るので、標準出力も
 * 標準エラーも渡さない (渡すと、裏の wl-copy が握ったままになり、ssh で回す linux-check-vm が閉じずに止まる)
 */
export async function feedClipboard(command, args, data) {
	await new Promise((resolve, reject) => {
		const child = spawn(command, args, {
			stdio: ['pipe', 'ignore', 'ignore']
		});
		child.once('error', reject);
		child.once('exit', (code) =>
			code === 0 ? resolve() : reject(new Error(`${command}: ${code}`))
		);
		child.stdin.end(data);
	});
}

/**
 * 利用者のクリップボードを控える。テストは文字をコピーするので、画像など文字でないものも、1つの形式で取っておく
 * (文字があれば文字を選ぶ)。空なら null、中身はあるのに読めなければ undefined (戻すときに触らない)
 */
async function holdClipboard() {
	const types = (await clipboardTypes()).filter(Boolean);
	const type =
		types.find((t) => t === 'text/plain;charset=utf-8') ??
		types.find((t) => t.startsWith('text/plain')) ??
		types.find((t) => t === 'UTF8_STRING' || t === 'STRING') ??
		types[0];
	if (!type) return null;
	try {
		const [command, args] = onX11()
			? ['xclip', [...XCLIP, '-o', '-t', type]]
			: ['wl-paste', ['-n', '-t', type]];
		const { stdout } = await execFileAsync(command, args, {
			encoding: 'buffer',
			maxBuffer: Infinity
		});
		return { type, data: stdout.toString('base64') };
	} catch (error) {
		console.warn(`[linux-check] クリップボードを控えられませんでした: ${error.message}`);
		return undefined;
	}
}

/** 控えたクリップボードに戻す。控えが空なら、テストがコピーした文字を残さないよう空にする */
async function restoreClipboard(held) {
	if (held === undefined) return;
	if (held === null) {
		if (onX11()) await setClipboard('');
		// data-control の無い GNOME では、wl-copy は窓を出してフォーカスを待つので、テストが落ちて画面が乱れていると戻らない
		// (ubuntu-2604 で、linux-check-vm が VM の時間切れまで止まった)。待ちきれなければ諦める
		else await execFileAsync('wl-copy', ['--clear'], { timeout: 10_000 });
		return;
	}
	await setClipboard(Buffer.from(held.data, 'base64'), held.type);
}

// ── トレイ (StatusNotifierItem と dbusmenu) ──

async function busctl(args) {
	// `--` の後は引数として読ませる (GetLayout の -1 をオプションと読まれないよう)
	return (await execFileAsync('busctl', ['--user', '--json=short', '--', ...args])).stdout;
}

/** 動いている Mawok (プロファイルを分けたもの) のトレイのアイコンの、D-Bus の名前とメニューのパス */
export async function trayItem() {
	const pids = await mawokPids();
	const items = JSON.parse(
		await busctl([
			'get-property',
			'org.kde.StatusNotifierWatcher',
			'/StatusNotifierWatcher',
			'org.kde.StatusNotifierWatcher',
			'RegisteredStatusNotifierItems'
		])
	).data;
	for (const item of items) {
		// `<バス名>/<パス>` (Hyprland のパネル) と `<バス名>@<パス>` (GNOME の AppIndicator の拡張) がある
		const split = item.search(/[@/]/);
		const [bus, object] =
			split < 0
				? [item, '/StatusNotifierItem']
				: [item.slice(0, split), item.slice(item[split] === '@' ? split + 1 : split)];
		const pid = await busctl([
			'call',
			'org.freedesktop.DBus',
			'/org/freedesktop/DBus',
			'org.freedesktop.DBus',
			'GetConnectionUnixProcessID',
			's',
			bus
		])
			.then((out) => JSON.parse(out).data[0])
			.catch(() => null);
		if (!pids.includes(pid)) continue;
		const menu = JSON.parse(
			await busctl(['get-property', bus, object, 'org.kde.StatusNotifierItem', 'Menu'])
		).data;
		return { bus, object, menu };
	}
	return null;
}

/** トレイのメニューの項目。区切りは `label: null` */
export async function trayMenu() {
	const item = await trayItem();
	if (!item) throw new Error('Mawok のトレイのアイコンが見つかりません');
	const layout = JSON.parse(
		await busctl([
			'call',
			item.bus,
			item.menu,
			'com.canonical.dbusmenu',
			'GetLayout',
			'iias',
			'0',
			'-1',
			'3',
			'label',
			'type',
			'enabled'
		])
	).data[1];
	// (id, { 項目 }, [子]) の入れ子。子は variant に包まれている
	return layout[2].map(({ data: [id, props] }) => ({
		id,
		label: props.type?.data === 'separator' ? null : (props.label?.data ?? null),
		enabled: props.enabled?.data ?? true
	}));
}

/** トレイのメニューの項目を、名前で押す */
export async function pressTrayItem(label) {
	const item = await trayItem();
	const entry = (await trayMenu()).find((e) => e.label === label);
	if (!entry) throw new Error(`トレイのメニューに「${label}」がありません`);
	await busctl([
		'call',
		item.bus,
		item.menu,
		'com.canonical.dbusmenu',
		'Event',
		'isvu',
		String(entry.id),
		'clicked',
		's',
		'',
		'0'
	]);
}

// ── Mawok のプロセス ──

export { isMawokRunning, mawokPids, waitMawokExited };

/** Mawok が動いていれば終了し、終わるまで待つ */
export async function quitMawok() {
	if (!(await isMawokRunning())) return;
	await execFileAsync('pkill', ['-x', PROCESS_NAME]).catch(() => {});
	await waitMawokExited('Mawok の終了', 10_000);
}

// ── 利用者の状態の控え ──

/**
 * 常用の Mawok を終了し、ログイン時の起動の .desktop とクリップボードの文字を控える。回している間は、
 * ログイン時の起動の .desktop を外し (テストの Mawok が書き換えるため)、portal に名乗るための .desktop を置く。
 * 前に中断されて控えが残っていれば、先にそれを戻す
 */
export async function holdUserState() {
	if (await fileExists(BACKUP_DIR)) {
		console.warn('[linux-check] 前に中断された控えが残っていたので、先に戻します');
		await restoreUserState();
	}
	await fs.mkdir(BACKUP_DIR, { recursive: true });
	// Linux ではコピーしたアプリがクリップボードの中身を配るので、常用の Mawok でコピーしたものは、止める前に取る
	const clipboard = await holdClipboard();
	await quitMawok();
	const autostart = await fs.readFile(AUTOSTART_FILE, 'utf8').catch(() => null);
	const held = await desktop.hold();
	await writeJsonAtomic(path.join(BACKUP_DIR, 'state.json'), {
		autostart,
		clipboard,
		desktop: held
	});
	await fs.rm(AUTOSTART_FILE, { force: true });
	await fs.mkdir(path.dirname(DESKTOP_FILE), { recursive: true });
	await fs.writeFile(DESKTOP_FILE, await testDesktopEntry());
}

/**
 * 回している間に置く .desktop。パッケージが入れるものを写し、名前にプロファイルを添え、アプリの一覧に並ばないよう隠す。
 * `Exec` は、`mawok` が PATH で回す版を指すときはそのまま (パッケージと同じく PATH で探させる)、違えば回す版を指す
 */
async function testDesktopEntry() {
	const packaged = await fs.readFile(PACKAGED_DESKTOP_FILE, 'utf8');
	const exec = (await which(PROCESS_NAME)) === APP_PATH ? PROCESS_NAME : APP_PATH;
	return `${packaged
		.replace(/^Name=.*$/m, `Name=Mawok (${PROFILE})`)
		.replace(/^Exec=.*$/m, `Exec=${exec}`)
		.trimEnd()}\nNoDisplay=true\n`;
}

/**
 * 控えた状態に戻す。控えたときに動いていても、常用の Mawok は起動し直さない
 * (ほかの確かめが動いている間に起動すると、ウィンドウのフォーカスを奪うため。利用者が要るときに起動する)。
 * 控えがあれば true、無ければ false を返す
 */
export async function restoreUserState() {
	if (!(await fileExists(BACKUP_DIR))) return false;
	await quitMawok();
	await fs.rm(DESKTOP_FILE, { force: true });
	const stateFile = path.join(BACKUP_DIR, 'state.json');
	const state = await fs.readFile(stateFile, 'utf8').then(JSON.parse, () => null);
	await desktop
		.restore(state?.desktop)
		.catch((error) =>
			console.warn(`[linux-check] ホットキーの割り当てを戻せませんでした: ${error.message}`)
		);
	if (state) {
		if (state.autostart === null) await fs.rm(AUTOSTART_FILE, { force: true });
		else {
			await fs.mkdir(path.dirname(AUTOSTART_FILE), { recursive: true });
			await fs.writeFile(AUTOSTART_FILE, state.autostart);
		}
		await restoreClipboard(state.clipboard).catch((error) =>
			console.warn(`[linux-check] クリップボードを戻せませんでした: ${error.message}`)
		);
	}
	await fs.rm(BACKUP_DIR, { recursive: true, force: true });
	return true;
}

/** 設定を書き、Mawok を起動する */
export async function launchApp(settings = {}) {
	await quitMawok();
	await writeTestSettings(settings);
	const mark = markLog(LOG_PATH);
	launchDirect();
	await waitStarted(mark);
	return { mark };
}

/** アプリを直接起動する。起動を待たずに返す */
export function launchDirect(args = []) {
	const child = spawnDetached(APP_PATH, args, {
		env: { ...process.env, [PROFILE_ENV]: PROFILE }
	});
	child.once('exit', (_code, signal) => {
		if (!CRASH_SIGNALS.includes(signal)) return;
		mkdirSync(FAILURE_DIR, { recursive: true });
		appendFileSync(CRASH_LOG, `${new Date().toISOString()} ${signal} (pid ${child.pid})\n`);
	});
}

/** 止めるときに送る合図 (SIGTERM・SIGKILL) を除いた、落ちたときの合図 */
const CRASH_SIGNALS = ['SIGABRT', 'SIGBUS', 'SIGFPE', 'SIGILL', 'SIGSEGV', 'SIGSYS', 'SIGTRAP'];
/** 直接起動した Mawok が落ちるたびに1行を書く記録。テストのファイルごとに別のプロセスなので、ファイルで入口に渡す */
const CRASH_LOG = path.join(FAILURE_DIR, 'crashes.txt');

/**
 * `since` から後に Mawok が落ちたことを示す行の数。デスクトップが起動したもの (アプリの一覧・割り当てたキー) の終わり方は
 * ここから見えないので、アプリのログの panic の行 (crates/app/src/logging.rs の record_panics) でも数える
 */
export async function countCrashes(since) {
	const logDir = path.dirname(LOG_PATH);
	const names = await orIfMissing(fs.readdir(logDir), []);
	const logs = names.filter((name) => /^Mawok.*\.log$/.test(name));
	const [crashes, ...texts] = await Promise.all(
		[CRASH_LOG, ...logs.map((name) => path.join(logDir, name))].map((file) =>
			orIfMissing(fs.readFile(file, 'utf8'), '')
		)
	);
	const lines = [
		...crashes.split('\n'),
		...texts.flatMap((text) => text.split('\n').filter((line) => line.includes('panicked at ')))
	];
	// どの行も UTC の時刻で始まる
	return lines.filter((line) => Date.parse(line.split(' ')[0]) >= since.getTime()).length;
}

/** ファイルかフォルダーが無いときだけ `fallback` にする */
function orIfMissing(reading, fallback) {
	return reading.catch((error) => {
		if (error.code === 'ENOENT') return fallback;
		throw error;
	});
}

/**
 * テストの設定を書く。`settings` は camelCase の名前で書いた設定で、置き場をそっくり置き換える (settings-files.mjs)。
 * ログイン時の起動は、指定しなければオフ (利用者の .desktop を書き換えないため)。設定があるので、初めての起動の扱いにはならない
 */
export function writeTestSettings(settings = {}) {
	return writeSettings(CONFIG_DIR, { autostart: false, language: 'ja', ...settings });
}

/** 動いている Mawok の設定を書き換え、読み直したログが出るまで待つ。今と違う設定を渡すこと */
export async function changeTestSettings(settings = {}) {
	await changeAndWaitReload(LOG_PATH, () => writeTestSettings(settings), { interval: 200 });
}

/**
 * `mark` の後に起動した Mawok が、portal への登録を終え、下書きの画面を読み込むまで待つ。GNOME は初めてのアプリ ID に
 * 確かめの画面を出し、出たままだとフォーカスを取ってほかのテストを乱すので、出ていれば足すほうを押す
 */
export async function waitStarted(mark) {
	await waitFor(
		() => readLogSince(LOG_PATH, mark),
		(log) => /Mawok \S+ started/.test(log),
		{ timeout: 15_000, interval: 200, label: 'Mawok の起動' }
	);
	if (!process.env.WAYLAND_DISPLAY) return;
	// portal への登録の結果 (できた・できなかった) が出るまで待つ
	await waitFor(
		async () => {
			if (readLogSince(LOG_PATH, mark).includes('with the desktop portal')) return true;
			await desktop.approvePortalShortcut();
			return false;
		},
		Boolean,
		{ timeout: 20_000, interval: 500, label: 'portal への登録の結果' }
	);
}

// ── アプリの一覧からの起動と、ログアウトでの終了 ──

/**
 * アプリの一覧で Mawok を選んだときと同じ道で、回している間に置いた .desktop から起動する。デスクトップごとの道は
 * linux-hyprland.mjs・linux-gnome.mjs の launchDesktopEntry。起動を待たずに返す
 */
export function launchFromAppList() {
	return desktop.launchDesktopEntry(DESKTOP_ID, { ...process.env, [PROFILE_ENV]: PROFILE });
}

/** プロセスの環境変数 */
export async function processEnv(pid) {
	const raw = await fs.readFile(`/proc/${pid}/environ`, 'utf8');
	return Object.fromEntries(
		raw
			.split('\0')
			.filter(Boolean)
			.map((entry) => {
				const eq = entry.indexOf('=');
				return [entry.slice(0, eq), entry.slice(eq + 1)];
			})
	);
}

/** プロセスが入っている cgroup (systemd のユニット) の、`/user.slice/…/app-….scope` の形のパス */
export async function processCgroup(pid) {
	const raw = await fs.readFile(`/proc/${pid}/cgroup`, 'utf8');
	return raw.trim().split('\n').at(-1).split(':').at(-1);
}

/**
 * ログアウトのときと同じく、プロセスの入っている systemd のユニットを止める。GNOME (gnome-session) と uwsm は、
 * ログアウトでアプリの scope をこうして止め、systemd が SIGTERM を送る
 */
export async function stopUnitOf(pid) {
	const unit = path.basename(await processCgroup(pid));
	await execFileAsync('systemctl', ['--user', 'stop', unit]);
	return unit;
}

/** 起動してからのログ */
export function logSince(mark) {
	return readLogSince(LOG_PATH, mark);
}

/** ログに `text` が出るまで待つ */
export function waitLog(mark, text, label = `ログの「${text}」`) {
	return waitFileLog(LOG_PATH, mark, text, { timeout: 10_000, interval: 200, label });
}

/** `app` のアプリ (`mawok` か、launchOtherWindow の `app`) の窓にフォーカスが移るまで待つ */
export function waitActiveApp(app, label) {
	return waitFor(activeWindow, (w) => w?.app === app, { label });
}

/** `activeWindow` の窓がテキストウィンドウか */
export const isDraftWindow = (w) => w?.app === 'mawok' && w?.title === DRAFT_TITLE;

/** テキストウィンドウにフォーカスが移るまで待つ */
export function waitDraftFocused(label) {
	return waitFor(activeWindow, isDraftWindow, { label });
}

/** 下書きの窓が見えているか (デスクトップの窓の一覧で) */
export async function isDraftVisible() {
	return (await mawokWindows(DRAFT_TITLE)).length > 0;
}

export function waitDraftVisible(visible, label) {
	if (visible) traceDesktop();
	return waitFor(isDraftVisible, (v) => v === visible, {
		timeout: 5_000,
		label: label ?? (visible ? '下書きの窓が出る' : '下書きの窓が隠れる')
	});
}

/** 出す操作をした後、テキストウィンドウが出て、フォーカスが入るまで待つ。ラベルは、出るのと、フォーカスが入るのを待つときのもの */
export async function waitDraftShown(
	label = 'テキストウィンドウを出す',
	focusLabel = `${label}とフォーカスが入る`
) {
	await waitDraftVisible(true, label);
	await waitDraftFocused(focusLabel);
}

/** `mawok --toggle` でテキストウィンドウを出し、フォーカスが入るまで待つ。ラベルは `waitDraftShown` と同じ */
export async function showDraft(label, focusLabel) {
	launchDirect(['--toggle']);
	await waitDraftShown(label, focusLabel);
}

const TRACE_MS = 3000;

/** 最後にテキストウィンドウが出るのを待ち始めてから `TRACE_MS` の間の、窓とフォーカスの移り変わり (変わった時刻と状態) */
let desktopTrace = [];

/**
 * 窓とフォーカスの状態を、`TRACE_MS` の間、変わるたびに `desktopTrace` に残す (待たずに返る)。
 * 出した直後にフォーカスが外れると、窓は自分で隠れ、落ちた時点の一覧からは、フォーカスの行き先が分からない
 */
function traceDesktop() {
	const trace = [];
	desktopTrace = trace;
	const deadline = Date.now() + TRACE_MS;
	let last;
	const read = async () => {
		const state = await desktop.state().catch((failure) => ({ stateError: failure.message }));
		const text = JSON.stringify(state);
		if (text !== last) trace.push({ at: new Date().toISOString(), ...state });
		last = text;
		// 次に出すのを待ち始めたら、そちらに任せる。待ちの時間の集計 (wait.mjs の sleep) に入れず、終わりも引き止めない
		if (desktopTrace === trace && Date.now() < deadline) setTimeout(read, 100).unref();
	};
	void read();
}

/** 前面のテキストウィンドウを Ctrl+Enter でコピーして隠し、クリップボードが `expected` になるまで待つ */
export async function copyAndHide(
	expected,
	label = '入力欄の中身',
	hideLabel = 'コピーして隠れる'
) {
	await pressKeys(KEY.ctrl, KEY.enter);
	await waitDraftVisible(false, hideLabel);
	await waitFor(clipboardText, (text) => text === expected, { label });
}

// ── ほかの窓 ──

/**
 * 下書きを隠した後にフォーカスが戻る先として、ほかのアプリの窓を1つ開いて前面にする。返すものの `app` は
 * activeWindow の `app` と比べる名前、`focus` で前面に戻し、`close` で閉じる
 */
export function launchOtherWindow() {
	return desktop.launchOtherWindow();
}

// ── 落ちたときの記録 ──

/** 落ちた時点の画面と、エラーの文・Mawok のプロセス・窓の一覧とフォーカスを `FAILURE_DIR` に置き、置いた先を返す。どれも投げない */
function captureFailure(name, { error } = {}) {
	return recordFailure({
		dir: FAILURE_DIR,
		name,
		tag: 'linux-check',
		screenshot: (file) => desktop.screenshot(file),
		state: async () => ({
			error: errorText(error),
			mawokPids: await mawokPids().catch((failure) => ({ error: failure.message })),
			// 後のテストの行が続くので、その時点の終わりの行を残す
			mawokLog: await fs.readFile(LOG_PATH, 'utf8').then(
				(log) => log.trimEnd().split('\n').slice(-60),
				(failure) => [failure.message]
			),
			desktopTrace,
			...(await desktop.state().catch((failure) => ({ stateError: failure.message })))
		})
	});
}

export const { recordError, recordBeforeCleanup } = createFailureRecorder(captureFailure);
