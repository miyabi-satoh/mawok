#Requires -Version 7
# 紹介のページの画像・動画と Microsoft Store の画面写真を、vm-checks の撮影用の状態 (vm.ps1 run -Staging) の VM の中で撮る
# (DEVELOPMENT.md「紹介とストアの画面を撮る」)。scripts/windows-vm-check.ps1 と同じく、配る形の MSIX を作って写し、
# 流し手が VM の鍵を取り、撮影用のチェックポイントから起動して、撮ったものを持ち帰って VM を止める。手元の画面と入力は使わない。
#   scripts/capture-windows-vm.ps1 <VM> [-NoBuild] [場面...]   場面は intro・store (省くと両方)
# 撮ったものは target/vm-captures/<VM>/<日時>-windows/out/shots/ に持ち帰る。仕上げ (動画の切り出しと圧縮・ストアの
# 画面写真の組み立て) は scripts/capture/finish-windows.ps1
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory, Position = 0)][string]$Vm,
    [switch]$NoBuild,
    [Parameter(ValueFromRemainingArguments)][string[]]$Scenes
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Set-Location (Split-Path -Parent $PSScriptRoot)
. "$PSScriptRoot/windows-vm-prepare.ps1"

foreach ($scene in $Scenes) {
    if ($scene -notin @('intro', 'store')) { throw "場面がありません: $scene (あるもの: intro・store)" }
}

$runner = Get-VmRunner

# 録画は VM の中の ffmpeg で行う。DLL の要らない static のビルド (gyan.dev の full・essentials など) を写す (vm-checks の capture.md「録画」)
$ffmpeg = if ($env:MAWOK_CAPTURE_FFMPEG) { $env:MAWOK_CAPTURE_FFMPEG } else { (Get-Command ffmpeg -ErrorAction Stop).Source }
$link = (Get-Item -LiteralPath $ffmpeg).LinkTarget
if ($link) { $ffmpeg = $link }

$cert = Get-TestCert

& "$PSScriptRoot/msix.ps1" -NoBuild:$NoBuild

# VM へ写すものを、リポジトリと同じ並びで置く (場面のスクリプトが e2e/lib と e2e/windows/lib.mjs を読む)
$stage = Join-Path $PWD 'target/vm-captures/stage-windows'
New-VmStage -Stage $stage -Cert $cert
New-Item -ItemType Directory -Force (Join-Path $stage 'scripts/capture') | Out-Null
Copy-Item -LiteralPath e2e/windows/lib.mjs -Destination (Join-Path $stage 'e2e/windows')
Copy-Item -LiteralPath scripts/capture/windows-scenes.mjs, scripts/capture/scene-data.mjs, scripts/capture/chat.html -Destination (Join-Path $stage 'scripts/capture')
Copy-Item -LiteralPath $ffmpeg -Destination (Join-Path $stage 'ffmpeg.exe')

$out = Join-Path $PWD "target/vm-captures/$Vm/$(Get-Date -Format yyyyMMdd-HHmmss)-windows"
$files = @(Get-ChildItem -LiteralPath $stage | ForEach-Object FullName)
$guestArgs = if ($Scenes) { @('-GuestArgs') + $Scenes } else { @() }
& pwsh -NoProfile -ExecutionPolicy Bypass -File $runner run $Vm -Staging -GuestScript (Join-Path $PWD 'scripts/capture/windows-guest.ps1') `
    -AdminScript (Join-Path $PWD 'e2e/windows/vm-trust-cert.ps1') -Files @files -Out $out -Minutes 50 @guestArgs
$code = $LASTEXITCODE
Write-Host "撮ったもの: $out\out\shots"
exit $code
