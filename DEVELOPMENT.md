# 開発

## 技術スタック

- アプリ: Tauri 2 + SvelteKit（静的出力の SPA）+ Tailwind CSS 4 + shadcn-svelte + Paraglide JS（日本語 / 英語）

ディレクトリ:

- `src/`: テキストウィンドウと設定の画面（SvelteKit）
- `src/lib/bindings/`: 画面との境目の型・定数・イベント名。Rust 側から `cargo test`（`just test`）が書き出す生成物なので、手で直さない。境目の型や定数を変えたら、書き出し直した結果もコミットする。
- `messages/`: 画面の文言（Paraglide JS）
- `src-tauri/`: 常駐、ホットキー、クリップボード、フォーカス復帰などのネイティブ側（Rust）。トレイメニューとエラーの文言は `src-tauri/src/i18n.rs` で翻訳する。
- `src-tauri/assets/`: アイコンの元の SVG。アプリのアイコン、タスクトレイ用、macOS のメニューバー用（モノクロ）がある。変えたら `just icons` で `src-tauri/icons/` を作り直す。
- `e2e/`: Windows 向けの E2E テスト（`tauri-driver` + WebdriverIO）と、macOS の自動の確認（`e2e/macos/`。アクセシビリティで動かす）と、Linux の自動の確認（`e2e/linux/`。VM は `e2e/vm/`）。依存はここだけ別に持ち、確かめを回すスクリプトが回す前に入れる。

技術の説明:

- [設定の置き場](docs/config.md)
- [OS ごとの作り](docs/platform.md)
- [第三者のソフトウェア](docs/third-party-licenses.md)

## セットアップ

必要なもの:

- [Tauri 2 の前提環境](https://v2.tauri.app/start/prerequisites/)（Rust と、OS ごとのビルドツール）
- Node.js と pnpm
- [cargo-about](https://github.com/EmbarkStudios/cargo-about)（`cargo install --locked cargo-about@0.9.2 --features cli`。依存を変えたときに、ライセンス表示を作り直すのに使う）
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
just ci         # CI と同じチェック一式（整形の確認・lint・型チェック・ライセンス表示が最新か・テスト・画面との境目の生成物が最新か）
just licenses   # Rust の依存のライセンス表示を作り直す（依存や Cargo.toml を変えたとき。要: cargo-about。結果と印 src-tauri/rust-licenses.stamp をコミットする）
```

開発版では、ログイン時の自動起動を登録しません。

開発版は、常用の Mawok と別の設定・履歴で動きます（プロファイル `dev`。→ docs/platform.md「プロファイル」）。

Linux（Ubuntu 24.04 以上の GNOME と Hyprland を支える）でも、`just ci` と `just dev` が動きます。Wayland では、開発版のホットキーもデスクトップの portal か、デスクトップのキー設定から `src-tauri/target/debug/mawok --toggle` を呼ぶ形になります（→ docs/platform.md「Linux のホットキー」）。

## テスト

`just test`（`just ci` にも含まれます）で次の3つを実行します。

- Rust の単体テスト（`cargo test`）: 文字列の加工、設定の読み書き、ウィンドウの位置決めなど。
- 画面のロジックのテスト（vitest の `node` プロジェクト）: キーの判定など、DOM の要らないもの。
- 画面の部品のテスト（vitest の `client` プロジェクト）: Chromium（Playwright）で実際に描いて操作する。`pnpm exec playwright install chromium` が要ります。

vitest は、落ちたテストを2回まで流し直します。流し直して通ったテストは、最後に `⚠ Flaky test` の行で出ます（GitHub Actions では警告の注記と実行の概要）。テストは通っても時々落ちているので、出たら原因を調べて直します。

Windows では、これらに加えて E2E テスト（`just e2e`）があります。`tauri-driver` + WebdriverIO で、インストーラー抜き・LTO なしでビルドしたリリース版（配る版と最適化だけが違う）を操作し、ホットキー・フォーカスの戻り・貼り付け・IME・トレイ・設定・ファイルを開く・保存の窓・画面の描かれ方などを通しで見ます。何を見ているかは `e2e/tests/` の各ファイルにあります。全部を回すと、ビルドし直す分を入れて10分ほどかかります。`just e2e draft-clipboard` のように回すテストファイルを選べ、コードを変えずに続けて回すときは `just e2e --no-build` でビルドを飛ばせます。始めるときに画面が点いていてロックされていなければ、その後は画面を点けたままにするので、離席してもかまいません（始めるときに画面が消えているかロック中なら、テストを始めずに失敗します）。`tauri-driver` と `msedgedriver` が要るので `just ci` には含めず、機能がまとまったときに手で回します。macOS は WKWebView に外部ドライバーがなく `tauri-driver` を直接使えないため対象外です。前提と注意点は [e2e/README.md](e2e/README.md) にあります。

MSIX 版だけの作り（StartupTask でのログイン時の起動、タスクバーのアイコンの下地、設定とログの置き場所とアンインストールでの消え方）と、スタートメニューからの起動、サインアウト・シャットダウンの終了の知らせは、`just msix-check` で見ます。`just msix` で作り直した MSIX を常用版と入れ替えて入れ、パッケージの中から起動して、画面と同じコマンドを送り、結果をレジストリ・エクスプローラー・タスクバーの画素などで読みます。ビルドし直す分を入れて5分ほどです。元から MSIX 版が入っていれば、終わると試した版が常用版として残ります（入っていなければ外します）。詳しくは [e2e/README.md](e2e/README.md) の「MSIX 版の確認」にあります。

Linux では、Linux だけの作り（portal と `mawok --toggle` のホットキー、トレイ、クリップボード、XDG autostart、描画プロセスが落ちたときの読み込み直し）と、ファイルを開く・保存の窓と、アプリの一覧からの起動・動いていないときの `mawok --toggle`・ログアウトでの終了を、`just linux-check-vm <VM>` が VM の中の Hyprland（`arch-hyprland`）と GNOME（`ubuntu-2604`・`ubuntu-2404`）で確かめます。VM は `e2e/vm/vm.sh <VM> create` で作り、今のビルド（`src-tauri/target/release/mawok`）を写して回すので、手元の画面と入力は使いません。手元のデスクトップ（Hyprland か GNOME）で回すときは `just linux-check` です。CI では回しません。詳しくは [e2e/README.md](e2e/README.md) の「Linux の確認」にあります。

macOS では、OS ごとに作りが分かれているところの macOS の側（フォーカスの戻り、クリップボードへの書き込み、ほかのアプリのクリックで隠れること、初めての起動など）と、ファイルを開く・保存の窓を、`just macos-check` がアクセシビリティで確かめます。今のツリーをビルドし、`/Applications/Mawok.app` をそのビルドに差し替えて動かします（常用の Mawok がこのビルドになります）。キーボードとフォーカスを使い、設定・履歴・クリップボードは控えて戻します。Terminal.app から回し、Terminal.app にアクセシビリティ・画面収録・フルディスクアクセスと System Events の操作の許可が要ります。詳しくは [e2e/README.md](e2e/README.md) の「macOS の確認」にあります。

## ビルド

```sh
just bundle   # 配布用にビルドする（macOS と Windows だけ。macOS の DMG は、開いたときのアイコンの並びを整えない）
```

## 配布

```sh
# Windows で、Microsoft Store 向けの MSIX を作る（要: Windows SDK と、試しに入れるための証明書。→ docs/platform.md「Windows の MSIX 版」）
just msix

# macOS で、Mac App Store に出すユニバーサル版の pkg を作り、App Store Connect に上げる（要: 証明書とプロビジョニングプロファイル。→ docs/platform.md「Mac 版の配る版」）
just release-mas
# 上げずに pkg までを作る（作り方を変えたときに試す。同じ版は2度上げられない）
just release-mas --no-upload

# macOS で、Store の外で配る、署名・公証したユニバーサル版の DMG を作る（要: Developer ID の証明書）
just release-mac
```

Linux 版は、`tauri.conf.json` の版と同じ `v<版>` のタグを push すると、GitHub Actions（`.github/workflows/release-linux.yml`）が .deb を作り、GitHub Releases・apt リポジトリ（GitHub Pages）・AUR の `mawok-bin` に出します（→ docs/platform.md「Linux の配る版」）。

## 設定とデータの置き場所

設定の置き場の形と場所は [設定の置き場](docs/config.md)、Microsoft Store（MSIX）版の置き場所は [OS ごとの作り](docs/platform.md)「Windows の MSIX 版」にあります。

## その他のコマンド

```sh
just   # コマンドの一覧
```
