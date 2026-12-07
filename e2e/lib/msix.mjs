import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { APP_VERSION, PROFILE, PROFILE_ENV, PROFILE_IDENTIFIER } from './app-conf.mjs';
import { APP_DATA_DIRS } from './config.mjs';
import {
	markLog,
	readBackupRecordSync,
	readLogSince,
	recordPath,
	writeJsonAtomicSync
} from './files.mjs';
import { describeForegroundWindow, isMawokRunning, powerShellArgs, runPowerShell } from './os.mjs';
import { waitFor } from './wait.mjs';
import { readTaskbarButtons, WINDOW_TYPE } from './window.mjs';

// MSIX 版の確認 (`just msix-check`) で使う、パッケージの出し入れと読み取り。
//
// MSIX 版は tauri-driver で動かせない (パッケージの中の mawok.exe を WebDriver から起動できない) ので、
// パッケージの中から WebView2 の開発者ツールの口 (CDP) を開けて起動し、画面が呼ぶのと同じコマンドを
// `window.__TAURI_INTERNALS__.invoke` で送る。結果は OS の側 (レジストリ・エクスプローラー・
// タスクバーの画素・ファイル) で読む。
//
// ここのスクリプトは、立ち上げたままの PowerShell (`os.mjs` の runPowerShell) の中で動く。`exit` は書かない

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..', '..');

/** scripts/msix.mjs の IDENTITY.name と、AppxManifest.xml の Application の Id */
const PACKAGE_NAME = 'amiiby.Mawok';
const APPLICATION_ID = 'Mawok';
/** AppxManifest.xml の StartupTask の TaskId */
const STARTUP_TASK_ID = 'Mawok';

/** テスト用の置き場 (EXE 版と同じ場所) のログのファイル */
export const E2E_LOG_FILE = path.join(APP_DATA_DIRS.local, 'logs', 'Mawok.log');

/** `just msix` が作る MSIX のパス (版番号は tauri.conf.json から) */
export function builtMsixPath() {
	return path.join(
		repoRoot,
		'src-tauri',
		'target',
		'release',
		'bundle',
		'msix',
		`Mawok_${APP_VERSION}_x64.msix`
	);
}

/**
 * 入っている MSIX 版。入っていなければ null
 *
 * @returns {Promise<{ familyName: string, installLocation: string, version: string } | null>}
 */
export async function readPackage() {
	const stdout = await runPowerShell(
		`
$p = Get-AppxPackage -Name $args[0]
if ($null -eq $p) { return 'null' }
ConvertTo-Json -Compress -InputObject @{ familyName = $p.PackageFamilyName; installLocation = $p.InstallLocation; version = [string]$p.Version }
`,
		[PACKAGE_NAME]
	);
	return JSON.parse(stdout.trim());
}

/** パッケージの AUMID (スタートメニューからの起動に使う名前) */
function appUserModelId(pkg) {
	return `${pkg.familyName}!${APPLICATION_ID}`;
}

/** MSIX を入れる。同じ版番号のまま上から入れられないので、先に `removePackage` で外しておく */
export async function addPackage(msixPath) {
	await runPowerShell('Add-AppxPackage -Path $args[0]', [msixPath]);
}

/** MSIX 版を外す。入っていなければ何もしない */
export async function removePackage() {
	await runPowerShell('Get-AppxPackage -Name $args[0] | Remove-AppxPackage', [PACKAGE_NAME]);
}

/** 動いている mawok.exe を終わらせ、いなくなるまで待つ */
export async function stopMawok() {
	await runPowerShell('Stop-Process -Name mawok -Force -ErrorAction SilentlyContinue');
	await waitFor(isMawokRunning, (running) => !running, {
		label: 'mawok.exe の終了',
		timeout: 10000
	});
}

/**
 * mawok.exe を、同期で終わらせる。待たない。中断のシグナルを受けたときに、非同期の後始末より先に止めるのに使う
 * (パッケージの中から起動した Mawok はコンソールの外で動いているので、Ctrl+C では止まらない)
 */
export function stopMawokSync() {
	try {
		execFileSync('taskkill', ['/F', '/IM', 'mawok.exe'], { stdio: 'ignore' });
	} catch {
		// 動いていなければ失敗するが、それでよい
	}
}

/** 動いている mawok.exe の実行ファイルのパスの一覧 (パッケージの版か EXE 版かを見分けるのに使う) */
export async function listRunningMawokPaths() {
	const stdout = await runPowerShell(
		'ConvertTo-Json -Compress -InputObject @(@(Get-Process -Name mawok -ErrorAction SilentlyContinue).Path)'
	);
	return JSON.parse(stdout.trim() || '[]');
}

/** EXE 版を、実行ファイルのパスから起動する */
export async function launchExecutable(exePath) {
	await runPowerShell('Start-Process -FilePath $args[0]', [exePath]);
}

/**
 * パッケージの中から、CDP を `port` で開けて mawok.exe を起動し、下書きの画面が読み込まれるまで待つ。
 * WebView2 は環境変数 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` を読むので、それを付けた cmd を
 * `Invoke-CommandInDesktopPackage` でパッケージの中に起こし、そこから mawok.exe を始める。
 * `env` は、mawok.exe に足して渡す環境変数 (値に空白や cmd の記号を入れない)
 */
export async function launchInPackage(pkg, port, env = {}) {
	// 置き場の名前を e2e で決め打ちしているので、呼ぶ側の値で替えさせない
	env = { ...env, [PROFILE_ENV]: PROFILE };
	const exe = path.join(pkg.installLocation, 'mawok.exe');
	const extra = Object.entries(env)
		.map(([name, value]) => `set ${name}=${value}&& `)
		.join('');
	await runPowerShell(
		`
Invoke-CommandInDesktopPackage -PackageFamilyName $args[0] -AppId $args[1] -Command 'cmd.exe' -Args ('/c set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=' + $args[2] + '&& ' + $args[4] + 'start "" "' + $args[3] + '"')
`,
		[pkg.familyName, APPLICATION_ID, String(port), exe, extra]
	);
	await waitFor(
		() =>
			evaluate(
				port,
				"document.readyState === 'complete' && !!document.querySelector('textarea')"
			).catch(() => false),
		(ready) => ready === true,
		{ label: 'パッケージの中から起動した下書きの画面の読み込み', timeout: 30000, interval: 500 }
	);
}

/** ふつうの起動 (スタートメニューから開くのと同じ) */
export async function launchNormally(pkg) {
	await runPowerShell('Start-Process ("shell:AppsFolder\\" + $args[0])', [appUserModelId(pkg)]);
}

// スタートメニューから起動した Mawok にプロファイル (MAWOK_PROFILE) を渡すため、利用者の環境変数に書いている間の記録。
// 中断されても、Ctrl+C ならその場で、強制終了なら次の実行が消す (e2e/.gitignore 済み)
const PROFILE_ENV_RECORD_PATH = recordPath('.msix-profile-env.json');

/** 利用者の環境変数に `value` を書く (null なら消す) と、エクスプローラーに環境変数が変わったことを知らせるスクリプト */
function userEnvironmentScript(value) {
	return `
if (-not ([System.Management.Automation.PSTypeName]'E2EMsixEnvironment').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class E2EMsixEnvironment {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint msg, UIntPtr wParam, string lParam, uint flags, uint timeout, out UIntPtr result);
}
"@
}
${
	value === null
		? `Remove-ItemProperty -Path HKCU:\\Environment -Name '${PROFILE_ENV}' -ErrorAction SilentlyContinue`
		: `Set-ItemProperty -Path HKCU:\\Environment -Name '${PROFILE_ENV}' -Value '${value}' -Type String`
}
# HWND_BROADCAST に WM_SETTINGCHANGE ("Environment") を送る。エクスプローラーは、これを受けて環境変数を読み直す
# 返り値が 0 なら送れていない (HWND_BROADCAST では、窓ごとの期限切れは返り値に出ない)。エクスプローラーが読み直していないので落とす
$result = [UIntPtr]::Zero
if ([E2EMsixEnvironment]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, 'Environment', 2, 5000, [ref]$result) -eq [IntPtr]::Zero) {
    throw "WM_SETTINGCHANGE (Environment) を送り切れませんでした"
}
`;
}

/**
 * スタートメニューから開くのと同じ形 (`shell:AppsFolder` の AUMID) で起動し、テスト用のプロファイルで動いて、画面の読み込み (ログの page ready) が済むまで待つ。
 * 起動のログ (packaged) の直後はまだホットキーを受けないことがある (Windows 11 の実機で、直後に送ったホットキーが届かなかった)。
 * この起動は呼んだプロセスでなくエクスプローラーが子として始めるので、環境変数はエクスプローラーのものを受け継ぎ、
 * `launchInPackage` のようには渡せない (Windows 11 の実機で、親が explorer.exe になり、呼んだ側の環境変数が届かないことを確かめた)。
 * FIX: そこで、利用者の環境変数 (HKCU\Environment) に MAWOK_PROFILE を書いてエクスプローラーに読み直させ、起動したらすぐ消す。
 * 書いたままにすると、利用者がその後に起動する常用の Mawok までテスト用の置き場で動くので、記録を残して必ず消す
 */
export async function launchFromStartMenu(pkg) {
	// 空の値も、開発版を常用の置き場で動かす意味を持つ (docs/platform.md「プロファイル」) ので、値があるかで見る
	const existing = await runPowerShell(
		`if ((Get-Item -Path HKCU:\\Environment).GetValueNames() -contains '${PROFILE_ENV}') { 'yes' } else { 'no' }`
	);
	if (existing.trim() !== 'no') {
		throw new Error(
			`利用者の環境変数に ${PROFILE_ENV} があります。テストが書き換えないよう、消してから回してください`
		);
	}
	const mark = markLog(E2E_LOG_FILE);
	writeJsonAtomicSync(PROFILE_ENV_RECORD_PATH, { savedAt: new Date().toISOString() });
	let launchError;
	try {
		await runPowerShell(userEnvironmentScript(PROFILE));
		await launchNormally(pkg);
		await waitFor(
			() => readLogSince(E2E_LOG_FILE, mark),
			(text) => text.includes('packaged (MSIX): true') && text.includes('page ready (main'),
			{
				label: 'スタートメニューから起動した Mawok が、テスト用の置き場のログに書く',
				timeout: 30000
			}
		);
	} catch (error) {
		launchError = error;
	}
	// 消せなかったら記録を残す (後始末と次の実行が消し直す)。起動の側でも落ちていれば、両方の誤りを出す
	try {
		await runPowerShell(userEnvironmentScript(null));
	} catch (error) {
		const cleanupError = new Error(
			`利用者の環境変数の ${PROFILE_ENV} を消せませんでした: ${error.message}`,
			{ cause: error }
		);
		if (launchError) {
			throw new AggregateError([launchError, cleanupError], cleanupError.message, { cause: error });
		}
		throw cleanupError;
	}
	fs.rmSync(PROFILE_ENV_RECORD_PATH, { force: true });
	if (launchError) throw launchError;
}

/**
 * 前の回が中断されて、利用者の環境変数に MAWOK_PROFILE が残っていれば消す。
 * 同期で動くので、中断のシグナルを受けたときにも呼べる
 */
export function recoverProfileEnvIfAny() {
	if (!fs.existsSync(PROFILE_ENV_RECORD_PATH)) return false;
	console.warn(`[msix] 前の実行で利用者の環境変数に書いた ${PROFILE_ENV} を消します`);
	execFileSync('powershell', powerShellArgs(userEnvironmentScript(null)), { stdio: 'ignore' });
	fs.rmSync(PROFILE_ENV_RECORD_PATH, { force: true });
	return true;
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

/**
 * サインアウト・シャットダウンのときに OS が送る終了の知らせ (WM_QUERYENDSESSION・WM_ENDSESSION) を、
 * Restart Manager で `pid` のアプリに送る (強制の終了は付けない)。Restart Manager は、アプリのウィンドウに
 * 同じ2つのメッセージを、lParam を ENDSESSION_CLOSEAPP にして送る (サインアウトは ENDSESSION_LOGOFF、シャットダウンは 0)。
 * Mawok が使う tao は lParam を読まずに、WM_ENDSESSION で終了の処理 (Tauri の RunEvent::Exit) を通して終わるので、
 * サインアウト・シャットダウンと同じ道を通る。アプリが終わらなければ、RmShutdown が ERROR_FAIL_SHUTDOWN (351) を返す
 */
export async function requestSessionEnd(pid) {
	if (pid === null) throw new Error('終了の知らせを送る mawok.exe が動いていません');
	const stdout = await runPowerShell(
		`
if (-not ([System.Management.Automation.PSTypeName]'E2EMsixRestartManager').Type) {
Add-Type @"
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public static class E2EMsixRestartManager {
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

    // 失敗した段と Win32 のエラーの番号を返す。済めば空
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
[E2EMsixRestartManager]::Shutdown([int]$args[0])
`,
		[String(pid)]
	);
	const failure = stdout.trim();
	if (failure !== '')
		throw new Error(`Restart Manager で終了の知らせを送れませんでした: ${failure}`);
}

/**
 * フォーカスのある要素の値 (UI Automation の ValuePattern)。読めなければ null。
 * CDP の口を開けずに起動した Mawok の入力欄の中身を読むのに使う (WebView2 の入力欄は ValuePattern を持つ)
 */
export async function readFocusedValue() {
	const stdout = await runPowerShell(`
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
# フォーカスが移っている最中は要素が消えて読めないことがあるので、読めなければ null にして待つ側に読み直させる
try {
    $focused = [System.Windows.Automation.AutomationElement]::FocusedElement
    $pattern = $null
    if ($null -ne $focused -and $focused.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) {
        ConvertTo-Json -InputObject $pattern.Current.Value
    } else { 'null' }
} catch { 'null' }
`);
	return JSON.parse(stdout.trim() || 'null');
}

/** CDP の口に出ているページの一覧 */
async function listPages(port) {
	const response = await fetch(`http://127.0.0.1:${port}/json`);
	const targets = await response.json();
	return targets.filter((target) => target.type === 'page');
}

/** 画面ごとの URL のパス (下書きは `/`、設定は `/settings`) */
export const PAGE = Object.freeze({ draft: '/', settings: '/settings' });

/** ページの中で式を評価し、値を返す。Promise は待つ。例外は投げ直す。`page` は `PAGE` のどれか */
export async function evaluate(port, expression, { page = PAGE.draft } = {}) {
	const pages = await listPages(port);
	const target = pages.find((candidate) => new URL(candidate.url).pathname === page);
	if (!target) throw new Error(`CDP (${port}) に ${page} のページがありません`);
	const socket = new WebSocket(target.webSocketDebuggerUrl);
	try {
		await new Promise((resolve, reject) => {
			socket.onopen = resolve;
			socket.onerror = () => reject(new Error(`CDP (${port}) につなげません`));
		});
		const reply = await new Promise((resolve, reject) => {
			socket.onmessage = (event) => {
				const message = JSON.parse(event.data);
				if (message.id === 1) resolve(message);
			};
			socket.onerror = () => reject(new Error(`CDP (${port}) が切れました`));
			socket.send(
				JSON.stringify({
					id: 1,
					method: 'Runtime.evaluate',
					params: { expression, awaitPromise: true, returnByValue: true }
				})
			);
		});
		if (reply.error) throw new Error(`CDP の評価に失敗しました: ${JSON.stringify(reply.error)}`);
		if (reply.result.exceptionDetails) {
			const details = reply.result.exceptionDetails;
			throw new Error(details.exception?.description ?? details.text);
		}
		return reply.result.result.value;
	} finally {
		socket.close();
	}
}

/**
 * 画面が呼ぶのと同じコマンドを送る。コマンドの失敗 (Rust の Err) は、`{ error }` で返す
 *
 * @returns {Promise<{ ok: true, value: unknown } | { ok: false, error: unknown }>}
 */
async function invokeCommand(port, command, args = {}) {
	const expression = `window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)}).then((value) => ({ ok: true, value }), (error) => ({ ok: false, error }))`;
	return evaluate(port, expression);
}

/** `invokeCommand` で、失敗したら投げる */
export async function invokeOrThrow(port, command, args = {}) {
	const result = await invokeCommand(port, command, args);
	if (!result.ok) throw new Error(`${command} が失敗しました: ${JSON.stringify(result.error)}`);
	return result.value;
}

// StartupTask の状態は、パッケージのデータの下のレジストリに置かれる。
// 値は Windows.ApplicationModel.StartupTaskState と同じ (0: Disabled、1: DisabledByUser、2: Enabled)
function startupTaskKey(pkg) {
	return `HKCU:\\Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\SystemAppData\\${pkg.familyName}\\${STARTUP_TASK_ID}`;
}

export const STARTUP_TASK_STATE = Object.freeze({ disabled: 0, disabledByUser: 1, enabled: 2 });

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

/** StartupTask の状態の値を消す (まだ一度も読み書きされていない状態に戻す) */
export async function clearStartupTaskState(pkg) {
	await runPowerShell(
		'Remove-ItemProperty -LiteralPath $args[0] -Name State -ErrorAction SilentlyContinue',
		[startupTaskKey(pkg)]
	);
}

/**
 * StartupTask の状態を書き換える。Windows の設定の「スタートアップ アプリ」で切った状態 (DisabledByUser) を
 * 作るのに使う (State を 1 にすると RequestEnableAsync が DisabledByUser を返すことを、Windows 11 の実機で確かめた)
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

/**
 * Windows の設定を閉じ、その窓が前面から消えるまで待つ。
 * 止めた後も窓 (ApplicationFrameHost) はしばらく残り、消えるときに前面が替わる。待たずにトレイのメニューを出すと、
 * 出たばかりのメニューがその前面の入れ替わりで閉じ、項目を読めない
 */
export async function closeSystemSettings() {
	await runPowerShell(`
$settings = @(Get-Process -Name SystemSettings -ErrorAction SilentlyContinue)
if ($settings.Count -gt 0) {
    $settings | Stop-Process -Force -ErrorAction SilentlyContinue
    $settings | Wait-Process -Timeout 5 -ErrorAction SilentlyContinue
}
`);
	await waitFor(
		describeForegroundWindow,
		(text) => !/title=(設定|Settings) process=ApplicationFrameHost/.test(text),
		{ label: 'Windows の設定が前面から消える' }
	);
}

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
	return JSON.parse(stdout.trim() || '[]');
}

/**
 * エクスプローラーの窓を閉じる。Shell.Application の窓の `Quit()` は、Windows 11 のタブのあるエクスプローラーでは
 * 閉じない (Windows 11 の実機で確かめた) ので、窓に WM_CLOSE を送る
 */
async function closeExplorerWindow(hwnd) {
	await runPowerShell(
		`
if (-not ([System.Management.Automation.PSTypeName]'E2EMsixWindow').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class E2EMsixWindow {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
}
"@
}
[void][E2EMsixWindow]::PostMessage([IntPtr][long]$args[0], 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
`,
		[hwnd]
	);
	await waitFor(
		async () => (await listExplorerWindows()).some((window) => window.hwnd === hwnd),
		(open) => !open,
		{ label: 'エクスプローラーの窓が閉じる' }
	);
}

/**
 * `command` (reveal_log_file) を送り、新しく開いたエクスプローラーの窓の場所と選ばれた項目を返す。
 * 開いた窓は閉じる。選ばれた項目は、窓が開いてから少し遅れて付くので、付くまで待つ
 *
 * @returns {Promise<{ folder: string | null, selected: string[] }>}
 */
export async function revealAndRead(port, command) {
	const before = new Set((await listExplorerWindows()).map((window) => window.hwnd));
	await invokeOrThrow(port, command);
	const opened = await waitFor(
		async () => (await listExplorerWindows()).find((window) => !before.has(window.hwnd)) ?? null,
		(window) => window !== null && window.folder !== null && window.selected.length > 0,
		{ label: `${command} で開いたエクスプローラーの窓`, timeout: 15000, interval: 300 }
	);
	await closeExplorerWindow(opened.hwnd);
	return { folder: opened.folder, selected: opened.selected };
}

/**
 * タスクバーの、名前が `name` で始まるボタンを撮り、アイコンがアクセントカラーの下地に載っているかを見る。
 * 下地は、アクセントの色の一覧 (Explorer\\Accent の AccentPalette の8色) のどれかで塗られる
 * (Windows 11 の実機では palette[3])。ボタンの下の4分の1は、動いている印の線 (これもアクセントの色) なので数えない。
 * タスクバーの背景もアクセントの色 (暗いほう) に染まることがあるので、ボタンの隅の背景に近い色は数えない。
 * 下地に載ったボタンでは13%ほど、下地なしのアイコンでは (背景が染まっていても) 0だった
 *
 * @returns {Promise<{ name: string, width: number, height: number, counted: number, accent: number }>}
 */
export async function measureTaskbarIconPlate(name = 'Mawok') {
	const button = (await readTaskbarButtons()).find((candidate) => candidate.name.startsWith(name));
	if (!button) throw new Error(`タスクバーに「${name}」のボタンがありません`);
	const { x, y, width, height } = button.rect;
	const stdout = await runPowerShell(
		`${WINDOW_TYPE}
Add-Type -AssemblyName System.Drawing
$x = [int]$args[0]; $y = [int]$args[1]; $width = [int]$args[2]; $height = [int]$args[3]
$bitmap = New-Object System.Drawing.Bitmap $width, $height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($x, $y, 0, 0, $bitmap.Size)
$graphics.Dispose()
$palette = (Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent').AccentPalette
$rows = [int]($height * 0.75)
$background = $bitmap.GetPixel([int]($width * 0.15), [int]($height * 0.15))
$accent = 0
for ($py = 0; $py -lt $rows; $py++) {
    for ($px = 0; $px -lt $width; $px++) {
        $c = $bitmap.GetPixel($px, $py)
        if ([math]::Abs($c.R - $background.R) + [math]::Abs($c.G - $background.G) + [math]::Abs($c.B - $background.B) -le 40) { continue }
        for ($i = 0; $i -lt 8; $i++) {
            if ([math]::Abs($c.R - $palette[$i * 4]) + [math]::Abs($c.G - $palette[$i * 4 + 1]) + [math]::Abs($c.B - $palette[$i * 4 + 2]) -lt 30) { $accent++; break }
        }
    }
}
$bitmap.Dispose()
ConvertTo-Json -Compress -InputObject @{ counted = $width * $rows; accent = $accent }
`,
		[x, y, width, height].map(String)
	);
	return { name: button.name, width, height, ...JSON.parse(stdout.trim()) };
}

/** パッケージごとの場所 (`%LOCALAPPDATA%\Packages\<ファミリー名>`) */
export function packageDataDir(pkg) {
	return path.join(process.env.LOCALAPPDATA, 'Packages', pkg.familyName);
}

/** パッケージの LocalCache (AppData の下に作ったファイルが回される先) */
function localCacheDir(pkg) {
	return path.join(packageDataDir(pkg), 'LocalCache');
}

/** AppData の下に作られたファイルが回される先 (EXE 版のファイルが無い環境。docs/platform.md「Windows の MSIX 版」) */
export function redirectedDataDirs(pkg) {
	const cache = localCacheDir(pkg);
	return {
		roaming: path.join(cache, 'Roaming', PROFILE_IDENTIFIER),
		local: path.join(cache, 'Local', PROFILE_IDENTIFIER)
	};
}

// 試す前の状態 (入っていたか・StartupTask・動いていた Mawok) の記録。後始末が最後まで済むまで残す。
// Ctrl+C では config.mjs の後始末が process.exit で終わらせ、テストの後始末 (after) は走らないので、
// 次の回は、そのとき見える状態 (試した版が入ったまま、など) ではなく、この記録を元の状態として使う
const ORIGINAL_RECORD_PATH = recordPath('.msix-original.json');
// 元から入っていた MSIX 版の LocalCache の控え。EXE 版のファイルが無い環境の利用者は、設定・履歴・ログがここにあり、
// パッケージを外すとまるごと消えるので、外す前に写し、入れ直した後に戻す
const LOCAL_CACHE_BACKUP_DIR = recordPath('.msix-localcache');

/** 前の回が残した、試す前の状態の記録。なければ null */
export function readOriginalRecord() {
	return readBackupRecordSync(
		ORIGINAL_RECORD_PATH,
		(record) => record !== null && typeof record === 'object' && !Array.isArray(record),
		`${ORIGINAL_RECORD_PATH} が読めません。中身を確かめ、元の状態に戻してから消してください`
	);
}

export function writeOriginalRecord(original) {
	writeJsonAtomicSync(ORIGINAL_RECORD_PATH, { savedAt: new Date().toISOString(), ...original });
}

export function clearOriginalRecord() {
	fs.rmSync(ORIGINAL_RECORD_PATH, { force: true });
}

/**
 * 入っている MSIX 版の LocalCache を、e2e/ の下に写す。写したら `'copied'`、中身が無ければ `'empty'` を返す
 * (どちらも試す前の状態の記録に残し、後始末はそれを見て戻す)。
 * 前の控えが残っていれば、上書きせずに落とす (戻し損ねた利用者のデータかもしれない)。
 * 写す途中で落ちたら、写しかけの控えは消す (元の LocalCache はそのままなので、残すと次の回を止めるだけになる)
 *
 * @returns {Promise<'copied' | 'empty'>}
 */
export async function backupLocalCache(pkg) {
	if (fs.existsSync(LOCAL_CACHE_BACKUP_DIR)) {
		throw new Error(
			`前の回の LocalCache の控えが残っています: ${LOCAL_CACHE_BACKUP_DIR}。` +
				`${localCacheDir(pkg)} へ戻すか要らないことを確かめてから、消してください`
		);
	}
	const source = localCacheDir(pkg);
	if (!fs.existsSync(source) || fs.readdirSync(source).length === 0) return 'empty';
	// mawok.exe を止めた直後は、WebView2 の描画プロセスがまだ EBWebView の下のファイルを消していて、
	// 一覧に載ったファイルが写す前に消える (ENOENT)。つかまれているときと同じく、収まるまで試し直す
	await retryWhileLocked(
		`${source} を写す`,
		() => {
			try {
				fs.cpSync(source, LOCAL_CACHE_BACKUP_DIR, { recursive: true });
			} catch (error) {
				fs.rmSync(LOCAL_CACHE_BACKUP_DIR, { recursive: true, force: true });
				throw error;
			}
		},
		[...LOCKED_CODES, 'ENOENT']
	);
	return 'copied';
}

/**
 * 入れ直したパッケージの LocalCache を、試す前の中身にする。テスト中にできたものは消し、
 * `backup` が `'copied'` なら控えを写す (`'empty'` なら空にするだけ)。控えは消さない (後始末が全部済んでから
 * `clearLocalCacheBackup` で消す。途中で落ちたときに、次の回がもう一度戻せるように)
 */
export async function restoreLocalCache(pkg, backup) {
	const target = localCacheDir(pkg);
	if (backup === 'copied' && !fs.existsSync(LOCAL_CACHE_BACKUP_DIR)) {
		throw new Error(`LocalCache の控えがありません: ${LOCAL_CACHE_BACKUP_DIR}`);
	}
	await retryWhileLocked(`${target} を戻す`, () => {
		fs.rmSync(target, { recursive: true, force: true });
		if (backup === 'copied') fs.cpSync(LOCAL_CACHE_BACKUP_DIR, target, { recursive: true });
		else fs.mkdirSync(target, { recursive: true });
	});
}

// ファイルがつかまれているときのエラー。消せる形でつかまれたファイルは放されるまで残るので、
// 入れ物のフォルダーを消すところで ENOTEMPTY になる
const LOCKED_CODES = ['EPERM', 'EBUSY', 'EACCES', 'ENOTEMPTY'];

/**
 * `step` を、ファイルがつかまれている間は試し直す。mawok.exe が終わっても、WebView2 の描画プロセスが
 * しばらく中のファイルをつかんでいることがあるため
 */
async function retryWhileLocked(label, step, codes = LOCKED_CODES) {
	await waitFor(
		() => {
			try {
				step();
				return null;
			} catch (error) {
				if (codes.includes(error.code)) return error.message;
				throw error;
			}
		},
		(failure) => failure === null,
		{ label, timeout: 15000, interval: 500 }
	);
}

/** LocalCache の控えを消す。後始末が全部済んでから呼ぶ */
export function clearLocalCacheBackup() {
	fs.rmSync(LOCAL_CACHE_BACKUP_DIR, { recursive: true, force: true });
}

// EXE 版のファイルが無い環境を作るため、常用の設定・履歴のフォルダーを別の名前に変えて退かす。
// 退かしている間に中断されても次の実行で戻せるよう、何をどこへ退かしたかを e2e/ の下に残す (e2e/.gitignore 済み)
const HELD_RECORD_PATH = recordPath('.msix-held.json');
const HELD_SUFFIX = '.msix-check-held';

/**
 * 常用の設定・履歴のフォルダー (`APP_DATA_DIRS`) を、名前を変えて退かす。返ってきた `restore` で戻す。
 * 中身には触らない (写さず、名前を変えるだけ)。mawok.exe を止めた直後は、WebView2 の描画プロセスが
 * まだ %LOCALAPPDATA% の下のファイルをつかんでいて名前を変えられない (EPERM) ので、放すまで試し直す
 *
 * @returns {Promise<{ restore: () => void }>}
 */
export async function holdAppData() {
	if (fs.existsSync(HELD_RECORD_PATH)) {
		throw new Error(`前に退かしたフォルダーの記録が残っています: ${HELD_RECORD_PATH}`);
	}
	const moves = Object.values(APP_DATA_DIRS)
		.filter((dir) => fs.existsSync(dir))
		.map((dir) => ({ from: dir, to: dir + HELD_SUFFIX }));
	for (const move of moves) {
		if (fs.existsSync(move.to)) throw new Error(`退かす先がすでにあります: ${move.to}`);
	}
	writeJsonAtomicSync(HELD_RECORD_PATH, { savedAt: new Date().toISOString(), moves });
	const done = [];
	try {
		for (const move of moves) {
			await retryWhileLocked(`${move.from} を退かす`, () => fs.renameSync(move.from, move.to));
			done.push(move);
		}
	} catch (error) {
		restoreMoves(done);
		fs.rmSync(HELD_RECORD_PATH, { force: true });
		throw error;
	}
	return {
		restore() {
			restoreMoves(moves);
			fs.rmSync(HELD_RECORD_PATH, { force: true });
		}
	};
}

/**
 * 退かしたフォルダーを元の名前に戻す。元の場所に、退かしている間にできたフォルダーがあれば、
 * 消さずに `.msix-check-leftover-<時刻>` の名前にして横へ置く (MSIX 版は回された先に書くので、ふつうはできない)
 */
function restoreMoves(moves) {
	for (const move of moves) {
		if (!fs.existsSync(move.to)) continue;
		if (fs.existsSync(move.from)) {
			const aside = `${move.from}.msix-check-leftover-${Date.now()}`;
			fs.renameSync(move.from, aside);
			console.warn(`[msix] 退かしている間に ${move.from} ができていたので、${aside} に移しました`);
		}
		fs.renameSync(move.to, move.from);
	}
}

/**
 * 前回の実行が中断されて、退かしたフォルダーが残っていれば戻す。同期で動くので、中断のシグナルを受けたときにも呼べる
 */
export function recoverHeldAppDataIfAny() {
	const record = readBackupRecordSync(
		HELD_RECORD_PATH,
		isValidHeldAppDataRecord,
		`${HELD_RECORD_PATH} の内容が読めません。${Object.values(APP_DATA_DIRS).join('・')} と、` +
			`その名前に ${HELD_SUFFIX} を付けたフォルダーを確かめ、戻してからこのファイルを消してください`
	);
	if (record === null) return false;
	console.warn(`[msix] 前回の実行 (${record.savedAt}) で退かしたフォルダーを戻します`);
	restoreMoves(record.moves);
	fs.rmSync(HELD_RECORD_PATH, { force: true });
	return true;
}

function isValidHeldAppDataRecord(record) {
	return (
		record !== null &&
		typeof record === 'object' &&
		Array.isArray(record.moves) &&
		record.moves.every(
			(move) =>
				typeof move.from === 'string' &&
				typeof move.to === 'string' &&
				move.to === move.from + HELD_SUFFIX
		)
	);
}
