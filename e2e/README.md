# OS ごとの確認

3つの OS の確認は、配布する形のアプリを vm-checks の VM に入れて動かす。画面の中の動きは `cargo test` のヘッドレステストで確認する。

落ちたテストファイルは、続くファイルへ進む前に、同じ VM の中で2回まで実行し直す（`lib/runner.mjs` の `runWithRetries`）。実行し直して通ると全体は成功になり、出力の最後に `⚠ Flaky test: <ファイル>` を出す。この行が出たら、落ちた回の記録から原因を調べて直す。

- 落ちた回の記録の名前には、何回目の実行かが入る（`1回目` など）。
- 途中で Mawok が落ちた回と、落ちたかを調べられない回は、実行し直さない。テストが通っていても、全体を失敗にする。実行し直して通ると、アプリの不具合が隠れるため。落ちたかは、macOS はカーネルのログ、Windows はイベントログ、Linux は終了の合図とアプリのログの panic の行で見る（`countCrashes`。デスクトップが起動した Mawok は、panic だけが分かる）。
- 実行し直しても落ちたファイルが3個になったら、続くファイルは実行し直さない。広く壊れているときに、VM の見込みの時間を超えて打ち切られ、結果と記録が残らなくなるのを防ぐため。
- Windows の `entry` と `uninstall` は実行し直さない。入れたての状態から見るか、途中でアプリを外すので、2回目は同じ状態から始められないため。
- macOS で画面が止まったとき（「画面が止まったとき」）も実行し直さない。

テストファイルごとに、終わりに `[e2e] 時間の内訳` の行を出す（`lib/timings.mjs`）。待ち（固定の待ちと、待ちの間隔）の合計と、macOS と Windows では、操作と読み取りにかかった時間を呼んだ関数ごとに出す（並べて呼んだ分は重ねて数える）。確認が長くなったら、ここから短くする所を探す。

## macOS の確認

```
just macos-check-vm macos-27             # アプリを作り、macOS 27 の VM で macos/*.test.mjs を全部
just macos-check-vm macos-26 draft ime   # 選んだファイルだけ
just macos-check-vm macos-27 --no-build  # ビルドを飛ばし、just bundle で作った版を使う
```

macOS の確認。vm-checks の VM（Tart。`macos-27`・`macos-26`）の中で流すので、手元の画面・キーボード・常用の Mawok には触れない。

- **流れ**: `scripts/macos-vm-check.sh` が、手元でビルドと e2e の依存の導入を済ませてから、vm-checks の `vm.sh run` で使い捨ての複製を起動し、アプリ・e2e 一式・手元の Node の実行ファイルを送って流す。終わると複製は消える。1つの VM で全部流すと、ビルドを除いて12分ほどかかる。結果・落ちたときの記録・アプリのログは `target/vm-checks/<VM>/<日時>-macos/` に残る。
- **VM の前提**: vm-checks の `vm.sh setup` で、ゲストエージェントに画面収録・アクセシビリティ・オートメーションに加えて、フルディスクアクセスを与えておく。サンドボックスのコンテナの設定・履歴を読み書きするため（無いと `EPERM` になり、macOS 27 ではダイアログも出ない）。
- **Intel の Mac**: VM は Apple シリコンなので、x86_64 の側は GitHub の Intel の runner（macOS 15）で、配る形と同じユニバーサル版を作って動かす。公開の前に `gh workflow run ci.yml --ref <ブランチ>` で実行する（`.github/workflows/ci.yml` の `macos-intel`）。日本語入力を使う `ime`、日本語の OS が前提の `config` などは対象に入れない。
- **VM の中の準備**（スクリプトが毎回行う）: 言語を日本語にする・日本語入力を有効にする・Finder をリスト表示にする・通知センターを止める（右上の通知がテストのクリックを受けるため）。
- **入れる版**: `scripts/bundle-macos.sh local` が作る、Apple Development で署名したサンドボックスの版（この Mac の CPU の分だけ。`target/bundle/local/Mawok.app`）を、VM の `/Applications/Mawok.app` に入れる。ビルドより新しいソースの変更（`crates/`・`packaging/macos/`・`docs/manual/` など）があれば、`--no-build` は止まる。
- **起動の分け方**: VM の中の起動と終了は1回に数秒かかるので、必要な所だけにする。
  - 利用者の状態の控えと戻しは、`macos-run.mjs` がすべてのファイルを通して1回だけ行う。各ファイルは、始めに `resetTestState` で控えたときの状態に戻す。
  - 1つのファイルの中では起動を共有する。ケースは、1つだけでも、どの順番でも通るよう、始めに自分で状態を戻す。使うたびに読まれる設定は、起動し直さずに `withTestConfig`・`changeTestConfig` で替える。
  - 起動し直すのは、起動・終了・初めての起動そのもの、起動したときや窓を作るときの設定の読み方（最前面・初めから透ける・読めない設定）、窓の位置が起動をまたいで残ることを見るときと、履歴を空にするとき（アプリが覚えていて、動いている間は消せない）。
- **ファイル**: `e2e/macos/` に置く。
  - `licenses.test.mjs` は、窓の出し方・閉じるキー・Dock だけを見る。一覧の中身は `crates/app/src/ui_tests/`、行が読み上げに出ることは `a11y` が見る。
  - 定型文（`snippets`）は流さない。一覧の中身と絞り込みは `crates/app/src/ui_tests/` が見る。行のメニューを押す操作で開けることだけ、`a11y` が見る。
- **ファイルと見るもの**:
  - `draft`: コピーと前のアプリへのフォーカス復帰、Esc と閉じるボタン、書きかけ、クリップボードの印を見る。
  - `ime`: 変換中の Esc・コピーのキー・ホットキーと候補の操作を見る。
  - `entry`・`launch`: ログイン項目や Dock からの起動、終了の要求、設定の Cmd+Q とテキストウィンドウで Cmd+Q を受けないこと、多重起動と Dock の表示を見る。
  - `autostart`: 設定の切り替えと、初めての起動で登録しないことを見る。
  - `file-dialog`: 開く・保存・取り消しの後も入力できることと、保存の窓の名前の欄で Cmd+A・C・X・V・Z が効くことを見る。
  - `config`: 設定のファイルを読めないときの警告と、設定とログの Finder での表示を見る。
  - `tray`: メニューの項目、ホットキー、コピーせずに隠すこととフォーカスの戻り先を見る。
  - `keys`・`font-size`: キーの変更（Shift と数字の組み合わせも）と文字の大きさの変更・保存を見る。`font-size` は、JIS 配列のキーボードとして送った ⌘⇧; で大きくなることも見る。
  - `transparent`: 背景の透過を、不透明・透過・隠したところの3枚を撮って、画素の色が決めた濃さで背後と混ざっているかで見る（`lib/transparency.mjs`）。画面は `e2e/screenshots/macos-transparent/` から持ち帰る。
  - `manual`・`licenses`: 窓の開閉と Dock の表示を見る。`manual` は、アプリのメニューから開けることも見る。
  - `settings`: 設定の開け閉めと、テキストウィンドウの出方・フォーカスの戻り先、位置と大きさ、テキストウィンドウのメニューの「Mawok を終了」で終わって書きかけが履歴に残ることを見る。
  - `window`: テキストウィンドウの位置と大きさが残ること、最小の大きさ、最小化と拡大のボタンを押せないことを見る。
  - `history`: 折り返した文の ↑↓ が、端の行の端でだけ履歴を移ることと、既定のキー（Cmd+PageUp・Cmd+PageDown）で履歴を移ることを見る。
  - `a11y`: VoiceOver が読む要素が OS に出ることと、設定のメニューを開くボタンを押す操作（AXPress）で開けることを見る。
- **アクセシビリティに合わせた読み方**（理由は docs/platform.md「macOS」）:
  - 読み始める前に、アプリの要素に `AXManualAccessibility` を書いて、accesskit を起こす。
  - テキストウィンドウの入力欄にフォーカスがあることは、アプリが前面で、前面の窓がテキストウィンドウであることで見る（`draftState`）。OS に出るフォーカスのある要素は `focusedElement` で読み、`a11y` が見る。打った文字がその入力欄に入ることは、各テストが値で見る。設定の欄は、本物のマウスでクリックしてフォーカスを入れ、その欄の値を読む。
  - スクロールで見えていない設定の要素は、押す前にホイール（CGEvent）で見える所まで回す。
  - アクセシビリティの木は初めて聞かれてから作り始めるので、要素が出るまで読み直す。読み上げに出るものは `macos/a11y.test.mjs` で見る。
  - 窓の最小の大きさは、枠がタイトルバーの分（32 ポイント）高い値で見る。
  - メニューバーのアイコンは、アプリのメニューと並んで読めるので、種類（`AXMenuExtra`）で見分ける。起動したことは、ログの `started (macos` で見る。

- **前面のアプリの読み方**: キー入力が Mawok に入るなら、Mawok を前面とみなす。テキストウィンドウはアプリを前面にしないパネルで出すので、`NSWorkspace` でも System Events の `frontmost` でも前のアプリのままになるが、Mawok のプロセスのアクセシビリティの `AXFrontmost` は true になる（2026-10 に macOS 26 で確かめた）。設定を開いたときのようにアプリごと前面になったときは、`NSWorkspace` の `frontmostApplication` で読む（こちらはアプリを終了した後などに古い値を返すことがあるので、ほかのアプリは System Events で読む）。`lib/macos.mjs` の `front()`。

- **画面が止まったとき**: VM の WindowServer が止まると、撮影・窓の一覧・アクセシビリティが戻らない。`macos-run.mjs` の見張りが、窓の一覧の問い合わせを 60 秒待っても戻らなければ、そのことを出力し、残りのテストも後始末もせずに、全体を失敗で終わらせる（同じ VM では続きも通らない）。確認を実行し直す。
  - `screencapture`・`open`・`osascript` は、`lib/macos.mjs` の `execLimited` で上限を付けて動かす。`open` は Mawok が固まったときにも戻らないので、画面が止まっていなければ、そのテストだけを失敗にして続ける。画面の撮影（`just capture-macos-vm`）も同じ関数を使う。
- **失敗時の記録**: テストの本体・`before`・`after` が落ちると、後始末で閉じる前に、その時点の画面（`.png`）と、エラーの文・窓の一覧（`.json`）を残す（`lib/macos-failure-capture.mjs`）。`scripts/macos-vm-check.sh` が `e2e/screenshots/macos-failures/` を VM から持ち帰る。
  - Mawok・計算機・TextEdit・システム設定を開いて使えるようにするまでに落ちたときと、Mawok が終了の要求で終わらなかったときは、そのアプリの分も残す。`.json` の `app` にプロセスの有無と ID・ウィンドウサーバーの一覧にある窓・System Events から見える窓の数（読めなければそのエラー）、`.sample-<ID>.txt` にスタック、`.log` に2分前からの OS のログが入る。
  - 本体の中の `finally` や `catch` で、開いたものを閉じる・設定を戻すときは、片付ける前に残るよう、落ちうる所を `lib/macos.mjs` の `recordBeforeCleanup` で包む。フックが動くのは、本体の片付けの後のため。
- **文字の大きさの見た目**: `macos/font-size.test.mjs` は、テキストウィンドウの文字の大きさをライトとダークで撮る。画面は `e2e/screenshots/macos-font-size/` から持ち帰る。

### 落ちたときの記録

確認の途中で Mawok が落ちたら、`macos-run.mjs` が次のものを `e2e/screenshots/macos-failures/` に集め、出力の最後に知らせる（`lib/macos-crash-record.mjs`）。テストが成功していても、クラッシュの記録が増えていれば集める（全体は失敗にする）。Intel の runner では、成果物の `macos-intel-failures` に入る。

OS がクラッシュの記録を書き終わるまで1分を超えることがあるので、すべてのテストの後に、カーネルのログに残る落ちた回数だけ記録がそろうまで、3分を上限に待つ。落ちていなければ待たない。そろわなければ、落ちた回数と集めた件数を出力に出す。

- `mawok-<日時>.ips`: OS のクラッシュの記録。
- `logs/<識別子>/Mawok*.log`: アプリのログ。テストが失敗したときも集める。落ちた時刻（`.ips` の `captureTime`。ログは UTC）の直前の行を読む。
- `logs/<識別子>/frames.txt`: ログのスタックにある Mawok のアドレスごとの、関数とファイルの行。記号を残してビルドしたとき（Intel の runner）だけに出る。

ログには、ウィンドウの中のビューの子の一覧が変わるたびに、`subview change:` の行と、変えた所のスタックが入る（`crates/app/src/view_log.rs`）。AppKit がビューを順に見ている間に一覧が変わると例外で落ちるが、クラッシュの記録には変えた所が出ないため。確認では環境変数 `MAWOK_LOG_SUBVIEWS=1` を付けて起動し、ふだんの利用では働かない。

- 1行目は `<メソッド> <子のクラス> <子> in <親のクラス> <親> < <親の親のクラス> < …`。右端がウィンドウの枠で、落ちた所のスタックの入れ子の段数と比べられる。
- 公開のメソッドを通らない AppKit の中だけの変更は出ない。落ちる直前に行がなければ、それを疑う。

### キーの受け取り方の記録

確認では環境変数 `MAWOK_LOG_KEYS=1` も付けて起動し、キーを受け取ってから文字を入れるまでの呼び出しを、`key:` の行でアプリのログに残す（`crates/app/src/key_log.rs`）。日本語入力の確認で、文字が余分に入る・抜けるときに、そのキーが IME を通ったかを見るため。打った文字が残るので、ふだんの利用では働かない。

- `keyDown:`・`performKeyEquivalent:`: ウィンドウが受けたキー。`composing` は変換中か、`source` は入力ソース。
- `handleEvent:`: そのキーを IME に渡した。`returned` が IME の答えで、行がなければ IME を通っていない。
- `insertText:…`・`setMarkedText:…`・`unmarkText`・`doCommandBySelector:`: IME が返した結果。`handleEvent:` の行と、その `returned` の行の間に出る。

余分に入った文字のキーで、`handleEvent:` から `returned` までが約3秒かかり、間の `insertText:` が打った文字（`i` など）なら、Mawok の不具合ではない。IME が3秒を超えて応えないと、macOS は打った文字をそのまま入れる（TextEdit でも同じになる）。`nihongo` が `abci日本語` になる失敗がこれに当たる。

VM と Intel の runner では、落ちたことを知らせるダイアログを止める（`defaults write com.apple.CrashReporter DialogType none`）。前面に残り、続くテストの操作が届かなくなるため。

## Windows の確認

```
just windows-check-vm win11-26h2              # MSIX を作り直して、Windows 11 の VM ですべて流す
just windows-check-vm win10-22h2              # Windows 10 の VM で
just windows-check-vm win10-22h2 -NoBuild draft ime   # ビルドを飛ばして just msix のものを使い、選んだファイルだけ
```

`e2e/windows/`。配る形の MSIX (`just msix`) を vm-checks の VM に入れ、スタートメニューと同じ `shell:AppsFolder` の AUMID で起動して、OS の側から動かして読む。キーとマウスは SendInput、窓は Win32 の API、設定画面の部品とトレイのメニューは UI Automation (GPUI の accesskit)、ほかにクリップボード・レジストリ (StartupTask)・エクスプローラー・Restart Manager を使う。補助は `e2e/lib/` と `e2e/windows/lib.mjs` に置く。

- **動かし方**: `scripts/windows-vm-check.ps1` が MSIX を作り、確認のファイル・手元の `node.exe`・試しの署名の証明書 (公開鍵だけ) を写して、vm-checks の流し手 (`vm.ps1 run <VM> -Interactive`) で VM のチェックポイントから起動する。VM の中では、管理者で証明書を信頼させ (`vm-trust-cert.ps1`)、ログインした利用者の画面で MSIX を入れて (`vm-guest.ps1`) `run.mjs` が各ファイルを順に `node --test` で流す。手元の画面・キーボード・常用の Mawok には触れないので、入力の鍵は要らない (VM の鍵は流し手が取る)。
- **記録**: `target/vm-checks/<VM>/<日時>-windows/out` に、結果 (`results.txt`)・アプリのログ (`app-*.log`)・撮った画面 (`*.png`。落ちた時点の画面と、エラーの文・プロセスと窓の一覧は、名前に `failure` の付いた `.png` と `.json`)・UI Automation の木 (`uia-*.txt`) を持ち帰る。`mawok.exe` が終わるのを待って時間切れになったら、残っているプロセスのスレッドの状態・ダンプ・CPU とディスクの使用状況・消えた時刻を、名前に `exit-wait` の付いた `.json` と `.dmp` に残す (`lib/windows-exit.mjs`)。記録を始める前に消えていれば、スレッド・ダンプ・消えた時刻は残らない。
- **ビルドを省くとき**: `-NoBuild` は実行ファイルのビルドを省き、`just msix` で作ったものを使う。MSIX の作成と署名は毎回行う。ビルドの後にアプリのソース（`crates/`・`docs/manual/` など）が変わっていれば止まる（`scripts/check-build-current.mjs`）。
- **設定の替え方**: 確認の設定は、起動の前に LocalCache の `settings.toml` を書き、動いている間はファイルを書き換えてアプリが読み直したログを待つ (`changeSettings`)。設定画面では、OS に頼む所と、ホットキーの記録・IME・辞書の表示を確認する。
- **ファイルと見るもの**:
  - `entry`: 素の VM で入れた MSIX が動く (cargo のソースの木なし)・窓のアイコン・初めての起動でテキストウィンドウが出る・2回目はトレイに常駐する・動いている間の2つ目の起動はプロセスもトレイのアイコンも増やさずに窓を出す・起動した親がエクスプローラー・トレイのメニューの項目と動き・トレイの「終了」でログに `exit`・設定ウィンドウと使い方を開いたままの「終了」の繰り返し。どれもログに ERROR の行が無いこと (終了の後の行も見る)。
  - `draft`: ホットキーで出て入力欄にフォーカスが入る・コピーのキーとボタンで戻り先へ戻り、置き換え辞書を適用した内容が貼り付け先に届く・ツールウィンドウのアプリにもフォーカスが戻る・`ExcludeClipboardContentFromMonitorProcessing` の印が設定に従う・Esc は書きかけを残す・既定のキーで履歴を移る・ほかのアプリのクリックで隠れる (オフなら隠れない)・常に最前面 (`WS_EX_TOPMOST`) が設定に従う。明るい・暗いテーマの画面を撮る。
  - `hotkey`: 設定画面で本物のキーを記録し、閉じる前と閉じた後に新しいキーが効く・既定のキーに戻せる・コピーのキーを Shift と数字の組み合わせに変えられる。
  - `ime`: 本物の Microsoft IME で、変換中の Esc・Enter は変換だけに効く・候補の一覧で隠れない・変換中のコピーのキーはコピーしない・変換中のホットキーは未確定の文字も含めてコピーし、出し直した入力欄に戻らない・設定の辞書欄の変換中に Esc と Ctrl+, で窓が閉じない。
  - `font-size`: JIS 配列を確かめ、Ctrl+Shift+; で文字の大きさが保存され、Ctrl+0 で既定に戻る。
  - `transparent`: 背景の透過を、不透明・透過・隠したところの3枚を撮って、画素の色が決めた濃さで背後と混ざっているかで見る（`lib/transparency.mjs`）。
  - `window`: テキストウィンドウと設定ウィンドウの最小の大きさ・位置と大きさの保存・タスクバーと Alt+Tab・辞書の行を増やしたときのスクロール・タスクバーのアイコンの下地。
  - `title-bar`: 設定ウィンドウとテキストウィンドウのタイトルバーの明暗を画素で見る。設定の「テーマ」がライト・ダークなら、OS のテーマと違っても、OS のテーマが途中で替わってもその明暗のまま・「システム」なら OS に合う。
  - `settings`: 「ログイン時に起動」で StartupTask が有効・無効になる・利用者が切った状態 (`DisabledByUser`。レジストリの State を 1 にして再現) では Windows の設定の「スタートアップ アプリ」が開き、設定画面 (UI Automation の名前で読む) とトレイの ⚠ に知らせが出る・設定の保存先とログを、回された先 (LocalCache) の実物を選んでエクスプローラーで開く・テキストウィンドウのメニューの「Mawok を終了」で終わり、書きかけが履歴に残る。
  - `config`: 設定の保存先が無いときのトレイの知らせと、フォルダーが戻ったときの設定の読み直し。
  - `tray`: トレイからテキストウィンドウを出して隠すと、元のアプリにフォーカスが戻る。
  - `file-dialog`: Ctrl+S・Ctrl+O の窓がテキストウィンドウに結び付いて前に出る・入っている名前のまま保存すると最初の行に .txt の付いたファイルになり、行末が CRLF・取り消すとテキストもフォーカスも残る。
  - `session-end`: Restart Manager (`RmShutdown`) で送るサインアウト・シャットダウンの知らせで、トレイだけのときも書きかけがあるときも、終了の処理 (ログの `exit` が1回) を通って終わる。書きかけは履歴に残る。
  - `uninstall` (最後に流す): アンインストール後の設定・ログを調べる。Windows 10 ではローカルのデータも残る。

- **PowerShell は1つを立ち上げたままにして使い回す**: `runPowerShell` は、テストのプロセスごとに PowerShell を1つだけ起動し、スクリプトを標準入力で流して結果を受け取る (`lib/os.mjs`)。呼ぶたびに起動すると、起動 (0.4 秒ほど) と Add-Type の C# のコンパイルが毎回かかり、何度も呼ぶテストではこれが合計の 9 割近くを占めていた。読み込んだ型はプロセスに残るので、同じ名前の型を別の中身で `Add-Type` し直さないこと (エラーになる)。結果は標準出力で返すので、スクリプトの中で `Write-Host` や `[Console]::Out` に書かないこと。
  - **ハンドルや座標など毎回変わる値は、スクリプトに埋め込まず `runPowerShell(script, args)` の `args` で渡す** (スクリプトでは `$args[0]` などで読む)。スクリプトは中身ごとに検査され (Windows の AMSI と見られる)、C# のソースを含むスクリプトは中身が変わるたびに 0.5〜1 秒かかる。同じ中身なら結果が覚えられていて数 ms で済む。前にクリックが1回 2 秒を超えていたのは、ハンドルと座標を埋め込んでいたため。
  - テストのプロセスが終わるとパイプが閉じ、PowerShell も自分で終わる。
  - **クリップボードに書く (`setClipboard`) のだけは、立ち上げたままの PowerShell を使わず、書くたびに起動する**。書いたプロセスがクリップボードの持ち主のまま残り、メッセージを処理しないので、ほかのプロセス (アプリのコピーも) がクリップボードに書くときに数秒待たされる。アプリは書き終わるまでテキストウィンドウを隠さないので、Ctrl+Enter の後に隠れないように見える。
- **トレイの操作**: トレイのアイコンが「非表示のアイコン」の中にあれば、先にフライアウトを開いてから押す（`lib/tray.mjs`）。開いたフライアウトは、テストの後始末で閉じる。Esc を無条件に送るとテキストウィンドウを隠してしまうので、開いているときだけボタンを押して閉じる。
  開いているかは、フライアウトのウィンドウが見えているかで見る。閉じてもウィンドウ自体は残る (実測で、開いているときは visible=True、閉じると visible=False になり、ウィンドウは消えない)。
  - Windows 11 と Windows 10 の2つのクラスをまとめて見ているのは、実測で並存しなかったため (Windows 11 build 26200 では `NotifyIconOverflowWindow` のウィンドウは1つも無い)。
  - **押すのは `setTrayOverflowOpen(wanted)` の1か所だけ** で、開く側 (`openTrayMenu`) も閉じる側 (`closeTrayOverflow`) もここを通る。押すたびに開閉が入れ替わるので、押す・読む・待つの作法が二手に分かれていると、片方を直すたびにもう片方へ穴が開く (実際に三度続いた)。

  - 押す前に状態を読み、すでに目的の状態なら押さない。押した直後は前の状態が読めるので、400ms 置いてから読み、変わらなければ押し直す。タスクバーやボタンが一時的に見つからないときも、すぐには落とさず状態を読み直す。どちらも、目的の状態になるまで、最長 20 秒繰り返す。閉じた後は閉じたままであることも確かめる（`lib/tray.mjs`）。

## Linux の確認

Linux の確認は、配る形（.deb）を vm-checks の VM に入れて行う。

```
just deb                                   # 先に .deb を作る
just linux-check-vm arch-hyprland          # VM の Hyprland で linux/*.test.mjs を全部
just linux-check-vm ubuntu-2604 tray       # VM の GNOME 50 で tray だけ
just linux-check-vm ubuntu-2404            # GNOME 46 の Wayland と、続けて Xorg のセッション
```

- **古い .deb では止まる**: .deb を作った後にアプリのソース（`crates/`・`packaging/linux/` など）が変わっていれば、VM を起動する前に止まる（`scripts/check-build-current.mjs`）。
- **VM は vm-checks の流し手の共通の VM**（ユーザー `e2e`。`~/.claude/skills/vm-checks/scripts/linux/vm.sh run`）。流し手が VM の鍵を取って起動し、終わったら止める。
- **配る形で見る**: `scripts/linux-vm-check.sh` が、.deb を Ubuntu では `apt-get install`、Arch では AUR の PKGBUILD（`packaging/aur/PKGBUILD.in`）の `depends` を入れてから展開して入れ、`ldd` で足りないライブラリが無いことを見てから、`e2e/linux-run.mjs` を流す。`/usr/bin/mawok` を起動する。
- **テスト**は `e2e/linux/`。トレイ・ホットキー・起動と終了の入口も確認する。クリップボード・ファイルの窓・テキストウィンドウは、入力欄の中身を外から読めないので、打った文字をコピーしてクリップボードで読む形で見る。ログイン時の起動は、設定のファイルを書いて起動し、autostart の .desktop を読む形で見る（起動したときに設定と登録をそろえる）。
- **失敗時の記録**: テストの本体・`before`・`after` が落ちると、macOS と同じく、後始末で閉じる前の画面（GNOME では、Xorg のセッションでも撮らない）と、エラーの文・Mawok のプロセス・窓の一覧を残す（`lib/linux-failure-capture.mjs`）。`scripts/linux-vm-check.sh` が `e2e/screenshots/linux-failures/` を VM から持ち帰る。
- **VM ごとの対象**:
  - `arch-hyprland`: Hyprland の Wayland セッションで確認する。
  - `ubuntu-2604`: GNOME 50 の Wayland セッションで確認する。
  - `ubuntu-2404`: GNOME 46 の Wayland に続けて Xorg のセッションでも確認する。
- **ファイルと見るもの**:
  - `entry`: アプリの一覧と `mawok --toggle` からの起動、SIGTERM による終了を見る。
  - `autostart`: ログイン時の起動の登録、登録先の更新、デスクトップで切られた状態を見る。
  - `hotkey`: portal・X11 での Mawok の登録・デスクトップのキー設定を通る操作を見る。
  - `clipboard`: コピーした内容が窓を隠した後も読めることと、履歴に残さない印を見る。
  - `file-dialog`: 開く・保存・取り消しの後も入力できることを見る。
  - `window`: 初回起動、書きかけ、多重起動、既定のキーでの履歴の移動、タイトルバーと X11 の最前面の設定を見る。
  - `tray`: メニューからの表示・設定・使い方・終了と、ほかのアプリの上でメニューから出して Esc で隠すとそのアプリへ戻ることを見る。
  - `no-tray`: GNOME でトレイを出す拡張とデスクトップのアイコンを出す拡張（起動し直すとフォーカスを取る）を切り、テキストウィンドウのメニューの「Mawok を終了」で終わり、書きかけが履歴に残ることを見る。メニューを開いたまま窓を隠しても、終了しても、panic しないことも見る。
  - `font-size`: デスクトップのキーボードの配列を JIS（jp）に替え、Ctrl+Shift+; で文字が大きくなって保存されることを見る。配列は、Hyprland は設定の値、GNOME は入力ソースの一覧で替え、終わったら戻す。
  - `transparent`: 背景の透過を、ほかの OS と同じ見方で見る。画面を VM の外から撮るので、`linux/*.test.mjs` でなく `scripts/linux-vm-check.sh` が行う。
  - `ime`: 日本語入力の変換中の Esc・Enter・コピーのキー（Ctrl+Enter）・ホットキーと候補の操作を見る（Windows・macOS の `ime` と同じ項目）。変換中の文字を半角カタカナにしても落ちないことも見る（Xorg の XIM で落ちていた。docs/platform.md「Linux のそのほか」）。
- **日本語入力**（`ime`）: 日本語入力は共通の VM のイメージに入れず、`ime` を流す回（テストを選ばない回も）だけ、`scripts/linux-vm-check.sh` が入れる。Ubuntu は IBus の Mozc（ibus-mozc）、Arch は fcitx5 の Mozc（fcitx5・fcitx5-mozc）。
  - 入れる・切るは、GNOME は入力ソースの一覧を Mozc だけ・us だけに替え、Hyprland は `fcitx5-remote` で行う。GNOME の Wayland では、入力欄にフォーカスがあると、キーは割り当てより先に IBus に渡り、Mozc で変換している間はホットキーが届かない（docs/platform.md「Linux のそのほか」）。変換中にホットキーで隠す確認は、割り当てが呼ぶのと同じ `mawok --toggle` で行う。Xorg と Hyprland では、ホットキーを押す。変換していないときは、GNOME の Wayland でもホットキー（Mozc が受けない Ctrl+Alt+M）を押す。
  - Mozc は、IBus では既定で直接入力から始まるので、`~/.config/mozc/ibus_config.textproto` の `active_on_launch` を True にして Mozc を起動し直し、終わったら戻す。fcitx5 が動いていなければ、一時の設定で起動し、終わったら止める。
  - GNOME の Wayland では、wl-copy・wl-paste が一瞬フォーカスを取り、変換を消す。クリップボードの目印は窓を出す前に置き、中身は窓を隠してから読む。
- **タイトルバー**: GNOME Wayland では、設定とテキストウィンドウの閉じるボタンを ydotool で押し、窓が消えることを見る。
- **窓とフォーカス**: Hyprland は hyprctl。GNOME では、アプリの窓がアクセシビリティ（AT-SPI）に出るのは支援の道具を使う設定がオンの間だけなので、vm-checks の GNOME Shell の拡張（`org.yorozuya.VmChecks`）で読む。拡張は、確認の初めに VM に入れて GDM を起こし直して読み込ませる。
- **窓の中の要素**: GNOME では、支援の道具を使う設定をオンにしてから（`lib/linux-gnome.mjs` の `exposeElements`）、`lib/atspi.py` で名前と役割から探して押す。テキストウィンドウのメニューと、撮影で選ぶ設定の分類に使う。
- **ファイルの窓**は portal（FileChooser）が出す。Hyprland は GTK の窓、GNOME 50 は Nautilus で、Nautilus はパスを打った最初の Enter でファイルを選ぶだけなので、窓が残っていればもう一度押す。保存の窓は、Nautilus の名前の欄が絶対パスを受け付けないので、名前だけを打ち、Mawok が渡す既定の場所（ドキュメントのフォルダー）に保存させる。
- **X11**: `ubuntu-2404` では、Wayland の後に Xorg のセッションに替えて同じテストを流し直し、`xprop` で WM_CLASS と「常に最前面に表示」（`_NET_WM_STATE_ABOVE`）を見る。
- **記録**: テストの出力・落ちた時点の窓の一覧・Mawok のログ・テキストウィンドウと設定の画面を、`target/vm-checks/<VM>/<日時>-linux/<wayland|x11>/` に置く。GNOME の Wayland では VM の中から確かめなしに画面を撮れないので、画面はホストから QMP で撮る。
- **画面の状態を撮る**: `just shots` は、窓を出さずに画面を描いて PNG に撮る（`crates/app/src/ui_tests/shots.rs`。Linux の wgpu で描く）。フォーカスリングやダイアログの余白など、目で見る所を確かめるときに使う。

## 育て方

貼り付け先に実際に届くところは、貼り付け先のアプリに Ctrl+V を送り、UI Automation で本文を読んで確かめる (`lib/paste-target.mjs`)。貼り付け先は、テキストボックスを1つだけ持つ WPF のウィンドウを、PowerShell でテストごとに別のプロセスとして起動する。メモ帳を使わないのは、Windows 11 のメモ帳が閉じても書きかけのタブを次の起動で戻し、1つのプロセスに複数のタブをまとめるので、まっさらな貼り付け先を用意して確実に片付けるのが難しいため。WinForms でないのは、複数行のテキストボックスが UI Automation の ValuePattern も TextPattern も持たず、中身を読めないため。前面にするのも Ctrl+V を送るのも、本物の入力 (`SendInput`、`lib/input.mjs`) で行う。戻り先へのフォーカスは、テキストウィンドウを隠した後の前面のウィンドウ (`GetForegroundWindow`) が貼り付け先であることで見る。

別に起動する PowerShell へのスクリプトは `-EncodedCommand` で渡す (`powerShellArgs`)。素朴に `-Command` へ日本語を渡すとコンソールのコードページ経由で化けることがある (`lib/os.mjs`)。

OS によって結果が変わる操作と、配布する形でしか確かめられない動きを VM のテストに加える。画面内のルールは `crates/core/src/ui/`、画面内で決まる操作は `crates/app/src/ui_tests/` のテストで確認する。
