#Requires -Version 7
# VM で撮ったもの (scripts/capture-windows-vm.ps1 が持ち帰る out/shots) を、載せる形に仕上げる (DEVELOPMENT.md「紹介とストアの画面を撮る」)。
#   pwsh scripts/capture/finish-windows.ps1 <shots のフォルダー> <書き出すフォルダー>
# 書き出すもの:
#   intro/draft.png・settings-keys.png   枠線を塗り直す (amiiby-site の src/content/products/mawok/images)
#   intro/flow.mp4・cleanup.mp4          題の帯の下の 1492x720 に切り抜き、テキストウィンドウが出る時刻で切り出して圧縮 (public/apps/mawok)
#   store/ja-JP・en-US/<n>-<名前>.png     Microsoft Store の画面写真 (2732x1536。knowledge の store-assets と同じ並び)
# 要: ffmpeg (動画の仕上げ)
param([Parameter(Mandatory)][string]$Source, [Parameter(Mandatory)][string]$Dest)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

# 撮った窓の絵を読み、外周の枠線 (200% で 2 px) を不透明な灰色で塗り直して返す。Windows 11 の枠線は半透明で、
# 見えている枠で切り抜くと、後ろの壁紙の色が四辺の帯になって残り、ほかの背景の上に置くと浮くため
function Read-Shot([string]$file) {
    $img = [Drawing.Image]::FromFile($file)
    $bmp = [Drawing.Bitmap]::new($img.Width, $img.Height)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.DrawImage($img, 0, 0, $img.Width, $img.Height)
    $img.Dispose()
    $edge = 2
    $brush = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(176, 180, 188))
    $g.FillRectangle($brush, 0, 0, $bmp.Width, $edge)
    $g.FillRectangle($brush, 0, $bmp.Height - $edge, $bmp.Width, $edge)
    $g.FillRectangle($brush, 0, 0, $edge, $bmp.Height)
    $g.FillRectangle($brush, $bmp.Width - $edge, 0, $edge, $bmp.Height)
    $brush.Dispose(); $g.Dispose()
    return $bmp
}

# --- 紹介の画像と動画 ---
$intro = Join-Path $Dest 'intro'
New-Item -ItemType Directory -Force $intro | Out-Null
foreach ($name in 'draft', 'settings-keys') {
    $file = Join-Path $Source "$name.png"
    if (-not (Test-Path -LiteralPath $file)) { continue }
    $bmp = Read-Shot $file
    $bmp.Save((Join-Path $intro "$name.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

# テキストウィンドウが出る時刻を、窓が見出しを隠す所 (切り抜いた 1492x720 の中の 600x60 を (446,340) から) の明るさの変わり目で見つけ、
# 出る時刻が前の動画と同じ (flow は 1.033 秒、cleanup は 0.733 秒) になるよう、決めた長さで切り出す
$videos = @{
    flow    = @{ Lead = 1.033; Length = 9.2 }
    cleanup = @{ Lead = 0.733; Length = 9.366667 }
}
foreach ($name in $videos.Keys) {
    $raw = Join-Path $Source "$name.mp4"
    if (-not (Test-Path -LiteralPath $raw)) { continue }
    $crop = (Get-Content -LiteralPath (Join-Path $Source "$name.json") -Raw | ConvertFrom-Json).crop
    $cropFilter = "crop=$($crop.width):$($crop.height):$($crop.x):$($crop.y)"
    $stats = & ffmpeg -hide_banner -nostats -i $raw -vf "$cropFilter,crop=600:60:446:340,signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-" -an -f null - 2>$null
    $first = $null; $appear = $null; $time = $null
    foreach ($line in $stats) {
        if ($line -match 'pts_time:([\d.]+)') { $time = [double]$Matches[1] }
        elseif ($line -match 'YAVG=([\d.]+)') {
            $value = [double]$Matches[1]
            if ($null -eq $first) { $first = $value }
            elseif ([math]::Abs($value - $first) -gt 8) { $appear = $time; break }
        }
    }
    if ($null -eq $appear) { throw "$name.mp4 でテキストウィンドウが出る時刻を見つけられません" }
    $start = [math]::Max(0.0, $appear - $videos[$name].Lead)
    Write-Host ("{0}: 出る時刻 {1:N3} 秒、{2:N3} 秒から {3} 秒を切り出す" -f $name, $appear, $start, $videos[$name].Length)
    & ffmpeg -hide_banner -loglevel error -y -i $raw -ss $start -t $videos[$name].Length -vf $cropFilter `
        -c:v libx264 -preset veryslow -crf 30 -pix_fmt yuv420p -r 30 -an -movflags +faststart (Join-Path $intro "$name.mp4")
    if ($LASTEXITCODE) { throw "$name.mp4 を書き出せません" }
}

# --- Microsoft Store の画面写真 ---
# テキストウィンドウ (1〜3枚目) は、淡い灰青のグラデーションの中央に薄い影を付けて置く (画面いっぱいに広げると入力欄が間延びするため)。
# 設定 (4・5枚目) は、撮った大きさのまま使う (枠線だけ塗り直す)。撮影用の状態は 200% なので、前の 1366x768 の2倍で組む
$W = 2732; $H = 1536; $scale = 2
$langs = @{ ja = 'ja-JP'; en = 'en-US' }
foreach ($lang in $langs.Keys) {
    if (-not (Test-Path -LiteralPath (Join-Path $Source "store-$lang-1-text.png"))) { continue }
    $out = Join-Path $Dest "store/$($langs[$lang])"
    New-Item -ItemType Directory -Force $out | Out-Null
    foreach ($name in '1-text', '2-history', '3-snippets') {
        $shot = Read-Shot (Join-Path $Source "store-$lang-$name.png")
        $canvas = [Drawing.Bitmap]::new($W, $H)
        $g = [Drawing.Graphics]::FromImage($canvas)
        $g.SmoothingMode = 'AntiAlias'
        $bg = [Drawing.Drawing2D.LinearGradientBrush]::new([Drawing.Rectangle]::new(0, 0, $W, $H), [Drawing.Color]::FromArgb(238, 241, 245), [Drawing.Color]::FromArgb(214, 220, 232), 35)
        $g.FillRectangle($bg, 0, 0, $W, $H)
        $x = [int](($W - $shot.Width) / 2); $y = [int](($H - $shot.Height) / 2)
        # 外へ向かって薄くなる影
        for ($i = 14 * $scale; $i -ge 1; $i--) {
            $alpha = [int](10 - $i / $scale * 0.6)
            if ($alpha -lt 1) { $alpha = 1 }
            $brush = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb($alpha, 40, 50, 80))
            $g.FillRectangle($brush, $x - $i, $y - $i + 6 * $scale, $shot.Width + 2 * $i, $shot.Height + 2 * $i)
            $brush.Dispose()
        }
        $g.DrawImage($shot, $x, $y, $shot.Width, $shot.Height)
        $border = [Drawing.Pen]::new([Drawing.Color]::FromArgb(60, 60, 70, 90), 1)
        $g.DrawRectangle($border, $x - 1, $y - 1, $shot.Width + 1, $shot.Height + 1)
        $canvas.Save((Join-Path $out "$name.png"), [Drawing.Imaging.ImageFormat]::Png)
        $g.Dispose(); $canvas.Dispose(); $shot.Dispose(); $bg.Dispose(); $border.Dispose()
    }
    foreach ($name in '4-copy', '5-settings-folder') {
        $file = Join-Path $Source "store-$lang-$name.png"
        $bmp = Read-Shot $file
        $size = "$($bmp.Width)x$($bmp.Height)"
        if ($size -ne "${W}x${H}") { $bmp.Dispose(); throw "$file が $size (${W}x${H} のはず)" }
        $bmp.Save((Join-Path $out "$name.png"), [Drawing.Imaging.ImageFormat]::Png)
        $bmp.Dispose()
    }
}
Write-Host "仕上げたもの: $Dest"
