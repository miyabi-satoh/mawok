// linux.mjs の、GNOME (Wayland) での窓・フォーカス・ホットキーの割り当ての扱い。
// 窓とフォーカスは vm-checks の GNOME 拡張から読む。
// portal のホットキーは、GNOME 48 以降が確かめの画面を出して自分でキーを付ける。`mawok --toggle` は、GNOME の
// キーボードのカスタムショートカット (gsettings) に割り当てて確かめる
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';
import { PROFILE, PROFILE_ENV } from './app-conf.mjs';
import { isOwnProcessRunning, spawnDetached, XDG_CONFIG_HOME } from './posix.mjs';
import { sleep, waitFor } from './wait.mjs';

const execFileAsync = promisify(execFile);

// GNOME の確かめの画面 (portal のホットキーの「Add」) と Mawok の窓の中は、アクセシビリティ (AT-SPI。atspi.py) で押す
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

/**
 * Mawok に、窓の中の要素をアクセシビリティへ出させる。アプリ (accesskit) は、支援の道具を使う設定がオンの間だけ出す。
 * 動いている Mawok にも効く。戻す関数を返す
 */
export async function exposeElements() {
	const key = ['org.gnome.desktop.interface', 'toolkit-accessibility'];
	const before = await gsettings('get', ...key);
	await gsettings('set', ...key, 'true');
	return () => gsettings('set', ...key, before);
}

/** Mawok の窓の中の、名前のある要素 (`{ role, name, selected }`)。役割の名前は AT-SPI のもの (タブは `page tab`、ボタンは `button`) */
export async function elements() {
	// ほかのアプリが終わりかけていると、読みに失敗することがある。待つ側が読み直すので、無いものとして返す
	return atspi('elements', 'mawok').then(JSON.parse, (error) => {
		console.error(`Mawok の要素を読めませんでした: ${error.stderr?.trim() || error.message}`);
		return [];
	});
}

/** Mawok の窓の中に、役割 `role`・名前 `name` の要素が出るまで待って押す */
export async function pressElement(role, name) {
	await waitFor(elements, (all) => all.some((e) => e.role === role && e.name === name), {
		timeout: 15_000,
		interval: 300,
		label: `${role}「${name}」が出る`
	});
	await atspi('press-in', 'mawok', role, name);
}

/** 設定の窓で分類 `name` を押し、その分類だけが選んだ状態になるまで待つ */
export async function selectSettingsCategory(name) {
	await pressElement('page tab', name);
	await waitFor(
		async () => (await elements()).filter((e) => e.role === 'page tab' && e.selected),
		(selected) => selected.length === 1 && selected[0].name === name,
		{ label: `設定の分類「${name}」だけが選ばれる` }
	);
}

/** トレイのアイコンを受け付けるデスクトップか (受け手の D-Bus の名前があるか) */
async function trayAvailable() {
	const { stdout } = await execFileAsync('busctl', [
		...['--user', '--json=short', 'call', 'org.freedesktop.DBus', '/org/freedesktop/DBus'],
		...['org.freedesktop.DBus', 'NameHasOwner', 's', 'org.kde.StatusNotifierWatcher']
	]);
	return JSON.parse(stdout).data[0];
}

/**
 * `gnome-extensions` を呼ぶ。相手の D-Bus のサービス (org.gnome.Shell.Extensions) は使われないと約2秒で終わり、終わる途中に
 * 呼ぶとつながらない (GNOME 50 で起きた)。次は新しく起動するので、呼び直す
 */
async function gnomeExtensions(...args) {
	// エラーの文で見分けるので、どの言語のデスクトップでも英語で出させる
	const env = { ...process.env, LC_ALL: 'C' };
	for (let attempt = 1; ; attempt++) {
		try {
			return (await execFileAsync('gnome-extensions', args, { env })).stdout;
		} catch (error) {
			if (attempt === 3 || !/Failed to connect to GNOME Shell/.test(error.stderr)) throw error;
			await sleep(500);
		}
	}
}

/** デスクトップのアイコンを出す拡張 (DING) のウィンドウ (`{ name, active, showing }`)。拡張が動いていなければ空、読めなければ null */
async function desktopIconWindows() {
	// ほかのアプリが終わりかけていると、読みに失敗することがある。待つ側が読み直す
	const out = await atspi('windows', 'gjs').catch((error) => {
		console.error(
			`デスクトップのアイコンを読めませんでした: ${error.stderr?.trim() || error.message}`
		);
		return null;
	});
	return out && JSON.parse(out).filter((w) => w.name.startsWith('Desktop Icons'));
}

/**
 * トレイを出す拡張を切り、トレイの無い素の GNOME と同じにする。戻す関数を返す。
 * FIX: デスクトップのアイコンの拡張 (DING) も先に切る。GNOME Shell は、拡張を切ると、後から有効にした拡張を起動し直す。Ubuntu では
 * DING がこれに当たり、起動し直したウィンドウがフォーカスを取る (GNOME 46 の Wayland)。VM が遅いと、テキストウィンドウを出した
 * 後になり、テキストウィンドウが隠れる。素の GNOME には DING も無い
 */
export async function disableTray() {
	const enabled = (await gnomeExtensions('list', '--enabled')).split('\n');
	const tray = enabled.filter((id) => /appindicator/i.test(id));
	if (tray.length === 0) throw new Error('トレイを出す拡張が入っていません');
	const icons = enabled.filter((id) => id.startsWith('ding@'));
	const enable = async () => {
		for (const id of [...tray, ...icons]) await gnomeExtensions('enable', id);
		await waitFor(trayAvailable, Boolean, { timeout: 15_000, label: 'トレイが戻る' });
		if (icons.length === 0) return;
		// 出たウィンドウがフォーカスを取り終えるまで待ち、次のテストのウィンドウから奪わせない。Xorg では、出ただけではフォーカスを取らない
		const settled = process.env.XDG_SESSION_TYPE === 'x11' ? 'showing' : 'active';
		await waitFor(desktopIconWindows, (all) => all?.some((w) => w[settled]), {
			timeout: 15_000,
			interval: 300,
			label: 'デスクトップのアイコンが戻る'
		});
	};
	try {
		for (const id of icons) await gnomeExtensions('disable', id);
		// 切り終える前にトレイの拡張を切ると、起動し直されるかもしれない
		await waitFor(desktopIconWindows, (all) => all?.length === 0, {
			timeout: 15_000,
			interval: 300,
			label: 'デスクトップのアイコンが無くなる'
		});
		for (const id of tray) await gnomeExtensions('disable', id);
		await waitFor(trayAvailable, (available) => !available, {
			timeout: 15_000,
			label: 'トレイが無くなる'
		});
	} catch (error) {
		await enable().catch((failure) => console.error(`拡張を戻せませんでした: ${failure.message}`));
		throw error;
	}
	return enable;
}

/** vm-checks の GNOME 拡張の返す、画面の大きさ (`stage`) と窓 (`windows`。重なりの下から上の順)。座標は論理の座標 */
async function readShell() {
	const { stdout } = await execFileAsync('busctl', [
		'--user',
		'--json=short',
		'call',
		'org.yorozuya.VmChecks',
		'/org/yorozuya/VmChecks',
		'org.yorozuya.VmChecks',
		'Windows'
	]);
	return JSON.parse(JSON.parse(stdout).data[0]);
}

/** 拡張の返す窓 (重なりの下から上の順)。`app` は WM_CLASS を小文字にしたもの (テキストエディターは OTHER_APP に揃える) */
async function shellWindows() {
	return (await readShell()).windows.map((w) => {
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
	if (!(await isOwnProcessRunning('gnome-shell'))) return false;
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

/** 見えている窓。`app` は shellWindows と同じ名前 (隠した窓は一覧から消える) */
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
 * ホットキーを、確かめる道に向ける。`portal` は GNOME が付けたキー (Mawok が希望した Ctrl+Shift+Space)、
 * `app` は Mawok が X11 に登録したキー (既定の Ctrl+Shift+Space) をそのまま使い、
 * `toggle` はカスタムショートカットで `mawok --toggle` を呼ぶ。押すキーの組み合わせ (linux.mjs の KEY の名前) を返す
 */
export async function bindHotkey(mode, appPath) {
	await unbindHotkey();
	if (mode === 'portal' || mode === 'app') return ['ctrl', 'shift', 'space'];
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
	spawnDetached(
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
		{ env }
	);
}

/**
 * 下書きを隠した後にフォーカスが戻る先として、テキストエディターを開く。新しい窓は前面に出る。
 * GNOME の Wayland では外から窓を前に出せないので、`focus` は前面にあることを待つだけ
 * (下書きを隠すと前面はここへ戻るので、テストの間は前面のまま)
 */
export async function launchOtherWindow() {
	spawnDetached('gnome-text-editor', ['--new-window']);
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

// ── 日本語入力 (ime.test.mjs) ──

const MOZC_ENGINE = 'mozc-jp';
const US_SOURCE = `[('xkb', 'us')]`;
const MOZC_SOURCE = `[('ibus', '${MOZC_ENGINE}')]`;
// ibus-mozc は、既定では Mozc に切り替えても直接入力で始まる (Mozc は、起動したときにこの設定を
// active_on_launch: False で書く)。ひらがなで始めさせ、終わったら元の中身に戻す
const MOZC_IBUS_CONFIG = path.join(XDG_CONFIG_HOME, 'mozc', 'ibus_config.textproto');
const MOZC_IBUS_CONFIG_TEXT = `engines {
  name : "${MOZC_ENGINE}"
  longname : "Mozc"
  layout : "default"
  layout_variant : ""
  layout_option : ""
  rank : 80
}
active_on_launch: True
`;
/** 書き換える前の設定。無かったら null、書き換えていなければ undefined */
let heldMozcConfig;

async function ibusEngine() {
	return (await execFileAsync('ibus', ['engine']).catch(() => ({ stdout: '' }))).stdout.trim();
}

/**
 * IBus の Mozc を使えるようにする。使えなければ、理由を返す (ibus-mozc は scripts/linux-vm-check.sh が入れる)。
 */
export async function prepareIme() {
	const { stdout } = await execFileAsync('ibus', ['list-engine', '--name-only']).catch(() => ({
		stdout: ''
	}));
	if (!stdout.split('\n').includes(MOZC_ENGINE)) return 'IBus に Mozc (ibus-mozc) がありません';
	const before = await fs.readFile(MOZC_IBUS_CONFIG, 'utf8').catch(() => null);
	if (!/^active_on_launch: True$/m.test(before ?? '')) {
		const text =
			before === null
				? MOZC_IBUS_CONFIG_TEXT
				: `${before.replace(/^active_on_launch:.*\n?/m, '').trimEnd()}\nactive_on_launch: True\n`;
		await fs.mkdir(path.dirname(MOZC_IBUS_CONFIG), { recursive: true });
		await fs.writeFile(MOZC_IBUS_CONFIG, text);
		heldMozcConfig = before;
		// 設定は Mozc のエンジンが起動したときに読む。ログインで起動していれば止め、次に Mozc へ切り替えたときに起動させる
		await execFileAsync('pkill', ['-f', '/ibus-engine-mozc']).catch(() => {});
	}
	return null;
}

/**
 * 日本語入力を入れる・切る。入力ソースの一覧を Mozc だけ・us だけに替えて、GNOME に切り替えさせる
 * (一覧は restore が戻す)。利用者が使う Super+Space は、GNOME の Wayland で Mozc 2.29 以前を使っている間、
 * Mozc が受けてしまい効かない (google/mozc の PR 1059 で直った) ので、テストでは使わない
 */
export async function setIme(on) {
	await gsettings('set', INPUT_SOURCES, 'sources', on ? MOZC_SOURCE : US_SOURCE);
	await waitFor(ibusEngine, (engine) => (on ? engine === MOZC_ENGINE : engine.startsWith('xkb:')), {
		label: on ? 'Mozc に切り替わる' : 'us の配列に切り替わる'
	});
	// Xorg では、IBus のエンジンが替わってから XIM (ibus-x11) の入力欄に効くまでに間があり、すぐ打つと
	// 前のエンジンが受けるか落とす (GNOME 46 で、切り替えた直後の n が落ちた)。効いたかは外から読めない
	if (process.env.XDG_SESSION_TYPE === 'x11') await sleep(500);
}

/** 英語のロケールで起動し直す前の、IBus のロケールの環境変数。起動し直していなければ null */
let sessionLocale = null;

/** 今の ibus-x11 の番号と、ロケールの環境変数 (`名前=値` の並び)。動いていなければ番号は null */
async function readIbusX11() {
	const { stdout } = await execFileAsync('pgrep', ['-n', 'ibus-x11']).catch(() => ({ stdout: '' }));
	const pid = stdout.trim() || null;
	const environ =
		pid === null ? '' : await fs.readFile(`/proc/${pid}/environ`, 'utf8').catch(() => '');
	return { pid, locale: environ.split('\0').filter(isLocaleVariable) };
}

const isLocaleVariable = (entry) => /^(LANG|LANGUAGE|LC_\w+)=/.test(entry);

/** (Xorg) IBus を `env` の環境で起動し直し、`started(今の ibus-x11)` が真になるまで待つ。`label` はロケールの呼び名 */
async function restartIbus(env, started, label) {
	spawnDetached('ibus-daemon', ['--daemonize', '--replace', '--xim'], { env });
	await waitFor(readIbusX11, started, {
		timeout: 20_000,
		label: `ibus-x11 が${label}のロケールで起動する`
	});
	// 起動した ibus-x11 が XIM の受け口を開いたかは外から読めない
	await sleep(2000);
}

const isEnglish = ({ locale }) => locale.includes('LC_ALL=en_US.UTF-8');

/** (Xorg) IBus を元のロケールで起動し直す。英語のままだと、実行し直したテストが日本語のロケールの符号を見ずに通る */
async function restartImeInSessionLocale() {
	const old = (await readIbusX11()).pid;
	// 確認は SSH の先で動くので、ロケールは確認のプロセスのものでなく、元の IBus のものを使う
	const env = Object.entries(process.env).filter(([name]) => !isLocaleVariable(`${name}=`));
	const locale = sessionLocale.map((entry) => entry.split(/=(.*)/s).slice(0, 2));
	await restartIbus(
		Object.fromEntries([...env, ...locale]),
		({ pid }) => pid !== null && pid !== old,
		'元'
	);
	sessionLocale = null;
}

/** 今の ibus-x11 が、英語のロケール (restartImeInEnglish) で動いているか */
export async function imeIsEnglish() {
	return isEnglish(await readIbusX11());
}

/**
 * (Xorg) IBus を英語のロケールで起動し直す。XIM で送る文字の符号は ibus-x11 のロケールで決まる。
 * 動いているアプリは前の ibus-x11 につながったままなので、この後に起動し直す。元のロケールには `endIme` が戻す
 */
export async function restartImeInEnglish() {
	const { stdout } = await execFileAsync('locale', ['-a']);
	if (!/^en_US\.utf8$/m.test(stdout)) throw new Error('en_US.UTF-8 のロケールがありません');
	sessionLocale ??= (await readIbusX11()).locale;
	await restartIbus(
		{ ...process.env, LANG: 'en_US.UTF-8', LC_ALL: 'en_US.UTF-8' },
		isEnglish,
		'英語'
	);
}

export async function endIme() {
	try {
		if (sessionLocale !== null) await restartImeInSessionLocale();
	} finally {
		if (heldMozcConfig === null) await fs.rm(MOZC_IBUS_CONFIG, { force: true });
		else if (heldMozcConfig !== undefined) await fs.writeFile(MOZC_IBUS_CONFIG, heldMozcConfig);
		heldMozcConfig = undefined;
	}
}

/**
 * Mozc で変換している間に、デスクトップのキーの割り当て (Mawok のホットキーも) が効くか。GNOME の Wayland では、
 * 入力欄にフォーカスがあると、キーは割り当てより先に IBus に渡り、エンジンが受けなかったキーだけが割り当てに届く
 * (mutter の events.c)。Mozc は変換中のキーを受けるので、変換中はどの割り当ても効かない (docs/platform.md「Linux のそのほか」)。
 * Xorg では割り当てがキーを先に取るので効く
 */
export function hotkeyWorksWhileComposing() {
	return process.env.XDG_SESSION_TYPE === 'x11';
}
