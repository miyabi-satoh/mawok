#Requires -Version 7
# VM の中で、vm-checks の流し手 (vm.ps1 run -Staging) が、撮影用の状態のログインしたユーザーの画面で実行する
# (scripts/capture-windows-vm.ps1 が渡す)。写した MSIX を入れ、写した node.exe で場面のスクリプト (windows-scenes.mjs) を流す。
# 撮ったものは $env:VM_CHECKS_OUT\shots に書く (流し手が手元へ持ち帰る)。引数は場面の名前 (intro・store。省くと両方)
param([Parameter(ValueFromRemainingArguments)][string[]]$Scenes)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$files = $env:VM_CHECKS_FILES
$out = $env:VM_CHECKS_OUT

# 撮影用の状態の画面 (3840x2160・200%) はそのまま使う。e2e/windows-gpui/vm-guest.ps1 の画面の大きさの変更はしない
# FIX: PowerShell 7 では Windows 10 の Appx のモジュールを読めない (0x80131539) ので、Windows PowerShell で入れる
& powershell.exe -NoProfile -Command "Add-AppxPackage -Path '$(Join-Path $files 'Mawok.msix')'"
if ($LASTEXITCODE) { throw "MSIX を入れられません (exit $LASTEXITCODE)" }

$env:MAWOK_GPUI_CHECK_OUT = $out
$code = 1
try {
    & (Join-Path $files 'node.exe') (Join-Path $files 'scripts/capture/windows-scenes.mjs') @Scenes
    $code = $LASTEXITCODE
} finally {
    # 撮れなかったときの手がかりに、アプリのログを持ち帰る
    foreach ($log in @(Get-ChildItem -Path $env:LOCALAPPDATA -Recurse -Force -Filter 'Mawok.log' -ErrorAction SilentlyContinue | Where-Object FullName -match 'mawok')) {
        Copy-Item -LiteralPath $log.FullName -Destination (Join-Path $out "app-$($log.Directory.Parent.Parent.Name)-$($log.Name)") -Force
    }
}
exit $code
