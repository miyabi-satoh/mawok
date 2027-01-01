// Windows の確認 (e2e/windows) の補助。VM の中で、入れた MSIX 版を動かして OS の側で読む。
// SendInput・トレイ・ウィンドウ・クリップボードは、e2e/lib の補助をそのまま使う。
// ここには、置き場所・起動・終了など Windows の確認に使う処理を置く。
// ADR: 置き場所は、プロファイル (MAWOK_PROFILE) を分けずに常用と同じ識別子にする。VM はきれいな状態から始まり、
// 守る常用のデータが無いため。EXE 版のファイルが無いので、設定・ログはパッケージの LocalCache に回される

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {
	changeAndWaitReload,
	DEVICE_FILE,
	HISTORY_DIR,
	markLog,
	readLogSince,
	SETTINGS_FILE
} from '../lib/files.mjs';
import { clickScreenPoint, sendKeySequence, VK, wheelScreenPoint } from '../lib/input.mjs';
import { APP_IDENTIFIER, SETTINGS_TITLE, TRAY_MENU_JA } from '../lib/app-conf.mjs';
import {
	getClipboard,
	getDraftWindowHandle,
	getForegroundWindowHandle,
	findVisibleMawokWindow,
	handleArg,
	isDraftWindowVisible,
	mawokPid,
	runPowerShell,
	sendGlobalHotkey,
	waitForegroundWindow,
	WIN32_HELPER_TYPE
} from '../lib/os.mjs';
import { expectStays, sleep, waitFor } from '../lib/wait.mjs';
import * as trayLib from '../lib/tray.mjs';
import { waitMawokExited } from '../lib/windows-exit.mjs';
import { captureScreen, OUT_DIR, recordBeforeCleanup } from '../lib/windows-failure.mjs';
import { closeWindow, raiseWindow, readWindow, UIA_WINDOW, WINDOW_TYPE } from '../lib/window.mjs';

export { sendGlobalHotkey, isDraftWindowVisible, getDraftWindowHandle, OUT_DIR };

/** packaging/windows/AppxManifest.xml の識別子 (scripts/msix.ps1 が埋める Name と、Application の Id・StartupTask の TaskId) */
export const PACKAGE_NAME = 'amiiby.Mawok';
const APPLICATION_ID = 'Mawok';
const STARTUP_TASK_ID = 'Mawok';

/**
 * 入っている MSIX 版。入っていなければ null
 * @returns {Promise<{ familyName: string, installLocation: string } | null>}
 */
async function readPackage() {
	const stdout = await runPowerShell(
		`
$p = Get-AppxPackage -Name $args[0]
if ($null -eq $p) { return 'null' }
ConvertTo-Json -Compress -InputObject @{ familyName = $p.PackageFamilyName; installLocation = $p.InstallLocation }
`,
		[PACKAGE_NAME]
	);
	return JSON.parse(stdout.trim());
}

/** 入っている MSIX 版。無ければ落とす */
export async function requirePackage() {
	const pkg = await readPackage();
	assert.ok(pkg, `${PACKAGE_NAME} が入っていません`);
	return pkg;
}

/**
 * 入っている MSIX 版を止めて設定を `settings` にし、起動する前の形にして返す。テストの before で使う。
 * 初めての起動ではテキストウィンドウが出て、テストが送る最初のホットキーが隠す側に働くので、1つのファイルだけを流すときも、
 * 続けて流すときと同じ2回目からの起動にする。アプリが入れたてから作るものを見るテストだけ、`firstLaunch` で残す
 */
export async function preparePackage(settings = BASE_SETTINGS, { firstLaunch = false } = {}) {
	const pkg = await requirePackage();
	await stopMawok();
	// 前の回の履歴を、この回に残ったものと取り違えないようにする
	fs.rmSync(path.join(dataDirs(pkg).roaming, HISTORY_DIR), { recursive: true, force: true });
	writeSettings(pkg, settings);
	if (!firstLaunch) skipFirstLaunch(pkg);
	return pkg;
}

/** デバイスの設定のファイルがなければ空で作る。アプリは、このファイルがないときを初めての起動とみなす (crates/core/src/launch.rs) */
function skipFirstLaunch(pkg) {
	const { local } = dataDirs(pkg);
	const file = path.join(local, DEVICE_FILE);
	if (fs.existsSync(file)) return;
	fs.mkdirSync(local, { recursive: true });
	fs.writeFileSync(file, '{}');
}

/** パッケージごとの場所 (`%LOCALAPPDATA%\Packages\<ファミリー名>`) */
export function packageDataDir(pkg) {
	return path.join(process.env.LOCALAPPDATA, 'Packages', pkg.familyName);
}

/**
 * Windows 10 では、パッケージのアプリが %LOCALAPPDATA% の下に新しく作るフォルダーは回されず、実際の場所にできる
 * (2026-12-17 に win10-22h2 の VM で見た。Roaming は回された。Windows 11 では Local も回される。docs/platform.md「Windows の MSIX 版」)
 */
export const LOCAL_REDIRECTED = Number(os.release().split('.')[2] ?? 0) >= 22000;

/** EXE 版のファイルが無い環境で、設定 (Roaming) とログ・デバイスの設定 (Local) ができる場所 (docs/platform.md「Windows の MSIX 版」) */
export function dataDirs(pkg) {
	const cache = path.join(packageDataDir(pkg), 'LocalCache');
	return {
		roaming: path.join(cache, 'Roaming', APP_IDENTIFIER),
		local: LOCAL_REDIRECTED
			? path.join(cache, 'Local', APP_IDENTIFIER)
			: path.join(process.env.LOCALAPPDATA ?? '', APP_IDENTIFIER)
	};
}

/**
 * 設定の保存先 (Roaming) を、アプリより先に外から作る。Windows 11 では、LocalCache に Roaming だけがあって Local が無いと、
 * アプリのログ・デバイスの設定が回されずに実際の %LOCALAPPDATA% にでき、logFile の場所とずれる (2026-12-17 に win11-26h2 の VM で見た)。
 * 回される環境では Local も一緒に作る
 */
export function makeDataDirs(pkg) {
	const dirs = dataDirs(pkg);
	fs.mkdirSync(dirs.roaming, { recursive: true });
	if (LOCAL_REDIRECTED) fs.mkdirSync(path.dirname(dirs.local), { recursive: true });
	return dirs;
}

/** EXE 版と同じ場所 (回されなければここに書く) */
export const EXE_DATA_DIRS = Object.freeze({
	roaming: path.join(process.env.APPDATA ?? '', APP_IDENTIFIER),
	local: path.join(process.env.LOCALAPPDATA ?? '', APP_IDENTIFIER)
});

export function logFile(pkg) {
	return path.join(dataDirs(pkg).local, 'logs', 'Mawok.log');
}

/** 設定のファイル */
export function settingsFile(pkg) {
	return path.join(dataDirs(pkg).roaming, SETTINGS_FILE);
}

/** 置き換え辞書のファイル */
export function replacementsFile(pkg) {
	return path.join(dataDirs(pkg).roaming, 'replacements.toml');
}

/**
 * 設定のファイル (settings.toml) を書く。値は TOML の右辺に書く形の文字列か、真偽値・数で渡す。
 * 動いている Mawok は、ファイルの変化を見て読み直す (crates/core/src/settings_watch.rs)
 */
export function writeSettings(pkg, values) {
	makeDataDirs(pkg);
	const lines = Object.entries(values).map(
		([key, value]) => `${key} = ${typeof value === 'string' ? JSON.stringify(value) : value}`
	);
	fs.writeFileSync(settingsFile(pkg), `${lines.join('\n')}\n`);
}

/** 動いている Mawok の設定を書き換え、読み直したログが出るまで待つ */
export async function changeSettings(pkg, values) {
	await changeAndWaitReload(logFile(pkg), () => writeSettings(pkg, values));
}

/** 置き換え辞書を書く。空ならファイルを消す */
export function writeReplacements(pkg, rows) {
	makeDataDirs(pkg);
	const file = replacementsFile(pkg);
	if (!rows.length) return fs.rmSync(file, { force: true });
	// VM には e2e の依存 (smol-toml) を入れないので、行ごとに書く。文字列は JSON の形が TOML でもそのまま読める
	const lines = rows.map(
		({ from, to }) =>
			`[[replacements]]\nfrom = ${JSON.stringify(from)}\nto = ${JSON.stringify(to)}\n`
	);
	fs.writeFileSync(file, lines.join('\n'));
}

/** 動いている Mawok の置き換え辞書を書き換え、読み直したログが出るまで待つ */
export async function changeReplacements(pkg, rows) {
	await changeAndWaitReload(logFile(pkg), () => writeReplacements(pkg, rows));
}

/** 確認で使う設定。言語を日本語に決め (トレイの項目を日本語で読む)、ほかは既定のまま */
export const BASE_SETTINGS = Object.freeze({ language: 'ja' });

/** AUMID (スタートメニューからの起動に使う名前) */
function appUserModelId(pkg) {
	return `${pkg.familyName}!${APPLICATION_ID}`;
}

/** スタートメニューから開くのと同じ形 (`shell:AppsFolder` の AUMID) で起動する。親はエクスプローラーになる */
export async function startFromStartMenu(pkg) {
	await runPowerShell('Start-Process ("shell:AppsFolder\\" + $args[0])', [appUserModelId(pkg)]);
}

/** スタートメニューから起動し (`startFromStartMenu`)、ホットキーを登録したログが出るまで待つ */
export async function launch(pkg) {
	const log = logFile(pkg);
	const mark = markLog(log);
	await startFromStartMenu(pkg);
	await waitFor(
		() => readLogSince(log, mark),
		(text) => text.includes('packaged (MSIX): true') && text.includes('hotkey registered'),
		{ label: 'スタートメニューから起動した Mawok がログに書く', timeout: 30000 }
	);
	return mark;
}

/** 動いている mawok.exe を強制で終わらせ、いなくなるまで待つ */
export async function stopMawok() {
	await runPowerShell('Stop-Process -Name mawok -Force -ErrorAction SilentlyContinue');
	await waitMawokExited('mawok.exe の終了', 10000);
}

/** mawok.exe を起動したプロセスの名前 (スタートメニューからの起動なら explorer.exe) */
export async function readMawokParentName() {
	const stdout = await runPowerShell(`
$mawok = @(Get-CimInstance Win32_Process -Filter "Name='mawok.exe'")
if ($mawok.Count -ne 1) { throw "mawok.exe が $($mawok.Count) 個動いています" }
(Get-CimInstance Win32_Process -Filter "ProcessId=$($mawok[0].ParentProcessId)").Name
`);
	return stdout.trim();
}

/** ホットキーでテキストウィンドウを出し、前面になるまで待つ。ハンドルを返す */
export async function showDraft(label = 'ホットキーでテキストウィンドウが出る') {
	await sendGlobalHotkey();
	return waitDraftForeground(label);
}

/**
 * テキストウィンドウが出て前面になるまで待つ。ハンドルを返す。出ただけで Esc などを送ると、
 * gpui-fast が後から前面にする処理が消えた窓に当たり、ログに ERROR (0x80070578) を出すことがある
 */
export async function waitDraftForeground(label) {
	await waitFor(isDraftWindowVisible, (visible) => visible, { label });
	const hwnd = await getDraftWindowHandle();
	await waitForegroundWindow(hwnd, `${label} (前面になる)`);
	return hwnd;
}

/** テキストウィンドウが隠れるまで待つ */
export async function waitDraftHidden(label) {
	await waitFor(isDraftWindowVisible, (visible) => !visible, { label });
}

/** 前面のテキストウィンドウを Esc で隠し、隠れるまで待つ */
export async function hideDraft() {
	await sendKeySequence([[VK.ESCAPE]]);
	await waitDraftHidden('Esc で隠れる');
}

/** テキストウィンドウが出たままでいることを見る */
export async function expectDraftStays(label, duration = 1500) {
	await expectStays(isDraftWindowVisible, true, { label, duration });
}

/** a〜z と空白を、前面のウィンドウへ本物のキー入力で打つ (IME はオフで打つ) */
export async function typeText(text) {
	if (!/^[a-z ]+$/.test(text)) throw new Error(`a〜z と空白だけで渡してください: ${text}`);
	await sendKeySequence(
		[...text].map((c) => [c === ' ' ? VK.SPACE : c.toUpperCase().charCodeAt(0)])
	);
}

/** 入力欄の名前 (crates/core/src/messages.rs の DraftLabel) */
const DRAFT_LABEL = 'テキスト';

/** `typeText` で打ち、テキストウィンドウの入力欄に届くまで待つ。終了の直前に打つとき、キーが届く前に終わらないようにする */
export async function typeInDraft(draft, text) {
	await typeText(text);
	await waitFor(
		async () => (await readUiaElements(draft, DRAFT_LABEL)).map((item) => item.value?.trim()),
		(values) => values.includes(text),
		{ label: `入力欄に「${text}」が入る` }
	);
}

/** コピーのキー (既定の Ctrl+Enter) */
export async function pressCopy() {
	await sendKeySequence([[VK.CONTROL, VK.ENTER]]);
}

/** テキストウィンドウをコピーのキーで隠し、隠れるまで待つ */
export async function copyDraft() {
	await pressCopy();
	await waitDraftHidden('コピーのキーで隠れる');
}

/** クリップボードが `expected` になるまで待つ */
export function waitClipboard(expected, label = 'コピーした中身') {
	return waitFor(getClipboard, (text) => text === expected, { label });
}

/** IME をオフにする。日本語の IME がオンのままだと、打った文字が変換中の文字になる */
export async function imeOff() {
	await sendKeySequence([[VK.IME_OFF]]);
	await sleep(200);
}

const IME_STATUS_TYPE = `
if (-not ([System.Management.Automation.PSTypeName]'E2EImeStatus').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class E2EImeStatus {
    [StructLayout(LayoutKind.Sequential)] struct GUITHREADINFO {
        public int cbSize; public int flags; public IntPtr hwndActive; public IntPtr hwndFocus;
        public IntPtr hwndCapture; public IntPtr hwndMenuOwner; public IntPtr hwndMoveSize; public IntPtr hwndCaret;
        public int left; public int top; public int right; public int bottom;
    }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint threadId, ref GUITHREADINFO info);
    [DllImport("imm32.dll")] static extern IntPtr ImmGetDefaultIMEWnd(IntPtr hWnd);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out UIntPtr answer);
    // 既定の IME の窓に WM_IME_CONTROL (0x0283) の IMC_GETOPENSTATUS (5) を送る。読めなければ false
    public static bool IsOpen() {
        var info = new GUITHREADINFO();
        info.cbSize = Marshal.SizeOf(typeof(GUITHREADINFO));
        if (!GetGUIThreadInfo(0, ref info) || info.hwndFocus == IntPtr.Zero) return false;
        IntPtr ime = ImmGetDefaultIMEWnd(info.hwndFocus);
        UIntPtr answer;
        if (ime == IntPtr.Zero) return false;
        if (SendMessageTimeoutW(ime, 0x0283, new IntPtr(5), IntPtr.Zero, 0x0002, 500, out answer) == IntPtr.Zero) return false;
        return answer != UIntPtr.Zero;
    }
}
"@
}
[E2EImeStatus]::IsOpen()
`;

/**
 * フォーカスのある欄の IME を、オンになるまで VK_IME_ON を送ってオンにする。
 * 欄を押した直後は、IME を受け取れる状態になる前のキーが落ちることがある
 */
export async function turnImeOn() {
	await waitFor(
		async () => {
			await sendKeySequence([[VK.IME_ON]]);
			return (await runPowerShell(IME_STATUS_TYPE)).trim() === 'True';
		},
		(open) => open,
		// 1回の試しで、キーを送るのと状態を読むのに PowerShell を2回使うので、既定の5秒では数回しか試せない
		{ label: 'IME がオンになる', timeout: 15000 }
	);
}

/** アプリのログの、`mark` より後の ERROR の行 */
function errorLines(pkg, mark) {
	return readLogSince(logFile(pkg), mark)
		.split(/\r?\n/)
		.filter((line) => line.includes('[ERROR]') && !ACTIVATE_AFTER_CLOSE.test(line));
}

// FIX: gpui-fast-windows の activate は、前面にする処理を後から実行する。その前に窓を隠す (窓を消す) と、消えた窓の配置を
// 読もうとして「ウィンドウ ハンドルが無効です (0x80070578)」の ERROR を1行出す (VM で、出した直後に隠すテストで時々出た)。
// 画面の動きには影響しないので、この行だけは数えない。上流が直ったら外す
// ログの行には出どころ (モジュール名・ファイル) が無いので、メッセージが行の全体と一致するときだけ外す
const ACTIVATE_AFTER_CLOSE = /^\S+ \[ERROR\] ウィンドウ ハンドルが無効です。 \(0x80070578\)$/;

/** ログの ERROR の行が無いことを見る (窓を隠す・閉じるたびの ERROR を出さない) */
export function assertNoErrorLog(pkg, mark, label) {
	const lines = errorLines(pkg, mark);
	assert.deepEqual(lines, [], `${label}: ログに ERROR の行があります`);
}

/** 画面全体を撮って OUT_DIR に PNG で残す (人が見る画面) */
export async function screenshot(name) {
	fs.mkdirSync(OUT_DIR, { recursive: true });
	const file = path.join(OUT_DIR, `${name}.png`);
	await captureScreen(file);
	return file;
}

/** 窓だけを撮る (PrintWindow。ほかの窓に覆われていても中身が写る) */
export async function screenshotWindow(hwnd, name) {
	fs.mkdirSync(OUT_DIR, { recursive: true });
	const file = path.join(OUT_DIR, `${name}.png`);
	await runPowerShell(
		`${WINDOW_TYPE}
Add-Type -AssemblyName System.Drawing
if (-not ([System.Management.Automation.PSTypeName]'E2EPrint').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class E2EPrint {
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
}
"@
}
$h = [IntPtr][long]$args[0]
$r = New-Object E2EWindow+RECT
[void][E2EWindow]::GetWindowRect($h, [ref]$r)
$bitmap = New-Object System.Drawing.Bitmap ($r.Right - $r.Left), ($r.Bottom - $r.Top)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$hdc = $graphics.GetHdc()
# PW_RENDERFULLCONTENT (2): DirectComposition で描く窓も写す
[void][E2EPrint]::PrintWindow($h, $hdc, 2)
$graphics.ReleaseHdc($hdc)
$bitmap.Save($args[1], [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose(); $bitmap.Dispose()
`,
		[handleArg(hwnd), file]
	);
	return file;
}

/**
 * `fn` の後、成否によらず `cleanup` で片付ける。落ちたら、片付ける前の様子を残す。`t` は node:test のテストの文脈。
 * 本体で片付けないテストは、これで包まない。落ちた時点の様子は、フック (failure-hooks.mjs) が test.after の前に残す
 */
export async function withCleanup(t, fn, cleanup) {
	try {
		await recordBeforeCleanup(t.fullName, fn);
	} finally {
		await cleanup();
	}
}

// --- StartupTask (ログイン時の起動) ---

/** StartupTask の状態の値 (レジストリの State)。0 無効・1 ユーザーが切った (DisabledByUser)・2 有効 */
export const STARTUP_TASK_STATE = Object.freeze({ disabled: 0, disabledByUser: 1, enabled: 2 });

function startupTaskKey(pkg) {
	return `HKCU:\\Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\SystemAppData\\${pkg.familyName}\\${STARTUP_TASK_ID}`;
}

/** StartupTask の状態。まだ一度も読み書きされていなければ null */
export async function readStartupTaskState(pkg) {
	const stdout = await runPowerShell(
		`
$item = Get-ItemProperty -LiteralPath $args[0] -ErrorAction SilentlyContinue
if ($null -eq $item -or $null -eq $item.State) { return 'null' }
[string]$item.State
`,
		[startupTaskKey(pkg)]
	);
	return JSON.parse(stdout.trim());
}

/**
 * StartupTask の状態を書き換える。Windows の設定の「スタートアップ アプリ」で切った状態 (DisabledByUser) を作るのに使う
 * (State を 1 にすると RequestEnableAsync が DisabledByUser を返す)
 */
export async function writeStartupTaskState(pkg, state) {
	await runPowerShell(
		`
if (-not (Test-Path -LiteralPath $args[0])) { New-Item -Path $args[0] -Force | Out-Null }
Set-ItemProperty -LiteralPath $args[0] -Name State -Value ([int]$args[1]) -Type DWord
`,
		[startupTaskKey(pkg), String(state)]
	);
}

/** 前面の窓の題名とプロセス名 */
export async function describeForegroundWindow() {
	const stdout = await runPowerShell(`${WIN32_HELPER_TYPE}
$h = [E2EWin32]::GetForegroundWindow()
$title = New-Object System.Text.StringBuilder 256
[void][E2EWin32]::GetWindowText($h, $title, 256)
$procId = 0
[void][E2EWin32]::GetWindowThreadProcessId($h, [ref]$procId)
$name = (Get-Process -Id $procId -ErrorAction SilentlyContinue).ProcessName
"title=$($title.ToString()) process=$name"
`);
	return stdout.trim();
}

/** `describeForegroundWindow` の文が、Windows の設定の窓か */
export const isSystemSettings = (text) =>
	/title=(設定|Settings) process=ApplicationFrameHost/.test(text);

/** Windows の設定 (SystemSettings) を閉じ、前面から消えるまで待つ */
export async function closeSystemSettings() {
	await runPowerShell(`
$settings = @(Get-Process -Name SystemSettings -ErrorAction SilentlyContinue)
if ($settings.Count -gt 0) {
    $settings | Stop-Process -Force -ErrorAction SilentlyContinue
    $settings | Wait-Process -Timeout 5 -ErrorAction SilentlyContinue
}
`);
	await waitFor(describeForegroundWindow, (text) => !isSystemSettings(text), {
		label: 'Windows の設定が前面から消える'
	});
}

// --- エクスプローラー ---

/** 開いているエクスプローラーの窓 (Shell.Application の Windows) の、ハンドル・場所・選ばれた項目 */
async function listExplorerWindows() {
	const stdout = await runPowerShell(`
$shell = New-Object -ComObject Shell.Application
$windows = @($shell.Windows() | ForEach-Object {
    $folder = $null
    $selected = @()
    try { $folder = $_.Document.Folder.Self.Path } catch {}
    try { $selected = @($_.Document.SelectedItems() | ForEach-Object { $_.Path }) } catch {}
    @{ hwnd = [string]$_.HWND; folder = $folder; selected = $selected }
})
ConvertTo-Json -Compress -Depth 3 -InputObject $windows
`);
	const parsed = JSON.parse(stdout.trim() || '[]');
	return Array.isArray(parsed) ? parsed : [parsed];
}

/**
 * `action` (画面のボタンを押すなど) で開いたエクスプローラーの窓の場所と選ばれた項目を読み、窓を閉じる。
 * 選ばれた項目は、窓が開いてから少し遅れて付くので、付くまで待つ
 */
export async function revealAndRead(action, label) {
	const before = new Set((await listExplorerWindows()).map((window) => window.hwnd));
	const added = async () => (await listExplorerWindows()).filter(({ hwnd }) => !before.has(hwnd));
	try {
		return await recordBeforeCleanup(label, async () => {
			await action();
			const opened = await waitFor(
				async () => (await added())[0] ?? null,
				(window) => window !== null && window.folder !== null && window.selected.length > 0,
				{ label: `${label} で開いたエクスプローラーの窓`, timeout: 15000, interval: 300 }
			);
			return { folder: opened.folder, selected: opened.selected };
		});
	} finally {
		// 落ちたときも閉じる。残った窓は、実行し直したときに使い回されて、開いた窓に見えない
		try {
			for (const { hwnd } of await added()) await closeWindow(hwnd);
		} catch (error) {
			console.warn(`エクスプローラーの窓を閉じられませんでした: ${error.message}`);
		}
	}
}

// --- UI Automation (窓は accesskit で UI Automation に出る) ---

/** UIA_WINDOW に続けて、名前が `$args[1]` の要素を探す条件を `$named` に入れる */
const UIA_NAMED = `${UIA_WINDOW}
$named = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $args[1])
`;

/** 窓の中の、名前が `name` の要素。`{ type, rect, value, focused }` の並び (値を持たなければ `value` は null) */
export async function readUiaElements(hwnd, name) {
	const stdout = await runPowerShell(
		`${UIA_NAMED}$elements = @($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $named) | ForEach-Object {
    $r = $_.Current.BoundingRectangle
    $pattern = $null; $value = $null
    if ($_.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) { $value = $pattern.Current.Value }
    @{ type = $_.Current.ControlType.ProgrammaticName.Replace('ControlType.', ''); rect = @{ x = $r.X; y = $r.Y; width = $r.Width; height = $r.Height }; value = $value; focused = $_.Current.HasKeyboardFocus }
})
ConvertTo-Json -InputObject $elements -Depth 4 -Compress
`,
		[handleArg(hwnd), name]
	);
	return JSON.parse(stdout.trim());
}

/** 窓の中に、名前が `name` の要素が出るまで待つ */
export function waitUiaElements(hwnd, name, label) {
	return waitFor(
		() => readUiaElements(hwnd, name),
		(items) => items.length > 0,
		{ label }
	);
}

/**
 * 要素がウィンドウの見える範囲の外にあれば、見える所までホイールで送り、その矩形を返す。UI Automation は、
 * スクロールの外にある要素の矩形も切り取らずに返すので、そのまま押すとウィンドウの外を押す
 */
async function scrollIntoWindow(hwnd, name, readRect) {
	const { window, scale } = await readWindow(hwnd);
	// 上はタイトルバー、下はウィンドウの枠の分を除く
	const top = window.y + 40 * scale;
	const bottom = window.y + window.height - 8 * scale;
	let rect = await readRect();
	for (let i = 0; i < 40; i++) {
		const below = rect.y + rect.height > bottom;
		if (!below && rect.y >= top) return rect;
		await wheelScreenPoint(
			window.x + window.width * 0.65,
			window.y + window.height / 2,
			below ? -1 : 1
		);
		// 描き直しが遅れることがあるので、動くまで1秒ほど待つ
		let next = rect;
		for (let wait = 0; wait < 10 && next.y === rect.y; wait++) {
			await sleep(100);
			next = await readRect();
		}
		// 動かなければ、端まで送ったか、スクロールしない所にある
		if (next.y === rect.y) break;
		rect = next;
	}
	const middle = rect.y + rect.height / 2;
	assert.ok(
		middle > top && middle < bottom,
		`「${name}」をウィンドウの見える所まで送れません: ${JSON.stringify({ rect, window })}`
	);
	return rect;
}

/** 種類が `type` で名前が `name` の要素が出るまで待ち、見える所まで送ってから、その真ん中を本物のマウスで押す */
export async function clickUia(hwnd, type, name) {
	const readRect = async () => {
		const element = await waitFor(
			async () => (await readUiaElements(hwnd, name)).find((item) => item.type === type) ?? null,
			(item) => item !== null && item.rect.width > 0 && item.rect.height > 0,
			{ label: `「${name}」が出る` }
		);
		return element.rect;
	};
	const rect = await scrollIntoWindow(hwnd, name, readRect);
	await clickScreenPoint(Math.round(rect.x + rect.width / 2), Math.round(rect.y + rect.height / 2));
}

/** 設定ウィンドウの分類 (「キー操作」など) を出す。開いた直後は UI Automation の木がまだ無いので、押せるまで待つ */
export async function showSettingsCategory(hwnd, name) {
	await waitFor(
		() => invokeUia(hwnd, name),
		(how) => how !== null && how !== 'none',
		{ label: `設定の「${name}」を押せる` }
	);
}

/** 表示中で、タイトルが `title` の Mawok のウィンドウが出るまで待つ。ハンドルを返す */
export function waitMawokWindow(title, label) {
	return waitFor(
		() => findVisibleMawokWindow(title),
		(found) => found !== null,
		{ label }
	);
}

/** トレイの「設定…」で設定ウィンドウを開き、前面になるまで待つ。ハンドルを返す */
export async function openSettings() {
	await pressTrayMenuItem(TRAY_MENU_JA.settings);
	const settings = await waitMawokWindow(SETTINGS_TITLE, '設定ウィンドウが出る');
	await waitForegroundWindow(settings, '設定ウィンドウが前面になる');
	return settings;
}

/** 設定ウィンドウを前面にして Esc で閉じ、消えるまで待つ。開いていなければ何もしない */
export async function closeSettings() {
	const settings = await findVisibleMawokWindow(SETTINGS_TITLE);
	if (settings === null) return;
	await raiseWindow(settings);
	if ((await getForegroundWindowHandle()) !== settings) {
		const { window } = await readWindow(settings);
		await clickScreenPoint(Math.round(window.x + window.width / 2), Math.round(window.y + 12));
	}
	await waitForegroundWindow(settings, '設定ウィンドウを前面にする');
	await sendKeySequence([[VK.ESCAPE]]);
	await waitFor(
		() => findVisibleMawokWindow(SETTINGS_TITLE),
		(found) => found === null,
		{ label: '設定ウィンドウが閉じる' }
	);
}

/** 窓の中の要素を、名前・種類・AutomationId で一覧にする (探す名前の見当を付けるための記録) */
export async function dumpUia(hwnd) {
	const stdout = await runPowerShell(
		`${UIA_WINDOW}$all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
@($all | ForEach-Object {
    $patterns = ($_.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName -replace 'PatternIdentifiers.Pattern','' }) -join '/'
    "$($_.Current.ControlType.ProgrammaticName -replace 'ControlType.','') name=[$($_.Current.Name)] id=[$($_.Current.AutomationId)] $patterns"
}) -join "\`n"
`,
		[handleArg(hwnd)]
	);
	return stdout.trim();
}

/**
 * 窓の中の、名前が `name` の要素を UI Automation で押す (Invoke・Toggle・SelectionItem のどれか)。
 * 押せたら使った操作の名前、見つからなければ null
 */
export async function invokeUia(hwnd, name) {
	const stdout = await runPowerShell(
		`${UIA_NAMED}# 項目の見出し (Text) とスイッチ (Button) が同じ名前を持つので、押せるものを選ぶ
$elements = @($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $named))
if ($elements.Count -eq 0) { return '' }
foreach ($element in $elements) {
    $pattern = $null
    if ($element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) { $pattern.Invoke(); return 'invoke' }
    if ($element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) { $pattern.Toggle(); return 'toggle' }
    if ($element.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) { $pattern.Select(); return 'select' }
}
return 'none'
`,
		[handleArg(hwnd), name]
	);
	return stdout.trim() || null;
}

// --- 終了の知らせ ---

/**
 * サインアウト・シャットダウンのときに OS が送る終了の知らせ (WM_QUERYENDSESSION・WM_ENDSESSION) を、
 * Restart Manager で `pid` のアプリに送る (強制の終了は付けない)。
 * アプリが終わらなければ、RmShutdown が ERROR_FAIL_SHUTDOWN (351) を返す
 */
export async function requestSessionEnd(pid) {
	const stdout = await runPowerShell(
		`
if (-not ([System.Management.Automation.PSTypeName]'E2ERestartManager').Type) {
Add-Type @"
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public static class E2ERestartManager {
    [StructLayout(LayoutKind.Sequential)]
    struct RM_UNIQUE_PROCESS { public int dwProcessId; public System.Runtime.InteropServices.ComTypes.FILETIME ProcessStartTime; }
    [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)]
    static extern int RmStartSession(out uint session, int flags, StringBuilder key);
    [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)]
    static extern int RmRegisterResources(uint session, uint files, string[] fileNames, uint apps, RM_UNIQUE_PROCESS[] processes, uint services, string[] serviceNames);
    [DllImport("rstrtmgr.dll")]
    static extern int RmShutdown(uint session, uint flags, IntPtr callback);
    [DllImport("rstrtmgr.dll")]
    static extern int RmEndSession(uint session);
    public static string Shutdown(int pid) {
        long started = Process.GetProcessById(pid).StartTime.ToFileTime();
        RM_UNIQUE_PROCESS process = new RM_UNIQUE_PROCESS();
        process.dwProcessId = pid;
        process.ProcessStartTime.dwLowDateTime = (int)(started & 0xFFFFFFFF);
        process.ProcessStartTime.dwHighDateTime = (int)(started >> 32);
        uint session;
        int error = RmStartSession(out session, 0, new StringBuilder(64));
        if (error != 0) return "RmStartSession " + error;
        try {
            error = RmRegisterResources(session, 0, null, 1, new[] { process }, 0, null);
            if (error != 0) return "RmRegisterResources " + error;
            error = RmShutdown(session, 0, IntPtr.Zero);
            if (error != 0) return "RmShutdown " + error;
            return "";
        } finally {
            RmEndSession(session);
        }
    }
}
"@
}
[E2ERestartManager]::Shutdown([int]$args[0])
`,
		[String(pid)]
	);
	const failure = stdout.trim();
	if (failure !== '')
		throw new Error(`Restart Manager で終了の知らせを送れませんでした: ${failure}`);
}

// FIX: Windows 10 のタスクバーの通知領域は、UI Automation にアイコンが出ない (weblav の e2e/lib/windows-tray.mjs と同じ)。
// tray-icon はアイコンごとに隠れた窓 (tray_icon_app) を作り、その窓と番号 (uID) で登録するので、その組で
// Shell_NotifyIconGetRect に位置を尋ね、本物のマウスで押す。VM のゲストは「常にすべてのアイコンを通知領域に表示する」にしている
// (vm-guest.ps1)。返すのは「状態 左 上 右 下」の行の並び。状態は HRESULT で、0 は見えている、1 は「非表示のアイコン」の中
const TRAY10_TYPE = `
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class E2ETray10 {
    [StructLayout(LayoutKind.Sequential)] struct NOTIFYICONIDENTIFIER { public uint cbSize; public IntPtr hWnd; public uint uID; public Guid guidItem; }
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    delegate bool EnumProc(IntPtr hWnd, IntPtr param);
    [DllImport("shell32.dll")] static extern int Shell_NotifyIconGetRect(ref NOTIFYICONIDENTIFIER id, out RECT rect);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr param);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hWnd, StringBuilder name, int max);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, int dx, int dy, uint data, UIntPtr extra);
    public static List<string> Locate(uint wantedPid) {
        if (!SetProcessDpiAwarenessContext(new IntPtr(-4))) SetProcessDPIAware();
        var windows = new List<IntPtr>();
        EnumWindows((hWnd, param) => {
            var name = new StringBuilder(64);
            GetClassNameW(hWnd, name, 64);
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            if (name.ToString() == "tray_icon_app" && pid == wantedPid) windows.Add(hWnd);
            return true;
        }, IntPtr.Zero);
        var found = new List<string>();
        foreach (var hWnd in windows) {
            for (uint id = 0; id < 8; id++) {
                var nid = new NOTIFYICONIDENTIFIER();
                nid.cbSize = (uint)Marshal.SizeOf(typeof(NOTIFYICONIDENTIFIER));
                nid.hWnd = hWnd;
                nid.uID = id;
                RECT r;
                int hr = Shell_NotifyIconGetRect(ref nid, out r);
                if (hr == 0 || hr == 1) found.Add(hr + " " + r.Left + " " + r.Top + " " + r.Right + " " + r.Bottom);
            }
        }
        return found;
    }
    public static void Click(int x, int y) {
        if (!SetProcessDpiAwarenessContext(new IntPtr(-4))) SetProcessDPIAware();
        SetCursorPos(x, y);
        Thread.Sleep(50);
        mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
        mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
    }
}
"@
`;

/** Windows 10 で、Mawok (`pid`) が通知領域に登録したアイコン。`{ visible, rect }` の並び */
async function locateTrayIcons10(pid) {
	const stdout = await runPowerShell(
		`${TRAY10_TYPE}\n[E2ETray10]::Locate([uint32]$args[0]) -join "\`n"`,
		[String(pid)]
	);
	return stdout
		.split(/\r?\n/)
		.filter((line) => line.trim())
		.map((line) => {
			const [hr, left, top, right, bottom] = line.trim().split(' ').map(Number);
			return { visible: hr === 0, rect: { left, top, right, bottom } };
		});
}

/**
 * 通知領域に出ている Mawok のアイコンの数 (Windows 11 は e2e/lib/tray.mjs の UI Automation、Windows 10 は位置で数える)。
 * Windows 11 では、タスクバーが一時的に読めずに 0 になることがある (e2e/lib/tray.mjs の setTrayOverflowOpen の FIX) ので、
 * 0 の間だけ読み直す。出ないままなら落とす
 */
export async function countMawokTrayIcons() {
	if (LOCAL_REDIRECTED) {
		// 数えるときの開閉だけで 20 秒近くかかることがあるので、その後でも読み直せる長さにする
		return waitFor(trayLib.countTrayIcons, (count) => count > 0, {
			label: 'トレイのアイコンが読める',
			timeout: 40_000
		});
	}
	return (await locateTrayIcons10(await mawokPid())).length;
}

/** トレイのアイコンを押してメニューを出す。`{ hwnd }` (メニューの窓) を返す。`name` は Windows 11 で引くアイコンの名前 */
export async function openMawokTrayMenu(pid, name) {
	if (LOCAL_REDIRECTED) return trayLib.openTrayMenu(pid, name);
	// 位置を読んでから押すまでの間に、通知領域のアイコンが増減して位置がずれることがある (VM で、隣のアイコンを押して
	// 「Windows セキュリティ」が開いた)。メニューが出なければ、位置を読み直して押し直す
	let last;
	// 待ちが切れた後に出たメニュー。確認が失敗したときは無いものとして、元の待ちのエラーを残す
	const findLateMenu = async () => {
		const list = await trayLib.listTrayMenuWindows(pid).catch(() => []);
		return list.length === 1 ? { hwnd: list[0] } : null;
	};
	for (let attempt = 0; attempt < 3; attempt++) {
		// 前の回の待ちが切れた後でメニューが出ていたら、押し直すと閉じてしまう
		const late = attempt > 0 ? await findLateMenu() : null;
		if (late) return late;
		const icons = await waitFor(
			() => locateTrayIcons10(pid),
			(list) => list.some((icon) => icon.visible),
			{ label: 'トレイのアイコンが通知領域に見える' }
		);
		const { rect } = icons.find((icon) => icon.visible);
		await runPowerShell(`${TRAY10_TYPE}\n[E2ETray10]::Click([int]$args[0], [int]$args[1])`, [
			String(Math.round((rect.left + rect.right) / 2)),
			String(Math.round((rect.top + rect.bottom) / 2))
		]);
		try {
			const hwnd = await waitFor(
				() => trayLib.listTrayMenuWindows(pid),
				(list) => list.length === 1,
				{ label: 'トレイのメニューが出る' }
			);
			return { hwnd: hwnd[0] };
		} catch (error) {
			last = error;
		}
	}
	const late = await findLateMenu();
	if (late) return late;
	throw last;
}

/** トレイのメニューを開いて、項目 `label` を押す */
export async function pressTrayMenuItem(label) {
	const { hwnd } = await openMawokTrayMenu(await mawokPid());
	await trayLib.clickTrayMenuItem(hwnd, label);
}
