# Windows の VM で流すスクリプト (windows-vm-check.ps1・capture-windows-vm.ps1) が読み込む、共通の手順。
# リポジトリの根で呼ぶ
. "$PSScriptRoot/version.ps1"

# vm-checks の流し手 (vm.ps1) の場所
function Get-VmRunner {
    $runnerHome = if ($env:VM_CHECKS_HOME) { $env:VM_CHECKS_HOME } else { Join-Path $HOME '.claude/skills/vm-checks' }
    $runner = Join-Path $runnerHome 'scripts/windows/vm.ps1'
    if (-not (Test-Path -LiteralPath $runner)) { throw "vm-checks の流し手がありません: $runner (VM_CHECKS_HOME で場所を変えられます)" }
    $runner
}

# 試しの署名の証明書 (packaging/windows/new-test-cert.ps1 が作る)。発行元は scripts/msix.ps1 の識別子から引く
function Get-TestCert {
    $publisher = (Select-String -Path scripts/msix.ps1 -Pattern "Publisher = '([^']+)'").Matches[0].Groups[1].Value
    $cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object Subject -eq $publisher | Sort-Object NotAfter -Descending | Select-Object -First 1
    if (-not $cert) { throw "試しの署名の証明書がありません ($publisher)。packaging/windows/new-test-cert.ps1 で作ってください" }
    $cert
}

# VM へ写すもののうち、どちらにも要るもの (確認の補助・MSIX・Node・証明書) を、リポジトリと同じ並びで置き場に並べ直す。
# MSIX は、先に scripts/msix.ps1 で作っておく
function New-VmStage([string]$Stage, $Cert) {
    $version = Get-AppVersion
    $msix = "target/msix/Mawok_${version}_x64.msix"
    if (Test-Path $Stage) { Remove-Item -LiteralPath $Stage -Recurse -Force }
    New-Item -ItemType Directory -Force (Join-Path $Stage 'e2e/lib'), (Join-Path $Stage 'e2e/windows') | Out-Null
    Copy-Item -LiteralPath e2e/package.json -Destination (Join-Path $Stage 'e2e')
    Copy-Item -Path e2e/lib/*.mjs -Destination (Join-Path $Stage 'e2e/lib')
    Copy-Item -LiteralPath e2e/windows/vm-install.ps1 -Destination (Join-Path $Stage 'e2e/windows')
    Copy-Item -LiteralPath $msix -Destination (Join-Path $Stage 'Mawok.msix')
    # VM には Node が無いので、手元の node.exe を写す (1つの実行ファイルで動く)
    $node = (Get-Command node -ErrorAction Stop).Source
    $node = & $node -e 'process.stdout.write(process.execPath)'
    Copy-Item -LiteralPath $node -Destination (Join-Path $Stage 'node.exe')
    # 試しの署名の証明書は公開鍵だけを写し、VM の中で LocalMachine\TrustedPeople に入れる (e2e/windows/vm-trust-cert.ps1)
    Export-Certificate -Cert $Cert -FilePath (Join-Path $Stage 'test-cert.cer') | Out-Null
}
