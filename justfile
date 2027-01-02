set windows-shell := ["cmd.exe", "/c"]

# Windows では、まれな C1056 のときだけビルドをやり直す (scripts/cargo-retry.mjs)
cargo := if os() == "windows" { "node scripts/cargo-retry.mjs cargo" } else { "cargo" }

[private]
default:
    @just --list --unsorted

# 要 lefthook (macOS は Homebrew、Windows は WinGet などで入れる)
[doc('コミットのときに整形し、push の前に整形を確かめるフック (lefthook) を入れる')]
[group('セットアップ')]
hooks-install:
    lefthook install

# 引数はそのまま渡す (例: just dev --toggle)
[doc('開発版を起動する')]
[group('開発')]
dev *args:
    cargo run -p mawok-app -- {{ args }}

[doc('コードを整形する (cargo fmt・oxfmt)')]
[group('開発')]
fmt:
    cargo fmt --all
    pnpm run format

# CI (.github/workflows/ci.yml) が PR ごとに macOS・Windows・Linux で流す
[doc('CI と同じ検査をまとめて流す (整形・lint・テスト)')]
[group('検査')]
ci: fmt-check lint test

[doc('整形の崩れを見る (書き換えない)')]
[group('検査')]
fmt-check:
    cargo fmt --all --check
    pnpm exec oxfmt --check

[doc('lint を流す (clippy・eslint・文言の括弧と長音・画面の説明文)')]
[group('検査')]
lint:
    {{ cargo }} clippy --workspace --all-targets -- -D warnings
    pnpm run lint
    node scripts/check-parentheses.mjs
    node scripts/check-long-vowel.mjs
    node scripts/check-screen-descriptions.mjs

[doc('テストを実行する (cargo test + フックと VM の確認のスクリプト)')]
[group('検査')]
test:
    {{ cargo }} test --workspace
    node --test scripts/format-staged.test.mjs scripts/cargo-retry.test.mjs e2e/lib/runner.test.mjs e2e/lib/wait.test.mjs e2e/lib/build-freshness.test.mjs

[doc('Rust の型を検査する')]
[group('検査')]
check:
    {{ cargo }} check --workspace --all-targets

# 配る形を macOS の使い捨て VM に入れ、手元の画面と入力を使わずに確認する。
# --no-build はビルドを飛ばし、just bundle で作ったものを使う。例: just macos-check-vm macos-27 --no-build draft
[doc('macOS の確認を VM の中で流す')]
[group('実機の確認')]
[macos]
macos-check-vm vm *args:
    bash scripts/macos-vm-check.sh {{ vm }} {{ args }}

# 配る形の MSIX (just msix) を vm-checks の VM (win11-26h2・win10-22h2) に入れ、e2e/windows のテストを VM の中の画面で流す。
# 手元の画面・キーボードは使わない。VM の鍵は vm-checks の流し手が取る。-NoBuild はビルドを飛ばし、just msix で作った実行ファイルを固め直す。
# 引数でテストファイルを選べる (例: just windows-check-vm win10-22h2 draft ime)。
# 記録は target/vm-checks/<VM>/<日時>-windows に残る。詳細は e2e/README.md の「Windows の確認」
[doc('Windows の確認を VM の中で流す (MSIX を入れて動かす)')]
[group('実機の確認')]
[windows]
windows-check-vm vm *args:
    pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\windows-vm-check.ps1 {{ vm }} {{ args }}

# 紹介のページの画像・動画と Microsoft Store の画面写真を、vm-checks の撮影用の状態の VM (win11-26h2) の中で撮る。
# 配る形の MSIX を作って入れ、scripts/capture/windows-scenes.mjs の場面を流す。場面は intro・store (省くと両方)。-NoBuild はビルドを飛ばす。
# 撮ったものは target/vm-captures/<VM>/<日時>-windows/out/shots に残る。仕上げは scripts/capture/finish-windows.ps1。
# 詳細は DEVELOPMENT.md の「紹介とストアの画面を撮る」
[doc('紹介とストアの画面を VM の中で撮る (Windows)')]
[group('撮影')]
[windows]
capture-windows-vm vm *args:
    pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\capture-windows-vm.ps1 {{ vm }} {{ args }}

# 紹介のページの画像とストア風の画面写真を、vm-checks の撮影の状態の Ubuntu の VM (ubuntu-2404・ubuntu-2604) の中で撮る。
# 先に just deb で .deb を作る。場面は intro・store (省くと両方)。撮ったものは target/vm-captures/<VM>/<日時>-linux/shots に残る。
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

# 配る形 (.deb) を VM に入れて、e2e/linux/*.test.mjs を流す。先に just deb で .deb を作る。
# 例: just linux-check-vm arch-hyprland window。詳細は e2e/README.md の「Linux の確認」
[doc('Linux の自動の確認を VM の中で流す (arch-hyprland・ubuntu-2404・ubuntu-2604)')]
[group('実機の確認')]
[linux]
linux-check-vm vm *tests:
    bash scripts/linux-vm-check.sh {{ vm }} {{ tests }}

# 出力は target/release/mawok。配る形は just deb など、OS ごとのレシピが作る
[doc('リリースの設定でビルドする')]
[group('ビルド')]
build:
    {{ cargo }} build -p mawok-app --release

# Linux のリリースのビルドの置き場。支える中でいちばん古い Ubuntu 24.04 の glibc (2.39) で動くよう、ほかの Linux では zig でリンクし、
# 置き場を分ける (scripts/zig-cc-glibc.sh)。CI の Ubuntu 24.04 ではそのまま組む (docs/platform.md「Linux の配布」)
linux_target := "x86_64-unknown-linux-gnu"
linux_target_dir := if os() == "linux" { `if [ "$(ldd --version | sed -n '1s/.* //p')" = 2.39 ]; then echo target; else echo target/glibc-2.39; fi` } else { "" }

# .deb と常用版で同じ cargo の設定を使い、片方のために組んだものをもう片方で使い回す
[linux]
_linux-cargo +args:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ '{{ linux_target_dir }}' != target ]; then
        export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$PWD/scripts/zig-cc-glibc.sh"
    fi
    CARGO_TARGET_DIR='{{ linux_target_dir }}' cargo {{ args }} -p mawok-app --locked --target {{ linux_target }}

# 要: cargo-deb (DEVELOPMENT.md「セットアップ」)。出力は target/deb/Mawok_<版>_amd64.deb (AUR の PKGBUILD が読む名前)
[doc('.deb を作る')]
[group('ビルド')]
[linux]
deb: licenses
    #!/usr/bin/env bash
    set -euo pipefail
    source scripts/version.sh
    version=$(app_version)
    mkdir -p target/deb
    deb="target/deb/Mawok_${version}_amd64.deb"
    just _linux-cargo deb --output "$deb"
    # dpkg の無い Linux (Arch) では中身を出さない
    if command -v dpkg-deb >/dev/null; then dpkg-deb --info "$deb"; dpkg-deb --contents "$deb"; fi
    echo "$deb"

# 出力は target/msix/Mawok_<版>_x64.msix、要: Windows SDK。識別子は旧版の MSIX と互換。
# ライセンスの一覧を作り、リリースでビルドしてから固め、試しの証明書 (packaging/windows/new-test-cert.ps1) で署名する。
# Store に上げる版は -Unsigned、ビルドを飛ばすのは -NoBuild (→ docs/platform.md「Windows の MSIX 版」)
[doc('MSIX を作る')]
[group('ビルド')]
[windows]
msix *args:
    pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\msix.ps1 {{ args }}

# 設定と履歴は残る。先に packaging/windows/new-test-cert.ps1 で証明書を作って信頼させておく (→ docs/platform.md「Windows の MSIX 版」)
[doc('Windows の常用の Mawok を入れ直す (起動はしない)')]
[group('ビルド')]
[windows]
install-windows:
    just msix -Install

# 管理者の権限を使わず、~/.local に入れる。.deb やパッケージで入れたものがあっても、こちらが先に使われるよう、
# .desktop は同じ名前で置き、ログイン時の起動がオンならその実行ファイルも替える
[doc('Linux の常用の Mawok を ~/.local に入れ直す (起動はしない)')]
[group('ビルド')]
[linux]
install-linux: licenses
    #!/usr/bin/env bash
    set -euo pipefail
    just _linux-cargo build --release
    bin="$HOME/.local/bin/mawok"
    share="${XDG_DATA_HOME:-$HOME/.local/share}"
    pkill -U "$(id -u)" -x mawok || true
    for _ in $(seq 50); do pgrep -U "$(id -u)" -x mawok >/dev/null || break; sleep 0.2; done
    if pgrep -U "$(id -u)" -x mawok >/dev/null; then echo 'Mawok が 10 秒たっても終わりません' >&2; exit 1; fi
    install -Dm755 "{{ linux_target_dir }}/{{ linux_target }}/release/mawok" "$bin"
    install -Dm644 crates/app/assets/app-icon.svg "$share/icons/hicolor/scalable/apps/mawok.svg"
    mkdir -p "$share/applications"
    for file in packaging/linux/*.desktop; do
        sed "s|^Exec=mawok$|Exec=$bin|" "$file" > "$share/applications/$(basename "$file")"
    done
    autostart="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/Mawok.desktop"
    if [ -f "$autostart" ]; then sed -i "s|^Exec=.*|Exec=$bin|" "$autostart"; fi
    echo "installed $bin"

# 出力は target/bundle/local/Mawok.app。この Mac の CPU の分だけを作り、サンドボックスの権限 (packaging/macos/Mawok.entitlements) を付けて
# Apple Development の証明書 (無ければ ad-hoc) で署名する。ライセンスの一覧も作る (→ docs/platform.md「macOS」)
[doc('Mawok.app を作る (この Mac の CPU の分だけ・サンドボックス)')]
[group('ビルド')]
[macos]
bundle:
    bash scripts/bundle-macos.sh local

# 公証とアップロードの Apple Account とアプリ用パスワードを、ログインのキーチェーンに入れる (→ docs/platform.md「Mac 版の配布」)
[doc('公証とアップロードの認証情報をキーチェーンに入れる')]
[group('ビルド')]
[macos]
mac-credentials:
    bash scripts/release-mac.sh store-credentials

#  Mac App Store 向けに署名して pkg にし、App Store Connect に上げる。--no-upload で上げずに pkg までにする。
# 出力は target/release-mas/<版>/。必要な認証情報は just mac-credentials で登録する (→ docs/platform.md「Mac 版の配布」)
[doc('Mac App Store に出す版を作って上げる')]
[group('ビルド')]
[macos]
release-mas *args:
    bash scripts/release-mac.sh mas {{ args }}

#  Developer ID で署名・公証し、DMG を target/release-mac/<版>/ に置く。--no-notarize で公証を飛ばす。
# 必要な認証情報は just mac-credentials で登録する (→ docs/platform.md「Mac 版の配布」)
[doc('Store の外で配る Mac 版の DMG を作る')]
[group('ビルド')]
[macos]
release-mac *args:
    bash scripts/release-mac.sh developer-id {{ args }}

# haruka の icons と同じ作り (sips・iconutil が要るので macOS だけ)。作ったものはリポジトリに入れる。
# tray*.png はトレイ、icon.icns は Mac の束、icon.ico は Windows の実行ファイルのリソースと MSIX のロゴ (scripts/msix.ps1 が層から作る)、
# linux/ は .deb の hicolor のアイコンと「このアプリについて」の画像
[doc('アイコンを crates/app/assets と mobile/ios の SVG から作り直す')]
[group('生成')]
[macos]
icons:
    #!/usr/bin/env bash
    set -euo pipefail
    bash scripts/ios-icon.sh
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

# 窓を出さずに描いて撮る（crates/app/src/ui_tests/shots.rs）。macOS と Windows では撮れない（同じファイルの先頭）
[doc('画面の状態を PNG に撮る（target/shots）')]
[group('検査')]
[linux]
shots *filter:
    cargo test -p mawok-app --lib ui_tests::shots -- --ignored --nocapture --test-threads=1 {{filter}}

# 要: cargo-about。配る形を作るレシピ (bundle・msix・deb) が先に流すので、ふだんは手で流さなくてよい。
# 結果は target/third-party-licenses/app.json で、crates/app/build.rs がアプリに埋め込む。開発版で「第三者のソフトウェア」を見る前にも流す。
# 条文の無い依存・ひな形のままの条文・許していないライセンスがあると止まる。→ docs/third-party-licenses.md
[doc('配布物に入る Rust の依存のライセンス表示を作る')]
[group('生成')]
licenses:
    node scripts/generate-rust-licenses.mjs

# 結果は target/third-party-licenses/mobile.json で、crates/mobile/build.rs が埋め込む。just ios-* と、実機に入れる前に流す
[doc('スマホ版の第三者のライセンスの一覧を作る')]
[group('生成')]
licenses-mobile:
    node scripts/generate-rust-licenses.mjs mobile

# 失敗したテストは2回まで実行し直し、それで成功したものは最後に警告に出す。
# ウィンドウは出さない。例: just ios-test -only-testing:MawokUITests/MawokUITests/testReusesTextFromTheHistory
[doc('iPhone 版をビルドし、シミュレーターの UI テストを流す')]
[group('検査')]
[macos]
ios-test *args: licenses-mobile
    rm -rf target/ios-test.xcresult
    xcodebuild test -project mobile/ios/Mawok.xcodeproj -scheme Mawok -derivedDataPath target/ios -resultBundlePath target/ios-test.xcresult -destination "platform=iOS Simulator,name=${MAWOK_IOS_SIMULATOR:-iPhone 17}" -retry-tests-on-failure -test-iterations 3 -quiet {{ args }} || status=$?; \
    node scripts/ios-flaky-tests.mjs target/ios-test.xcresult || true; \
    exit "${status:-0}"
