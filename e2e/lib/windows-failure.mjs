// Windows の確認が落ちた時点の記録 (画面と、プロセスと窓の一覧)
import path from 'node:path';
import { createFailureRecorder, errorText, recordFailure } from './failure-record.mjs';
import { runPowerShell } from './os.mjs';
import { sleep } from './wait.mjs';

/** 記録 (画面・ログ) の置き場。流し手が手元へ持ち帰る */
export const OUT_DIR =
	process.env.MAWOK_CHECK_OUT ?? path.resolve(import.meta.dirname, '..', 'windows', 'out');

/** 画面全体を `file` に PNG で撮る */
export async function captureScreen(file) {
	await runPowerShell(
		`
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
$bitmap.Save($args[0], [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose(); $bitmap.Dispose()
`,
		[file]
	);
}

/** 見えている窓 (手前から) と、mawok.exe の見えていない窓・プロセス。前面の窓は `foreground` が true */
async function desktopState() {
	const stdout = await runPowerShell(`
if (-not ([System.Management.Automation.PSTypeName]'E2EWindowList').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class E2EWindowList {
    public delegate bool Callback(IntPtr hWnd, IntPtr lParam);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [DllImport("user32.dll")] public static extern bool EnumWindows(Callback callback, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsHungAppWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassNameW(IntPtr hWnd, StringBuilder text, int max);
    // GetWindowText は、応答しないプロセスの窓では待たされうるので、待たないほうを使う
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int InternalGetWindowText(IntPtr hWnd, StringBuilder text, int max);
}
"@
}
$names = @{}
Get-Process | ForEach-Object { $names[[uint32]$_.Id] = $_.ProcessName }
$front = [E2EWindowList]::GetForegroundWindow()
$windows = New-Object System.Collections.ArrayList
$callback = [E2EWindowList+Callback]{
    param($hWnd, $lParam)
    $procId = [uint32]0
    [void][E2EWindowList]::GetWindowThreadProcessId($hWnd, [ref]$procId)
    $visible = [E2EWindowList]::IsWindowVisible($hWnd)
    if (-not $visible -and $names[$procId] -ne 'mawok') { return $true }
    $title = New-Object System.Text.StringBuilder 256
    [void][E2EWindowList]::InternalGetWindowText($hWnd, $title, 256)
    $class = New-Object System.Text.StringBuilder 256
    [void][E2EWindowList]::GetClassNameW($hWnd, $class, 256)
    $rect = New-Object E2EWindowList+RECT
    [void][E2EWindowList]::GetWindowRect($hWnd, [ref]$rect)
    [void]$windows.Add([ordered]@{
        hwnd = $hWnd.ToInt64(); process = $names[$procId]; pid = $procId; title = $title.ToString(); class = $class.ToString()
        visible = $visible; foreground = ($hWnd -eq $front); hung = [E2EWindowList]::IsHungAppWindow($hWnd)
        left = $rect.Left; top = $rect.Top; width = $rect.Right - $rect.Left; height = $rect.Bottom - $rect.Top
    })
    return $true
}
[void][E2EWindowList]::EnumWindows($callback, [IntPtr]::Zero)
$mawok = @(Get-CimInstance Win32_Process -Filter "Name='mawok.exe'" | ForEach-Object {
    [ordered]@{ pid = $_.ProcessId; parent = $_.ParentProcessId; started = $_.CreationDate.ToString('o'); commandLine = $_.CommandLine }
})
ConvertTo-Json -Compress -Depth 4 -InputObject ([ordered]@{ mawok = $mawok; windows = @($windows) })
`);
	return JSON.parse(stdout);
}

/** 落ちた時点の画面と、エラーの文・プロセスと窓の一覧を `OUT_DIR` に置き、置いた先を返す。どれも投げない */
function captureFailure(name, { error } = {}) {
	return recordFailure({
		dir: OUT_DIR,
		name: `failure ${name}`,
		tag: 'windows-check',
		screenshot: captureScreen,
		state: async () => ({
			error: errorText(error),
			...(await desktopState().catch((failure) => ({ stateError: failure.message })))
		})
	});
}

export const { recordError, recordBeforeCleanup } = createFailureRecorder(captureFailure);

/** OS が落ちたことをイベントログに書くまでの待ち (ミリ秒) */
const LOG_DELAY = 3000;

/** `since` (Date) から後に、mawok.exe が落ちたか固まったと OS がイベントログに残した数 */
export async function countCrashes(since) {
	await sleep(LOG_DELAY);
	const stdout = await runPowerShell(
		`
try {
    $events = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = @('Application Error', 'Windows Error Reporting', 'Application Hang'); StartTime = [datetime]::Parse($args[0]) } -ErrorAction Stop)
} catch {
    # 1件も無いときもエラーになる
    if ($_.FullyQualifiedErrorId -notlike 'NoMatchingEventsFound*') { throw }
    $events = @()
}
@($events | Where-Object { $_.Message -match 'mawok\\.exe' }).Count
`,
		[since.toISOString()]
	);
	const count = Number(stdout.trim());
	if (!Number.isInteger(count) || stdout.trim() === '')
		throw new Error(`イベントログの件数を読めません: ${stdout}`);
	return count;
}
