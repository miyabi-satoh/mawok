// Windows の確認で、mawok.exe が終わるのを待つ。時間切れになったら、残っているプロセスが何を待っているかを、消える前に残す
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';
import { failureBase } from './failure-record.mjs';
import { mawokPids, powerShellArgs } from './os.mjs';
import { waitFor } from './wait.mjs';
import { OUT_DIR, recordError } from './windows-failure.mjs';

/** 時間切れの後、プロセスが消えるまで待って時刻を読む長さ (ミリ秒)。過ぎても残っていれば、終わらないものとして記録する */
const GONE_TIMEOUT = 30000;
/** 記録の全体を打ち切る長さ (ミリ秒)。固まったプロセスのダンプが返らないことがありうる */
const RECORD_TIMEOUT = 90000;

/**
 * 残っているプロセス `pid` の記録を JSON で返し、ダンプを `dump` に書くスクリプト。
 * 消えると読めないものから順に読む。どれかが失敗しても、ほかは残す
 */
const lingeringScript = (pid, dump) => `
$record = [ordered]@{ pid = ${pid}; dump = '${dump.replaceAll("'", "''")}' }
$errors = New-Object System.Collections.ArrayList
function Read-Step([string]$name, [scriptblock]$read) {
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    try { $value = & $read } catch { $value = $null; [void]$errors.Add($name + ': ' + $_.Exception.Message) }
    $record[$name] = $value
    $record[$name + 'Ms'] = $watch.ElapsedMilliseconds
}
$record.startedAt = [DateTime]::UtcNow.ToString('o')
$process = Get-Process -Id $record.pid -ErrorAction SilentlyContinue
if ($null -eq $process) { $record.gone = $true; return (ConvertTo-Json -Compress -InputObject $record) }
# ハンドルを持っておくと、プロセスが消えた後も、終わった時刻を読める
Read-Step 'handle' { $process.Handle.ToInt64() }
Read-Step 'threads' {
    # 1つずつ書き出すと、1つだけのときに配列でなくなるので、カンマを付けて配列のまま返す
    , @($process.Threads | ForEach-Object {
        $waiting = $_.ThreadState -eq [System.Diagnostics.ThreadState]::Wait
        [ordered]@{ id = $_.Id; state = [string]$_.ThreadState; wait = $(if ($waiting) { [string]$_.WaitReason } else { $null }); cpuMs = $_.TotalProcessorTime.TotalMilliseconds }
    })
}
Read-Step 'dumpBytes' {
    if (-not ([System.Management.Automation.PSTypeName]'E2EDump').Type) {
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
    }
    [E2EDump]::Write($process.Handle, $record.pid, $record.dump)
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
Read-Step 'cpu' { (Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'").PercentProcessorTime }
Read-Step 'disk' {
    $disk = Get-CimInstance Win32_PerfFormattedData_PerfDisk_PhysicalDisk -Filter "Name='_Total'"
    [ordered]@{ busyPercent = $disk.PercentDiskTime; queue = $disk.CurrentDiskQueueLength }
}
Read-Step 'busiest' {
    $before = @{}
    Get-Process | ForEach-Object { $before[$_.Id] = $_.CPU }
    Start-Sleep -Seconds 1
    , @(Get-Process | Where-Object { $before.ContainsKey($_.Id) -and $null -ne $_.CPU } |
        ForEach-Object { [ordered]@{ name = $_.ProcessName; pid = $_.Id; cpuSeconds = [Math]::Round($_.CPU - $before[$_.Id], 2) } } |
        Sort-Object { $_.cpuSeconds } -Descending | Select-Object -First 8)
}
Read-Step 'exited' { $process.WaitForExit(${GONE_TIMEOUT}) }
# exitedAt は終わり始めた時刻。メモリーやハンドルの解放が終わって消えるのは、その後の goneAt
$record.goneAt = $(if ($record.exited) { [DateTime]::UtcNow.ToString('o') } else { $null })
Read-Step 'exitedAt' { if ($record.exited) { $process.ExitTime.ToUniversalTime().ToString('o') } else { $null } }
$record.errors = @($errors)
ConvertTo-Json -Compress -Depth 4 -InputObject $record
`;

/** 残っているプロセスの記録を `OUT_DIR` の `… exit-wait ….json` と `.dmp` に置く。投げない */
async function recordLingering(pids, label) {
	const base = await failureBase(OUT_DIR, `exit-wait ${label}`, 'windows-check');
	if (base === null) return;
	for (const pid of pids) {
		const file = `${base} ${pid}`;
		try {
			// 立ち上げたままの PowerShell で読むと、ダンプが返らないときに、後始末まで止まる
			const { stdout } = await promisify(execFile)(
				'powershell',
				powerShellArgs(lingeringScript(pid, `${file}.dmp`)),
				{ timeout: RECORD_TIMEOUT, windowsHide: true }
			);
			const record = JSON.parse(stdout);
			await fs.writeFile(`${file}.json`, `${JSON.stringify(record, null, '\t')}\n`);
			console.error(`[windows-check] 残っていた mawok.exe の記録: ${path.basename(file)}.json`);
		} catch (error) {
			console.error(`[windows-check] 残っていた mawok.exe を記録できませんでした: ${error.message}`);
		}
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
		await Promise.all([recordLingering(pids, label), recordError(error, label)]);
		throw error;
	}
}
