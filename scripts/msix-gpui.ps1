#Requires -Version 7
# GPUI 版の MSIX を作る (`just gpui-msix` から呼ぶ。→ docs/platform.md「GPUI 版の Windows」)。haruka の scripts/msix.ps1 と同じ作り。
# リリースでビルドした mawok-gpui.exe を mawok.exe としてロゴと並べ、Windows SDK の makepri で resources.pri を作り、makeappx で固めて、
# 試しに入れるための自己署名の証明書 (packaging/windows/new-test-cert.ps1) で署名する。宣言は packaging/windows/AppxManifest.xml。
# 識別子は Tauri 版の MSIX (scripts/msix.mjs) と同じで、Store の同じ製品の次の版として出す。
#   -Unsigned  Store に上げる版。Store が署名するので、自分では署名しない
#   -NoBuild   ライセンスの一覧と実行ファイルを作り直さない (just gpui-windows-check-vm -NoBuild)
param(
    [switch]$Unsigned,
    [switch]$NoBuild
)
$ErrorActionPreference = 'Stop'
# 端末が UTF-8 で読むので、日本語の知らせを UTF-8 で書く
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Set-Location (Split-Path -Parent $PSScriptRoot)

# Store での識別子。Partner Center の製品の「Product identity」に出る値 (scripts/msix.mjs の IDENTITY と同じ)
$identity = @{ Name = 'amiiby.Mawok'; Publisher = 'CN=BA27F417-AAC4-43D9-9E55-3320F7F52C6F'; PublisherDisplayName = 'amiiby' }
# ワークスペースの target-dir は src-tauri/target (.cargo/config.toml)
$target = Join-Path $PWD 'src-tauri/target'
$exe = Join-Path $target 'release/mawok-gpui.exe'

if (-not $NoBuild) {
    # 第三者のソフトウェアの一覧は、build.rs が実行ファイルに埋め込むので先に作る
    node scripts/generate-rust-licenses-gpui.mjs
    if ($LASTEXITCODE -ne 0) { throw 'ライセンスの一覧の作成に失敗しました' }
    cargo build --release -p mawok-app --locked
    if ($LASTEXITCODE -ne 0) { throw 'GPUI 版のビルドに失敗しました' }
}
if (-not (Test-Path -LiteralPath $exe)) { throw "ありません: $exe (-NoBuild を外してビルドしてください)" }

# MSIX のバージョンは4つ組で、Store は最後を 0 に限る
$match = Select-String -Path crates/app/Cargo.toml -Pattern '^version\s*=\s*"(\d+\.\d+\.\d+)"' | Select-Object -First 1
if (-not $match) { throw 'アプリのバージョンが見つかりません' }
$baseVersion = $match.Matches[0].Groups[1].Value
$version = "$baseVersion.0"

$root = Join-Path $target 'gpui-msix'
$layout = Join-Path $root 'layout'
if (Test-Path $layout) { Remove-Item -LiteralPath $layout -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $layout 'Assets') | Out-Null
# ADR: 実行ファイルの名前は Tauri 版と同じ mawok.exe にする。マニフェストの Executable・StartupTask と、
# 利用者が見るタスクマネージャーの名前を、Tauri 版の MSIX から変えないため
Copy-Item -LiteralPath $exe -Destination (Join-Path $layout 'mawok.exe')
$template = Get-Content -Raw 'packaging/windows/AppxManifest.xml'
foreach ($entry in @{ NAME = $identity.Name; PUBLISHER = $identity.Publisher; PUBLISHER_DISPLAY_NAME = $identity.PublisherDisplayName; VERSION = $version }.GetEnumerator()) {
    $template = $template.Replace('{{' + $entry.Key + '}}', [Security.SecurityElement]::Escape($entry.Value))
}
[IO.File]::WriteAllText((Join-Path $layout 'AppxManifest.xml'), $template, [Text.UTF8Encoding]::new($false))

# ロゴは、実行ファイルに埋め込むのと同じ icon.ico の層 (PNG) から作る (just gpui-icons)。ちょうどの大きさが無ければ、次に大きい層を縮める
Add-Type -AssemblyName System.Drawing
$ico = [IO.File]::ReadAllBytes((Join-Path $PWD 'crates/app/assets/icon.ico'))
$count = [BitConverter]::ToUInt16($ico, 4)
$layers = @{}
for ($i = 0; $i -lt $count; $i++) {
    $entry = 6 + 16 * $i
    $size = if ($ico[$entry] -eq 0) { 256 } else { [int]$ico[$entry] }
    $length = [BitConverter]::ToUInt32($ico, $entry + 8)
    $offset = [BitConverter]::ToUInt32($ico, $entry + 12)
    $bytes = [byte[]]::new($length)
    [Array]::Copy($ico, $offset, $bytes, 0, $length)
    $layers[$size] = $bytes
}
function Write-Logo([int]$size, [string]$path) {
    $sourceSize = @($layers.Keys | Where-Object { $_ -ge $size } | Sort-Object)[0]
    if (-not $sourceSize) { throw "アイコンの大きさがありません: $size" }
    if ($sourceSize -eq $size) { [IO.File]::WriteAllBytes($path, $layers[$size]); return }
    $stream = [IO.MemoryStream]::new($layers[$sourceSize])
    $source = [Drawing.Image]::FromStream($stream)
    $image = [Drawing.Bitmap]::new($size, $size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [Drawing.Graphics]::FromImage($image)
    try {
        $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $graphics.DrawImage($source, 0, 0, $size, $size)
        $image.Save($path, [Drawing.Imaging.ImageFormat]::Png)
    } finally { $graphics.Dispose(); $image.Dispose(); $source.Dispose(); $stream.Dispose() }
}
$assets = Join-Path $layout 'Assets'
Write-Logo 50 (Join-Path $assets 'StoreLogo.png')
Write-Logo 44 (Join-Path $assets 'Square44x44Logo.png')
Write-Logo 150 (Join-Path $assets 'Square150x150Logo.png')
# タスクバーに下地なしで出すアイコン。Microsoft の文書が Required とする大きさの全部を、3つの作り (既定・暗いテーマ・明るいテーマ) で置く。
# そろっていないと、Windows は下地に載せて出す (scripts/msix.mjs と同じ)
foreach ($size in 16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256) {
    foreach ($suffix in '', '_altform-unplated', '_altform-lightunplated') {
        Write-Logo $size (Join-Path $assets "Square44x44Logo.targetsize-$size$suffix.png")
    }
}

# Windows SDK の中で、いちばん新しい版の x64 のツールを探す。別の場所なら環境変数 (MAKEAPPX・MAKEPRI・SIGNTOOL) で指定する
function Find-SdkTool([string]$name, [string]$variable) {
    $override = [Environment]::GetEnvironmentVariable($variable)
    if ($override) { return $override }
    $bin = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
    $versions = Get-ChildItem -LiteralPath $bin -Directory | Where-Object { $_.Name -match '^10\.\d+(\.\d+)+$' } | Sort-Object { [version]$_.Name } -Descending
    foreach ($item in $versions) { $path = Join-Path $item.FullName "x64/$name.exe"; if (Test-Path $path) { return $path } }
    throw "Windows SDK の $name が見つかりません。Windows SDK を入れるか、環境変数 $variable にパスを指定してください"
}
function Invoke-Tool([string]$tool, [string[]]$arguments) {
    & $tool @arguments
    if ($LASTEXITCODE -ne 0) { throw "$tool failed ($LASTEXITCODE)" }
}
# targetsize などの付いた画像は、resources.pri に載っていないと Windows に使われない。設定はパッケージに入れないよう layout の外に置く
$pri = Find-SdkTool makepri MAKEPRI
$config = Join-Path $root 'priconfig.xml'
Invoke-Tool $pri @('createconfig', '/cf', $config, '/dq', 'en-US', '/pv', '10.0.0', '/o')
Invoke-Tool $pri @('new', '/pr', $layout, '/cf', $config, '/mn', (Join-Path $layout 'AppxManifest.xml'), '/of', (Join-Path $layout 'resources.pri'), '/o')
$output = Join-Path $root "Mawok_${baseVersion}_x64.msix"
Invoke-Tool (Find-SdkTool makeappx MAKEAPPX) @('pack', '/o', '/h', 'SHA256', '/d', $layout, '/p', $output)
if ($Unsigned) {
    Write-Host "wrote $output (unsigned)"
    return
}
# 証明書は、今の人の証明書ストア (CurrentUser\My) から Subject で選ぶ
# 署名できなかった MSIX を、配る名前で残さない
try {
    Invoke-Tool (Find-SdkTool signtool SIGNTOOL) @('sign', '/fd', 'SHA256', '/s', 'My', '/n', ($identity.Publisher -replace '^CN=', ''), $output)
} catch {
    Remove-Item -LiteralPath $output -Force -ErrorAction SilentlyContinue
    throw
}
Write-Host "wrote $output"
