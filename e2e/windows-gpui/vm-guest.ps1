#Requires -Version 7
# VM の中で、vm-checks の流し手 (vm.ps1 run -Interactive) が、ログインしたユーザーの画面で実行する (scripts/gpui-windows-vm-check.ps1 が渡す)。
# 写した MSIX を入れ、写した node.exe で e2e/windows-gpui のテストを流し、記録を VM_CHECKS_OUT へ書く (流し手が手元へ持ち帰る)。
# 引数はテストファイルの名前 (省くと全部)
param([Parameter(ValueFromRemainingArguments)][string[]]$Tests)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$files = $env:VM_CHECKS_FILES
$out = $env:VM_CHECKS_OUT

# 設定・使い方の窓と、テキストウィンドウ・貼り付け先・ファイルの窓を並べるので、VM の画面の既定 (1024x768) を広げる
# (Hyper-V の画面の上限は Set-VMVideo の 1920x1200。haruka の scripts/vm-guest.ps1 と同じ)
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class VmGuestDisplay {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct DEVMODE {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
        public short dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra; public int dmFields;
        public int dmPositionX, dmPositionY, dmDisplayOrientation, dmDisplayFixedOutput;
        public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
        public short dmLogPixels; public int dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency;
        public int dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2, dmPanningWidth, dmPanningHeight;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettings(string device, int mode, ref DEVMODE devMode);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettings(ref DEVMODE devMode, int flags);
    // 0 は DISP_CHANGE_SUCCESSFUL。今の設定を読めなければ -100
    public static int Resize(int width, int height) {
        DEVMODE mode = new DEVMODE(); mode.dmSize = (short)Marshal.SizeOf(typeof(DEVMODE));
        if (!EnumDisplaySettings(null, -1 /* ENUM_CURRENT_SETTINGS */, ref mode)) return -100;
        mode.dmPelsWidth = width; mode.dmPelsHeight = height; mode.dmFields = 0x80000 | 0x100000; // DM_PELSWIDTH | DM_PELSHEIGHT
        return ChangeDisplaySettings(ref mode, 0);
    }
}
'@
$result = [VmGuestDisplay]::Resize(1920, 1080)
if ($result -ne 0) { throw "VM の画面を 1920x1080 にできません (ChangeDisplaySettings: $result)" }
Start-Sleep -Seconds 2

# 配る形で入れる。入れた後の起動は、テストがスタートメニューと同じ形 (shell:AppsFolder) で行う
# Windows 10 は、トレイのアイコンを「非表示のアイコン」の中に入れると押せない (lib.mjs の TRAY10_TYPE)。
# 「常にすべてのアイコンを通知領域に表示する」にして、エクスプローラーを起動し直す (weblav の e2e/msix-vm/guest.ps1 と同じ)
Set-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer' -Name EnableAutoTray -Value 0 -Type DWord
$old = @(Get-Process -Name explorer -ErrorAction SilentlyContinue)
$old | Stop-Process -Force
$old | Wait-Process -Timeout 30 -ErrorAction SilentlyContinue
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class GpuiGuestTaskbar {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string cls, string name);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string name);
    public static bool Ready() { IntPtr tray = FindWindowW("Shell_TrayWnd", null); return tray != IntPtr.Zero && FindWindowExW(tray, IntPtr.Zero, "TrayNotifyWnd", null) != IntPtr.Zero; }
}
'@
$deadline = (Get-Date).AddSeconds(60)
while (-not (Get-Process -Name explorer -ErrorAction SilentlyContinue) -or -not [GpuiGuestTaskbar]::Ready()) {
    if ((Get-Date) -ge $deadline) { throw 'エクスプローラーのタスクバーができません' }
    if (-not (Get-Process -Name explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
    Start-Sleep -Seconds 1
}
Start-Sleep -Seconds 3

# EXE 版のファイルが無い環境で見る (あると MSIX 版も同じ場所を読み書きし、LocalCache に回されない。docs/platform.md「Windows の MSIX 版」)。
# VM はチェックポイントへ戻すので消してよい。あったかどうかは記録に残す
foreach ($dir in @("$env:APPDATA\com.amiiby.mawok", "$env:LOCALAPPDATA\com.amiiby.mawok")) {
    if (Test-Path -LiteralPath $dir) {
        Add-Content -Path (Join-Path $out 'preexisting.txt') -Value ((Get-ChildItem -LiteralPath $dir -Recurse -Force | ForEach-Object { "$($_.FullName) $($_.LastWriteTime.ToString('s'))" }) -join "`n")
        Remove-Item -LiteralPath $dir -Recurse -Force
    }
}
# FIX: PowerShell 7 では Windows 10 の Appx のモジュールを読めない (0x80131539) ので、Windows PowerShell で入れる
& powershell.exe -NoProfile -Command "Add-AppxPackage -Path '$(Join-Path $files 'Mawok.msix')'"
if ($LASTEXITCODE) { throw "MSIX を入れられません (exit $LASTEXITCODE)" }

$env:MAWOK_GPUI_CHECK_OUT = $out
$node = Join-Path $files 'node.exe'
$code = 1
try {
    & $node (Join-Path $files 'e2e/windows-gpui/run.mjs') @Tests
    $code = $LASTEXITCODE
} finally {
    # アプリのログは、テストが読んだ後も持ち帰る (ERROR の行の確かめと、失敗の手がかり)
    # 回された先が見込みと違っても持ち帰れるよう、AppData の下を広く探す。見つかった場所は data-files.txt に残す
    $found = @(Get-ChildItem -Path $env:LOCALAPPDATA, $env:APPDATA -Recurse -Force -Include 'Mawok.log', 'settings.toml', 'device.json' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match 'mawok' })
    $roots = @("$env:APPDATA\com.amiiby.mawok", "$env:LOCALAPPDATA\com.amiiby.mawok") + @(Get-ChildItem -Path "$env:LOCALAPPDATA\Packages\amiiby.Mawok_*\LocalCache" -ErrorAction SilentlyContinue | ForEach-Object FullName)
    @(foreach ($root in $roots) { Get-ChildItem -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue | ForEach-Object { "$($_.FullName) $($_.CreationTime.ToString('HH:mm:ss.fff'))" } }) |
        Set-Content -Path (Join-Path $out 'data-files.txt') -Encoding utf8
    foreach ($log in @($found | Where-Object Name -eq 'Mawok.log')) {
        Copy-Item -LiteralPath $log.FullName -Destination (Join-Path $out "app-$($log.Directory.Parent.Parent.Name)-$($log.Name)") -Force
    }
}
exit $code
