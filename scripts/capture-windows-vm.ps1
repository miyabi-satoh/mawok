#Requires -Version 7
# 紹介のページの画像・動画と Microsoft Store の画面写真を、vm-checks の撮影用の状態 (vm.ps1 run -Staging) の VM の中で撮る
# (DEVELOPMENT.md「紹介とストアの画面を撮る」)。scripts/gpui-windows-vm-check.ps1 と同じく、配る形の MSIX を作って写し、
# 流し手が VM の鍵を取り、撮影用のチェックポイントから起動して、撮ったものを持ち帰って VM を止める。手元の画面と入力は使わない。
#   scripts/capture-windows-vm.ps1 <VM> [-NoBuild] [場面...]   場面は intro・store (省くと両方)
# 撮ったものは src-tauri/target/vm-captures/<VM>/<日時>-windows/out/shots/ に持ち帰る。仕上げ (動画の切り出しと圧縮・ストアの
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

foreach ($scene in $Scenes) {
    if ($scene -notin @('intro', 'store')) { throw "場面がありません: $scene (あるもの: intro・store)" }
}

$runnerHome = if ($env:VM_CHECKS_HOME) { $env:VM_CHECKS_HOME } else { Join-Path $HOME '.claude/skills/vm-checks' }
$runner = Join-Path $runnerHome 'scripts/windows/vm.ps1'
if (-not (Test-Path -LiteralPath $runner)) { throw "vm-checks の流し手がありません: $runner (VM_CHECKS_HOME で場所を変えられます)" }

# 録画は VM の中の ffmpeg で行う。DLL の要らない static のビルド (gyan.dev の full・essentials など) を写す (vm-checks の capture.md「録画」)
$ffmpeg = if ($env:MAWOK_CAPTURE_FFMPEG) { $env:MAWOK_CAPTURE_FFMPEG } else { (Get-Command ffmpeg -ErrorAction Stop).Source }
$link = (Get-Item -LiteralPath $ffmpeg).LinkTarget
if ($link) { $ffmpeg = $link }

$publisher = (Select-String -Path scripts/msix-gpui.ps1 -Pattern "Publisher = '([^']+)'").Matches[0].Groups[1].Value
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object Subject -eq $publisher | Sort-Object NotAfter -Descending | Select-Object -First 1
if (-not $cert) { throw "試しの署名の証明書がありません ($publisher)。packaging/windows/new-test-cert.ps1 で作ってください" }

& "$PSScriptRoot/msix-gpui.ps1" -NoBuild:$NoBuild
$version = (Select-String -Path crates/app/Cargo.toml -Pattern '^version\s*=\s*"(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
$msix = "src-tauri/target/gpui-msix/Mawok_${version}_x64.msix"

# VM へ写すものを、リポジトリと同じ並びで置く (場面のスクリプトが e2e/lib と e2e/windows-gpui/lib.mjs を読む)
$stage = Join-Path $PWD 'src-tauri/target/vm-captures/stage-windows'
if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage 'e2e/lib'), (Join-Path $stage 'e2e/windows-gpui'), (Join-Path $stage 'src-tauri'), (Join-Path $stage 'scripts/capture') | Out-Null
Copy-Item -LiteralPath e2e/package.json -Destination (Join-Path $stage 'e2e')
Copy-Item -Path e2e/lib/*.mjs -Destination (Join-Path $stage 'e2e/lib')
Copy-Item -LiteralPath e2e/windows-gpui/lib.mjs -Destination (Join-Path $stage 'e2e/windows-gpui')
Copy-Item -LiteralPath src-tauri/tauri.conf.json -Destination (Join-Path $stage 'src-tauri')
Copy-Item -LiteralPath scripts/capture/windows-scenes.mjs, scripts/capture/scene-data.mjs, scripts/capture/chat.html -Destination (Join-Path $stage 'scripts/capture')
Copy-Item -LiteralPath $msix -Destination (Join-Path $stage 'Mawok.msix')
Copy-Item -LiteralPath $ffmpeg -Destination (Join-Path $stage 'ffmpeg.exe')
$node = (Get-Command node -ErrorAction Stop).Source
$node = & $node -e 'process.stdout.write(process.execPath)'
Copy-Item -LiteralPath $node -Destination (Join-Path $stage 'node.exe')
Export-Certificate -Cert $cert -FilePath (Join-Path $stage 'test-cert.cer') | Out-Null

$out = Join-Path $PWD "src-tauri/target/vm-captures/$Vm/$(Get-Date -Format yyyyMMdd-HHmmss)-windows"
$files = @(Get-ChildItem -LiteralPath $stage | ForEach-Object FullName)
$guestArgs = if ($Scenes) { @('-GuestArgs') + $Scenes } else { @() }
& pwsh -NoProfile -ExecutionPolicy Bypass -File $runner run $Vm -Staging -GuestScript (Join-Path $PWD 'scripts/capture/windows-guest.ps1') `
    -AdminScript (Join-Path $PWD 'e2e/windows-gpui/vm-trust-cert.ps1') -Files @files -Out $out -Minutes 50 @guestArgs
$code = $LASTEXITCODE
Write-Host "撮ったもの: $out\out\shots"
exit $code
