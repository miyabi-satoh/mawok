// Windows の確認で、mawok.exe が終わるのを待つ。時間切れになったら、残っているプロセスが何を待っているかを、消える前に残す
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import { promisify } from 'node:util';
import { failureBase } from './failure-record.mjs';
import { mawokPids, powerShellArgs, runPowerShell } from './os.mjs';
import { waitFor } from './wait.mjs';
import { OUT_DIR, recordError } from './windows-failure.mjs';

/** 時間切れの後、プロセスが消えるまで待って時刻を読む長さ (ミリ秒)。過ぎても残っていれば、終わらないものとして記録する */
const GONE_TIMEOUT = 30000;
/** 記録の全体を打ち切る長さ (ミリ秒)。固まったプロセスのダンプが返らないことがありうる */
const RECORD_TIMEOUT = 90000;

/**
 * 残っているプロセス (`$args[0]`) のスレッドを JSON で返し、ハンドルを持っておく (消えた後も、終わった時刻を読める)。
 * 新しい PowerShell は、VM が遅いと起動に何秒もかかり、その間にプロセスが消えるので、立ち上げたままのもので読む
 */
const THREADS_SCRIPT = `
$process = Get-Process -Id $args[0] -ErrorAction SilentlyContinue
if ($null -eq $process) { return '{"gone":true}' }
$null = $process.Handle
$global:E2ELingering = $process
$threads = @($process.Threads | ForEach-Object {
    $waiting = $_.ThreadState -eq [System.Diagnostics.ThreadState]::Wait
    [ordered]@{ id = $_.Id; state = [string]$_.ThreadState; wait = $(if ($waiting) { [string]$_.WaitReason } else { $null }); cpuMs = $_.TotalProcessorTime.TotalMilliseconds }
})
ConvertTo-Json -Compress -Depth 3 -InputObject ([ordered]@{ readAt = [DateTime]::UtcNow.ToString('o'); threads = $threads })
`;

/** THREADS_SCRIPT が持ったプロセスの、終わり始めた時刻 (まだ残っていれば空)。ハンドルは放す */
const EXIT_TIME_SCRIPT = `
if ($null -eq $global:E2ELingering) { return }
if ($global:E2ELingering.HasExited) { $global:E2ELingering.ExitTime.ToUniversalTime().ToString('o') }
$global:E2ELingering.Dispose()
$global:E2ELingering = $null
`;

/**
 * プロセス `pid` のダンプを `dump` に書き、VM の混み具合と、プロセスが消えた時刻を読むスクリプト。
 * 項目ごとに JSON の1行を出すので、途中で打ち切っても、そこまでに読めた分は残る。どれかが失敗しても、ほかは残す
 */
const loadScript = (pid, dump) => `
function Read-Step([string]$name, [scriptblock]$read) {
    $row = [ordered]@{ name = $name }
    try { $row.value = & $read } catch { $row.error = $_.Exception.Message }
    [Console]::Out.WriteLine((ConvertTo-Json -Compress -Depth 4 -InputObject $row))
}
Read-Step 'startedAt' { [DateTime]::UtcNow.ToString('o') }
$process = Get-Process -Id ${pid} -ErrorAction SilentlyContinue
if ($null -ne $process) {
    Read-Step 'dumpBytes' {
Add-Type @"
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
public static class E2EDump {
    [DllImport("dbghelp.dll", SetLastError = true)]
    static extern bool MiniDumpWriteDump(IntPtr process, int pid, SafeFileHandle file, int type, IntPtr exception, IntPtr stream, IntPtr callback);
    // 0x1024: ハンドル・外したモジュール・スレッドの情報 (MiniDumpWithHandleData・WithUnloadedModules・WithThreadInfo)
    public static long Write(IntPtr process, int pid, string path) {
        using (FileStream file = new FileStream(path, FileMode.Create)) {
            if (!MiniDumpWriteDump(process, pid, file.SafeFileHandle, 0x1024, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero)) throw new Win32Exception(Marshal.GetLastWin32Error());
            return file.Length;
        }
    }
}
"@
        [E2EDump]::Write($process.Handle, ${pid}, '${dump.replaceAll("'", "''")}')
    }
}
# ホストが混んで VM に CPU が回らないと、10ms の待ちが大きく延びる (VM の中の CPU の使用率には出ない)
Read-Step 'sleep10MaxMs' {
    $longest = 0
    foreach ($i in 1..20) {
        $watch = [System.Diagnostics.Stopwatch]::StartNew()
        [System.Threading.Thread]::Sleep(10)
        $longest = [Math]::Max($longest, $watch.ElapsedMilliseconds)
    }
    $longest
}
Read-Step 'cpuPercent' { (Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'").PercentProcessorTime }
Read-Step 'disk' {
    $disk = Get-CimInstance Win32_PerfFormattedData_PerfDisk_PhysicalDisk -Filter "Name='_Total'"
    [ordered]@{ busyPercent = $disk.PercentDiskTime; queue = $disk.CurrentDiskQueueLength }
}
Read-Step 'busiest' {
    $before = @{}
    Get-Process | ForEach-Object { $before[$_.Id] = $_.CPU }
    Start-Sleep -Seconds 1
    # 1つずつ書き出すと、1つだけのときに配列でなくなるので、カンマを付けて配列のまま返す
    , @(Get-Process | Where-Object { $before.ContainsKey($_.Id) -and $null -ne $_.CPU } |
        ForEach-Object { [ordered]@{ name = $_.ProcessName; pid = $_.Id; cpuSeconds = [Math]::Round($_.CPU - $before[$_.Id], 2) } } |
        Sort-Object { $_.cpuSeconds } -Descending | Select-Object -First 8)
}
# ダンプを書く間に消えていれば、この時刻は消えた時刻より遅い。exitedAt と合わせて読む
if ($null -ne $process) {
    Read-Step 'goneAt' { if ($process.WaitForExit(${GONE_TIMEOUT})) { [DateTime]::UtcNow.ToString('o') } else { $null } }
}
`;

/** loadScript の出力の行を、項目の名前ごとの値と、読めなかった項目のエラーに分ける。改行で終わっていない最後の行 (打ち切りで途中まで) は捨てる */
function parseSteps(stdout) {
	const values = {};
	const errors = [];
	for (const line of stdout.split(/\r?\n/).slice(0, -1)) {
		try {
			const { name, value, error } = JSON.parse(line);
			values[name] = value ?? null;
			if (error !== undefined) errors.push(`${name}: ${error}`);
		} catch {
			// PowerShell の警告などが標準出力に混ざった行
			errors.push(line);
		}
	}
	return { values, errors };
}

/** ダンプと混み具合を読む。失敗や打ち切りは errors に残す */
async function readLoad(pid, dump) {
	try {
		const { stdout } = await promisify(execFile)(
			'powershell',
			powerShellArgs(loadScript(pid, dump)),
			{ timeout: RECORD_TIMEOUT, windowsHide: true }
		);
		return parseSteps(stdout);
	} catch (error) {
		// error.message は、符号化したスクリプトの全体を含むので使わない
		const { values, errors } = parseSteps(error.stdout ?? '');
		const how = error.killed ? `${RECORD_TIMEOUT}ms で打ち切り` : `終了コード ${error.code}`;
		return { values, errors: [...errors, `PowerShell: ${how} ${error.stderr ?? ''}`.trim()] };
	}
}

/** 残っているプロセス `pids` の記録を `OUT_DIR` の `… exit-wait ….json` と `.dmp` に置く。詳しく読むのは先頭の1つ。投げない */
async function recordLingering(pids, label) {
	const [pid] = pids;
	try {
		const first = JSON.parse(await runPowerShell(THREADS_SCRIPT, [pid]));
		const base = await failureBase(OUT_DIR, `exit-wait ${label} ${pid}`, 'windows-check');
		if (base === null) return;
		// 立ち上げたままの PowerShell で読むと、ダンプが返らないときに、後始末まで止まる
		const { values, errors } = await readLoad(pid, `${base}.dmp`);
		const exitedAt = await runPowerShell(EXIT_TIME_SCRIPT).then(
			(text) => text.trim() || null,
			(error) => {
				errors.push(`exitedAt: ${error.message}`);
				return null;
			}
		);
		await fs.writeFile(
			`${base}.json`,
			`${JSON.stringify({ pid, pids, ...first, exitedAt, ...values, errors }, null, '\t')}\n`
		);
		console.error(`[windows-check] 残っていた mawok.exe の記録: ${base}.json`);
	} catch (error) {
		console.error(`[windows-check] 残っていた mawok.exe を記録できませんでした: ${error.message}`);
	}
}

/** mawok.exe が終わるまで待つ。時間切れになったら、残っているプロセスの様子と、消えた時刻を残してから落とす */
export async function waitMawokExited(label, timeout) {
	let pids = [];
	try {
		await waitFor(
			async () => (pids = await mawokPids()),
			(found) => found.length === 0,
			{ label, timeout }
		);
	} catch (error) {
		// 画面とプロセスの一覧は、消えるのを待たずに、落ちた時点で撮る
		// pids が空なのは、残っているプロセスを一度も読めずに落ちたとき
		await Promise.all([pids.length > 0 && recordLingering(pids, label), recordError(error, label)]);
		throw error;
	}
}
