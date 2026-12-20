#Requires -Version 7
# Windows の確認を、Hyper-V の VM の中の Windows で、vm-checks の流し手 (vm.ps1 run) で流す
# (e2e/README.md「Windows の確認」。haruka の scripts/windows-vm-check.ps1 と同じ作り)。
# 手元では、配る形の MSIX を作り (just msix)、確認に使うものを並べるだけ。流し手が VM の鍵を取り、VM をきれいな状態
# (設定のチェックポイント) に戻して起動し、ファイルを写して確認を流し、記録を持ち帰って VM を止める。
# 手元の画面・キーボードは使わないので、入力の鍵は要らない。VM のアカウントとチェックポイントは流し手の設定 (~/.claude/vm-checks.json) にある。
#   scripts/windows-vm-check.ps1 <VM> [-NoBuild] [テストファイルの名前...]   (例: win10-22h2 draft tray)
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory, Position = 0)][string]$Vm,
    [switch]$NoBuild,
    [Parameter(ValueFromRemainingArguments)][string[]]$Tests
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Set-Location (Split-Path -Parent $PSScriptRoot)
. "$PSScriptRoot/windows-vm-prepare.ps1"

# テストファイルの名前は、VM を起こす前に確かめる (名前の誤りで VM を起こさない)
$suite = 'e2e/windows'
$known = @(Get-ChildItem -LiteralPath $suite -Filter '*.test.mjs' | ForEach-Object { $_.Name -replace '\.test\.mjs$', '' })
foreach ($test in $Tests) {
    if ($test -notin $known) { throw "テストファイルがありません: $test (あるもの: $($known -join '・'))" }
}

$runner = Get-VmRunner

$cert = Get-TestCert

# 配る形で流す (vm-checks の SKILL.md 手順 2)。-NoBuild でも、前に作った MSIX を固め直して署名はする
& "$PSScriptRoot/msix.ps1" -NoBuild:$NoBuild

# VM へ写すものを、リポジトリと同じ並び (e2e) で置く。VM の中の確認は、自分の上のフォルダーをリポジトリとみなして読む。
# ADR: 確認は Node で書き、e2e/lib の補助 (SendInput・トレイ・ウィンドウ・クリップボード) を使い回す
$stage = Join-Path $PWD 'target/vm-checks/stage-windows'
New-VmStage -Stage $stage -Cert $cert
Copy-Item -Path "$suite/*" -Destination (Join-Path $stage 'e2e/windows') -Exclude 'vm-guest.ps1', 'vm-trust-cert.ps1'

$out = Join-Path $PWD "target/vm-checks/$Vm/$(Get-Date -Format yyyyMMdd-HHmmss)-windows"
$files = @(Get-ChildItem -LiteralPath $stage | ForEach-Object FullName)
# 画面・クリップボード・トレイ・SendInput を使うので、ログインしたユーザーの画面で流す (-Interactive)
# -GuestArgs は値が無いと流し手が引数の誤りにするので、テストを選んだときだけ最後に付ける
$guestArgs = if ($Tests) { @('-GuestArgs') + $Tests } else { @() }
& pwsh -NoProfile -ExecutionPolicy Bypass -File $runner run $Vm -GuestScript (Join-Path $PWD "$suite/vm-guest.ps1") `
    -AdminScript (Join-Path $PWD "$suite/vm-trust-cert.ps1") -Files @files -Interactive -Out $out -Minutes 40 @guestArgs
$code = $LASTEXITCODE
Write-Host "記録: $out"
exit $code
