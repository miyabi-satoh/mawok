import { execFile, spawn } from 'node:child_process';
import { promisify } from 'node:util';
import { DRAFT_TITLE } from './app-conf.mjs';

/**
 * PowerShell に `script` を渡す引数を作る。
 *
 * 素朴に `-Command <script>` で日本語を渡すと、コンソールのコードページ (既定では
 * Shift_JIS のことが多い) 経由でエンコードが化ける。`-EncodedCommand` (UTF-16LE を
 * Base64 にしたもの) で渡し、標準出力のエンコーディングも明示的に UTF-8 にすることで避ける。
 * 進捗の表示 (Add-Type などが出す) は、標準エラーを繋いだままだと CLIXML として流れ込み、
 * 本来のエラーの文言を埋もれさせるので止める。
 * 終わるまで待たずに動かし続けるプロセス (spawn) にも使う
 */
export function powerShellArgs(script) {
	const wrapped = `[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)\n$ProgressPreference = 'SilentlyContinue'\n$ErrorActionPreference = 'Stop'\n${script}`;
	const encoded = Buffer.from(wrapped, 'utf16le').toString('base64');
	return ['-NoProfile', '-EncodedCommand', encoded];
}

// 呼ぶたびに PowerShell を起動すると、起動だけで 0.4 秒ほどかかり、Add-Type の C# のコンパイルも毎回やり直しになる
// (draft-buttons では、これが合計の 9 割近くを占めていた)。PowerShell を1つ立ち上げたままにし、スクリプトを標準入力へ
// 1行ずつ流して、結果を標準出力の1行で受け取る。読み込んだ型はプロセスに残り、同じ定義の Add-Type は2回目から何もしない
// (定義が違うとエラーになるので、同じ名前の型を別の中身で定義し直さないこと)。
// **ハンドルや座標など毎回変わる値は、スクリプトに埋め込まず `args` で渡す** (スクリプトの中では `$args[0]` などで読む)。
// スクリプトは中身ごとに検査され、C# のソースを含むスクリプトは中身が変わるたびに 0.5〜1 秒かかる (同じ中身なら覚えていて数 ms。
// Windows の AMSI と見られる)。値を埋め込むと、クリックのたびに検査し直しになる。
// スクリプトと `args` は JSON にし、UTF-8 を Base64 にして渡す。結果は「@@e2e」の印、「ok か error」、UTF-8 を Base64 にした本文を1行で返す
// (改行や日本語を1行に収めるため)。
// 結果は標準出力を使って返すので、スクリプトの中で Write-Host や [Console]::Out に書かないこと (印のない行は、読み飛ばして警告を出す)。
// スクリプトは呼ぶたびに子のスコープで動くので、変数は次の呼び出しに残らない。
// 立ち上げたプロセスは標準入力が閉じると終わる。テストのプロセスが落ちたり強制終了されたりしてもパイプが閉じるので、残らない
const HOST_SCRIPT = `
# 警告などは、出力をパイプにしていると標準出力に混ざり、応答の行と取り違えるので出さない
$WarningPreference = 'SilentlyContinue'
$VerbosePreference = 'SilentlyContinue'
$InformationPreference = 'SilentlyContinue'
$utf8 = [System.Text.UTF8Encoding]::new($false)
$blocks = @{}
while ($true) {
    $line = [Console]::In.ReadLine()
    if ($null -eq $line) { break }
    try {
        $request = $utf8.GetString([Convert]::FromBase64String($line)) | ConvertFrom-Json
        if (-not $blocks.ContainsKey($request.script)) { $blocks[$request.script] = [ScriptBlock]::Create($request.script) }
        $arguments = @($request.args)
        $items = @(& $blocks[$request.script] @arguments)
        $text = ($items | ForEach-Object { if ($_ -is [string]) { $_ } else { ($_ | Out-String -Width 4096).TrimEnd() } }) -join "\`n"
        if ($items.Count -gt 0) { $text += "\`n" }
        $status = 'ok'
    } catch {
        $text = $_ | Out-String -Width 4096
        $status = 'error'
    }
    [Console]::Out.WriteLine('@@e2e ' + $status + ' ' + [Convert]::ToBase64String($utf8.GetBytes($text)))
    [Console]::Out.Flush()
}
`;

/** 立ち上げたままの PowerShell。まだ起動していないか、終わった後は null */
let host = null;
/** 1つのプロセスに1つずつ流すための順番待ち */
let queue = Promise.resolve();

function startHost() {
	const child = spawn('powershell', powerShellArgs(HOST_SCRIPT), {
		stdio: ['pipe', 'pipe', 'inherit'],
		windowsHide: true
	});
	const self = { child, pending: [] };
	let buffered = '';
	child.stdout.setEncoding('utf8');
	child.stdout.on('data', (chunk) => {
		buffered += chunk;
		for (let index = buffered.indexOf('\n'); index >= 0; index = buffered.indexOf('\n')) {
			const line = buffered.slice(0, index).trim();
			buffered = buffered.slice(index + 1);
			const [marker, status, payload = ''] = line.split(' ');
			if (marker !== '@@e2e') {
				// スクリプトが標準出力に直接書いた行。応答と取り違えて、以降の対応がずれないよう読み飛ばす
				if (line) console.warn(`[e2e] PowerShell が応答以外の行を出しました: ${line}`);
				continue;
			}
			const request = self.pending.shift();
			if (self.pending.length === 0) child.stdout.unref();
			if (!request) continue;
			const text = Buffer.from(payload, 'base64').toString('utf8');
			if (status === 'ok') request.resolve(text);
			else request.reject(new Error(`PowerShell のスクリプトが失敗しました: ${text.trim()}`));
		}
	});
	const fail = (error) => {
		if (host === self) host = null;
		for (const request of self.pending.splice(0)) request.reject(error);
	};
	child.once('error', fail);
	child.once('exit', (code, signal) =>
		fail(new Error(`立ち上げたままの PowerShell が終わりました (code=${code}, signal=${signal})`))
	);
	// 待っている間に ref しているのは標準出力だけなので、落ちたときは exit より先に閉じたことで気づく
	// (unref した child の exit を待っていると、届く前にイベントループが空になってテストのプロセスが終わることがある)
	child.stdout.once('close', () =>
		fail(new Error('立ち上げたままの PowerShell の標準出力が閉じました'))
	);
	// Ctrl+C は同じコンソールの PowerShell にも届き、先に終わっていることがある。そのとき書き込もうとして落ちないようにする
	child.stdin.on('error', () => {});
	// 待っている結果がないときは、テストのプロセスがこの子を待たずに終われるようにする (終わればパイプが閉じ、PowerShell も終わる)
	child.unref();
	child.stdin.unref();
	child.stdout.unref();
	return self;
}

function send(script, args) {
	host ??= startHost();
	const current = host;
	return new Promise((resolve, reject) => {
		current.pending.push({ resolve, reject });
		current.child.stdout.ref();
		const request = Buffer.from(JSON.stringify({ script, args }), 'utf8').toString('base64');
		current.child.stdin.write(`${request}\n`);
	});
}

/**
 * PowerShell でスクリプトを実行し、出力を文字列で返す (出力があれば、末尾に改行が1つ付く)。失敗したら、PowerShell のエラーの文言で失敗させる。
 * 毎回変わる値は `args` (文字列か数値の配列) で渡し、スクリプトの中では `$args[0]` などで読む (上の HOST_SCRIPT の説明を参照)
 *
 * @param {string} script
 * @param {(string | number)[]} [args]
 */
export function runPowerShell(script, args = []) {
	const result = queue.then(() => send(script, args));
	queue = result.catch(() => {});
	return result;
}

/** OS のグローバルホットキーとして Ctrl+Shift+Space を送る (SendKeys 経由。RegisterHotKey はフォーカスに関係なく反応する) */
export async function sendGlobalHotkey() {
	await runPowerShell(
		`Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('^+ ')`
	);
}

/** OS のクリップボードを読む */
export async function getClipboard() {
	const stdout = await runPowerShell('Get-Clipboard -Raw');
	// Get-Clipboard -Raw は末尾に改行を付けない想定だが、PowerShell 側の出力に
	// 余計な改行が付くことがあるため、末尾の改行だけ落とす (中身の改行は保持する)
	return stdout.replace(/\r?\n$/, '');
}

/**
 * OS のクリップボードに値をセットする (テスト前の初期化用)。
 * 立ち上げたままの PowerShell で書くと、そのプロセスがクリップボードの持ち主のまま残り、メッセージを処理しないので、
 * ほかのプロセス (アプリのコピーも) がクリップボードに書くときに数秒待たされる。書くたびに PowerShell を起動し、
 * 書き終えたら終わらせる (値は -EncodedCommand で渡すので、日本語も化けない)
 */
export async function setClipboard(value) {
	const escaped = value.replace(/'/g, "''");
	await promisify(execFile)('powershell', powerShellArgs(`Set-Clipboard -Value '${escaped}'`));
}

/** mawok.exe が動いているか */
export async function isMawokRunning() {
	const stdout = await runPowerShell(
		`if (Get-Process -Name mawok -ErrorAction SilentlyContinue) { 'yes' } else { 'no' }`
	);
	return stdout.trim() === 'yes';
}

// EnumWindows で mawok.exe の各ウィンドウの実際の表示状態 (IsWindowVisible) を見る。
const WIN32_HELPER_TYPE = `
if (-not ([System.Management.Automation.PSTypeName]'E2EWin32').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class E2EWin32 {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr hWndParent, EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
}
"@
}
`;

/**
 * mawok.exe が持つトップレベルウィンドウそれぞれの { hwnd, title, visible, isForeground } を返す
 * (hwnd は 10 進の文字列)。
 * 下書きウィンドウは常に title === DRAFT_TITLE で、設定ウィンドウは
 * 表示言語に応じた文言 ("設定" / "Settings") になる (crates/core/src/i18n.rs の settings_title)
 */
async function getMawokWindowStates() {
	const script = `${WIN32_HELPER_TYPE}
$procIds = @(Get-Process -Name mawok -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
$fg = [E2EWin32]::GetForegroundWindow()
$results = New-Object System.Collections.Generic.List[Object]
$callback = {
	param($hWnd, $lParam)
	$procId = 0
	[E2EWin32]::GetWindowThreadProcessId($hWnd, [ref]$procId) | Out-Null
	if ($procIds -contains $procId) {
		$sb = New-Object System.Text.StringBuilder 256
		[E2EWin32]::GetWindowText($hWnd, $sb, 256) | Out-Null
		$results.Add([PSCustomObject]@{
			hwnd = $hWnd.ToInt64().ToString()
			title = $sb.ToString()
			visible = [bool]([E2EWin32]::IsWindowVisible($hWnd))
			isForeground = ($hWnd -eq $fg)
		})
	}
	return $true
}
[E2EWin32]::EnumWindows($callback, [IntPtr]::Zero) | Out-Null
, $results | ConvertTo-Json -Compress
`;
	const stdout = await runPowerShell(script);
	const trimmed = stdout.trim();
	if (!trimmed) return [];
	const parsed = JSON.parse(trimmed);
	return Array.isArray(parsed) ? parsed : [parsed];
}

/** 前面のウィンドウのハンドル (10進の文字列。ウィンドウがなければ '0') */
export async function getForegroundWindowHandle() {
	const stdout = await runPowerShell(
		`${WIN32_HELPER_TYPE}\n[E2EWin32]::GetForegroundWindow().ToInt64()`
	);
	return stdout.trim();
}

/** 下書きウィンドウが実際に (ネイティブウィンドウとして) 表示されているか */
export async function isDraftWindowVisible() {
	const windows = await getMawokWindowStates();
	return windows.some((w) => w.title === DRAFT_TITLE && w.visible);
}

// クリップボードに載っている形式の一覧を読む。履歴に残さない印は、本文とは別の「形式」として
// 同じクリップボードに載る (arboard の exclude_from_monitoring が
// `ExcludeClipboardContentFromMonitorProcessing` を登録して置く) ので、印が付いたかどうかは
// 形式の名前で見る。標準の形式 (CF_UNICODETEXT など) には名前がなく、GetClipboardFormatName が
// 0 を返すので、その場合は番号を文字列にして返す
const CLIPBOARD_FORMATS_TYPE = `
if (-not ([System.Management.Automation.PSTypeName]'E2EClipboardFormats').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class E2EClipboardFormats {
    [DllImport("user32.dll", SetLastError = true)] public static extern bool OpenClipboard(IntPtr hWndNewOwner);
    [DllImport("user32.dll", SetLastError = true)] public static extern bool CloseClipboard();
    [DllImport("user32.dll", SetLastError = true)] public static extern uint EnumClipboardFormats(uint format);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClipboardFormatName(uint format, StringBuilder lpszFormatName, int cchMaxCount);
}
"@
}
`;

/**
 * 今クリップボードに載っている形式の名前の一覧。登録された形式は名前 (例:
 * `ExcludeClipboardContentFromMonitorProcessing`)、標準の形式は番号の文字列で返す。
 * ほかのアプリがクリップボードを開いている間は開けないので、少し待って数回試す
 */
export async function getClipboardFormats() {
	const stdout = await runPowerShell(`${CLIPBOARD_FORMATS_TYPE}
$opened = $false
for ($attempt = 0; $attempt -lt 20; $attempt++) {
    if ([E2EClipboardFormats]::OpenClipboard([IntPtr]::Zero)) { $opened = $true; break }
    Start-Sleep -Milliseconds 50
}
if (-not $opened) { throw 'クリップボードを開けませんでした' }
try {
    $names = New-Object System.Collections.Generic.List[string]
    $format = [E2EClipboardFormats]::EnumClipboardFormats(0)
    while ($format -ne 0) {
        $sb = New-Object System.Text.StringBuilder 256
        $length = [E2EClipboardFormats]::GetClipboardFormatName($format, $sb, 256)
        if ($length -gt 0) { $names.Add($sb.ToString()) } else { $names.Add([string]$format) }
        $format = [E2EClipboardFormats]::EnumClipboardFormats($format)
    }
    ConvertTo-Json -InputObject @($names) -Compress
} finally {
    [void][E2EClipboardFormats]::CloseClipboard()
}
`);
	return JSON.parse(stdout.trim());
}

/** 動いている mawok.exe のプロセス ID の一覧 */
async function listMawokProcessIds() {
	const stdout = await runPowerShell(
		'ConvertTo-Json -InputObject @(@(Get-Process -Name mawok -ErrorAction SilentlyContinue).Id) -Compress'
	);
	return JSON.parse(stdout.trim() || '[]');
}

/** mawok.exe のプロセスの数 */
export async function countMawokProcesses() {
	return (await listMawokProcessIds()).length;
}

/**
 * 動いている mawok.exe のプロセス ID。E2E は single-instance で1つしか動かさないので、
 * 2つ以上あればテストの前提が崩れている。動いていなければ null
 */
export async function getMawokProcessId() {
	const ids = await listMawokProcessIds();
	if (ids.length > 1)
		throw new Error(`mawok.exe が ${ids.length} 個動いています: ${ids.join(', ')}`);
	return ids[0] ?? null;
}

/**
 * 前面のウィンドウを、ハンドル・タイトル・プロセス名で言い表す (思わぬウィンドウが前面に出て落ちたときの手がかり)
 */
export async function describeForegroundWindow() {
	const stdout = await runPowerShell(`${WIN32_HELPER_TYPE}
$fg = [E2EWin32]::GetForegroundWindow()
$sb = New-Object System.Text.StringBuilder 256
[E2EWin32]::GetWindowText($fg, $sb, 256) | Out-Null
$procId = 0
[E2EWin32]::GetWindowThreadProcessId($fg, [ref]$procId) | Out-Null
$name = (Get-Process -Id $procId -ErrorAction SilentlyContinue).ProcessName
"hwnd=$($fg.ToInt64()) title=$($sb.ToString()) process=$name"`);
	return stdout.trim();
}

/** 表示中で、タイトルが `title` の Mawok のウィンドウのハンドル (10 進の文字列)。なければ null */
export async function findVisibleMawokWindow(title) {
	const windows = await getMawokWindowStates();
	return windows.find((w) => w.title === title && w.visible)?.hwnd ?? null;
}

/** 表示中の下書きウィンドウのハンドル (10 進の文字列)。表示されていなければ失敗させる */
export async function getDraftWindowHandle() {
	const windows = await getMawokWindowStates();
	const draft = windows.find((w) => w.title === DRAFT_TITLE && w.visible);
	if (!draft) throw new Error('表示中の下書きウィンドウが見つかりません');
	return draft.hwnd;
}
