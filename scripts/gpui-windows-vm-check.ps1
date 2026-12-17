#Requires -Version 7
# GPUI 版の Windows の確認を、Hyper-V の VM の中の Windows で、vm-checks の流し手 (vm.ps1 run) で流す
# (e2e/README.md「GPUI 版の Windows の確認」。haruka の scripts/windows-vm-check.ps1 と同じ作り)。
# 手元では、配る形の MSIX を作り (just gpui-msix)、確認に使うものを並べるだけ。流し手が VM の鍵を取り、VM をきれいな状態
# (設定のチェックポイント) に戻して起動し、ファイルを写して確認を流し、記録を持ち帰って VM を止める。
# 手元の画面・キーボードは使わないので、入力の鍵は要らない。VM のアカウントとチェックポイントは流し手の設定 (~/.claude/vm-checks.json) にある。
#   scripts/gpui-windows-vm-check.ps1 <VM> [-NoBuild] [テストファイルの名前...]   (例: win10-22h2 draft tray)
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory, Position = 0)][string]$Vm,
    [switch]$NoBuild,
    [Parameter(ValueFromRemainingArguments)][string[]]$Tests
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Set-Location (Split-Path -Parent $PSScriptRoot)

# テストファイルの名前は、VM を起こす前に確かめる (名前の誤りで VM を起こさない)
$suite = 'e2e/windows-gpui'
$known = @(Get-ChildItem -LiteralPath $suite -Filter '*.test.mjs' | ForEach-Object { $_.Name -replace '\.test\.mjs$', '' })
foreach ($test in $Tests) {
    if ($test -notin $known) { throw "テストファイルがありません: $test (あるもの: $($known -join '・'))" }
}

$runnerHome = if ($env:VM_CHECKS_HOME) { $env:VM_CHECKS_HOME } else { Join-Path $HOME '.claude/skills/vm-checks' }
$runner = Join-Path $runnerHome 'scripts/windows/vm.ps1'
if (-not (Test-Path -LiteralPath $runner)) { throw "vm-checks の流し手がありません: $runner (VM_CHECKS_HOME で場所を変えられます)" }

$publisher = (Select-String -Path scripts/msix-gpui.ps1 -Pattern "Publisher = '([^']+)'").Matches[0].Groups[1].Value
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object Subject -eq $publisher | Sort-Object NotAfter -Descending | Select-Object -First 1
if (-not $cert) { throw "試しの署名の証明書がありません ($publisher)。packaging/windows/new-test-cert.ps1 で作ってください" }

# 配る形で流す (vm-checks の SKILL.md 手順 2)。-NoBuild でも、前に作った MSIX を固め直して署名はする
& "$PSScriptRoot/msix-gpui.ps1" -NoBuild:$NoBuild
$version = (Select-String -Path crates/app/Cargo.toml -Pattern '^version\s*=\s*"(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
$msix = "src-tauri/target/gpui-msix/Mawok_${version}_x64.msix"

# VM へ写すものを、リポジトリと同じ並び (e2e・src-tauri の設定) で置く。VM の中の確認は、自分の上のフォルダーをリポジトリとみなして読む。
# ADR: 確認は Node で書き、e2e/lib の WebDriver を使わない補助 (SendInput・トレイ・ウィンドウ・クリップボード) を使い回す。
# VM には Node が無いので、手元の node.exe を写す (1つの実行ファイルで動く)
$stage = Join-Path $PWD 'src-tauri/target/vm-checks/stage-gpui-windows'
if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage 'e2e/lib'), (Join-Path $stage 'e2e/windows-gpui'), (Join-Path $stage 'src-tauri') | Out-Null
Copy-Item -LiteralPath e2e/package.json -Destination (Join-Path $stage 'e2e')
Copy-Item -Path e2e/lib/*.mjs -Destination (Join-Path $stage 'e2e/lib')
Copy-Item -Path "$suite/*" -Destination (Join-Path $stage 'e2e/windows-gpui') -Exclude 'vm-guest.ps1', 'vm-trust-cert.ps1'
# e2e/lib/app-conf.mjs が窓の題名と最小の大きさを読む
Copy-Item -LiteralPath src-tauri/tauri.conf.json -Destination (Join-Path $stage 'src-tauri')
Copy-Item -LiteralPath $msix -Destination (Join-Path $stage 'Mawok.msix')
$node = (Get-Command node -ErrorAction Stop).Source
$node = & $node -e 'process.stdout.write(process.execPath)'
Copy-Item -LiteralPath $node -Destination (Join-Path $stage 'node.exe')
# 試しの署名の証明書は公開鍵だけを写し、VM の中で LocalMachine\TrustedPeople に入れる (e2e/windows-gpui/vm-trust-cert.ps1)
Export-Certificate -Cert $cert -FilePath (Join-Path $stage 'test-cert.cer') | Out-Null

$out = Join-Path $PWD "src-tauri/target/vm-checks/$Vm/$(Get-Date -Format yyyyMMdd-HHmmss)-gpui-windows"
$files = @(Get-ChildItem -LiteralPath $stage | ForEach-Object FullName)
# 画面・クリップボード・トレイ・SendInput を使うので、ログインしたユーザーの画面で流す (-Interactive)
# -GuestArgs は値が無いと流し手が引数の誤りにするので、テストを選んだときだけ最後に付ける
$guestArgs = if ($Tests) { @('-GuestArgs') + $Tests } else { @() }
& pwsh -NoProfile -ExecutionPolicy Bypass -File $runner run $Vm -GuestScript (Join-Path $PWD "$suite/vm-guest.ps1") `
    -AdminScript (Join-Path $PWD "$suite/vm-trust-cert.ps1") -Files @files -Interactive -Out $out -Minutes 40 @guestArgs
$code = $LASTEXITCODE
Write-Host "記録: $out"
exit $code
