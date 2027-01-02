# AGENTS.md

## プロジェクトルール

- 開発の手順は [DEVELOPMENT.md](DEVELOPMENT.md)、コードだけでは分からない技術の説明は `docs/<テーマ>.md`。
- 要件・仕様・運用のルールはこのリポジトリに置いていない。

## コードの規約

整形・lint・型検査（まとめて `just ci`）が見る項目は書かない。ここには、検査が見ないが、このコードで揃えている書き方を書く。新しく書くときは、似た処理を探してその書き方に合わせる。

### 画面とロジック

- 既定のキー・既定のアクションなど、ロジックと画面の両方で必要な値は `crates/core` に置く。

- iPhone 版（`mobile/ios`）の Swift には、画面と OS の機能だけを書く。整え・履歴・設定・ファイルの読み書きは Rust に置き、PC 版と共有する（[iPhone 版](docs/mobile.md)）。

### OS で分けるコード

- OS ごとの実装は `#[cfg(windows)]`・`#[cfg(target_os = "macos")]`・`#[cfg(target_os = "linux")]` で分ける。ある OS でしか使わない変数や import は、ほかの OS で使われないものになり、その OS の clippy で失敗する。分けたコードを変えたら、どの OS でも検査を通す（CI が PR ごとに、macOS・Windows・Linux（Ubuntu 24.04）で `just ci` を実行する）。

### 文言

- 画面と文書で「テキストウィンドウ」「テキスト」（英語は text window・text）と呼ぶものを、コード（識別子・メッセージの ID・E2E のファイル名）では draft と呼ぶ。設定の項目名と、それを持つ型のフィールドは、画面に合わせて text の側にする（`text_window_keys`・`text_font_family` など）。その値を扱う関数・変数は draft のままにする（`draft_font`・`clamp_draft_font_size` など）。コメント・テストの見出しで設定の項目名や画面の文言を挙げるときは、その名前のとおりに書く。
- 画面の文言は `crates/core/src/messages.rs`に置く。トレイメニューとエラーの文言は `crates/core/src/i18n.rs` に置く。
- iPhone 版の画面の文言も `crates/core/src/messages.rs` に置き（iPhone 版だけのものは `Phone…`）、`crates/mobile/src/texts.rs` に Swift から引く名前を足す。アプリが動いていないときに OS が出す文言（ウィジェット・コントロール・App Shortcuts・アイコンの長押し）だけは、`mobile/ios/` の String Catalog に置く。
- 機能を統合する・取り除く・移動するときは、同じ変更の中で、前の機能の呼び名・ボタン・キー・入力欄の案内・マニュアルを洗い、残りを直す。変わった事実は仕様に書き、紹介のページ（amiiby-site）の直しは、公開のときにまとめて依頼する（時期のルールは knowledge の `02-knowledge/amiiby.md`「決まっていること」）。機能のコードを消しても、呼び名や案内の文はどの検査にも掛からずに残るため。

利用者が読む文言（画面・トレイ・エラー・マニュアル）は、`ui-preferences` skill に従う。このリポジトリでの差は次のとおり。

- 文に差し込む利用者の名前には、定型文の名前・実行した行が当たる。
- トレイのメニューは OS のメニューなので、項目の末尾は「...」でなく OS の書き方の「…」（U+2026。「設定…」）にする。
- OS やライブラリのエラーの原文は、画面に出さずにログに残す。画面の文言は、Rust が返した符号（`crates/core/src/error_codes.rs`）で原因を判別できたものだけ原因を書き、ほかは起きたことだけにする。
- `ui-preferences` の合格条件の検査は、次のとおり置く。
  - 数字の後に日本語か単位が続く所のノーブレークスペースは `crates/core/src/messages.rs`・`crates/core/src/i18n.rs`・`crates/core/src/ui/manual.rs` のテストが見る。取り違えやすい長音と括弧は `just lint` の `scripts/check-long-vowel.mjs`・`scripts/check-parentheses.mjs` が見る。
  - 避ける言い方は、`.ja-lint.json` の対象を hook が `ja-lint.mjs` で見る。
  - 入力欄の `placeholder` は、「画面」の例外の欄だけにあることを人が見る。部品の中の1か所だけで、検査を置くほどの量がないため。
- 画面の説明文は、`just lint`（`scripts/check-screen-descriptions.mjs`。`crates/app`）が、`ui-preferences` skill の4つのどれに当たるかを一覧に書いていない説明文を止める。
- 次の用語は言い換えない。画面とマニュアルで同じものを別の語で呼ばず、文の中でボタンや項目を引くときは、そのラベルと同じ語にする。

  | 指すもの | 日本語 | 英語 |
  | --- | --- | --- |
  | 書いておく窓 | テキストウィンドウ | text window |
  | テキストウィンドウに書いた内容 | テキスト | text |
  | テキストウィンドウの書く欄 | 入力欄 | text box |
  | 登録して挿入する文 | 定型文 | snippet |
  | コピーのときに文字列を置き換える一覧 | 置き換え辞書 | replacements |
  | コピーしたテキストの記録 | 履歴 | history |
  | 設定と履歴のファイルを置くフォルダー | 設定の保存先 | settings folder |
  | テキストウィンドウを出すキー | ホットキー | hotkey |
  | テキストウィンドウの中で割り当てたキー | キー操作 | keyboard shortcuts |
  | 利用者の PC など | デバイス | device |

### マニュアル

- 使い方の窓に出すマニュアルは `docs/manual/ja.md`（原典）と `en.md`。動き・文言・設定の項目を変えたら、両方を同じ変更の中で直す（節の数が揃っていることは `crates/core/src/ui/manual.rs` のテスト が見る）。
- iPhone 版のマニュアルは `docs/manual/phone/ja.md`（原典）と `en.md`。操作が PC 版と違うので分けてある。PC 版と同じ動きの説明を変えたら、こちらも直す。書けるのは、見出し2・1行の段落・箇条書き・番号付きの手順だけ（`crates/mobile/src/manual.rs`）。
- マニュアルには、使う人が次にすることに必要なことだけを、手順を先にして書く。正確でも、仕組み・例外・各社の規約の細目まで書くと情報が多すぎて読まれない。そうした説明は `docs/<テーマ>.md` や、その場で読む画面（保存先を替えるときの確認など）に任せる。
- 画面の文言（「」で囲む名前）は、`crates/core/src/messages.rs` と `crates/core/src/i18n.rs` の文言に合わせる。
- OS で違う所（キー・メニューバーとトレイ・置き場所・片方の OS だけの説明）は、併記せずに書き分ける。窓は開いた OS の分だけを出す（`crates/core/src/ui/manual.rs` の `select_platform`）。アプリの中のヘルプは開いた OS の書き方だけを出すのが多数派で、読み手が括弧の中を読み替える必要がなくなるため。
  - 文の中は `{macos:…}{windows:…}{linux:…}` の3つを続けて書く（欠けると `crates/core/src/ui/manual.rs` のテスト が落ちる）。中に波かっこは書けない。ある OS では何も出さないなら、その側を空にする。
  - 段落・箇条書きの項目・表は、`::: macos`・`::: windows`・`::: linux` の行から `:::` の行までで囲む。マークの行は字下げしない。

### 画面

- 入力欄の `placeholder` は、テキストウィンドウの入力欄の操作の案内だけに、例外として置く。使い方を伝える場所がほかにないため。緑みの薄い色と斜体で、入力した文字と見分ける。Linux では書体に斜体がない場合、色だけで見分ける。

### テストの置き場所

共通の「テストの層」を、このリポジトリでは次の場所で守る。

- iPhone 版は、画面によらない動きを `crates/mobile` のテストで、画面と OS のつながりを `mobile/ios/MawokUITests/` で確認する。
- 画面のルールは `crates/core/src/ui/` に置き、単体テストで確認する。画面内で決まる表示や操作は `crates/app/src/ui_tests/` の `#[gpui_kit::test]` で確認する。OS に依存する動きは `e2e/` の OS ごとのテストで、VM 内に配布する形を入れて確認する。

### 生成物と取得物

- `crates/app/assets/` の PNG・ICNS・ICO と、`mobile/ios` のアイコンの PNG は、macOS で `just icons` が SVG から作成する。
- `mobile/ios/Generated/` は、Xcode のビルドが `build-rust.sh` で作成する。git に入れない。
- `crates/core/tests/fixtures/tauri-settings/` は旧版が書いた設定の保存先の見本。手で直さない（`crates/core/tests/tauri_settings_fixture.rs`）。
- `just licenses` は `target/third-party-licenses/app.json` を作り、`crates/app/build.rs` が埋め込む（[第三者のソフトウェア](docs/third-party-licenses.md)）。

## レビューの観点

共通の観点に、このリポジトリでは次を追加する。

- 画面の説明文やマニュアルに、仕組み（設定のファイルの書き方・履歴の混ぜ方など）や OS ごとの例外の網羅を書いていないか（「文言」の画面の説明文と「マニュアル」のルール）。設定の保存先の行の下に、ファイルの書き方や履歴の混ぜ方まで書いた説明を出すのは、ロジックが正しくても指摘する。

## Codex レビューの依頼

依頼文で対象から外す生成物は ロックファイル・`crates/app/assets/**` と `mobile/ios/Mawok/Assets.xcassets/**` の生成画像・`crates/core/tests/fixtures/**`。

## マージまでの流れ

共通の流れに、このリポジトリでは次を追加する。

- 実機の確認を受けた直しも、二重のレビューに出してから積む。
- マージの前の OS ごとの自動の確認は、次のコマンドを1つずつ、重い処理の列（`heavy-task` skill）に並べて実行する。ビルドと VM の確認を1つのコマンドにまとめると、1件が15分を超え、ほかの処理を待たせるため。
  - macOS: `just ci`・`just bundle`・`just macos-check-vm <macos-27|macos-26> --no-build`
  - Windows: `just ci`・`just msix`・`just windows-check-vm <VM> -NoBuild`
  - iPhone（iPhone 版に入るものを変えたとき）: `just ios-test`
  - Linux: `just ci`・`just deb`・`just linux-check-vm <VM>`
  - OS で結果が変わる所（OS で分けたコードの動き・ホットキー・トレイ・窓のフォーカス・IME・クリップボード）は、その OS の自動の確認を追加して見る。画面の側の共通のコードで決まる表示や文言は、作業したマシンでだけ撮る。
