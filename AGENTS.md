# AGENTS.md

## プロジェクトルール

- 開発の手順は [DEVELOPMENT.md](DEVELOPMENT.md)、コードだけでは分からない技術の説明は `docs/<テーマ>.md`。
- 要件・仕様・運用のルールはこのリポジトリに置いていない。

## コードの規約

整形・lint・型検査（まとめて `just ci`）が見る項目は書かない。ここには、検査が見ないが、このコードで揃えている書き方を書く。新しく書くときは、似た処理を探してその書き方に合わせる。

### 画面と Rust の境目

- 画面との境目の型・定数・イベント名は Rust 側が持ち、`cargo test`（`just test`）が `src/lib/bindings/` に書き出す（型は ts-rs、定数は `src-tauri/src/bindings.rs`）。`src/lib/bindings/` は手で直さない。境目の型や定数を変えたら、書き出し直した結果もコミットする（`just bindings-check` が見る）。
- 既定のキー・既定のアクションのように両側で必要な値は、Rust 側に置いて画面へ渡す。
- GPUI への移行の間、`crates/core/src/ui/` は `src/lib/` の画面のルールを Rust に写したもの（各ファイルの先頭に対応するファイルを書いている）。片方を直したら、同じ変更でもう片方も直す。どの検査も食い違いを見ないため。画面の文言の表（`crates/core/src/messages.rs`）は `messages/*.json` を写したもので、こちらは食い違うと `cargo test` が落ちる。

### OS で分けるコード

- OS ごとの実装は `#[cfg(windows)]`・`#[cfg(target_os = "macos")]`・`#[cfg(target_os = "linux")]` で分ける。ある OS でしか使わない変数や import は、ほかの OS で使われないものになり、その OS の clippy で失敗する。分けたコードを変えたら、どの OS でも検査を通す（CI が PR ごとに、macOS・Windows・Linux（Ubuntu 24.04）で `just ci` を実行する）。

### 文言

- 画面と文書で「テキストウィンドウ」「テキスト」（英語は text window・text）と呼ぶものを、コード（識別子・イベント名・メッセージの ID・E2E のファイル名）では draft と呼ぶ。設定の項目名と、同じ名前で結ぶ Rust・画面との境目の型（SettingsView）のフィールドは、画面に合わせて text の側にする（`text_window_keys`・`textFontFamily` など）。その値を扱う関数・変数・コマンドは draft のままにする（`draftFontFamily`・`set_draft_text_color` など）。コメント・テストの見出しで設定の項目名や画面の文言を挙げるときは、その名前のとおりに書く。
- 画面の文言は `messages/ja.json`・`messages/en.json`（Paraglide JS）に置く。トレイメニューとエラーの文言は `crates/core/src/i18n.rs` に置く。
- 機能を統合する・取り除く・移動するときは、同じ変更の中で、前の機能の呼び名・ボタン・キー・入力欄の案内・マニュアルを洗い、残りを直す。紹介のページ（amiiby-site）に残りがあれば、amiiby-site に直しを依頼する。機能のコードを消しても、呼び名や案内の文はどの検査にも掛からずに残るため。

利用者が読む文言（画面・トレイ・エラー・マニュアル）は、`ui-preferences` skill に従う。このリポジトリでの差は次のとおり。

- 文に差し込む利用者の名前には、定型文の名前・実行した行が当たる。
- トレイのメニューは OS のメニューなので、項目の末尾は「...」でなく OS の書き方の「…」（U+2026。「設定…」）にする。
- OS やライブラリのエラーの原文は、画面に出さずにログに残す。画面の文言は、Rust が返した符号（`crates/core/src/error_codes.rs`）で原因を判別できたものだけ原因を書き、ほかは起きたことだけにする。
- `ui-preferences` の合格条件の検査は、次のとおり置く。
  - 書き直すと戻りやすい表記は、検査が見る。数字（数が入るプレースホルダーを含む）の後に日本語か単位が続く所のノーブレークスペース（U+00A0）は `src/lib/messages.test.ts`（画面の文言とマニュアル。マニュアルの `docs/manual/ja.md` も含む）と `crates/core/src/i18n.rs` のテスト（トレイとエラーの文言）と `crates/core/src/messages.rs` のテスト（GPUI 版の画面の文言）、取り違えやすい長音は `just lint`（`scripts/check-long-vowel.mjs`）、全角の括弧と和文に直に接した括弧は `just lint`（`scripts/check-parentheses.mjs`）。
  - 日本語の折り返し（`text-balance`・`text-pretty`・`text-wrap` と `auto-phrase`）は `just lint`（`scripts/check-text-wrap.mjs`）。部品が付ける `text-balance`・`text-pretty` が `layout.css` で外れているかも見る。
  - 避ける言い方は、`.ja-lint.json` の対象（画面の文言とマニュアル）を、ファイルを書いたときに hook が `ja-lint.mjs` で見る。`ja-lint.mjs` は `ui-preferences` skill にあり、CI には無いので `just lint` には入れない。
  - 入力欄の `placeholder` は、「画面」の例外の欄だけにあることを人が見る。部品の中の1か所だけで、検査を置くほどの量がないため。
- 画面の説明文は、`just lint`（`scripts/check-screen-descriptions.mjs`。Svelte の画面と GPUI 版の `crates/app`）が、`ui-preferences` skill の4つのどれに当たるかを一覧に書いていない説明文を止める。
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

- 使い方の窓に出すマニュアルは `docs/manual/ja.md`（原典）と `en.md`。動き・文言・設定の項目を変えたら、両方を同じ変更の中で直す（節の数が揃っていることは `src/lib/manual.test.ts` が見る）。
- マニュアルには、使う人が次にすることに必要なことだけを、手順を先にして書く。正確でも、仕組み・例外・各社の規約の細目まで書くと情報が多すぎて読まれない。そうした説明は `docs/<テーマ>.md` や、その場で読む画面（保存先を替えるときの確認など）に任せる。
- 画面の文言（「」で囲む名前）は、`messages/*.json` と `crates/core/src/i18n.rs` の文言に合わせる。
- OS で違う所（キー・メニューバーとトレイ・置き場所・片方の OS だけの説明）は、併記せずに書き分ける。窓は開いた OS の分だけを出す（`src/lib/manual.ts` の `selectPlatform`）。アプリの中のヘルプは開いた OS の書き方だけを出すのが多数派で、読み手が括弧の中を読み替える必要がなくなるため。
  - 文の中は `{macos:…}{windows:…}{linux:…}` の3つを続けて書く（欠けると `src/lib/manual.test.ts` が落ちる）。中に波かっこは書けない。ある OS では何も出さないなら、その側を空にする。
  - 段落・箇条書きの項目・表は、`::: macos`・`::: windows`・`::: linux` の行から `:::` の行までで囲む。マークの行は字下げしない。

### 画面

- 入力欄の `placeholder` は、テキストウィンドウの入力欄の操作の案内だけに、例外として置く。使い方を伝える場所がほかにないため。色の系統と書体の傾きで、入力した文字と見分ける。
- 折り返しは `src/routes/layout.css` で決めている（`ui-preferences` の `decided.md`「折り返し」の形）。部品（shadcn-svelte の nova）が説明文に付ける `text-balance`・`md:text-pretty` は、日本語では `layout.css` で外している。そうした部品を追加したら、そこの一覧にも追加する（`scripts/check-text-wrap.mjs` が見る）。
- Tailwind の任意値で、数値や色を直接書かない（`text-[13px]` など）。数値を書いたクラスが増えると大きさの段階が揃わなくなるので、定義済みのクラス（`text-xs`・`gap-4` など）から近いものを選ぶ。定義済みのクラスで表せないもの（`calc()`・`min()`・`dvh`・グリッドの型・`inherit` などのキーワード）と、shadcn-svelte の部品（`src/lib/components/ui/`）は除く。`just lint`（`scripts/check-tailwind-arbitrary.mjs`）が見る。

### テストの置き場所

共通の「テストの層」を、このリポジトリでは次の場所で守る。

- 画面のルールの内容は `src/lib/<名前>.ts` に置き、`src/lib/<名前>.test.ts`（node で動く。DOM や runes が必要なものは Chromium で動く `src/lib/<名前>.svelte.test.ts`）で確認する。画面のテスト（`src/routes/**/*.svelte.test.ts`）と E2E（`e2e/tests/`）は、つながりの代表と、画面でしか決まらないこと（出し分け・フォーカス・キー操作・イベントの流れ）だけを見る。

### 生成物と取得物

- `src/lib/components/ui/` は shadcn-svelte の registry から取得したもので、整形と lint の対象から外している。shadcn-svelte の部品（`src/lib/components/ui/`）を直すときは、取得し直し（`shadcn-svelte add`）で上書きされて消えることを考えに入れ、直した所に理由をコメントで残す。
- `src-tauri/icons/` は `just icons` が、`crates/app/assets/` の SVG から作成する。`crates/app/assets/` の PNG・ICNS・ICO は、macOS で `just gpui-icons` が同じ SVG から作成する。
- `crates/core/tests/fixtures/tauri-settings/` は、Tauri 版が書く形の設定の保存先の見本で、整形の対象から外している。手で直さない（作り方と、ファイルの形を変えるときの扱いは `crates/core/tests/tauri_settings_fixture.rs` の先頭）。
- 依存のライセンス表示は、どちらもビルドのたびに作成し、リポジトリには入れない。Rust の分（`static/third-party-licenses/rust.json`）は画面のビルド（`pnpm build`）の始めに `scripts/generate-rust-licenses.mjs`（手で実行するときは `just licenses`）が、npm の分はビルドの中で `scripts/third-party-licenses.ts` が作成する（→ docs/third-party-licenses.md）。

## レビューの観点

共通の観点に、このリポジトリでは次を追加する。

- 画面の説明文やマニュアルに、仕組み（設定のファイルの書き方・履歴の混ぜ方など）や OS ごとの例外の網羅を書いていないか（「文言」の画面の説明文と「マニュアル」のルール）。設定の保存先の行の下に、ファイルの書き方や履歴の混ぜ方まで書いた説明を出すのは、ロジックが正しくても指摘する。

## Codex レビューの依頼

依頼文で対象から外す生成物は `src/lib/components/ui/**`・ロックファイル・`src-tauri/icons/**`。

## マージまでの流れ

共通の流れに、このリポジトリでは次を追加する。

- 実機の確認を受けた直しも、二重のレビューに出してから積む。
- マージの前の OS ごとの自動の確認は、macOS は `just ci` と `just macos-check`、Windows は `just ci` と E2E、Linux は `just ci` と `just linux-check-vm`。
  - OS で結果が変わる所（OS で分けたコードの動き・ホットキー・トレイ・窓のフォーカス・IME・クリップボード）は、その OS の自動の確認を追加して見る。画面の側の共通のコードで決まる表示や文言は、作業したマシンでだけ撮る。
