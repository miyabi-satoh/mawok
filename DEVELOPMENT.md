# 開発

## 技術スタック

- アプリ: Tauri 2 + SvelteKit（静的出力の SPA）+ Tailwind CSS 4 + shadcn-svelte + Paraglide JS（日本語 / 英語）

ディレクトリ:

- `src/`: テキストウィンドウと設定の画面（SvelteKit）
- `src/lib/bindings/`: 画面との境目の型・定数・イベント名。Rust 側から `cargo test`（`just test`）が書き出す生成物なので、手で直さない。境目の型や定数を変えたら、書き出し直した結果もコミットする。
- `messages/`: 画面の文言（Paraglide JS）
- `src-tauri/`: 常駐、ホットキー、クリップボード、フォーカス復帰などのネイティブ側（Rust）のうち、Tauri の型に触れる分。
- `crates/core/`: Tauri にも画面にも触れないロジック（設定・履歴・置き換え・キーの決まりなど）と、画面のルールを Rust に移したもの。Tauri 版と、移行中の GPUI 版が同じものを使う。トレイメニューとエラーの文言は `crates/core/src/i18n.rs` で翻訳する。リポジトリの直下が、`src-tauri` と `crates/core` の Cargo の workspace で、ビルドの置き場は `src-tauri/target` のまま（`.cargo/config.toml`）。
- `crates/app/assets/`: アイコンの元の SVG（アプリのアイコン、トレイ用、macOS のメニューバー用（モノクロ））と、GPUI 版が使うアイコン。SVG を変えたら、`just icons` で Tauri 版の `src-tauri/icons/` を、macOS で `just gpui-icons` で GPUI 版のアイコンを作成し直す。
- `e2e/`: Windows 向けの E2E テスト（`tauri-driver` + WebdriverIO）と、macOS の自動の確認（`e2e/macos/`。アクセシビリティで動かす）と、Linux の自動の確認（`e2e/linux/`。VM は `e2e/vm/`）。依存はここだけ別に持ち、確認を実行するスクリプトが、実行する前に入れる。

技術の説明:

- [設定の保存先](docs/config.md)
- [OS ごとの実装](docs/platform.md)
- [第三者のソフトウェア](docs/third-party-licenses.md)

## セットアップ

必要なもの:

- [Tauri 2 の前提環境](https://v2.tauri.app/start/prerequisites/)（Rust と、OS ごとのビルドツール）
- Node.js と pnpm
- [cargo-about](https://github.com/EmbarkStudios/cargo-about)（`cargo install --locked cargo-about@0.9.3 --features cli`。画面のビルドが、Rust の依存のライセンス表示を作成するのに使う）
- [just](https://github.com/casey/just) と [lefthook](https://github.com/evilmartians/lefthook)

```sh
pnpm install
just hooks-install   # push 時に整形を確かめるフックを入れる
pnpm exec playwright install chromium   # 画面の部品テストで使うブラウザーを入れる
```

## 開発

```sh
just dev        # 開発版を起動する（起動時にはウィンドウを出さないので、ホットキーで表示する）
just fmt        # Rust（cargo fmt）と画面側（Prettier）をまとめて整形する
just ci         # CI と同じチェック一式（整形の確認・lint・型チェック・テスト・画面との境目の生成物が最新か）
just licenses   # Rust の依存のライセンス表示を作る（画面のビルドが始めに流す。開発版で「第三者のソフトウェア」を見る前に流す。要: cargo-about）
```

開発版では、ログイン時の自動起動を登録しません。

開発版は、常用の Mawok と別の設定・履歴で動きます（プロファイル `dev`。→ docs/platform.md「プロファイル」）。

Linux（Ubuntu 24.04 以上の GNOME と Hyprland を支える）でも、`just ci` と `just dev` が動きます。Wayland では、開発版のホットキーもデスクトップの portal か、デスクトップのキー設定から `src-tauri/target/debug/mawok --toggle` を呼ぶ形になります（→ docs/platform.md「Linux のホットキー」）。

## テスト

`just test`（`just ci` にも含まれます）で次の3つを実行します。

- Rust の単体テスト（`cargo test`）: 文字列の加工、設定の読み書き、ウィンドウの位置決めなど。
- 画面のロジックのテスト（vitest の `node` プロジェクト）: キーの判定など、DOM が必要ないもの。
- 画面の部品のテスト（vitest の `client` プロジェクト）: Chromium（Playwright）で実際に描いて操作する。`pnpm exec playwright install chromium` が要ります。

vitest は、失敗したテストを2回まで再実行します。再実行して成功したテストは、最後に `⚠ Flaky test` の行で出ます（GitHub Actions では警告の注記と実行の概要）。テストは成功しても時々失敗しているので、出たら原因を調べて直します。

Windows では、これらに加えて E2E テスト（`just e2e`）があります。`tauri-driver` + WebdriverIO で、インストーラー抜き・LTO なしでビルドしたリリース版（配布するビルドと最適化だけが違う）を操作し、ホットキー・フォーカスの戻り・貼り付け・IME・テキストウィンドウのキー（文字の大きさのキーを含む）・トレイ・設定・ファイルを開く・保存の窓・画面の描かれ方などを通しで見ます。何を見ているかは `e2e/tests/` の各ファイルにあります。動いている常用の Mawok は始めに終了し、終わっても起動し直さないので、要るときに起動します（ほかの確認の途中で起動してフォーカスを奪わないため）。すべてを実行すると、ビルドし直す分を入れて10分ほどかかります。`just e2e draft-clipboard` のように実行するテストファイルを選べ、コードを変えずに続けて実行するときは `just e2e --no-build` でビルドを飛ばせます。始めるときに画面が点いていてロックされていなければ、その後は画面を点けたままにするので、離席してもかまいません（始めるときに画面が消えているかロック中なら、テストを始めずに失敗します）。`tauri-driver` と `msedgedriver` が必要なので `just ci` には含めず、機能がまとまったときに手で実行します。macOS は WKWebView に外部ドライバーがなく `tauri-driver` を直接使えないため対象外です。前提と注意点は [e2e/README.md](e2e/README.md) にあります。

MSIX 版だけの実装（StartupTask でのログイン時の起動、タスクバーのアイコンの下地、設定とログの置き場所とアンインストールでの消え方）と、スタートメニューからの起動、サインアウト・シャットダウンの終了の通知は、`just msix-check` で見ます。`just msix` で作成し直した MSIX を常用版と入れ替えて入れ、パッケージの中から起動して、画面と同じコマンドを送り、結果をレジストリ・エクスプローラー・タスクバーの画素などで読みます。ビルドし直す分を入れて5分ほどです。元から MSIX 版が入っていれば、終わると試したバージョンが常用版として残ります（入っていなければ外します）。動いていた常用の Mawok は、終わっても起動し直しません。詳しくは [e2e/README.md](e2e/README.md) の「MSIX 版の確認」にあります。

Linux では、Linux だけの実装（portal と `mawok --toggle` のホットキー、トレイ、クリップボード、XDG autostart、描画プロセスが落ちたときの読み込み直し）と、ファイルを開く・保存の窓と、アプリの一覧からの起動・実行中でないときの `mawok --toggle`・ログアウトでの終了を、`just linux-check-vm <VM>` が VM の中の Hyprland（`arch-hyprland`）と GNOME（`ubuntu-2604`・`ubuntu-2404`）で確認します。VM は `e2e/vm/vm.sh <VM> create` で作成し、現在のビルド（`src-tauri/target/release/mawok`）をコピーして実行するので、手元の画面と入力は使いません。手元のデスクトップ（Hyprland か GNOME）で実行するときは `just linux-check` です（常用の Mawok を終了し、終わっても起動し直しません）。CI では実行しません。詳しくは [e2e/README.md](e2e/README.md) の「Linux の確認」にあります。

macOS では、OS ごとに実装が分かれているところの macOS の側（フォーカスの戻り、クリップボードへの書き込み、ほかのアプリのクリックで隠れること、初めての起動など）と、ファイルを開く・保存の窓を、`just macos-check` がアクセシビリティで確認します。現在のツリーをビルドし、`/Applications/Mawok.app` をそのビルドに差し替えて動かします（常用の Mawok がこのビルドになります）。キーボードとフォーカスを使い、設定・履歴・クリップボードは控えて戻します。動いていた常用の Mawok は、終わっても起動し直しません。Terminal.app から実行し、Terminal.app にアクセシビリティ・画面収録・フルディスクアクセスと System Events の操作の許可が必要です。詳しくは [e2e/README.md](e2e/README.md) の「macOS の確認」にあります。

## ビルド

```sh
just bundle   # 配布用にビルドする（macOS と Windows だけ。macOS の DMG は、開いたときのアイコンの並びを整えない）
```

## 配布

```sh
# Windows で、Microsoft Store 向けの MSIX を作る（要: Windows SDK と、試しに入れるための証明書。→ docs/platform.md「Windows の MSIX 版」）
just msix

# macOS で、公証とアップロードの Apple Account とアプリ用パスワードをキーチェーンに入れる（Mac ごとに一度）
just mac-credentials

# macOS で、Mac App Store に出すユニバーサル版の pkg を作り、App Store Connect に上げる（要: 証明書とプロビジョニングプロファイル。→ docs/platform.md「Mac 版の配布」）
just release-mas
# 上げずに pkg までを作る（作り方を変えたときに試す。同じ版は2度上げられない）
just release-mas --no-upload

# macOS で、Store の外で配る、署名・公証したユニバーサル版の DMG を作る（要: Developer ID の証明書）
just release-mac
```

Linux 版は、`tauri.conf.json` のバージョンと同じ `v<バージョン>` のタグを push すると、GitHub Actions（`.github/workflows/release-linux.yml`）が .deb を作成し、GitHub Releases・apt リポジトリ（GitHub Pages）・AUR の `mawok-bin` に出します（→ docs/platform.md「Linux の配布」）。

## GPUI 版

Tauri 版から移している GPUI 版（`crates/app`。実行ファイルは `mawok-gpui`）の作り方と確かめ方。切り替えるまでは、上の Tauri 版のコマンドと並べて置いている。設定の保存先・識別子・MSIX のパッケージの名前は Tauri 版と同じなので、同じ機械で両方を常用版として入れて並べることはできない。

必要なもの（上の「セットアップ」に加えて）:

- [cargo-deb](https://github.com/kornelski/cargo-deb)（`cargo install --locked cargo-deb`。Linux の .deb を作る）
- Ubuntu 24.04 以外の Linux で .deb を作るときは [zig](https://ziglang.org/)（`mise use -g zig@latest`。Ubuntu 24.04 の glibc に向けてリンクする。→ docs/platform.md「GPUI 版の Linux」）

```sh
just gpui-dev        # 開発版を起動する
just gpui-build      # リリースの設定でビルドする（src-tauri/target/release/mawok-gpui）
just gpui-licenses   # 配布物に入る Rust の依存のライセンス表示を作る（要: cargo-about。→ docs/third-party-licenses.md「GPUI 版」）
just gpui-icons      # macOS で、crates/app/assets の SVG からアイコンを作り直す
just gpui-shots      # Linux で、画面の状態を窓を出さずに PNG に撮る（src-tauri/target/gpui-shots）
just gpui-deb        # Linux で .deb を作る（src-tauri/target/gpui-deb/Mawok_<版>_amd64.deb）
just gpui-msix       # Windows で MSIX を作る（Tauri 版と同じ証明書で署名する。-Unsigned で Store に上げる署名なしの版。→ docs/platform.md「GPUI 版の Windows」）
just gpui-bundle     # macOS で、ユニバーサルの Mawok.app を作る（src-tauri/target/gpui-bundle/local。→ docs/platform.md「GPUI 版の macOS」）
just gpui-release-mas  # macOS で、Store 版の pkg を作って上げる（--no-upload で作るだけ）
just gpui-release-mac  # macOS で、Developer ID の DMG を作って公証する（--no-notarize で作るだけ）
```

テストは、`just ci` の `cargo test` が、画面のルール（`crates/core`）と、窓を出さずに画面を動かすテスト（`crates/app/src/ui_tests/`）を3つの OS で流します。OS で結果が変わる所（ホットキー・トレイ・フォーカスの戻り・IME・クリップボードの印・ログイン時の起動・ファイルの窓・起動と終了の入口）は、配る形のアプリを入れて動かす確認で見ます。

- Linux: `just gpui-linux-check-vm <VM> [テスト]` が、`just gpui-deb` で作った .deb を vm-checks の VM（`arch-hyprland`・`ubuntu-2604`・`ubuntu-2404`）に入れて、`e2e/linux-gpui/` を流します。`ubuntu-2404` では、続けて Xorg のセッションに替えて流し直します（X11 の「常に最前面に表示」）。手元の画面と入力は使いません。詳しくは [e2e/README.md](e2e/README.md) の「GPUI 版の Linux の確認」にあります。
- macOS: `just gpui-macos-check-vm <VM> [テスト]` が、`just gpui-bundle` と同じサンドボックスのユニバーサル版を作り、vm-checks の VM（`macos-27`・`macos-26`）の `/Applications` に入れ、ホットキー・フォーカスの戻り・貼り付け・クリップボードの印・日本語入力・窓・メニューバー・Dock・ログイン項目・ファイルの窓・起動と終了の入口を、System Events とアクセシビリティと CGEvent で確認します。手元の画面と入力と常用の Mawok には触れません。`--no-build` でビルドを飛ばせます。詳しくは [e2e/README.md](e2e/README.md) の「GPUI 版の macOS の確認」にあります。
- Windows: `just gpui-windows-check-vm <VM> [テストファイル]` が、配る形の MSIX（`just gpui-msix`）を vm-checks の VM（`win10-22h2`）に入れ、ホットキー・フォーカスの戻り・貼り付け・クリップボードの印・IME・窓の形・トレイ・設定から OS に頼む所・ファイルの窓・サインアウトの知らせ・アンインストールを、SendInput と UI Automation で確認します。手元の画面と常用の Mawok には触れません。`-NoBuild` でビルドを飛ばせます。詳しくは [e2e/README.md](e2e/README.md) の「GPUI 版の Windows の確認」にあります。

Linux 版の配布は、`.github/workflows/release-linux-gpui.yml` が PR で .deb を作り、使い捨ての apt リポジトリと Arch の `makepkg` で入れて確かめます。公開（GitHub Releases・apt・AUR）は、切り替えるときに Tauri 版の workflow と入れ替えます。

## 紹介とストアの画面を撮る

紹介のページの画像とストアの画面写真は、GPUI 版を vm-checks の撮影用の状態の VM（Windows と Linux は 3840×2160 を 200%、macOS は 2880×1800 を2倍で描く）の中で撮ります。手元の画面と入力は使いません。場面のテキスト・設定・置き換え辞書・定型文・履歴は、どの OS も `scripts/capture/scene-data.mjs` から使います。

- Windows: `just capture-windows-vm win11-26h2 [-NoBuild] [場面]` が、配る形の MSIX（`just gpui-msix` と同じ）を撮影の状態の VM に入れ、`scripts/capture/windows-scenes.mjs` の場面を動かして、vm-checks の `capture.ps1` で撮ります。紹介のページとストアには今の Windows の見た目を載せるので、Windows 11 の VM で撮ります。撮ったものは `src-tauri/target/vm-captures/<VM>/<日時>-windows/out/shots/` に残ります。
  - `intro`: `draft.png`（1114×710）・`settings-keys.png`（1714×1120）は、窓の題の帯を含めた見えている枠で切り抜きます。`flow.mp4`・`cleanup.mp4` は、チャット風の画面（`scripts/capture/chat.html`）を開いた Edge の窓の範囲の録画で、切り抜く範囲を同じ名前の `.json` に書きます（VM の中の ffmpeg で、実際は 20 コマ/秒ほど）。
  - `store`: `store-<ja|en>-<1〜5>-*.png`。テキストウィンドウは 1520×920、設定は 2732×1536（前の 1366×768 の2倍）で撮ります。設定の保存先は `C:\OneDrive\Mawok` です。
  - 仕上げ: `pwsh scripts/capture/finish-windows.ps1 <shots> <書き出す先>` が、動画を題の帯の下の 1492×720 に切り抜き、テキストウィンドウが出る時刻で切り出して 30 fps の H.264 に圧縮し、ストアの画面写真を 2732×1536 に組みます（テキストウィンドウはグラデーションの余白の中央に置きます）。使う絵だけを amiiby-site と knowledge の `store-assets` へ写します。
- Linux: `just capture-linux-vm <VM> [場面]` が、`just gpui-deb` で作った .deb を撮影の状態の Ubuntu の VM（`ubuntu-2604`・`ubuntu-2404`。先に vm-checks の `vm.sh stage` で作る）に入れ、`scripts/capture/linux-scenes.mjs` の場面を動かして、窓だけを撮ります。場面は `intro`（`draft.png`・`settings-keys.png`）と `store`（`store-<ja|en>-<1〜5>-*.png`）で、省くと両方です。撮ったものは `src-tauri/target/vm-captures/<VM>/<日時>-linux/shots/` に残ります。窓の大きさは外から決められない（GNOME の Wayland）ので、アプリの既定の大きさで撮ります。設定の保存先は `~/OneDrive/Mawok`（VM の確認用のユーザー `e2e` の下）です。録画はしません。
- macOS: `just capture-macos-vm <VM> [--no-build] [場面]` が、`just gpui-bundle` と同じ版を作り、撮影の状態の macOS の VM（`macos-27`・`macos-26`。先に vm-checks の `vm.sh stage` で作る）に入れ、`scripts/capture/macos-scenes.mjs` の場面を動かして、窓だけを撮ります（窓の影は入れず、角は透過）。場面は `intro`（`draft.png`・`settings-keys.png`）と `store`（`store-<ja|en>-<1〜4>-*.png`。Mac App Store に載せる4枚）で、省くと両方です。撮ったものは `src-tauri/target/vm-captures/<VM>/<日時>-macos/shots/` に残ります。設定のウィンドウに出る保存先は撮りません（サンドボックスの版の既定のパスが出るため）。録画はしません。

## 設定とデータの置き場所

設定の保存先の形と場所は [設定の保存先](docs/config.md)、Microsoft Store（MSIX）で入れたときの設定とログの置き場所は [OS ごとの実装](docs/platform.md)「Windows の MSIX 版」にあります。

## その他のコマンド

```sh
just   # コマンドの一覧
```
