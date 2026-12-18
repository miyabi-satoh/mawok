# 第三者のソフトウェア

設定の「このアプリについて」から、配布物に含まれる依存とライセンスの本文を表示する。

`just licenses` は `scripts/generate-rust-licenses.mjs` と cargo-about で一覧を作り、`scripts/license-display.mjs` で表示用に整えて `target/third-party-licenses/app.json` に置く。`crates/app/build.rs` が実行ファイルに埋め込む。配布物を作るレシピはビルド前に一覧を作る。

対象のターゲットと許可するライセンスは `crates/app/about.toml` に置く。条文の差し替えは `crates/app/license-texts/` に置く。本文のない依存や許可していないライセンスがあれば生成を止める。
