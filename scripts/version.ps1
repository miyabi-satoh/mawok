# アプリのバージョン (crates/app/Cargo.toml の x.y.z)。PowerShell のスクリプトが読み込み、リポジトリの根で呼ぶ
function Get-AppVersion {
    $match = Select-String -Path crates/app/Cargo.toml -Pattern '^version\s*=\s*"(\d+\.\d+\.\d+)"' | Select-Object -First 1
    if (-not $match) { throw 'アプリのバージョンが見つかりません' }
    $match.Matches[0].Groups[1].Value
}
