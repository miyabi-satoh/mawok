# GPUI の IME と窓の動きの試作（フェーズ 0）

knowledge の todo 202612161341 の試作。main には入れない。ホットキーで GPUI の窓を出し、gpui-kit の `Textarea` に日本語を打って、mawok の仕様（knowledge の `02-knowledge/projects/mawok/spec/01-text-window.md`）を満たせるかを見る。

版は haruka・rencon と同じ（gpui-kit 0.12.0・gpui-fast 0.1.20。`Cargo.lock` は haruka のものから始めた）。

## 動かし方

```sh
cd spike/gpui-ime
cargo build --release
./target/release/mawok-gpui-spike [オプション] --log spike.log
```

| オプション | 意味 |
| --- | --- |
| `--kind normal\|popup` | 窓の種類。既定は normal。popup は GPUI の `WindowKind::PopUp`（macOS は NonactivatingPanel の NSPanel、Windows は枠なしの `WS_EX_TOOLWINDOW\|WS_EX_TOPMOST`、Wayland は normal と同じ、X11 は override-redirect） |
| `--hide close\|os` | 出し入れ。close は閉じて作り直す、os は閉じずに OS で隠す（macOS は orderOut、Windows は ShowWindow）。既定は Windows が os、ほかは close。Linux は os が無いので close |
| `--hotkey <キー>` | 既定は `CmdOrCtrl+Shift+Space`（mawok と同じ）。常用の Mawok を止めてから使う |
| `--early-nsapp` | macOS だけ。GPUI より先に NSApplication を作る（gpui#134 の回避策。NonactivatingPanel で IME が変換を出さずに確定する不具合） |
| `--no-topmost` | normal の窓を最前面にしない（既定は macOS が NSFloatingWindowLevel、Windows が HWND_TOPMOST） |
| `--no-hide-on-blur` | ほかのアプリに移っても隠さない（既定は spec と同じく 150ms 待って隠す） |
| `--show` | 起動したらすぐ出す |
| `--toggle` / `--stats` / `--quit` | 実行中の試作へ送る（手元の TCP 127.0.0.1:47391）。Wayland ではホットキーの代わりに、デスクトップのキー設定で `--toggle` を割り当てる |

キー: Esc で隠す（コピーしない）、Cmd/Ctrl+Enter でコピーして隠す、表示中で前面ならホットキーでコピーして隠す。変換中（`is_composing()`）は、どれも横取りしない。

ログ（標準エラーと `--log` のファイル）の見方:

- `key down: key=… composing=… native=…` — GPUI に届いたキーと、同じキーの物理的な位置（macOS は keyCode、Windows はスキャンコード、Wayland は配列から逆に引いた位置）。
- `input change: value=… composing=…` — 入力欄の中身。未確定の文字も入る。
- `show: first render / first frame N ms after toggle` — ホットキー（`--toggle`）を受けてから描くまで。
- `window active=…` — ほかのアプリに移ったか。
- `hide: … value=… composing=…` と `hide: frontmost 200 ms later` — 隠したときの中身と、フォーカスが戻った先。
- `stats:` — 30 秒ごと（`--stats` でもすぐ）。前回からの描画の回数（何もしていなければ 0 のはず）とメモリ（Linux・Windows）。

## 確かめること（OS ごと）

日本語入力は、その OS の主な IME（macOS は標準の日本語入力と Google 日本語入力、Windows は Microsoft IME、Linux は fcitx5-mozc）。それぞれ `--kind normal` と `--kind popup`、`--hide close` と `--hide os`（ある OS だけ）の組で見る。

1. ホットキーで出した直後に、クリックせずに日本語を打てるか。1打目（例: `k`）が IME を通るか（`kあ` にならないか）。窓のどこか（入力欄の外の余白）をクリックした直後の1打目も見る。
2. 変換・確定・候補の窓の位置（入力欄のカーソルに付くか、変換中に付いてくるか）。
3. 変換中の Esc・Enter・Cmd/Ctrl+Enter が変換の操作になり、窓が隠れたり改行・コピーになったりしないか（ログの `composing=true` で横取りしていないこと）。
4. 変換中にホットキーで隠したとき、未確定の文字がコピーに入るか（ログの `hide: copy=true value=…`）。次に出したときに入力欄に何が残るか。
5. 隠したときに直前のアプリへフォーカスが戻るか（Esc とホットキーで）。normal で最前面に出るか。ほかのアプリをクリックしたときに `window active=false` が来て隠れるか。
6. 出すまでの速さ（`show: first frame` の値を5回）と、出していない常駐の間・出している間のメモリ、何もしていないときの CPU（`ps`・タスクマネージャー）と描画の回数（`stats` の `renders since last`）。
7. キーの届き方: JIS 配列と US 配列で、`@` `[` `;` `:` `^` `¥` `\` `,` と英字・数字を押し、`key=` と `native=` を控える。
8. macOS: Fn（Globe）キーの音声入力が入力欄に入るか。
9. macOS のサンドボックスの署名・Windows の MSIX に入れた状態で起動して打てるか。
10. 動作環境: macOS の版、Windows の版と GPU、Linux の Vulkan の有無と、VM で描けるか。
