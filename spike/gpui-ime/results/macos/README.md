# macOS での結果（2026-12-16）

## 環境

- Mac mini（M1、Macmini9,1、メモリ 8 GB、GPU は M1 の内蔵）、macOS 26.7.3（25G342）。
- 入力ソース: ABC と Google 日本語入力。Apple の日本語入力は入れていない。キーボードの種類は ANSI（JIS のキーボードはつないでいない）。
- 試作: `0dbfcde`（コードの直しなし。macOS でもそのままビルドが通った）。release ビルド。
- キーとクリックは HID の入口（`kCGHIDEventTap`）から合成して送り、入力ソースは TextEdit を前面にして「英数」「かな」のキーで切り替えた（`tools.md`）。直前のアプリは TextEdit。

## 結果

| 項目 | normal / close | normal / os | popup / close・os | popup + `--early-nsapp` |
| --- | --- | --- | --- | --- |
| 1 出した直後の1打目 | 通過（`か`、変換中の表示） | 通過 | **不可**: IME を通らずローマ字のまま入る（`value="ka"`）。「かな」キーまで `\u{10}` として入る | **不可**: 起動時に落ちる |
| 1 余白をクリックした直後の1打目 | 通過（`value="かあ"`: か が先頭のカーソルに入った） | 通過 | 不可（同上） | ― |
| 2 未確定の文字・候補の位置 | 通過（入力欄の中に下線つきで出て、候補の窓がカーソルの下に付き、変換中も付いてくる） | 通過 | 不可 | ― |
| 3 変換中の Esc・Enter・Cmd+Enter | 通過（`action:` の行が出ず、窓は残る。キーは GPUI に届かず IME が受ける） | 通過 | ― | ― |
| 4 変換中のホットキー | コピーに未確定の文字が入る（`hide: copy=true value="かなかなみかくてい" composing=true`、クリップボードも同じ）。次に出すと空 | コピーは同じ。**次に出すと、未確定だった文字が入力欄に確定して残る**（`value="みかくていあ"`）。コピーと入力欄の両方に入る | ― | ― |
| 5 隠したときのフォーカス | 通過（Esc・ホットキー・閉じるボタンのどれも `frontmost 200 ms later = テキストエディット`） | 通過 | 通過（窓が出ても前面のアプリは TextEdit のまま） | ― |
| 5 最前面 | `level=3`（NSFloatingWindowLevel） | 同じ | `level=101` | ― |
| 5 ほかのアプリをクリック | 通過（`window active=false` から 150〜160 ms で `action: hide (blur)`） | 通過 | 通過 | ― |
| 5 ほかのアプリのフルスクリーンの Space | 通過（TextEdit のフルスクリーンの上に出て、Esc で TextEdit に戻る。`fullscreen-normal.png`） | 未確認 | 通過（`fullscreen-popup.png`） | ― |
| 9 サンドボックスの署名 | 通過（ホットキー・IME の変換・フォーカスの戻り・`--toggle`。下の節） | 未確認 | 未確認 | ― |

- ディスプレイは1つで試した。ディスプレイが2つあると normal の窓はほかのディスプレイに出ることがある（mawok の `docs/platform.md`「パネル」）。これは確かめていない。
- 画像: `normal-close-1a-ka.png`（1打目）、`normal-close-2a-marked.png`（未確定と予測の候補）、`normal-close-2b-candidates.png`（変換の候補の窓）、`normal-close-3c-after-cmd-enter.png`（変換中の Cmd+Enter の後も変換が続いている）、`fullscreen-*.png`。
- ログ: `logs.md`（組ごとの全体と、手順の印 `###`）。

### popup で IME が通らないこと

- 窓が出ている間、前面のアプリは TextEdit のまま（`window active=true frontmost=テキストエディット`）。キーは窓に届き、GPUI は `inputContext` の `handleEvent:` へ渡すが、IME は変換せず、文字がそのまま入る。
- 窓を出した後で試作のアプリを前面にすると（System Events で `frontmost`）、同じパネルで IME が通った（`value="か"`。`logs.md` の pk3）。前面にしないまま使う形では通らない。
- 起動の後にアプリを一度前面にしてから TextEdit に戻しても、通らないままだった。
- 出した後に、入力欄の `NSTextInputContext` を `activate` する直しも試したが、効かなかった。直しはコミットしていない。
- 今の Tauri の mawok は、同じ NonactivatingPanel で変換が通っている（`docs/platform.md`「パネル」）。GPUI（gpui-fast 0.1.20）の側の作りの違い。

### `--early-nsapp`

起動するとすぐに落ちる。

```
thread 'main' panicked at gpui-fast-macos-0.1.20/src/platform.rs:1332:10:
platform ivar is missing
```

gpui-fast は NSApplication の下位クラス `GPUIApplication` を登録して `sharedApplication` で作る。先に素の NSApplication を作ると共有のアプリがその素のクラスになり、gpui-fast が持たせる変数（`platform`）が無い。この回避策は gpui-fast 0.1.20 ではこの形では使えない。直していない（直すには gpui-fast の初期化の中に入る必要がある）。

## 6 出すまでの速さ・メモリ・CPU

`show: first frame` の値（ms）。1つ目はプロセスを起動してから初めて出したとき。

| 組 | 初回 | 2回目から |
| --- | --- | --- |
| normal / close | 578.7 | 23.1・30.0・34.3・33.2・29.1・24.2・23.1・35.9・30.1 |
| normal / os | 212.3 | 27.8・21.0・27.7・27.7・24.6・27.6・27.9・27.0・34.7 |
| popup / close | 471.0 | 21.6・20.1・16.3・18.0・20.8・13.8・17.6・21.5・14.1 |
| popup / os | 82.4 | 23.5・20.8・27.7・23.9・20.8・27.7・27.7・23.0・27.7 |

- normal は、初めの描画のときは `active=false` で、10〜60 ms 後に `window active=true`。
- サンドボックスの .app の初回は 708.2 ms、2回目（`--toggle` から）は 73.5 ms。

常駐（normal、`footprint` と `ps`）:

| 状態 | close | os |
| --- | --- | --- |
| 起動して一度も出していない | 12 MB（RSS 40 MB）、CPU 0.0 % | 12 MB（RSS 41 MB）、0.0 % |
| 出して 30 秒何もしない | 32 MB（RSS 86 MB）、0.1 % | 32 MB（RSS 86 MB）、0.1 % |
| 隠して 30 秒 | 29 MB（RSS 88 MB）、0.0 % | 30 MB（RSS 88 MB）、0.0 % |
| さらに 10 回出し入れした後 | 29 MB（RSS 89 MB） | 30 MB（RSS 88 MB） |

- `stats: renders since last`: 隠している間は 0（close・os とも）。出して何もしない 25 秒で 48〜49 回（カーソルの点滅とみられる）。

## 7 キーの届き方（ABC、ANSI のキーボード）

| keyCode（位置） | shift なし `key=` | shift あり `key=` |
| --- | --- | --- |
| 0x32 Backquote | `` ` `` | |
| 0x12 Digit1 / 0x13 Digit2 | `1` / `2` | Digit2 → `@` |
| 0x16 Digit6 | | `^` |
| 0x1B Minus / 0x18 Equal | `-` / `=` | Minus → `_` |
| 0x21 BracketLeft / 0x1E BracketRight | `[` / `]` | |
| 0x2A Backslash | `\\` | |
| 0x29 Semicolon | `;` | `:` |
| 0x27 Quote | `'` | `"` |
| 0x2B Comma / 0x2F Period / 0x2C Slash | `,` / `.` / `/` | |
| 0x5D IntlYen / 0x5E IntlRo | `""`（文字なし） | IntlRo → `""` |
| 0x00 KeyA / 0x0B KeyB | `a` / `b` | |

- `key=` は配列で変わる文字で、keyCode は物理的な位置。物理的な位置での照合は keyCode（`native=`）で取れる。GPUI の `Keystroke` だけでは位置は分からず、試作のように AppKit のローカルモニターで keyCode を控える必要がある。
- JIS のキーボードがないので、JIS 配列の `key=` は見ていない。¥ と ろ のキーは、ANSI の種類のまま keyCode だけを送ったので文字が無い。
- Esc は、変換していないときは `key="escape"` で GPUI に届く。

## 8 Fn（Globe）キーの音声入力

試していない（声が要るのでユーザーに頼んだが、今回は試さないことになった）。

## 9 サンドボックスの署名

- 試作の release の実行ファイルを最小の .app（`LSUIElement`、識別子 `com.amiiby.mawok.gpui-spike`）に入れ、ad-hoc で、`app-sandbox`・`network.server`・`network.client` の entitlements を付けて署名し、`open` で起動した（normal / close）。
- ホットキー（Carbon の `RegisterEventHotKey`）は届いた。`かんじ` → スペースで「感じ」に変換して確定し、変換中に `か` を打ってホットキーでコピーした値は `感じか`（`composing=true`）。隠すとフォーカスは TextEdit に戻った。サンドボックスの外から `--toggle`（127.0.0.1:47391）でも出た。
- ログはコンテナ（`~/Library/Containers/com.amiiby.mawok.gpui-spike/Data/spike.log`）に書けた。

## popup と gpui#134 の回避策（2026-12-16、72e7417）

`--early-nsapp` を、gpui-fast が main の前に登録する `GPUIApplication` を `sharedApplication` で作る形に直した版（72e7417）で確かめ直した。環境・道具・直前のアプリ（TextEdit）・入力ソース（Google 日本語入力）は上と同じ。手順は scenario.sh を縮めたもの、ログは `logs.md`「popup と gpui#134 の回避策」。

| 項目 | popup / close + `--early-nsapp` | popup / os + `--early-nsapp` | normal / close + `--early-nsapp` | popup / close（回避策なし。対照） |
| --- | --- | --- | --- | --- |
| 起動 | 通過（`GPUIApplication created before GPUI's platform (gpui#134 workaround)`） | 通過（同じ行） | 通過（同じ行） | ― |
| `ka`・`kanji` + スペース | 通過（入力欄の中に下線つきの未確定の文字、予測と変換の候補の窓。`popup-early-close-1a-ka.png`・`popup-early-close-2b-candidates.png`） | 通過（`popup-early-os-2b-candidates.png`） | 通過 | **不可**（前回と同じ。`value="kanji  "`） |
| 候補の窓の見え方 | 見える。パネルも Google 日本語入力の候補の窓も layer 101 で、候補の窓が前（`front of the two: front=<renderer の pid> layer=101`） | 同じ | 見える（パネルは layer 3） | ― |
| 変換中の Esc・Enter・Cmd+Enter | 通過（`action:` の行が出ず IME だけが受ける。確定した値は `かな`→`かなかな`） | 通過 | 通過 | ― |
| 出ている間の前面のアプリ | 通過（TextEdit のまま。`window active=true frontmost=テキストエディット`） | 通過 | normal なので試作が前面（前回と同じ） | TextEdit のまま |
| 隠したときのフォーカス | 通過（Esc・ホットキーのどちらも `hide: frontmost 200 ms later = テキストエディット`） | 通過 | 通過 | 通過 |

- gpui#134 の回避策（GPUI の platform より前に `GPUIApplication` の共有のアプリを作る）で、popup（NonactivatingPanel）でも IME が通った。アプリを前面にしないまま変換でき、隠すと TextEdit にフォーカスが戻る。今の Tauri の mawok と同じ動きになる。
- 候補の窓は、layer 101 のパネルの上に出た（1つのディスプレイで、Google 日本語入力の候補の窓）。パネルの階層を 3 に下げる直しは要らなかった。Apple の日本語入力の候補の窓は試していない（入れていない）。
- 回避策が効いたので、`[NSApp unhideWithoutActivation]` の試しはしていない。
- normal + `--early-nsapp` は、前回の表の項目 1・2 を同じく通過した（回帰なし）。
