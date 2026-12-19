// linux.mjs の、GNOME (Wayland) での窓・フォーカス・ホットキーの割り当ての扱い。
// 窓とフォーカスは vm-checks の GNOME 拡張から読む。
// portal のホットキーは、GNOME 48 以降が確かめの画面を出して自分でキーを付ける。`mawok --toggle` は、GNOME の
// キーボードのカスタムショートカット (gsettings) に割り当てて確かめる
import { execFile, spawn } from 'node:child_process';
import path from 'node:path';
import { promisify } from 'node:util';
import { PROFILE, PROFILE_ENV } from './app-conf.mjs';
import { waitFor } from './wait.mjs';

const execFileAsync = promisify(execFile);

// GNOME の確かめの画面 (portal のホットキーの「Add」) は、アクセシビリティ (AT-SPI。atspi.py) で押す
const ATSPI = path.join(import.meta.dirname, 'atspi.py');
const OTHER_APP = 'gnome-text-editor';
const MEDIA_KEYS = 'org.gnome.settings-daemon.plugins.media-keys';
const CUSTOM_PATH = '/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/mawok-e2e/';
const CUSTOM_SCHEMA = `${MEDIA_KEYS}.custom-keybinding:${CUSTOM_PATH}`;
// `mawok --toggle` に割り当てるキー。portal に付けた Ctrl+Shift+Space とぶつからないものにする
const TOGGLE_BINDING = '<Control><Alt>m';

async function atspi(...args) {
	return (await execFileAsync('python3', [ATSPI, ...args])).stdout;
}

/** 拡張の返す窓 (重なりの下から上の順)。`app` は WM_CLASS を小文字にしたもの (テキストエディターは OTHER_APP に揃える) */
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
	const json = JSON.parse(stdout).data[0];
	return JSON.parse(json).windows.map((w) => {
		const wmClass = String(w.wmClass).toLowerCase();
		return {
			app: /text-?editor/.test(wmClass) ? OTHER_APP : wmClass,
			title: w.title,
			frame: w.frame,
			showing: !w.minimized && w.onActiveWorkspace,
			active: w.focus
		};
	});
}

async function gsettings(...args) {
	return (await execFileAsync('gsettings', args)).stdout.trim();
}

/** GNOME Shell が動いていれば、そのセッションの環境変数を足して true を返す */
export async function detect(runtime) {
	const running = await execFileAsync('pgrep', [
		'-u',
		String(process.getuid()),
		'-x',
		'gnome-shell'
	]).then(
		() => true,
		() => false
	);
	if (!running) return false;
	// Xorg のセッション (X11 の確認) では Wayland につながない
	if (process.env.XDG_SESSION_TYPE !== 'x11') process.env.WAYLAND_DISPLAY ??= 'wayland-0';
	process.env.DBUS_SESSION_BUS_ADDRESS ??= `unix:path=${runtime}/bus`;
	return true;
}

export const name = 'gnome';
export const tools = [
	['python3', 'sudo apt install python3-gi gir1.2-atspi-2.0'],
	['gsettings', 'sudo apt install libglib2.0-bin'],
	['gdbus', 'sudo apt install libglib2.0-bin'],
	['systemd-run', 'systemd に含まれる']
];

export async function preflight() {
	await shellWindows().catch((error) => {
		throw new Error(`vm-checks の GNOME の拡張で窓を読めません: ${error.message}`);
	});
	// ログインの後にアクティビティの画面が開いたままだと、どの窓にもフォーカスが入らない (GNOME 46 の Xorg)。
	// ホットコーナーも先に切り、テストが始まるまでに反映させておく
	await preparePointer();
}

/** GNOME Shell のプロパティ (org.gnome.Shell の D-Bus。GNOME 46・50 で読み書きできる) */
async function shellProperty(method, ...args) {
	const { stdout } = await execFileAsync('gdbus', [
		'call',
		'--session',
		'--dest',
		'org.gnome.Shell',
		'--object-path',
		'/org/gnome/Shell',
		'--method',
		`org.freedesktop.DBus.Properties.${method}`,
		'org.gnome.Shell',
		...args
	]);
	return stdout.trim();
}

async function overviewActive() {
	return (await shellProperty('Get', 'OverviewActive')) === '(<true>,)';
}

/**
 * アクティビティの画面が開いていれば閉じ、閉じたことを読んで確かめる。閉じたら true。
 * OverviewActive の書き込みで閉じることは、GNOME 46 (Wayland・Xorg) と 50 で、開いた画面 (書き込み・Super キー) を閉じて確かめた
 */
export async function closeOverview() {
	if (!(await overviewActive())) return false;
	await shellProperty('Set', 'OverviewActive', '<false>');
	await waitFor(overviewActive, (active) => !active, { label: 'アクティビティの画面が閉じる' });
	return true;
}

/** 見えている窓。`app` は AT-SPI のアプリ名 (隠した窓は一覧から消える) */
export async function windows() {
	return (await shellWindows())
		.filter((w) => w.showing)
		.map((w) => ({ app: w.app, title: w.title, active: w.active, frame: w.frame }));
}

export async function activeWindow() {
	const active = (await windows()).find((w) => w.active);
	return active ? { app: active.app, title: active.title } : null;
}

/**
 * ydotool の `mousemove --absolute` は、左上へ寄せてから相対で動かすので、GNOME の既定のポインターの加速 (adaptive) が
 * 掛かると行き過ぎる (ubuntu-2604 で画面の中ほどを狙うと右端へ行った。ydotool の `mousemove --help` も加速を切るよう書いている)。
 * 加速を外して、相対の移動を座標のとおりにする。
 * VM の使い捨てのセッションでだけ流すので、戻さない
 */
export async function preparePointer() {
	await gsettings('set', 'org.gnome.desktop.peripherals.mouse', 'accel-profile', 'flat');
	// 左上へ寄せるときに、左上の隅のホットコーナーでアクティビティの画面が開き、窓からフォーカスが外れる
	await gsettings('set', 'org.gnome.desktop.interface', 'enable-hot-corners', 'false');
	await closeOverview();
}

/** GNOME の登録の一覧は外から読めないので、確かめない (null) */
export async function portalShortcutRegistered() {
	return null;
}

/**
 * GNOME 48 以降は、アプリが初めて portal に登録を頼むと「Add Keyboard Shortcuts」の確かめの画面を出す。出ていれば「Add」を押す。
 * 押せたら true
 */
export function approvePortalShortcut() {
	return atspi('press', 'Add').then(
		() => true,
		() => false
	);
}

/**
 * ホットキーを、確かめる道に向ける。`portal` は GNOME が付けたキー (Mawok が希望した Ctrl+Shift+Space) をそのまま使い、
 * `toggle` はカスタムショートカットで `mawok --toggle` を呼ぶ。押すキーの組み合わせ (linux.mjs の KEY の名前) を返す
 */
export async function bindHotkey(mode, appPath) {
	await unbindHotkey();
	if (mode === 'portal') return ['ctrl', 'shift', 'space'];
	await gsettings('set', CUSTOM_SCHEMA, 'name', 'Mawok (e2e)');
	await gsettings(
		'set',
		CUSTOM_SCHEMA,
		'command',
		`env ${PROFILE_ENV}=${PROFILE} ${appPath} --toggle`
	);
	await gsettings('set', CUSTOM_SCHEMA, 'binding', TOGGLE_BINDING);
	const list = parseList(await gsettings('get', MEDIA_KEYS, 'custom-keybindings'));
	await gsettings('set', MEDIA_KEYS, 'custom-keybindings', formatList([...list, CUSTOM_PATH]));
	return ['ctrl', 'alt', 'm'];
}

export async function unbindHotkey() {
	const list = parseList(await gsettings('get', MEDIA_KEYS, 'custom-keybindings'));
	if (list.includes(CUSTOM_PATH)) {
		await gsettings(
			'set',
			MEDIA_KEYS,
			'custom-keybindings',
			formatList(list.filter((p) => p !== CUSTOM_PATH))
		);
	}
	for (const key of ['name', 'command', 'binding']) await gsettings('reset', CUSTOM_SCHEMA, key);
}

/** `@as []`・`['/a/', '/b/']` を配列にする */
function parseList(text) {
	return [...text.matchAll(/'([^']*)'/g)].map((m) => m[1]);
}

function formatList(list) {
	return `[${list.map((p) => `'${p}'`).join(', ')}]`;
}

const INPUT_SOURCES = 'org.gnome.desktop.input-sources';

/**
 * キーボードの配列を替え、戻す関数を返す。GNOME (Wayland は mutter、Xorg は gnome-settings-daemon) が入力ソースの一覧の
 * 先頭を使う。替わったことは外から読めないので、使う側が打った文字で確かめる
 */
export async function setKeyboardLayout(layout) {
	const before = await gsettings('get', INPUT_SOURCES, 'sources');
	await gsettings('set', INPUT_SOURCES, 'sources', `[('xkb', '${layout}')]`);
	return () => gsettings('set', INPUT_SOURCES, 'sources', before);
}

/** カスタムショートカットの一覧と入力ソースの一覧を控える */
export async function hold() {
	return {
		customKeybindings: await gsettings('get', MEDIA_KEYS, 'custom-keybindings'),
		inputSources: await gsettings('get', INPUT_SOURCES, 'sources')
	};
}

export async function restore(held) {
	await unbindHotkey().catch(() => {});
	if (held?.customKeybindings) {
		await gsettings('set', MEDIA_KEYS, 'custom-keybindings', held.customKeybindings);
	}
	if (held?.inputSources) await gsettings('set', INPUT_SOURCES, 'sources', held.inputSources);
}

let launches = 0;

/**
 * アプリの一覧で選んだときと同じく、.desktop から起動する。GNOME Shell は、GLib の GDesktopAppInfo で .desktop を起動し、
 * 起動したプロセスを systemd の scope (`app-gnome-<ID>-<PID>.scope`) に入れる。外からは Shell に起動を頼めないので、
 * 同じ名前の scope の中で gtk-launch (同じ GDesktopAppInfo) を動かす。ログアウトでは、gnome-session がこの scope を止める
 */
export function launchDesktopEntry(desktopId, env) {
	launches += 1;
	spawn(
		'setsid',
		[
			'-f',
			'systemd-run',
			'--user',
			'--scope',
			'--quiet',
			'--slice=app.slice',
			`--unit=app-gnome-${desktopId}-e2e${process.pid}x${launches}.scope`,
			'gtk-launch',
			`${desktopId}.desktop`
		],
		{ stdio: 'ignore', detached: true, env }
	).unref();
}

/**
 * 下書きを隠した後にフォーカスが戻る先として、テキストエディターを開く。新しい窓は前面に出る。
 * GNOME の Wayland では外から窓を前に出せないので、`focus` は前面にあることを待つだけ
 * (下書きを隠すと前面はここへ戻るので、テストの間は前面のまま)
 */
export async function launchOtherWindow() {
	const child = spawn('gnome-text-editor', ['--new-window'], { stdio: 'ignore', detached: true });
	child.unref();
	await waitFor(activeWindow, (w) => w?.app === OTHER_APP, {
		timeout: 15_000,
		label: 'ほかの窓が開いて前面に出る'
	});
	return {
		app: OTHER_APP,
		async focus() {},
		async close() {
			await execFileAsync('pkill', ['-x', 'gnome-text-edit']).catch(() => {});
		}
	};
}

/** GNOME の Wayland では、画面を撮るには portal の確かめが要るので撮らない */
export async function screenshot() {
	throw new Error('GNOME の Wayland では、確かめなしに画面を撮れません');
}

export async function state() {
	return {
		overviewActive: await overviewActive().catch(() => null),
		windows: await shellWindows()
	};
}
