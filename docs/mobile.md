# iPhone 版

## 作り

- `crates/mobile` が `crates/core` を [UniFFI](https://mozilla.github.io/uniffi-rs/) で包み、`mobile/ios` のアプリ（SwiftUI）が呼ぶ。Swift に渡すのは、画面に出す値と操作だけにする。
- Xcode のビルドは、最初に `mobile/ios/build-rust.sh` を流す。Rust を静的ライブラリにし、それを呼ぶ Swift のコードと一緒に `mobile/ios/Generated/` に置く（git に入れない）。
- 入力欄は UITextView。SwiftUI の TextEditor では、変換中かどうかを見られず、置き換わる文字に色を付けるときに変換を壊すため。
- ウィジェットとコントロール（`mobile/ios/Widgets`）は、アプリを開くだけで、Rust もアプリのデータも使わない。開く画面の指定は `mobile/ios/Shared/OpenMawok.swift` に置き、アプリとウィジェットの両方に入れる。

## データ

アプリのフォルダー（Application Support の `Mawok`）に、次の2つを置く。

- `settings/`: [設定の保存先](config.md) と同じ形の、設定のファイルと `history/`。エクスポートは、このフォルダーの中身を、ZIP と同じ名前のフォルダーに入れて ZIP にする。履歴を消した・ピン留めを外した記録（`cleared_at`・`deleted`・`unpinned`）は入れない。入れると、受け取ったデバイスに前からある履歴まで消えるため。ピン留め（`pinned`）は、外した記録がなくても正しいよう、今効いているものだけを入れる。
- `device/`: このデバイスだけのもの。履歴のファイルの名前になるデバイスの ID（`device.json`）と、書きかけ（`draft.json`）。

PC 版と違う所:

- 操作から戻る前にファイルに書く。アプリはいつ OS に止められてもよく、保存先は必ず手元にあるため。
- 中身を読めない設定のファイルは、写しを残して作り直す。利用者がファイルを直せないため。
- PC 版だけの設定は画面に出さず、インポートしたファイルにある値をそのまま残す。

## 実機で動かす

`mobile/ios/Signing.local.xcconfig`（git に入らない）に `DEVELOPMENT_TEAM = <チームの ID>` と書き、`just licenses-mobile` を流してから、Xcode で `mobile/ios/Mawok.xcodeproj` を開いて実行する。
