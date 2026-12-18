set windows-shell := ["cmd.exe", "/c"]

[private]
default:
    @just --list --unsorted

# 要 lefthook (macOS は Homebrew、Windows は WinGet などで入れる)
[doc('push 前に整形を確かめるフック (lefthook) を入れる')]
[group('セットアップ')]
hooks-install:
    lefthook install

# 起動時にはウィンドウを出さないので、ホットキーで表示する。ログイン時の自動起動は登録しない
[doc('開発版を起動する')]
[group('開発')]
dev:
    pnpm tauri dev

# 移行中の GPUI 版 (crates/app)。Tauri 版と並べて置き、切り替えまで実行ファイルは mawok-gpui (knowledge の gpui-migration.md)。
# 開発版は Tauri の開発版と同じプロファイル dev で動くので、同時には起動しない。引数はそのまま渡す (例: just gpui-dev --toggle)
[doc('GPUI 版の開発版を起動する')]
[group('開発')]
gpui-dev *args:
    cargo run -p mawok-app -- {{ args }}

[doc('コードを整形する (cargo fmt・prettier)')]
[group('開発')]
fmt:
    cargo fmt --all
    pnpm run format

# CI (.github/workflows/ci.yml) が PR ごとに macOS・Windows・Linux で流す
[doc('CI と同じ検査をまとめて流す (整形・lint・型検査・生成物・テスト)')]
[group('検査')]
ci: fmt-check lint check pinned-deps-check tauri-versions-check test bindings-check

[doc('Rust の整形の崩れを見る (書き換えない)')]
[group('検査')]
fmt-check:
    cargo fmt --all --check

[doc('lint を流す (clippy・prettier・eslint・文言の括弧と長音・画面の説明文・Tailwind の任意値)')]
[group('検査')]
lint:
    cargo clippy --workspace --all-targets -- -D warnings
    pnpm run lint
    node scripts/check-parentheses.mjs
    node scripts/check-long-vowel.mjs
    node scripts/check-screen-descriptions.mjs
    node scripts/check-text-wrap.mjs
    node scripts/check-tailwind-arbitrary.mjs

# Rust 側の型検査は lint の clippy が兼ねる
[doc('画面の型検査を流す (svelte-check)')]
[group('検査')]
check:
    pnpm run check

# cargo test は画面との境目の生成物 (src/lib/bindings) を書き出す。
# 型を消したときに古い生成物が残らないよう、書き出す前に消す
[doc('テストを流す (cargo test・vitest)')]
[group('検査')]
test:
    node -e "require('fs').rmSync('src/lib/bindings', { recursive: true, force: true })"
    cargo test --workspace
    pnpm run test

[doc('cargo test が書き出す、画面との境目の型と定数 (src/lib/bindings) が最新か見る')]
[group('検査')]
bindings-check:
    node scripts/check-generated.mjs test src/lib/bindings

[doc('Tauri の側と揃えている Rust の依存の版が揃っているか見る')]
[group('検査')]
pinned-deps-check:
    node scripts/check-pinned-deps.mjs

[doc('Tauri の Rust の crate と npm のパッケージの major・minor が揃っているか見る')]
[group('検査')]
tauri-versions-check:
    node scripts/check-tauri-versions.mjs

# tauri-driver + WebdriverIO。既定では、インストーラー抜き・LTO なしでビルドし直してから回す
# (e2e/run.mjs が、画面を点けたままビルドとテストを続けて行う)。
# --no-build を付けるとビルドだけを飛ばし、前に作った実行ファイルで回す (例: just e2e --no-build tray)。
# 引数でテストファイルを選べる (例: just e2e draft-clipboard)。省略すると全部回す。
# 動いている常用の Mawok は始めに終了し、終わっても起動し直さない (要るときに自分で起動する)。
# tauri-driver と msedgedriver が要るため just ci には含めない。機能がまとまったときに手動で回す運用。
# 詳細は e2e/README.md を参照
[doc('Windows の E2E を流す (引数でテストファイルを選べる)')]
[group('実機の確認')]
[windows]
e2e *tests:
    cd e2e && node run.mjs {{ tests }}

# ログイン時の起動・タスクバーのアイコン・データの置き場所を見る。
# just msix で作り直した MSIX を常用版と入れ替え、パッケージの中から起動して見る (e2e/msix-run.mjs)。元から MSIX 版が入っていれば、試した版が常用版として残る。
# 動いていた常用の Mawok は、終わっても起動し直さない (要るときに自分で起動する)。
# --no-build を付けると作り直さない。引数でテストファイルを選べる (例: just msix-check msix)。詳細は e2e/README.md の「MSIX 版の確認」を参照
[doc('MSIX 版だけの作りを確かめる (常用版と入れ替わる)')]
[group('実機の確認')]
[windows]
msix-check *args:
    cd e2e && node msix-run.mjs {{ args }}

# 今のツリーをビルドして /Applications/Mawok.app と入れ替え (常用版がこのビルドになる)、アクセシビリティで動かす。Terminal.app から回す。
# 動いている常用の Mawok は終了し、終わっても起動し直さない (要るときに自分で起動する)。
# --no-build を付けると作り直さない (ビルドの後にソースが変わっていれば止まる)。依存は e2e/macos-run.mjs が入れる。
# 引数でテストファイルを選べる (例: just macos-check draft)。キーボードとフォーカスを使い、
# 設定・履歴・クリップボードは控えて戻す。詳細は e2e/README.md の「macOS の確認」を参照
[doc('macOS の自動の確認を流す (今のビルドを /Applications に入れて動かす)')]
[group('実機の確認')]
[macos]
macos-check *tests:
    cd e2e && node macos-run.mjs {{ tests }}

# 配る形を macOS の使い捨て VM に入れ、手元の画面と入力を使わずに確認する。
# --no-build はビルドを飛ばす。例: just gpui-macos-check-vm macos-27 draft
[doc('GPUI 版の macOS の確認を VM の中で流す')]
[group('実機の確認')]
[macos]
gpui-macos-check-vm vm *args:
    bash scripts/gpui-macos-vm-check.sh {{ vm }} {{ args }}

# 引数でテストファイルを選べる (例: just linux-check tray)。キーボードとフォーカスを使い、ログイン時の起動・
# クリップボード・ホットキーの割り当てを控えて戻す。常用の Mawok は始めに終了し、終わっても起動し直さない。詳細は e2e/README.md の「Linux の確認」を参照
[doc('Linux の自動の確認を手元のデスクトップ (Hyprland か GNOME) で流す (入れてある /usr/bin/mawok を動かす)')]
[group('実機の確認')]
[linux]
linux-check *tests:
    cd e2e && node linux-run.mjs {{ tests }}

# VM (e2e/vm/vm.sh) の中で回すので、手元の画面と入力を使わない。今のビルド (src-tauri/target/release/mawok) を写して回す。
# ビルドの後にソースが変わっていれば止まるので、pnpm tauri build --no-bundle で作り直してから回す。
# 例: just linux-check-vm arch-hyprland tray。詳細は e2e/README.md の「Linux の確認」を参照
[doc('Linux の自動の確認を VM の中で流す (arch-hyprland・ubuntu-2404・ubuntu-2604)')]
[group('実機の確認')]
[linux]
linux-check-vm vm *tests:
    cd e2e && node linux-vm-run.mjs {{ vm }} {{ tests }}

# 配る形の MSIX (just gpui-msix) を vm-checks の VM (win10-22h2 など) に入れ、e2e/windows-gpui のテストを VM の中の画面で流す。
# 手元の画面・キーボードは使わない。VM の鍵は vm-checks の流し手が取る。-NoBuild はビルドを飛ばし、前に作った実行ファイルを固め直す。
# 引数でテストファイルを選べる (例: just gpui-windows-check-vm win10-22h2 draft ime)。
# 記録は src-tauri/target/vm-checks/<VM>/<日時>-gpui-windows に残る。詳細は e2e/README.md の「GPUI 版の Windows の確認」
[doc('GPUI 版の Windows の確認を VM の中で流す (MSIX を入れて動かす)')]
[group('実機の確認')]
[windows]
gpui-windows-check-vm vm *args:
    pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\gpui-windows-vm-check.ps1 {{ vm }} {{ args }}

# 紹介のページの画像・動画と Microsoft Store の画面写真を、vm-checks の撮影用の状態の VM (win11-26h2) の中で撮る。
# 配る形の MSIX を作って入れ、scripts/capture/windows-scenes.mjs の場面を流す。場面は intro・store (省くと両方)。-NoBuild はビルドを飛ばす。
# 撮ったものは src-tauri/target/vm-captures/<VM>/<日時>-windows/out/shots に残る。仕上げは scripts/capture/finish-windows.ps1。
# 詳細は DEVELOPMENT.md の「紹介とストアの画面を撮る」
[doc('紹介とストアの画面を VM の中で撮る (Windows)')]
[group('撮影')]
[windows]
capture-windows-vm vm *args:
    pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\capture-windows-vm.ps1 {{ vm }} {{ args }}

# 紹介のページの画像とストア風の画面写真を、vm-checks の撮影の状態の Ubuntu の VM (ubuntu-2404・ubuntu-2604) の中で撮る。
# 先に just gpui-deb で .deb を作る。場面は intro・store (省くと両方)。撮ったものは src-tauri/target/vm-captures/<VM>/<日時>-linux/shots に残る。
# 詳細は DEVELOPMENT.md の「紹介とストアの画面を撮る」
[doc('紹介とストアの画面を VM の中で撮る (Linux)')]
[group('撮影')]
[linux]
capture-linux-vm vm *args:
    bash scripts/capture-linux-vm.sh {{ vm }} {{ args }}

# 撮影用の macOS VM で紹介とストアの画面を撮る。場面は intro・store (省くと両方)。
[doc('紹介とストアの画面を VM の中で撮る (macOS)')]
[group('撮影')]
[macos]
capture-macos-vm vm *args:
    bash scripts/capture-macos-vm.sh {{ vm }} {{ args }}

# 配る形 (.deb) を VM に入れて、e2e/linux-gpui/*.test.mjs を流す。先に just gpui-deb で .deb を作る。
# 例: just gpui-linux-check-vm arch-hyprland window。詳細は e2e/README.md の「GPUI 版の Linux の確認」
[doc('GPUI 版の Linux の自動の確認を VM の中で流す (arch-hyprland・ubuntu-2404・ubuntu-2604)')]
[group('実機の確認')]
[linux]
gpui-linux-check-vm vm *tests:
    bash scripts/gpui-linux-vm-check.sh {{ vm }} {{ tests }}

# 出力は src-tauri/target/release/mawok-gpui。配る形は just gpui-deb など、OS ごとのレシピが作る
[doc('GPUI 版をリリースの設定でビルドする')]
[group('ビルド')]
gpui-build:
    cargo build -p mawok-app --release

# 要: cargo-deb (DEVELOPMENT.md「セットアップ」)。出力は src-tauri/target/gpui-deb/Mawok_<版>_amd64.deb (AUR の PKGBUILD が読む名前)。
# 支える中でいちばん古い Ubuntu 24.04 の glibc (2.39) で動くよう、ほかの Linux では zig でリンクし、置き場を分ける (scripts/zig-cc-glibc.sh)。
# CI の Ubuntu 24.04 ではそのまま組む (docs/platform.md「Linux の配布」)
[doc('GPUI 版の .deb を作る')]
[group('ビルド')]
[linux]
gpui-deb:
    #!/usr/bin/env bash
    set -euo pipefail
    node scripts/generate-rust-licenses-gpui.mjs
    version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/app/Cargo.toml | sed -n '1p')
    if [ "$(ldd --version | sed -n '1s/.* //p')" != 2.39 ]; then
        export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$PWD/scripts/zig-cc-glibc.sh" CARGO_TARGET_DIR=src-tauri/target/glibc-2.39
    fi
    mkdir -p src-tauri/target/gpui-deb
    deb="src-tauri/target/gpui-deb/Mawok_${version}_amd64.deb"
    cargo deb -p mawok-app --locked --target x86_64-unknown-linux-gnu --output "$deb"
    # dpkg の無い Linux (Arch) では中身を出さない
    if command -v dpkg-deb >/dev/null; then dpkg-deb --info "$deb"; dpkg-deb --contents "$deb"; fi
    echo "$deb"

# DMG を開いたときのアイコンの並びを整えるには AppleScript で Finder を操作し、
# ターミナルに Finder のオートメーション許可が要る (ないと DMG の作成が失敗する)。Tauri は CI=true のときにこの操作を飛ばす。
[doc('配布用にビルドする')]
[group('ビルド')]
[macos]
bundle:
    CI=true pnpm tauri build

[doc('配布用にビルドする')]
[group('ビルド')]
[windows]
bundle:
    pnpm tauri build

# 出力は src-tauri/target/release/bundle/msix/Mawok_<版>_x64.msix、要: Windows SDK。
# 試しに入れるための自己署名の証明書で署名する。証明書は先に src-tauri/msix/new-test-cert.ps1 で作っておく
# (→ docs/platform.md「Windows の MSIX 版」)。Store に上げる版は `just msix --unsigned` で、署名せずに作る
[doc('Microsoft Store 向けの MSIX を作る')]
[group('ビルド')]
[windows]
msix *args:
    pnpm tauri build --no-bundle
    node scripts/msix.mjs {{ args }}

# 出力は src-tauri/target/gpui-msix/Mawok_<版>_x64.msix、要: Windows SDK。識別子は Tauri 版の MSIX と同じ。
# ライセンスの一覧を作り、リリースでビルドしてから固め、試しの証明書 (packaging/windows/new-test-cert.ps1) で署名する。
# Store に上げる版は -Unsigned、ビルドを飛ばすのは -NoBuild (→ docs/platform.md「GPUI 版の Windows」)
[doc('GPUI 版の MSIX を作る')]
[group('ビルド')]
[windows]
gpui-msix *args:
    pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\msix-gpui.ps1 {{ args }}

# 出力は src-tauri/target/gpui-bundle/local/Mawok.app。ユニバーサルにし、サンドボックスの権限 (packaging/macos/Mawok.entitlements) を付けて
# Apple Development の証明書 (無ければ ad-hoc) で署名する。ライセンスの一覧も作る (→ docs/platform.md「GPUI 版の macOS」)
[doc('GPUI 版の Mawok.app を作る (ユニバーサル・サンドボックス)')]
[group('ビルド')]
[macos]
gpui-bundle:
    bash scripts/bundle-macos-gpui.sh local

# 公証とアップロードの Apple Account とアプリ用パスワードを、ログインのキーチェーンに入れる (→ docs/platform.md「Mac 版の配布」)
[doc('公証とアップロードの認証情報をキーチェーンに入れる')]
[group('ビルド')]
[macos]
mac-credentials:
    node scripts/release-mac.mjs --store-credentials

# ユニバーサル版を署名・公証し、DMG を src-tauri/target/release-mac/<版>/ に置く。
# 要: Developer ID の証明書とキーチェーンの認証情報 (→ docs/platform.md「Mac 版の配布」)
[doc('Store の外で配る Mac 版の DMG を作る')]
[group('ビルド')]
[macos]
release-mac:
    node scripts/release-mac.mjs

# ユニバーサル版を Mac App Store 向けに署名して pkg にし、App Store Connect に上げる。--no-upload で上げずに pkg までにする。
# 要: Apple Distribution と Mac Installer Distribution の証明書、環境変数 APPLE_PROVISIONING_PROFILE と (上げるとき) キーチェーンの認証情報 (→ docs/platform.md「Mac 版の配布」)
[doc('Mac App Store に出す版を作って上げる')]
[group('ビルド')]
[macos]
release-mas *args:
    node scripts/release-mac.mjs --app-store {{ args }}

# GPUI 版を Mac App Store 向けに署名して pkg にし、App Store Connect に上げる。--no-upload で上げずに pkg までにする。
# 出力は src-tauri/target/gpui-release-mas/<版>/。要るものは Tauri 版の release-mas と同じ (→ docs/platform.md「GPUI 版の macOS」)
[doc('GPUI 版の Mac App Store に出す版を作って上げる')]
[group('ビルド')]
[macos]
gpui-release-mas *args:
    bash scripts/release-mac-gpui.sh mas {{ args }}

# GPUI 版を Developer ID で署名・公証し、DMG を src-tauri/target/gpui-release-mac/<版>/ に置く。--no-notarize で公証を飛ばす。
# 要るものは Tauri 版の release-mac と同じ (→ docs/platform.md「GPUI 版の macOS」)
[doc('GPUI 版の Store の外で配る Mac 版の DMG を作る')]
[group('ビルド')]
[macos]
gpui-release-mac *args:
    bash scripts/release-mac-gpui.sh developer-id {{ args }}

# デスクトップ専用なので Android・iOS 用は消す
[doc('Tauri 版のアイコンを crates/app/assets の SVG から作り直す')]
[group('生成')]
icons:
    pnpm tauri icon crates/app/assets/app-icon.svg
    # MSIX 版のタスクバーのアイコン。Microsoft の文書が Required とする大きさの全部 (scripts/msix.mjs が並べる)
    pnpm tauri icon crates/app/assets/app-icon.svg --png 16,20,24,30,32,36,40,48,60,64,72,80,96,256 -o src-tauri/icons/msix
    pnpm tauri icon crates/app/assets/tray.svg --png 32 -o src-tauri/icons/tray
    pnpm tauri icon crates/app/assets/tray-template.svg --png 36 -o src-tauri/icons/tray-template
    node -e "for (const dir of ['android', 'ios']) require('fs').rmSync('src-tauri/icons/' + dir, { recursive: true, force: true })"

# haruka の icons と同じ作り (sips・iconutil が要るので macOS だけ)。作ったものはリポジトリに入れる。
# tray*.png はトレイ、icon.icns は Mac の束、icon.ico は Windows の実行ファイルのリソースと MSIX のロゴ (scripts/msix-gpui.ps1 が層から作る)、
# linux/ は .deb の hicolor のアイコンと「このアプリについて」の画像
[doc('GPUI 版のアイコンを crates/app/assets の SVG から作り直す')]
[group('生成')]
[macos]
gpui-icons:
    #!/usr/bin/env bash
    set -euo pipefail
    assets=crates/app/assets
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    png() { sips -s format png -z "$2" "$2" "$1" --out "$3" >/dev/null; }
    png "$assets/tray.svg" 32 "$assets/tray.png"
    png "$assets/tray-template.svg" 36 "$assets/tray-template.png"
    for size in 32 128 256; do png "$assets/app-icon.svg" "$size" "$assets/linux/${size}x${size}.png"; done
    mkdir "$work/icon.iconset"
    for size in 16 32 128 256 512; do
        png "$assets/app-icon.svg" "$size" "$work/icon.iconset/icon_${size}x${size}.png"
        png "$assets/app-icon.svg" "$((size * 2))" "$work/icon.iconset/icon_${size}x${size}@2x.png"
    done
    iconutil -c icns "$work/icon.iconset" -o "$assets/icon.icns"
    layers=()
    for size in 16 24 32 48 64 256; do
        png "$assets/app-icon.svg" "$size" "$work/ico-$size.png"
        layers+=("$work/ico-$size.png")
    done
    python3 - "$assets/icon.ico" "${layers[@]}" <<'PY'
    import struct, sys
    out, *paths = sys.argv[1:]
    images = [open(path, "rb").read() for path in paths]
    head = struct.pack("<HHH", 0, 1, len(images))
    body = b""
    for data in images:
        width, height = struct.unpack(">II", data[16:24])
        offset = 6 + 16 * len(images) + len(body)
        head += struct.pack("<BBBBHHII", width % 256, height % 256, 0, 0, 1, 32, len(data), offset)
        body += data
    open(out, "wb").write(head + body)
    PY

# 要: cargo-about。画面のビルド (pnpm build) が始めに流すので、ふだんは手で流さなくてよい。
# 入力と結果が前に作ったときのままなら作り直さない。→ docs/third-party-licenses.md「第三者のソフトウェア」
[doc('配布物に入る Rust の依存のライセンス表示を作る')]
[group('生成')]
licenses:
    node scripts/generate-rust-licenses.mjs

# 要: cargo-about。配る形を作るレシピ (gpui-bundle・gpui-msix・gpui-deb) が先に流すので、ふだんは手で流さなくてよい。
# 結果は src-tauri/target/third-party-licenses/app.json で、crates/app/build.rs がアプリに埋め込む。開発版で「第三者のソフトウェア」を見る前にも流す。
# 窓を出さずに描いて撮る（crates/app/src/ui_tests/shots.rs）。macOS と Windows では撮れない（同じファイルの先頭）
[doc('GPUI 版の画面の状態を PNG に撮る（src-tauri/target/gpui-shots）')]
[group('検査')]
[linux]
gpui-shots *filter:
    cargo test -p mawok-app --lib ui_tests::shots -- --ignored --nocapture --test-threads=1 {{filter}}

# 条文の無い依存・ひな形のままの条文・許していないライセンスがあると止まる。→ docs/third-party-licenses.md「GPUI 版」
[doc('GPUI 版の配布物に入る Rust の依存のライセンス表示を作る')]
[group('生成')]
gpui-licenses:
    node scripts/generate-rust-licenses-gpui.mjs
