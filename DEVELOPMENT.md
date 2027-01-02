# 開発

## 技術スタック

Rust と GPUI（gpui-kit・gpui-fast）を使う。ロジックと画面のルールは `crates/core/`、アプリと画面は `crates/app/` に置く。OS ごとの確認は `e2e/` に置く。iPhone 版は、画面を SwiftUI で `mobile/ios/` に、`crates/core` を Swift から呼ぶ口を `crates/mobile/` に置く。

技術の説明は [設定の保存先](docs/config.md)、[OS ごとの実装](docs/platform.md)、[iPhone 版](docs/mobile.md)、[第三者のソフトウェア](docs/third-party-licenses.md) を参照。

## セットアップ

Rust、just、[lefthook](https://github.com/evilmartians/lefthook)（2.2.3 以上）、Node.js と pnpm が必要。Node.js と pnpm は整形・lint と `e2e/` で使う。`pnpm install` で oxfmt と eslint を入れる。`just hooks-install` で、コミットのときに整形し、push の前に整形を確認する git フックを入れる（clone したときに1回）。

配布物を作るときは、次のものも必要。

- cargo-about（どの OS でも、ライセンス一覧を作る。→ docs/third-party-licenses.md）
- macOS: Rust の Apple シリコンと Intel のターゲット（配る版はユニバーサル）
- Windows: Windows SDK（MSIX を作る）と、試用の署名の証明書（`packaging/windows/new-test-cert.ps1` で作る）
- Linux: [cargo-deb](https://github.com/kornelski/cargo-deb)（`cargo install --locked cargo-deb`。.deb を作る）。glibc が 2.39（Ubuntu 24.04 のバージョン）でない Linux では、.deb と常用版のビルドに [zig](https://ziglang.org/) も使う（`mise use -g zig@latest`。2.39 に向けてリンクする。→ docs/platform.md「Linux の配布」）

iPhone 版をビルドするときは、macOS で次のものも必要。

- Xcode 27.3 以上（27.3 の SDK で定義された値を使う）と、iOS のシミュレーター
- Rust の iOS のターゲット（`rustup target add aarch64-apple-ios aarch64-apple-ios-sim`）
- cargo-about

## 開発

`just dev` で開発版を起動する。`just fmt` で整形し、`just ci` で整形・lint・テストを実行する。`just test` は Rust の単体テスト、画面のヘッドレステスト、コミットのときの整形のテストを実行する。開発版の設定と履歴は常用版と分かれる（[プロファイル](docs/platform.md)）。

Rust は `cargo fmt`、スクリプトと設定のファイルは [oxfmt](https://oxc.rs/docs/guide/usage/formatter.html) で整形する。oxfmt はバージョンを上げると整形の結果が変わることがあるので、`package.json` でバージョンを固定する。上げるとき（Dependabot が、ほかの依存と分けた PR を作成する）は、そのブランチで `pnpm install` と `just fmt` を実行し、変わったファイルも同じ PR に入れる。

コミットのときの整形（`scripts/format-staged.mjs`。結果は `just fmt` と同じ）:

- 整形するのは、コミットに入るファイルのうち、ステージした内容だけ。ステージしていない変更は、コミットに入れず、作業フォルダに残す。
- 整形できないファイル（構文の誤り、`pnpm install` をしていない worktree など）は、知らせて、そのままコミットする。
- `git add -N` をしただけのファイルと、一部だけをステージしたファイルが両方あると、lefthook がコミットを止める（evilmartians/lefthook #1561。変更は失われない）。`git add -N` のファイルを `git add` するか `git reset -- <ファイル>` で外して、コミットし直す。
- rebase や、衝突なしのマージでは整形しない。崩れは push の前と CI の検査が止めるので、`just fmt` で整形してコミットする。

## テスト

テストは、`just ci` の `cargo test` が、画面のルール（`crates/core`）と、窓を出さずに画面を動かすテスト（`crates/app/src/ui_tests/`）を3つの OS で流します。OS で結果が変わる所（ホットキー・トレイ・フォーカスの戻り・IME・クリップボードの印・ログイン時の起動・ファイルの窓・起動と終了の入口）は、配る形のアプリを入れて動かす確認で見ます。

- Linux: `just linux-check-vm <VM> [テスト]` が、`just deb` で作った .deb を vm-checks の VM（`arch-hyprland`・`ubuntu-2604`・`ubuntu-2404`）に入れて、`e2e/linux/` を流します。`ubuntu-2404` では、続けて Xorg のセッションに替えて流し直します（X11 の「常に最前面に表示」）。手元の画面と入力は使いません。詳しくは [e2e/README.md](e2e/README.md) の「Linux の確認」にあります。
- macOS: `just macos-check-vm <VM> [テスト]` が、`just bundle` と同じサンドボックスの版（この Mac の CPU の分だけ）を作り、vm-checks の VM（`macos-27`・`macos-26`）の `/Applications` に入れ、ホットキー・フォーカスの戻り・貼り付け・クリップボードの印・日本語入力・窓・メニューバー・Dock・ログイン項目・ファイルの窓・起動と終了の入口を、System Events とアクセシビリティと CGEvent で確認します。手元の画面と入力と常用の Mawok には触れません。`--no-build` でビルドを飛ばし、先に `just bundle` で作った版を使えます。詳しくは [e2e/README.md](e2e/README.md) の「macOS の確認」にあります。
- Windows: `just windows-check-vm <VM> [テストファイル]` が、配る形の MSIX（`just msix`）を vm-checks の VM（`win11-26h2`・`win10-22h2`）に入れ、ホットキーの記録・フォーカスの戻り・置き換えと貼り付け・クリップボードの印・IME・文字の大きさ・窓の形と位置・タイトルバーの明暗・トレイ・設定の保存先の復帰・設定から OS に頼む所・ファイルの窓・サインアウトの知らせ・アンインストールを、SendInput と UI Automation で確認します。手元の画面と常用の Mawok には触れません。`-NoBuild` でビルドを飛ばし、先に `just msix` で作った実行ファイルを使えます。詳しくは [e2e/README.md](e2e/README.md) の「Windows の確認」にあります。

- iPhone: `just ios-test` が、iPhone 版をビルドし、シミュレーターで `mobile/ios/MawokUITests/` を流します。シミュレーターのウィンドウは出しません。CI も PR ごとに流します（iPhone 版に入るものが変わらない PR では飛ばします）。整え・履歴・ファイルの読み書きは、`just ci` が `crates/mobile` と `crates/core` のテストで見ます。

## GitHub Actions の部品

ワークフローが使う部品（`uses:` のアクション）は、GitHub 公式の拡張 [gh-actions-lock](https://github.com/github/gh-actions-lock) で `.github/workflows/actions.lock` に固定する。部品のコードは、タグが差し替えられても、ここに記録したコミットのものが動く。部品が実行中にダウンロードするツールは固定されない。

- 拡張は、`ci.yml` の `github/gh-actions-lock@verify/v<バージョン>` と同じバージョンを入れる（`gh extension install github/gh-actions-lock --pin v<バージョン>`）。
- 部品を足す・変える・外すときは、`uses:` を直してから `gh actions-lock` を実行し、ワークフローと `actions.lock` を一緒にコミットする。`actions.lock` は手で直さない。忘れると、PR の CI の `gh actions-lock --verify` が失敗する。
- このリポジトリの中の部品は、`./` でなく `$/.github/actions/<名前>` と書く。ワークフローと同じコミットの内容が動き、その部品が使う部品も固定できる。
- バージョンのタグで指した部品は、Dependabot の PR が `actions.lock` も一緒に更新する。その PR で `--verify` が失敗したら、そのブランチで `gh actions-lock` を実行してコミットする。
- `dtolnay/rust-toolchain` は `@master` で指し、`toolchain: stable` を渡す。`@stable` のブランチは Rust のリリースのたびに作り直され、固定したコミットがブランチの履歴から外れて、ワークフローが落ちるため。
- ブランチで指した部品は、Dependabot が更新しない（入る Rust は、固定したままでも最新の stable）。更新するときは `gh actions-lock --relock` を実行する。ほかの部品の固定先も動きうるので、`actions.lock` の差分と上流の変更を見てからコミットする。
- ジョブのコンテナのイメージ（`release-linux.yml` の `archlinux:base-devel`）は固定されない。

## ビルド

`just` でコマンドの一覧を表示する。

```sh
just dev        # 開発版を起動する
just build      # リリースの設定でビルドする（target/release/mawok）
just licenses   # 配布物に入る Rust の依存のライセンス表示を作る（要: cargo-about。→ docs/third-party-licenses.md）
just licenses-mobile  # iPhone 版に入る Rust の依存のライセンス表示を作る（要: cargo-about）
just ios-test   # macOS で、iPhone 版をビルドし、シミュレーターの UI テストを流す
just icons      # macOS で、crates/app/assets と mobile/ios の SVG からアイコンを作り直す
just shots      # Linux で、画面の状態を窓を出さずに PNG に撮る（target/shots）
just deb        # Linux で .deb を作る（target/deb/Mawok_<版>_amd64.deb）
just msix       # Windows で MSIX を作る（試しの証明書で署名する。-Unsigned で Store に上げる署名なしの版。→ docs/platform.md「Windows の MSIX 版」）
just bundle     # macOS で、この Mac の CPU の分の Mawok.app を作る（target/bundle/local。→ docs/platform.md「macOS」）
just install-linux    # Linux で、常用の Mawok を ~/.local に入れ直す（管理者の権限は使わない。起動はしない。ビルドは just deb と共有する）
just install-windows  # Windows で、常用の Mawok を入れ直す（設定と履歴は残る。起動はしない）
just release-mas  # macOS で、Store 版の pkg を作って上げる（--no-upload で作るだけ）
just release-mac  # macOS で、Developer ID の DMG を作って公証する（--no-notarize で作るだけ）
```

Windows では、C++ のコンパイルが、ほかのプロセスに `.o` を読まれて C1056 でまれに失敗します。`just` の clippy・テスト・型の検査・ビルドと MSIX の作成は、そのときだけ警告を出して2回までやり直します（`scripts/cargo-retry.mjs`）。

## 配布

`just mac-credentials` は `scripts/release-mac.sh` で公証とアップロードの認証情報を登録します。

Linux 版は、`crates/app/Cargo.toml` のバージョンと同じ `v<バージョン>` のタグを push すると、GitHub Actions（`.github/workflows/release-linux.yml`）が .deb を作成し、GitHub Releases・apt リポジトリ（GitHub Pages）・AUR の `mawok-bin` に出します（→ docs/platform.md「Linux の配布」）。

## 紹介とストアの画面を撮る

紹介のページの画像とストアの画面写真は、アプリを vm-checks の撮影用の状態の VM（Windows と Linux は 3840×2160 を 200%、macOS は 2880×1800 を2倍で描く）の中で撮ります。手元の画面と入力は使いません。場面のテキスト・設定・置き換え辞書・定型文・履歴は、どの OS も `scripts/capture/scene-data.mjs` から使います。

- Windows: `just capture-windows-vm win11-26h2 [-NoBuild] [場面]` が、配る形の MSIX（`just msix` と同じ）を撮影の状態の VM に入れ、`scripts/capture/windows-scenes.mjs` の場面を動かして、vm-checks の `capture.ps1` で撮ります。紹介のページとストアには今の Windows の見た目を載せるので、Windows 11 の VM で撮ります。撮ったものは `target/vm-captures/<VM>/<日時>-windows/out/shots/` に残ります。
  - `intro`: `draft.png`（1114×710）・`settings-keys.png`（1714×1120）は、窓の題の帯を含めた見えている枠で切り抜きます。`flow.mp4`・`cleanup.mp4` は、チャット風の画面（`scripts/capture/chat.html`）を開いた Edge の窓の範囲の録画で、切り抜く範囲を同じ名前の `.json` に書きます（VM の中の ffmpeg で、実際は 20 コマ/秒ほど）。
  - `store`: `store-<ja|en>-<1〜5>-*.png`。テキストウィンドウは 1520×920、設定は 2732×1536（前の 1366×768 の2倍）で撮ります。設定の保存先は `C:\OneDrive\Mawok` です。
  - 仕上げ: `pwsh scripts/capture/finish-windows.ps1 <shots> <書き出す先>` が、動画を題の帯の下の 1492×720 に切り抜き、テキストウィンドウが出る時刻で切り出して 30 fps の H.264 に圧縮し、ストアの画面写真を 2732×1536 に組みます（テキストウィンドウはグラデーションの余白の中央に置きます）。使う絵だけを amiiby-site と knowledge の `store-assets` へ写します。
- Linux: `just capture-linux-vm <VM> [場面]` が、`just deb` で作った .deb を撮影の状態の Ubuntu の VM（`ubuntu-2604`・`ubuntu-2404`。先に vm-checks の `vm.sh stage` で作る）に入れ、`scripts/capture/linux-scenes.mjs` の場面を動かして、窓だけを撮ります。場面は `intro`（`draft.png`・`settings-keys.png`）と `store`（`store-<ja|en>-<1〜5>-*.png`）で、省くと両方です。撮ったものは `target/vm-captures/<VM>/<日時>-linux/shots/` に残ります。窓の大きさは外から決められない（GNOME の Wayland）ので、アプリの既定の大きさで撮ります。設定の保存先は `~/OneDrive/Mawok`（VM の確認用のユーザー `e2e` の下）です。録画はしません。
- macOS: `just capture-macos-vm <VM> [--no-build] [場面]` が、`just bundle` と同じ版を作り、撮影の状態の macOS の VM（`macos-27`・`macos-26`。先に vm-checks の `vm.sh stage` で作る）に入れ、`scripts/capture/macos-scenes.mjs` の場面を動かして、窓だけを撮ります（窓の影は入れず、角は透過）。場面は `intro`（`draft.png`・`settings-keys.png`）と `store`（`store-<ja|en>-<1〜4>-*.png`。Mac App Store に載せる4枚）で、省くと両方です。撮ったものは `target/vm-captures/<VM>/<日時>-macos/shots/` に残ります。設定のウィンドウに出る保存先は撮りません（サンドボックスの版の既定のパスが出るため）。録画はしません。

## 設定とデータの置き場所

[設定の保存先](docs/config.md) と [OS ごとの実装](docs/platform.md) を参照。
