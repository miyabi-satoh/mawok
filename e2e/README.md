# E2E テスト

Windows の E2E テスト (「前提 (Windows)」から「注意点」まで) と、「macOS の確認」「Linux の確認」を置く。

Windows では、`tauri-driver` + WebdriverIO で、実際にビルドしたリリース版を操作して確認する。
配る物と同じコードを試すのが目的なので、テスト専用のプラグインなどは埋め込まない。ビルドは組み直しを縮めるため、インストーラーを作らず、LTO を切る (最適化だけが配る版と違う)。LTO ありで作る配る形 (MSIX) は `just msix-check` が見る。

## 前提 (Windows)

- Windows。macOS は WKWebView に外部ドライバーがなく tauri-driver を直接使えないため対象外。
  - macOS でも、アプリに WebDriver のサーバーを埋め込む `tauri-plugin-wdio-webdriver` (webdriverio/desktop-mobile、MIT。2026-09-25 時点で v1.4.0) を使えば回せる。採らないのは次のため。
    - アプリのビルドに埋め込むので、E2E 専用のビルドが要り、配る物と同じコードを試せない (今の E2E は最適化だけが違う)。
    - クリックやキー入力は JS で合成したイベント (`isTrusted` が false) で、IME・グローバルホットキー・フォーカス・トレイは確かめられない。OS で違いが出るのはそこなので、macOS はアクセシビリティで見る (「macOS の確認」)。
    - Windows の機が使えなくなったときや、macOS だけで画面の中身の不具合が続くときは見直す。
- `cargo install tauri-driver`
- リポジトリ直下に `msedgedriver.exe` を用意する。WebView2 のバージョンと合わせる必要があるので、
  `cargo install --git https://github.com/chippers/msedgedriver-tool` などで入れた `msedgedriver-tool`
  を実行すると、入っている WebView2 に合わせて自動でダウンロードしてくれる。
  `msedgedriver-tool` は今いるフォルダーに書き出すので、元の clone の直下で流す。worktree では、その直下に無ければ元の clone のものを使うので、写さなくてよい。
  `just e2e` は始める前に、これがあることを確かめ、無ければ止まる。WebView2 とメジャーバージョンが違えば知らせる (違っても通ることがあるので止めない)。
- 常用の Mawok が起動していると、グローバルホットキーと、`mawok.exe` を数える後始末の確認がかち合う。
  `run.mjs` が始めに終了し、終わっても起動し直さない (下の「常用版が動いていても、頼まずに終了して回す」)。

## 実行 (Windows)

```
just e2e
just e2e draft-clipboard settings-replacements
just e2e --no-build
just e2e --no-build tray
```

`pnpm tauri build --no-bundle` (環境変数 `CARGO_PROFILE_RELEASE_LTO=false`・`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16` 付き) でビルドし直してから、`e2e/tests/*.test.mjs` をファイル名順に1つずつ実行する。
引数でテストファイルを選べる。`draft-clipboard` のように名前だけなら `tests/<名前>.test.mjs`、パスやグロブならそのまま使う。選んだファイルは1つずつ `node` で直接回す (`node --test` は通さない。下の「中断したときに残るファイルは、次の実行が片付ける」)。
入口は `e2e/run.mjs` で、ビルドの前に画面がロック中でないことを確かめ (消えていれば起こし)、ビルドとテストが終わるまで画面を点けたままにする (「注意点」の画面のロックの項を参照)。

**`--no-build` を付けると、ビルドだけを飛ばす。** 画面とスタンバイの面倒はこれまでどおり見る。ファイルの選択と一緒に使える。
使いどころは、**コードを変えずに続けて何度も回すとき** (間欠的に落ちるものを追うなど)。ビルドは1回あたり1分半ほどかかり、変えていなくても走る。`vite build` がフロントの成果物を毎回書き直すので、cargo がそれを入力の変化と見て建て直すため。
**成果物の新しさで自動では飛ばさない。** 自動にすると、古いビルドで回していることに気づかないまま通ってしまう。飛ばすかどうかは、毎回その場で決める。
飛ばしたときは、どのビルドで回すのかを最初に出す。実行ファイルの場所とビルドした時刻、今の HEAD とそのコミットの時刻、作業ツリーに変更があるか。HEAD のコミットが実行ファイルより後のとき、作業ツリーに変更があるときは、`※` を付けて言う (実行ファイルの更新時刻との比べなので、目安であって保証ではない。古いコミットに戻した後などは、新しくなくても中身は合っていない)。
実行ファイルが無いときは、黙ってビルドせずに、その旨で落ちる。
tauri-driver は各テストファイルの `before` フックが自分で起動・終了するので、事前に手動で
立ち上げておく必要はない。

依存は、入口のスクリプト（`run.mjs`・`msix-run.mjs`・`macos-run.mjs`・`linux-run.mjs`・`linux-vm-run.mjs`）が回す前に、`e2e/` で `pnpm install --frozen-lockfile --prefer-offline` を流して入れる（ビルドするときはリポジトリ直下も）。新しい worktree でも、手で入れずに回せる。`pnpm` が PATH に要る（VM の中は、`linux-vm-run.mjs` が手元の `e2e/node_modules` を写す）。

## 描かれ方と画面の撮影

`tests/rendering.test.mjs` は、画面の状態ごとに、テーマ・言語・大きさを変えながら `lib/rendering.mjs` で描かれ方の崩れ（重なり・はみ出し・省略・潰れ）を調べ、WebView の中を `e2e/screenshots/<状態>-<言語>-<テーマ>[-min].png` に撮る（gitignore 済み。実行のたびに消して撮り直す。消すのは `e2e/screenshots/` の直下の画面だけで、フォルダーは残す）。`tests/draft-file.test.mjs` は、ファイルの窓がテキストウィンドウより前に出ている見た目を `e2e/screenshots/file-dialog/` に撮る。

- 撮った画面は人かエージェントが目で見る。気づいたものは直すか、直さない理由を残す。
- 直す前の崩れがあるテストは `todo` にしてある（落ちても全体は通り、`todo` の数に出る）。直したら外す。
- 状態を足すときは、`inspect` に状態の名前と、上に出す部品（`overlays`）・出ているときだけ上に重ねて出す部品（`floats`。テキストウィンドウでは文字の大きさのボタンを、`inspectDraft` が渡している）・窓に収まるべき押せない部品（`inViewport`）を渡す。3 秒で消える知らせのように撮るたびに作り直す状態は `prepare` で作る。

## MSIX 版の確認

```
just msix-check
just msix-check --no-build
just msix-check msix        # msix/msix.test.mjs だけ
```

`e2e/msix/msix.test.mjs`。tauri-driver はパッケージの中の `mawok.exe` を動かせないので、MSIX 版だけの作りはここで別に見る。

- **動かし方**: `just msix` で作り直した MSIX を入れ、`Invoke-CommandInDesktopPackage` でパッケージの中から、環境変数 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` で CDP の口 (9340) を開けて起動する。画面が呼ぶのと同じコマンドを CDP で `window.__TAURI_INTERNALS__.invoke` に送り、結果を OS の側で読む (`lib/msix.mjs`)。
- **常用版との入れ替え**: 常用の MSIX 版と同じパッケージなので、動いている Mawok (MSIX 版でも EXE 版でも) を終了し、外してから入れる (同じ版番号のまま上から入れられないため)。元から MSIX 版が入っていれば、終わると**試した版が常用版として残る** (外した版の MSIX は手元に残らないため)。入っていなければ外す。ログイン時の起動 (StartupTask) の状態は元に戻す。動いていた Mawok は起動し直さない (ほかの確認の途中で起動してフォーカスを奪わないため。要るときに自分で起動する)。パッケージの中から起動した Mawok はコンソールの外で動くので、Ctrl+C では、設定や履歴を戻す前に止める。
- **スタートメニューからの起動と終了の知らせ**: スタートメニューと同じ `shell:AppsFolder` の AUMID で起動し、テキストウィンドウを出さずにトレイに常駐して、ホットキーで出ることを見る。この起動はエクスプローラーが始めるので、`MAWOK_PROFILE=e2e` は利用者の環境変数 (`HKCU\Environment`) に書いて `WM_SETTINGCHANGE` でエクスプローラーに読み直させ、起動したらすぐ消す (`lib/msix.mjs` の `launchFromStartMenu`)。書いている間は `e2e/.msix-profile-env.json` を残し、中断されても Ctrl+C ならその場で、強制終了なら次の実行が消す。サインアウト・シャットダウンで OS が送る終了の知らせ (`WM_QUERYENDSESSION`・`WM_ENDSESSION`) は Restart Manager (`RmShutdown`) で送り、終了の処理 (`RunEvent::Exit`) のログを通って終わることを見る。本物のサインアウト・シャットダウンはセッションごと切れるので流さない。
- **元の版のデータ**: 外すとパッケージごとの場所 (`LocalCache`) が消える。EXE 版のファイルが無い環境の利用者は、設定・履歴・ログがそこにあるので、外す前に `e2e/.msix-localcache/` へ写し、入れ直した後に戻す。
- **中断されたとき**: 試す前の状態 (入っていたか・StartupTask) を `e2e/.msix-original.json` に控え、後始末が最後まで済んだら消す。Ctrl+C や強制終了で後始末が走らなかったときは、次の回がこの控えを元の状態として戻す (そのとき見える状態を元の状態と取り違えない)。後始末は1つが落ちても残りを試し、落ちたものをまとめて知らせる。
- **設定と履歴**: パッケージの中から起動するときに、環境変数 `MAWOK_PROFILE=e2e` を cmd の `set` で渡す (`lib/msix.mjs` の `launchInPackage`)。常用版と分かれた `com.amiiby.mawok.e2e` の置き場を、E2E と同じ控え (`lib/config.mjs`) でテスト用の設定に替え、終わったら戻す。EXE 版のファイルが無い環境は、`%APPDATA%` と `%LOCALAPPDATA%` の `com.amiiby.mawok.e2e` を `….msix-check-held` に名前を変えて退かして作る。常用版の置き場には触れない。何を退かしたかは `e2e/.msix-held.json` に残し、中断されても Ctrl+C ならその場で、強制終了なら次の実行が戻す。
- **読み方**: タスクバーのアイコンの下地は、設定ウィンドウのボタンを撮り、アクセントの色 (`AccentPalette` の8色) の画素がボタンの2%未満であることで見る。タスクバーの背景がアクセントの色に染まっていることもあるので、ボタンの隅の背景に近い色は数えない。下地に載ったボタンは13%ほどがアクセントの色になり、下地なしでは0だった。
- **画面とフォーカスを使う**: トレイのメニューを本物のマウスで開き、Windows の設定とエクスプローラーの窓が前面に出る (開いた窓は閉じる)。

## 注意点

- **文字の大きさの見た目**: `macos/font-size.test.mjs` は、テキストウィンドウの文字の大きさ（10・16・32 px）をライトとダークで、マウスを動かして出した文字の大きさのボタンと一緒に `e2e/screenshots/macos-font-size/` に撮る（gitignore 済み）。見た目はユーザーに見てもらう。
- **落ちたときの記録**: テストの本体が落ちると、その時点の画面（すべてのモニター）と、表示中のトップレベルウィンドウの一覧（手前から順に、プロセス・タイトル・クラス・位置と大きさ（物理ピクセル）・最前面か・隠れている (cloaked) か、前面のウィンドウ）を `e2e/screenshots/windows-failures/` に置く（gitignore 済み。`just e2e`・`just msix-check` を回すたびに消す。描かれ方のテストが撮った画面を消すときも、これは残す）。テストファイルの `afterEach` がアプリを閉じる（`lib/setup.mjs` の `closeClient`）前に残すので、クリックがどの窓に落ちたか・前面がどこだったかを後から読める（全体の `afterEach` はファイルの `afterEach` より後に回るので、閉じる所でも残す）。テストの本体の `finally` で閉じた窓は写らず、`test.before` の準備で落ちたときは残らない。`lib/windows-failure-capture.mjs` を各テストファイルの前に読み込んで、全部のテストに掛けている。記録に失敗しても、ログに出すだけでテストの結果は変えない。
- **設定の置き場の名前の書き方**: 設定は置き場の TOML のファイル（`settings.toml`・`snippets.toml`・`replacements.toml`。docs/config.md）に、ログイン時の起動はアプリ設定フォルダーの `device.json` にあり、項目名は snake_case、既定と違う値だけが書かれる。ホットキーとキー操作は OS の名前（`macos`・`windows`・`linux`）の表に分かれる。テストは画面とのやり取りと同じ camelCase の名前（`textWindowKeys`・`hideTextWindowOnBlur` など）で読み書きし、`lib/settings-files.mjs` が名前を付け替える。Windows の `lib/config.mjs` は、書いていない項目を既定値で埋める（既定値は `crates/core/src/config.rs`・`draft_keys.rs` の写しなので、既定値を変えたら揃える）。TOML の読み書きは `smol-toml` で行う。テストは置き場を選ばずに回す（書き換えるときに `device.json` の置き場を既定に戻す）。
- **設定・履歴は常用のものと分ける**: テストが起動するアプリは、プロファイル `e2e` で動く (`tauri-driver` を起動するときに環境変数 `MAWOK_PROFILE=e2e` を渡す。→ docs/platform.md「プロファイル」)。設定と履歴は `%APPDATA%\com.amiiby.mawok.e2e`、ログは `%LOCALAPPDATA%\com.amiiby.mawok.e2e` に置かれる。プロファイルを見ない前の版を起動したら、プロファイルのログが書かれないので、起動したところで止まる (`lib/setup.mjs`)。
- **設定の置き場の後始末**: `%APPDATA%\com.amiiby.mawok.e2e` の設定のファイル・`device.json`・`history` フォルダーを書き換えるテストは、
  前後でバックアップ・復元する (`lib/config.mjs`)。落ちても壊れた設定が残らないよう、必ず
  `test.after` (ファイル単位の後処理) で復元すること。
  同じフォルダーの `.window-state.json` (テキストウィンドウと設定ウィンドウの位置と大きさの記録) も、同じ控えに入れて一緒に戻す。
- **ウィンドウの大きさは、下限を見るときだけドラッグで変える**: `SetWindowPos` は最小の大きさを通り抜けて小さくなるので、最小の大きさは右下の角を本物のドラッグで縮めて見る (`lib/input.mjs` の `dragBottomRightCorner`)。位置と大きさの記憶を見るときは、`SetWindowPos` で動かす (`lib/window.mjs`)。
- **中断したときに残るファイルは、次の実行が片付ける**: 実行中は `e2e/.e2e.lock` (同時に2つ
  回さないための排他ロック) と `e2e/.config-backup.json` (設定の置き場の控え) を置く
  (`lib/config.mjs`、どちらも `e2e/.gitignore` 済み)。
  Ctrl+C (`SIGINT`) やコンソールの窓を閉じたとき (`SIGHUP`。Windows は約10秒後にプロセスを終わらせるが、片付けはそれより早く済む) なら、その場で控えを書き戻してロックを外す (コードは `SIGTERM` も同じく受けるが、Windows では OS から `SIGTERM` は届かない)。
  `node --test` を通すと、Ctrl+C を受けた `node --test` がテストのプロセスをすぐ強制終了し、この書き戻しが途中で打ち切られる (設定が空のまま残ったことがある) ので、`run.mjs` はテストファイルを1つずつ `node` で直接回す。中断したら、残りのファイルは回さない。
  タスクマネージャーなどでの強制終了では、その場では書き戻さないので、設定の置き場はテスト用の設定のまま残る (次の実行までに常用するなら、先に `just e2e` をもう一度回して片付ける)。
  残ったファイルは、次の実行がロックの持ち主のプロセスがもういないことを確かめて取り直し、控えを書き戻してから始めるので、手で消さない。
  手で
  消すのは、控えが壊れている・ロックの中身が読めない・持ち主のプロセスが生きている、と
  エラーで言われたときだけ (その場合も、設定の置き場の今の中身を確かめてから)。
- **クリップボードは実機の OS のものを使う**: サンドボックス化されていないので、テスト実行中は
  実際のクリップボードの中身が書き換わる。並行して手作業しながら回さないこと。
  リモートデスクトップでつないでいる間は、つないでいる側でコピーした中身も、クリップボードの共有でテストのクリップボードに入る。
  貼り付けの中身が合わないときにクリップボードが入れたはずの中身と違えば、テストはそう伝えて落ちる (`lib/paste-target.mjs` の `expectPasted`)。
  つないでいる側でのコピーと重なっただけなら、流し直せば通る。
- **BiDi を無効化する**: WebdriverIO は既定で BiDi セッションを張るが、このアプリでは
  BiDi 経由だと about:blank のまま何も表示していない別 webview に繋がってしまい、実際の
  ウィンドウの内容にも `invoke` にも届かない (`Origin header is not a valid URL` で拒否される)。
  `capabilities` に `'wdio:enforceWebDriverClassic': true` を必ず入れる (`lib/app.mjs` 参照)。
- **テキストウィンドウへの入力にタブ文字を使わない**: WebDriver 経由でテキストエリアに文字を送ると、
  タブ文字は実際の Tab キー押下として扱われ、フォーカスがテキストエリアの外に出てしまう。
  タブ文字の除去そのものは Rust 側の単体テスト (`text::tests::removes_trailing_fullwidth_space_and_tab`)
  で担保する。
- **PowerShell 経由の文字列は `-EncodedCommand` で渡す**: 素朴に `-Command` へ日本語を渡すと
  コンソールのコードページ経由で化けることがある (`lib/os.mjs` 参照)。
- **PowerShell は1つを立ち上げたままにして使い回す**: `runPowerShell` は、テストのプロセスごとに PowerShell を1つだけ起動し、スクリプトを標準入力で流して結果を受け取る (`lib/os.mjs`)。呼ぶたびに起動すると、起動 (0.4 秒ほど) と Add-Type の C# のコンパイルが毎回かかり、draft-buttons ではこれが合計の 9 割近くを占めていた。
  読み込んだ型はプロセスに残るので、同じ名前の型を別の中身で `Add-Type` し直さないこと (エラーになる)。結果は標準出力で返すので、スクリプトの中で `Write-Host` や `[Console]::Out` に書かないこと。
  **ハンドルや座標など毎回変わる値は、スクリプトに埋め込まず `runPowerShell(script, args)` の `args` で渡す** (スクリプトでは `$args[0]` などで読む)。スクリプトは中身ごとに検査され (Windows の AMSI と見られる)、C# のソースを含むスクリプトは中身が変わるたびに 0.5〜1 秒かかる。同じ中身なら結果が覚えられていて数 ms で済む。前にクリックが1回 2 秒を超えていたのは、ハンドルと座標を埋め込んでいたため。
  テストファイルの `after` で終わらせる (`stopPowerShell`) が、落ちても、Ctrl+C で中断しても、強制終了されても、パイプが閉じて PowerShell は自分で終わる。
  **クリップボードに書く (`setClipboard`) のだけは、立ち上げたままの PowerShell を使わず、書くたびに起動する**。書いたプロセスがクリップボードの持ち主のまま残り、メッセージを処理しないので、ほかのプロセス (アプリのコピーも) がクリップボードに書くときに数秒待たされる。アプリは書き終わるまでテキストウィンドウを隠さないので、Ctrl+Enter の後に隠れないように見える。
  貼り付け先のウィンドウと画面を点けておく要求は、終わるまで動かし続けるので、これまでどおり別の PowerShell を起動する。
- **画面がロック中は回せない。消えているだけなら起こして回す**: ロック中はホットキーの送信 (`SendKeys`) がセキュアデスクトップへの入力を拒否されて「Access is denied」で落ち、スタンバイ中は WebView2 がウィンドウを作れない。
  そのため `run.mjs` は、ビルドの前に入力を受けているデスクトップと画面の状態を読む (`lib/power.mjs` の `ensureSessionReady`)。画面が消えていればマウスを1px 動かして起こし、点くまで最長 10 秒待つ。ロック中か、起こしても点かなければ、テストを始めずにその旨のメッセージで失敗する。
  リモートデスクトップでつないでいる間は、手元の画面 (`GUID_CONSOLE_DISPLAY_STATE`) が消えた扱いになるので、代わりにそのセッションの画面 (`GUID_SESSION_DISPLAY_STATUS`) を見る (判断は `lib/session-state.mjs`)。
  始めた後は、`SetThreadExecutionState` (`ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED`) で、終わるまで画面を消さずスリープにも入らないようにする。
  画面が消えないので、消えたときに掛かるロックも起きない。PC の電源とロックの設定は変えない。
  Modern Standby の機では `ES_SYSTEM_REQUIRED` だけだと、画面が消えた時点でスタンバイに入ってしまうので、画面ごと点けておく。
  この要求は、要求を出したまま標準入力が閉じるのを待つ PowerShell の子プロセスが持つ (`keepDisplayOn`)。
  テストが落ちても、Ctrl+C で中断しても、`run.mjs` が強制終了されてもパイプが閉じて子プロセスが終わるので、要求は取り消される。
  テストファイルを `node` で直接回すとこの仕組みを通らないので、画面が消えないよう自分で気をつける。
- **常用版が動いていても、頼まずに終了して回す**: single-instance のためテストのアプリと同時には動かせないので、`run.mjs` が始めに動いている mawok.exe を終了する (`stopRunningMawok`)。書きかけの下書きは失われる。終わっても起動し直さない。ほかの確認の途中で起動すると、ウィンドウのフォーカスを奪うため。要るときに自分で起動する。テストを `node` で直接回したときも、テストの頭 (`ensureMawokNotRunning`) が終了する。
  画面が消えているだけなら、`ensureSessionReady` がマウスを1px 動かして起こす。ロックは外から解除できないので、ロック中だけは始めずに失敗する。
- **トレイのテストは、アイコンがどこに出ていてもよい**: タスクバーに常設で出ていれば直接押し、「非表示のアイコン」の中にいれば、先に「非表示のアイコンを表示する」を押して開いてから押す (`lib/tray.mjs`)。
  常設にするかは実行ファイルごとの設定なので、E2E がビルドする `src-tauri/target/release/mawok.exe` は、常用版 (`%LOCALAPPDATA%\Mawok`) を常設にしていても別扱いで、既定では「非表示のアイコン」の中に入る。
  「非表示のアイコンを表示する」は、時計や音量と同じ AutomationId (`SystemTrayIcon`) なので名前で見分けている。日本語と英語の名前を見るので、ほかの言語の Windows では見つけられない。
  **開いたフライアウトは、テストの後始末で閉じる** (`closeTrayOverflow`)。フライアウトは Explorer 側のものなので、出したメニューを閉じても開いたまま残る。
  トレイのメニューを出すテストは、ファイルをまたいで開きっぱなしを持ち越さないよう、どのファイルでも閉じる (`run.mjs` はファイル名順に回す)。
  Esc を無条件に送るとテキストウィンドウが出ているときにそれを隠してしまうので、開いているときだけ、「非表示のアイコンを表示する」をもう一度押して閉じる (押すたびに開閉が入れ替わる)。
  開いているかは、フライアウトのウィンドウが見えているかで見る。閉じてもウィンドウ自体は残る (実測で、開いているときは visible=True、閉じると visible=False になり、ウィンドウは消えない)。
  Windows 11 と Windows 10 の2つのクラスをまとめて見ているのは、実測で並存しなかったため (Windows 11 build 26200 では `NotifyIconOverflowWindow` のウィンドウは1つも無い)。
  **押すのは `setTrayOverflowOpen(wanted)` の1か所だけ** で、開く側 (`openTrayMenu`) も閉じる側 (`closeTrayOverflow`) もここを通る。押すたびに開閉が入れ替わるので、押す・読む・待つの作法が二手に分かれていると、片方を直すたびにもう片方へ穴が開く (実際に三度続いた)。
  **押す前に、毎回その場で状態を読む。** すでに目的の状態なら押さない。無条件に押すと、閉じ損ねたフライアウトを次のテストが逆に閉じてしまい、閉じた中をアイコンが見つかるまで覗き続けることになる。逆に、判定を待ちのループの外で1回だけにすると、読んだ値が古いときに一度も押さないまま覗き続ける。
  **押した直後は、まだ押す前の状態が読める。** 400ms 置いてから読む。ここを詰めると、開きかけを「まだ閉じている」と読んでもう一度押し、閉じてしまう。
  **1回押しただけでは変わらないことがある** (主に閉じる側で、落ちる場所は回ごとに違う)。なぜそうなるのかは掴めていないので、開くときも閉じるときも、そうなるまで押し直す。
  2回目以降に入ると `[e2e] 「非表示のアイコン」が閉じないので、N 回目を押します` を出す (開く側は「開かないので」)。この行が一度も出ないまま安定しているなら、効いているのは押し直しではなく、押す前に状態を読むようにしたほうだということ。
  それでも目的の状態にならないときは、そのときのウィンドウの状態 (`visible`・`cloaked`・`rect`・前面のウィンドウ) を添えて落とす。推測で書いた原因が二度続けて外れたので、次は実測から始められるようにしてある。
  閉じたあとは、閉じたままであることも確かめる (`expectStays`)。読むのと押すのは同期しておらず、読んでから押すまでにフライアウトが自分で閉じると、押した結果また開くため。
- **トレイと設定の置き場のテストは、警告の文言が日本語である前提**: トレイに出る警告は Rust 側が表示言語から作る。設定のファイル (`settings.toml`) が読めないときは表示言語も読めないため、OS の地域と言語に従う。
- **IME のテストは、入力言語が日本語で、日本語の IME (Microsoft IME か Google 日本語入力) が入っている前提**: 変換中のキーの扱いは、SendInput で `VK_IME_ON` を送ってローマ字を打ち、本物の IME を変換中にして見る (`lib/ime.mjs`)。Google 日本語入力で通ることを確かめてある。
  **入力言語が英語 (タスクバーの入力の表示が ENG) だと、`VK_IME_ON` は何もしない**。`turnImeOn()` は入力欄のスレッドのキーボードレイアウトを読み、日本語 (下位の語が `411`) でなければ待たずに `入力言語が日本語ではないので、IME をオンにできません` で落とす。Win+Space で日本語の IME に戻してから回し直す。
  言語の一覧に英語が無くても ENG は出る。msedgedriver (ChromeDriver と同じ作り) は WebDriver のセッションを作るたびに `LoadKeyboardLayout("00000409", KLF_ACTIVATE)` で英語 (US) のキーボードを読み込み (Chromium の `chrome/test/chromedriver/chrome_launcher.cc` の `SwitchToUSKeyboardLayout`)、読み込んだレイアウトはサインアウトまで残る。残った ENG に、Win+Space などで切り替わることがある。
  **変換の第一候補は IME の学習で入れ替わる**。`nihon` の第一候補は「日本」のことも「にほん」のこともあるので、変換したかは「読みの `にほｎ` から変わったか」で見て、何に変わったかは見ない (`convertComposition`)。末尾の `ｎ` は変換すると必ず「ん」になるので、第一候補が「にほん」でも見分けられる。
  **2番目より後の候補を選んだテストは、終わりに `cancelComposition()` で変換を取り消す**。選んだままにすると、後始末で IME をオフにしたときも、アプリを閉じたときも、その候補で確定して IME が学習する。実測で、候補の一覧を出すテストが2番目の候補を確定させ、回すたびに第一候補が「日本」と「にほん」で入れ替わった。学習は使う人の IME の辞書にも残る。
  **`VK_IME_ON` が届かず、IME がオンにならないことがある**。ウィンドウが IME を受け取れる状態になる前に送ると落ちるとみられる。
  そのまま打つとローマ字が生のまま入り、`変換中の文字が入力欄に出る がタイムアウトまでに条件を満たしませんでした (最後の値: "nihon")` という、3手あとの値の不一致としてしか気づけなかった
  (実測で、全体を回して6回に1回ほど。落ちるのは `settings-ime` の2件目に偏っていた。前のテストの後始末で `turnImeOff()` を送った後、新しいアプリを起動した直後に送る流れ)。
  今は `turnImeOn()` が、送った後に本当にオンになったかを読み (`ImmGetDefaultIMEWnd` + `WM_IME_CONTROL` の `IMC_GETOPENSTATUS`)、なるまで `VK_IME_ON` を送り直す。
  文字を打ち直すのではなく前提が整うのを待つ形なので、IME そのものが壊れているときは隠れず、`IME をオンにできませんでした` で落ちる。
- **前面を「新しい通知」(ShellExperienceHost) が握ったままだと、アプリの前面化が通らず、本物のキー入力が別の窓に入る**: 放置していても、バックグラウンドの動きで通知が前面を取ることがある。
  通知は、小さな窓を出して前面を取っても、閉じると前面が通知に戻る。通知センターを Win+N で開いて閉じると、前面がデスクトップに戻る。
  `neutralizeForeground()` (`lib/input.mjs`) が、前面がシェルのときだけこれを行う。テストの頭 (`lib/setup.mjs` の `newClient`) と、下書きを出す前 (`showDraft`) で呼ぶ。3回試してもシェルが前面のままなら、`前面がシェルのままです: <プロセス名>` で落ちる。
- **IME の開閉は、最前面のウィンドウではなく「フォーカスのあるウィンドウ」から読む**: テキストウィンドウも設定も中身は WebView2 で、入力欄のキーボードのフォーカスは別プロセス (`msedgewebview2.exe`) の `Chrome_WidgetWin_1` にある。
  IME の開閉はそちらが持っているので、最前面の Tauri のウィンドウに `ImmGetDefaultIMEWnd` を掛けて読んでも、オンにした後も 0 のままになる。
  `GetGUIThreadInfo(0)` の `hwndFocus` (スレッド ID に 0 を渡すと最前面のスレッドの情報が返る) を相手にして読む (`lib/ime.mjs` の `readImeStatus`)。

  実測 (`VK_IME_ON` を送る前と後の `IMC_GETOPENSTATUS` の値):

  | 読む相手 | 送る前 | 送った後 |
  | --- | --- | --- |
  | 最前面 (`Tauri Window`、pid=mawok) | 0 | 0 のまま |
  | フォーカス (`Chrome_WidgetWin_1`、pid=msedgewebview2) | 0 | 1 |

  最前面を読む形で書いたときは、IME を使うテストが `IME をオンにできませんでした` で全滅した。
  前面が WezTerm のような単一プロセスのアプリなら最前面でも正しく読めてしまうので、手で試すときは必ずアプリのウィンドウを相手に確かめること。
  E2E だけの話ではなく、アプリ側で IME に触るときにも同じことが起きる。
- **E2E はログイン時の起動の登録に触れることがある**: アプリは起動したときに、登録を設定に合わせる。オンなら、登録があれば E2E が起動した実行ファイルのパスで HKCU の Run に登録し直して `Explorer\StartupApproved\Run` もオンにし (Windows では起動のたびに書き直す)、登録が無ければ初めての起動でだけ登録する (2回目からは設定をオフにそろえ、登録には触れない)。オフなら登録を外す。`beginTestConfig` は autostart を、今の設定によらずオフにする。オンで起動するのは、設定の置き場のない初めての起動 (draft-first-launch)、settings-autostart が `set_autostart` でオンにするとき、settings-store が読めない置き場を作り直させて既定の設定 (既定はオン) で起動するとき。
  - `just e2e` (run.mjs) は、テスト全体の前後で1度だけ、両方の `Mawok` の値を控えて書き戻し (`os.mjs` の `snapshotAutostartEntry`)、回している間は外しておく (`clearAutostartEntry`)。外しておけば、オフで起動したアプリは登録に触れない。テストファイルごとに控えて戻すと、アプリが登録し直す・外すのと書き戻すのが1回の E2E で約100回くり返され、Windows Defender が Behavior:Win32/Persistence.A!ml と見て常用版を取り除く。
  - run.mjs を通さずに `node` で直接回すときは、`setup.mjs` の `createSuite` がテストファイルごとに控えて戻す (run.mjs からは環境変数 `MAWOK_E2E_AUTOSTART_HELD` で伝え、させない)。常用版が登録されていると、ファイルごとにアプリが外すのと書き戻すのが重なり、Defender に取り除かれたのと同じ形になる。直接回すのは1〜数ファイルに限り、全体は `just e2e` で回す。
  - 控えは `e2e/.autostart-backup.json` にも置き (`e2e/.gitignore` 済み)、設定の置き場の控えと同じく、Ctrl+C やコンソールの窓を閉じたときはその場で、強制終了されたときは次の実行の始めに書き戻す。控えが読めないとエラーで言われたときは、両方の値を確かめてからファイルを消す。
- **ログイン時の起動とクリップボードの印は、OS 側を直接読む**: 登録は HKCU の `Run` と `Explorer\StartupApproved\Run` を読む (`lib/os.mjs` の `readAutostartEntry`)。
  クリップボードの履歴に残さない印は、本文とは別の「形式」として同じクリップボードに載るので、載っている形式の名前で見る (`getClipboardFormats`。`EnumClipboardFormats` と `GetClipboardFormatName`)。
- **E2E は Windows の外観 (アプリのモード) を一時的に切り替える**: テキストの文字色のテストは、テーマを「システム」にしたときの入れ替わりを見るため、HKCU の `AppsUseLightTheme` を書き換える。書き換える前の値は `e2e/.apps-theme-backup.json` に控え (`e2e/.gitignore` 済み)、終わったら・中断されたら書き戻す。次の実行も、残った控えがあれば先に書き戻す (`os.mjs` の `snapshotAppsTheme`・`recoverStaleAppsThemeIfAny`)。
- **Win+V の履歴に、テストがコピーした項目が入ることがある**: クリップボードの履歴のテストは、設定をオフにしてコピーした項目が履歴に出ることを見て、見た後にその項目を履歴から消す (`removeFromClipboardHistory`)。利用者の履歴の中身は、あるかどうかを読むだけ。履歴がオフの機では、履歴のテストを飛ばす。
- **色は、画面の中で解決した後の値どうしで比べる**: `getComputedStyle` は CSS 変数の色を oklch のまま返すので、テスト側の `#rrggbb` と直には比べられない。
  同じ画面に作った要素にその色を当てて、解決した後の値で比べる (`lib/app.mjs` の `resolveColor`・`readDraftColors`)。
- 壊れたら落ちることを一度は確認してから直す。実装をわざと壊して red になることを見ないと、
  待ち方が甘いテストや条件が緩いテストに気づけない。

## GPUI 版の Windows の確認

```
just gpui-windows-check-vm win10-22h2              # MSIX を作り直して、すべて流す
just gpui-windows-check-vm win10-22h2 -NoBuild draft ime   # ビルドを飛ばし、選んだファイルだけ
```

`e2e/windows-gpui/`。GPUI 版には WebDriver がないので、配る形の MSIX (`just gpui-msix`) を vm-checks の VM に入れ、スタートメニューと同じ `shell:AppsFolder` の AUMID で起動して、OS の側から動かして読む。キーとマウスは SendInput、窓は Win32 の API、設定画面の部品とトレイのメニューは UI Automation (GPUI の accesskit)、ほかにクリップボード・レジストリ (StartupTask)・エクスプローラー・Restart Manager を使う。補助は `e2e/lib/` の WebDriver を使わないもの (`input.mjs`・`window.mjs`・`tray.mjs`・`os.mjs` など) を使い回し、GPUI 版だけの分は `windows-gpui/lib.mjs` に置く。

- **動かし方**: `scripts/gpui-windows-vm-check.ps1` が MSIX を作り、確認のファイル・手元の `node.exe`・試しの署名の証明書 (公開鍵だけ) を写して、vm-checks の流し手 (`vm.ps1 run <VM> -Interactive`) で VM のチェックポイントから起動する。VM の中では、管理者で証明書を信頼させ (`vm-trust-cert.ps1`)、ログインした利用者の画面で MSIX を入れて (`vm-guest.ps1`) `run.mjs` が各ファイルを順に `node --test` で流す。手元の画面・キーボード・常用の Mawok には触れないので、入力の鍵は要らない (VM の鍵は流し手が取る)。
- **記録**: `src-tauri/target/vm-checks/<VM>/<日時>-gpui-windows/out` に、結果 (`results.txt`)・アプリのログ (`app-*.log`)・撮った画面 (`*.png`。落ちたテストの画面は `failure-*.png`)・UI Automation の木 (`uia-*.txt`) を持ち帰る。
- **設定の替え方**: 確認の設定は、起動の前に LocalCache の `settings.toml` を書き、動いている間はファイルを書き換えてアプリが読み直したログを待つ (`changeSettings`)。設定画面を通すのは、OS に頼む所 (ログイン時の起動・エクスプローラーで表示) だけ。
- **ファイルと見るもの**:
  - `entry`: 素の VM で入れた MSIX が動く (cargo のソースの木なし)・窓のアイコン・初めての起動でテキストウィンドウが出る・2回目はトレイに常駐する・動いている間の2つ目の起動はプロセスもトレイのアイコンも増やさずに窓を出す・起動した親がエクスプローラー・トレイのメニューの項目と動き・トレイの「終了」でログに `exit`。ここまでの ERROR の行が無いこと。
  - `draft`: ホットキーで出て入力欄にフォーカスが入る・コピーのキーで戻り先へ戻り、貼り付け先に末尾の改行なしで届く・`ExcludeClipboardContentFromMonitorProcessing` の印が設定に従う・Esc は書きかけを残す・ほかのアプリのクリックで隠れる (オフなら隠れない)・常に最前面 (`WS_EX_TOPMOST`) が設定に従う。明るい・暗いテーマの画面を撮る。
  - `ime`: 本物の Microsoft IME で、変換中の Esc・Enter は変換だけに効く・候補の一覧で隠れない・変換中のコピーのキーはコピーしない・変換中のホットキーは未確定の文字も含めてコピーし、出し直した入力欄に戻らない。
  - `window`: テキストウィンドウに最小化・最大化のボタンがなく、タスクバーと Alt+Tab に出ず、最小の大きさより縮まない・位置と大きさが出し直しと起動し直しで残る・設定ウィンドウはタスクバーと Alt+Tab に出て、アイコンが下地に載らない (読み方は「MSIX 版の確認」の「読み方」と同じ)。
  - `settings`: 「ログイン時に起動」で StartupTask が有効・無効になる・利用者が切った状態 (`DisabledByUser`。レジストリの State を 1 にして再現) では Windows の設定の「スタートアップ アプリ」が開き、設定画面とトレイの ⚠ に知らせが出る・設定の保存先とログを、回された先 (LocalCache) の実物を選んでエクスプローラーで開く。
  - `file-dialog`: Ctrl+S・Ctrl+O の窓がテキストウィンドウに結び付いて前に出る・保存したファイルの行末が CRLF・取り消すとテキストもフォーカスも残る。
  - `session-end`: Restart Manager (`RmShutdown`) で送るサインアウト・シャットダウンの知らせで、トレイだけのときも書きかけがあるときも、終了の処理 (ログの `exit` が1回) を通って終わる。
  - `uninstall` (最後に流す): 設定・ログが LocalCache に回され、EXE 版の場所に何もできず、アンインストールでまるごと消える。

## macOS の確認

macOS の WKWebView には WebDriver がないので、macOS だけの作り（フォーカスの戻し方・クリップボードへの書き込み・隠し方など、OS ごとに作りが分かれているところの macOS の側）と、OS の窓の扱いで決まる、テキストウィンドウに結び付けたファイルの窓（開く・保存。出ている間テキストウィンドウが隠れないか・閉じた後に入力欄へフォーカスが戻るか）は、`osascript` の JXA で動かして見る。キーとウィンドウは System Events、画面の中の要素はアクセシビリティの API（AXUIElement）、マウスは CGEvent、ウィンドウの重なりの層はウィンドウサーバーの一覧（CGWindowList）で扱う。両 OS に共通の振る舞いは、Windows の E2E に任せて見ない。

```
just macos-check             # ビルドして入れ、macos/*.test.mjs を全部
just macos-check draft       # macos/draft.test.mjs だけ
just macos-check --no-build  # ビルドを飛ばす
just macos-check --restore   # 中断して残った控えから戻すだけ
```

- **今のビルドを `/Applications` に入れて回す**。`pnpm tauri build --bundles app` で今のツリーをビルドし、`/Applications/Mawok.app` をそのビルドに差し替えてから回す。常用の Mawok はこのビルドになる（動いていれば終了し、差し替えた後も起動し直さない。ほかの確認の途中で起動してフォーカスを奪わないため、要るときに自分で起動する）。Dock とログイン項目からの起動は `/Applications` に入れた版を開くので、ほかの場所のビルドは指せない（環境変数 `MAWOK_APP`・`MAWOK_REGULAR_APP` が付いていると、始める前に止まる）。
  - `--no-build` を付けると、ビルドだけを飛ばし、前に作ったビルドを（入っている版と違えば）入れる。そのビルドの後にアプリのソースが変わっていれば（`linux-check-vm` と同じ見方）、古い版で回さないよう止まる。
  - 入っている版が管理者の権限で入れたもの（App Store・TestFlight から入れた版）だと差し替えられずに止まるので、Finder でゴミ箱に入れて（管理者のパスワードを聞かれる）から回し直す。同じ識別子のアプリがほかにもある（TestFlight の「Mawok 2.app」など）ときも、Dock やログイン項目からそちらが開くことがあるので止まる。
- **設定・履歴は常用のものと分ける**。プロファイル `e2e` で起動する（→ docs/platform.md「プロファイル」）。プロファイルを見ない版が起動したら、そこで止まる。
- **許可**: Terminal.app から回し、システム設定の「プライバシーとセキュリティ」でアクセシビリティ・画面収録とシステムオーディオ録音・フルディスクアクセスを許可する。「オートメーション」の System Events も許可する（初回は、始める前の確かめで尋ねられるので「許可」を選ぶ）。フルディスクアクセスにより、Mawok のコンテナを読み書きするときの「ほかのアプリのデータへのアクセス」の確認が出なくなる。Terminal.app は Apple の署名があるので更新後も許可が保たれるが、Alacritty などのアドホック署名の端末は更新で許可が外れる。Herdr・hc のタブはログインした画面のセッションの外なので使えない。
- **エージェントから回す**: リポジトリに移動して実行し、ログと終了コードをファイルに書く `.command` を作って Terminal.app で開く。Terminal.app は、スクリプトが終わってもウィンドウを開いたままにするので、最後に自分のウィンドウを閉じる（シェルが終わってから閉じるので、プロセスを終了するかの確認は出ない）。

  ```sh
  #!/bin/bash
  # /tmp/mawok-check.command（REPO はリポジトリのパスに置き換える）
  cd 'REPO' || exit 1
  rm -f /tmp/mawok-check.log /tmp/mawok-check.exit
  just macos-check > /tmp/mawok-check.log 2>&1
  echo "$?" > /tmp/mawok-check.exit
  tty=$(tty)
  (sleep 1; osascript -e "tell application \"Terminal\" to close (every window whose tty of selected tab is \"$tty\")") </dev/null >/dev/null 2>&1 &
  disown
  ```

  `chmod +x /tmp/mawok-check.command` の後、`open -a Terminal /tmp/mawok-check.command` で開く。
- **途中で出る確認のダイアログ**: キーボードを使う前に上記の許可を確かめ、足りなければ止まる。実行中は macOS の許可・同意の確認を出すプロセスのウィンドウを見張り、見つけたら表示と音で知らせ、`screenshots/macos-failures/system-dialogs.txt` に記録する。`caffeinate` でディスプレイのスリープを防ぐ。
- **キーボードとフォーカスを使う**。回している間（全部で十数分）は、キーボードとマウスに触らない。貼り付け先に TextEdit を使うので、TextEdit が動いていると始めずに落ちる。ログイン時の起動の確認（`autostart`）はシステム設定のログイン項目の画面を開いて読み、読んだら終了するので、システム設定が開いていても始めずに落ちる。
- **起動と終了の入口**: 起動は `open`（Finder・Launchpad・Spotlight と同じ LaunchServices）で行う。Dock・ログイン項目からの起動は、起動の Apple event に起動の理由（keyAEPropData）を載せて `NSWorkspace` で開き、Dock のアイコンとその「終了」は Dock をアクセシビリティで押す（`macos/entry.test.mjs`）。Mawok を終わらせるときは、Dock の「終了」やログアウトと同じ終了の要求（`NSRunningApplication` の `terminate`）を送り、終わらなければ `pkill` で止める。
- **後始末**: 動いている Mawok を終了し、プロファイル `e2e` の設定・履歴（サンドボックスのコンテナの中の `~/Library/Containers/com.amiiby.mawok/Data/Library/Application Support/com.amiiby.mawok.e2e/` の設定のファイル・`device.json`・`history` フォルダー）、テキストウィンドウの位置の記録（NSUserDefaults の `NSWindow Frame main`。常用と共通）、クリップボードを `e2e/.macos-backup/` に控えてから始める。位置の記録は消してから回し、テキストウィンドウを画面の中央に出す（記録された位置が貼り付け先のクリックする点に重なると落ちるため）。終わったら Mawok を終了して戻す。動いていても起動し直さない。
  - **ログイン時の起動**: macOS の既定はオフで、登録するのは設定でオンにしたときだけ。控えるときに、設定（`device.json`）でオンになっていれば、常用の Mawok として（プロファイルを付けず、利用者の設定のまま）一度起動し、ログイン時の起動が効いているかを読んでおく（登録の状態はほかのアプリから読めないので、ログイン項目が有効でない（システム設定で切った、登録が無い）ときに Mawok がログに書く一行で見分ける）。オンになっていなければ、起動せずに効いていないとみなす。戻すときは、オフの設定で一度起動して登録を外し、効いていたなら設定画面の「ログイン時に起動」を押して登録し直す（ログイン時の起動の確認は登録を書き換え、オンの設定で登録が無いまま起動すると、Mawok は設定をオフにそろえるため）。
  - **中断したとき**: Ctrl+C では後始末が走らず、控えが残る（Mawok はテストの設定のまま）。`just macos-check --restore` で、テストを回さずに戻す。戻さずに次に回したときも、先に戻してから始める。`/Applications/Mawok.app` の差し替えの途中で止まったときは、次の回が前の版を戻してから入れ直す。
- **落ちたときの記録**: テストの本体が落ちると、その時点の画面（主のディスプレイ）と、画面に出ている窓の一覧（手前から順に、アプリ・窓の名前・位置と大きさ、前面のアプリ）を `e2e/screenshots/macos-failures/` に置く（gitignore 済み。回すたびに消す）。ファイルの後始末（`test.after`）の前に残すので、クリックがどの窓に落ちたか・前面がどこだったかを後から読める。テストの本体の `finally` で閉じた窓は写らず、`test.before` の準備で落ちたときは残らない。`lib/macos-failure-capture.mjs` を各テストファイルの前に読み込んで、全部のテストに掛けている。
- **前面のアプリの読み方**: キー入力が Mawok に入るなら、Mawok を前面とみなす。テキストウィンドウはアプリを前面にしないパネルで出すので、`NSWorkspace` でも System Events の `frontmost` でも前のアプリのままになるが、Mawok のプロセスのアクセシビリティの `AXFrontmost` は true になる（2026-10 に macOS 26 で確かめた）。設定を開いたときのようにアプリごと前面になったときは、`NSWorkspace` の `frontmostApplication` で読む（こちらはアプリを終了した後などに古い値を返すことがあるので、ほかのアプリは System Events で読む）。`lib/macos.mjs` の `front()`。

## GPUI 版の macOS の確認

```
just gpui-macos-check-vm macos-27             # ユニバーサル版を作り、macOS 27 の VM で macos-gpui/*.test.mjs を全部
just gpui-macos-check-vm macos-26 draft ime   # 選んだファイルだけ
just gpui-macos-check-vm macos-27 --no-build  # ビルドを飛ばす
```

GPUI 版（`crates/app`）の macOS の確認。vm-checks の VM（Tart。`macos-27`・`macos-26`）の中で流すので、手元の画面・キーボード・常用の Mawok には触れない。見る項目と動かし方は上の「macOS の確認」と同じで、`MAWOK_E2E_GPUI=1` で `macos-run.mjs` と `lib/macos.mjs` を GPUI 版に合わせて動かす。切り替えたら、上の Tauri 版の節と入れ替える。

- **流れ**: `scripts/gpui-macos-vm-check.sh` が、手元でビルドと e2e の依存の導入を済ませてから、vm-checks の `vm.sh run` で使い捨ての複製を起動し、アプリ・e2e 一式・手元の Node の実行ファイルを送って流す。終わると複製は消える。1つの VM で全部流すと15分ほどかかる。結果・落ちたときの記録・アプリのログは `src-tauri/target/vm-checks/<VM>/<日時>-gpui-macos/` に残る。
- **VM の前提**: vm-checks の `vm.sh setup` で、ゲストエージェントに画面収録・アクセシビリティ・オートメーションに加えて、フルディスクアクセスを与えておく。サンドボックスのコンテナの設定・履歴を読み書きするため（無いと `EPERM` になり、macOS 27 ではダイアログも出ない）。
- **VM の中の準備**（スクリプトが毎回行う）: 言語を日本語にする・日本語入力を有効にする・Finder をリスト表示にする・通知センターを止める（右上の通知がテストのクリックを受けるため）。
- **入れる版**: `scripts/bundle-macos-gpui.sh local` が作る、Apple Development で署名したサンドボックスのユニバーサル版（`src-tauri/target/gpui-bundle/local/Mawok.app`）を、VM の `/Applications/Mawok.app` に入れる。ビルドより新しいソースの変更（`crates/`・`packaging/macos/`・`messages/`・`docs/manual/` など）があれば、`--no-build` は止まる。
- **ファイル**: `e2e/macos-gpui/` のほとんどは、`e2e/macos/` の同じ名前のファイルを読み込むだけで、Tauri 版と同じ確かめを流す。GPUI 版で違うのは次のとおり。
  - `licenses.test.mjs` は GPUI 版だけのもの。一覧の行がアクセシビリティに出ないので、中身は `crates/app/src/ui_tests/` に任せ、窓の出し方・閉じるキー・Dock だけを見る。
  - 定型文（`snippets`）は流さない。一覧の中身と絞り込みは `crates/app/src/ui_tests/` が見る。
- **GPUI 版のアクセシビリティに合わせた読み方**（`lib/macos.mjs` の `GPUI` の分かれ目。理由は docs/platform.md「GPUI 版の macOS」）:
  - 読み始める前に、アプリの要素に `AXManualAccessibility` を書いて、accesskit を起こす。
  - フォーカスは出ないので、テキストウィンドウの入力欄にフォーカスがあることは、アプリが前面で、前面の窓がテキストウィンドウであることで見る。打った文字がその入力欄に入ることは、各テストが値で見る。設定の欄は、本物のマウスでクリックしてフォーカスを入れ、その欄の値を読む。
  - スクロールで見えていない設定の要素は、押す前にホイール（CGEvent）で見える所まで回す。
  - 入力欄の案内（placeholder）・使い方の見出しは読めないので、案内の確かめは飛ばし、使い方は本文の文で見る。
  - 窓の最小の大きさは、枠がタイトルバーの分（32 ポイント）高い値で見る。
  - メニューバーは、アプリのメニューが無いので、`menuBars()[0]` がメニューバーのアイコン。起動したことは、ログの `started (macos` で見る。

## Linux の確認

Linux だけの作り（`#[cfg(target_os = "linux")]`。portal と `mawok --toggle` のホットキー、トレイ、コピーした中身を持ち続けるクリップボード、XDG autostart の .desktop、WebKitGTK の描画プロセスが落ちたときの読み込み直し、ログアウトで受ける SIGTERM）と、利用者がたどる起動と終了の入口（アプリの一覧の .desktop からの起動・動いていないときの `mawok --toggle`・ログアウト）と、デスクトップの窓の扱いで決まる、テキストウィンドウに結び付けたファイルの窓（開く・保存。手前に出るか・出ている間テキストウィンドウが隠れないか・閉じた後に入力欄へフォーカスが戻るか）を、Wayland のデスクトップの上で見る。画面の中は WebDriver（`tauri-driver` + WebKitWebDriver）、キーは ydotool（uinput の本物の入力）、トレイは D-Bus（StatusNotifierItem と dbusmenu）、クリップボードは wl-clipboard で扱う。窓とフォーカスとホットキーの割り当てはデスクトップで違うので、Hyprland は hyprctl（`lib/linux-hyprland.mjs`）、GNOME はアクセシビリティの AT-SPI と gsettings（`lib/linux-gnome.mjs`・`lib/atspi.py`）で扱う。両 OS に共通の振る舞いは、Windows の E2E に任せて見ない。CI の runner には Wayland のデスクトップと portal が無いので、CI では回さない。

```
just linux-check-vm arch-hyprland        # VM の Hyprland で linux/*.test.mjs を全部
just linux-check-vm ubuntu-2604 tray     # VM の GNOME 50 で linux/tray.test.mjs だけ
just linux-check                         # 手元のデスクトップ (Hyprland か GNOME) で回す
just linux-check --restore               # 中断して残った控えから戻すだけ
```

- **ふだんは VM で回す**。手元の画面・キーボード・フォーカスを使わず、keyd や Deskflow の条件も要らない。VM は `e2e/vm/vm.sh` が Ubuntu・Arch の cloud image から作る（`vm.sh <名前> create`。ディスクは `~/VMs/<名前>`、cloud-init で道具まで入れる）。
  - `arch-hyprland`: Arch と Hyprland（portal は xdph、トレイは waybar）。Hyprland は Aero（Omarchy）と同じく uwsm の下で立ち上げる（前に作った VM は、`sudo pacman -S uwsm` を入れて `~/.bash_profile` の `exec Hyprland` を `exec uwsm start -e -D Hyprland hyprland.desktop` に替える）。Hyprland は 3D 描画が要るので、virgl を `egl-headless` で使う。
  - `ubuntu-2604`: GNOME 50。GlobalShortcuts の portal があり、初めてのアプリ ID には確かめの画面（「Add Keyboard Shortcuts」）を出すので、起動のたびに出ていれば AT-SPI で「Add」を押す。
  - `ubuntu-2404`: GNOME 46。GlobalShortcuts の portal が無く、portal のテストは飛ばす。
  - `linux-check-vm` は、VM が止まっていれば画面なしで起動し、今のビルド（`src-tauri/target/release/mawok`）と `e2e/` を写して回し、落ちた時点の記録を `e2e/screenshots/linux-vm-failures/<VM>/` に持ち帰って止める（`--keep` で動かしたまま）。ビルドが無いときと、ビルドの後にアプリのソース（`e2e/`・`.github/`・`.claude/`・`justfile`・`lefthook.yml`・`*.test.ts`・`docs/manual/` 以外の Markdown と、Rust の側から書き出す `src/lib/bindings/` を除く。checkout や pull で入ったものも含む）が変わっているときは、古い版で通らないよう、VM を起動せずに止まるので、`pnpm tauri build --no-bundle` でビルドし直してから回す。画面つきで見るときは `vm.sh <名前> start`。
- **ビルドしない**。`linux-check` は入れてある `/usr/bin/mawok` を動かす。起動の入口（アプリの一覧・`mawok --toggle`・ログイン時の起動）はどれも `/usr/bin/mawok` を起動するので、ほかの場所のビルドは指せない（環境変数 `MAWOK_APP` が付いていると、始める前に止まる）。変更を見るときは、ビルドを `/usr/bin/mawok` に入れてから回す。
- **設定・履歴は常用のものと分ける**。プロファイル `e2e` で起動する（→ docs/platform.md「プロファイル」）。portal は名乗ったアプリ ID の .desktop が無いと登録を断るので、回している間だけ `~/.local/share/applications/com.amiiby.mawok.e2e.desktop` を置く。
- **後始末**: 常用の Mawok を終了し、ログイン時の起動の .desktop（`~/.config/autostart/Mawok.desktop`。プロファイルでは分かれない）とクリップボードの文字、GNOME のカスタムショートカットの一覧を `e2e/.linux-backup/` に控えてから始める。終わったら戻し、Hyprland は設定を読み直して割り当てを戻す。動いていた Mawok は起動し直さない。中断したときは `just linux-check --restore` で戻す。
- **ホットキーの道**: Hyprland の portal は登録を受けても自分ではキーを付けないので、確かめる間だけ Hyprland の割り当てを替える（portal の道は `global` で登録へ、`mawok --toggle` の道は `exec` で）。GNOME は portal が付けたキーをそのまま押し、`mawok --toggle` はカスタムショートカット（Ctrl+Alt+M）に割り当てる。
- **ssh から回す**: Wayland・Hyprland・D-Bus・`DISPLAY` の環境変数は、ログインしたセッションのもの（`systemctl --user show-environment`）を足す。GNOME には外から使える Wayland のクリップボードの仕組み（data-control）が無く、Mawok（arboard）は X11（Xwayland）のクリップボードを使うので、`DISPLAY` が無いとコピーが失敗する。
- **起動と終了の入口**（`linux/entry.test.mjs`）は、WebDriver を使わずに起動する。アプリの一覧からの起動は、Hyprland は Omarchy のアプリの一覧と同じ `uwsm-app -- gtk-launch`、GNOME は GNOME Shell と同じ名前の systemd の scope の中の `gtk-launch` で、回している間に置く .desktop（パッケージの .desktop の写し）から起動する。ログアウトは、GNOME も uwsm もアプリの scope を止めて SIGTERM を送るので、その scope を `systemctl --user stop` で止める（本物のログアウトはセッションごと切れて続きを回せないため）。入力欄にフォーカスがあることは、打った文字がコピーされることで見る。
- **WebDriver で見えるのは下書きの窓だけ**。WebKitWebDriver に出る窓のハンドルは最初の窓の1つだけなので、設定や使い方の窓は、デスクトップの窓の一覧で開いたことだけを見る。描画プロセスを落とすと WebDriver のセッションも切れるので、そのテストはファイルの最後に置く。
- **落ちたときの記録**: テストの本体が落ちると、その時点の画面（Hyprland は grim。GNOME は確かめなしに撮れないので撮らない）と、窓の一覧とフォーカスを `e2e/screenshots/linux-failures/` に置く（回すたびに消す）。`lib/linux-failure-capture.mjs` を各テストファイルの前に読み込む。

### 手元で回すとき (`just linux-check`)

VM で回せない事情（VM に無い手元の設定で起きる不具合など）があるときだけ使う。手元の Hyprland か GNOME の上で回す。下の道具と条件は、手元の Hyprland (Aero) のもの。

- **道具**: `ydotool`・`grim`・`foot`・`wl-clipboard`・`webkitgtk-6.0`（WebKitWebDriver が入っている。`webkit2gtk-4.1` には無い）・`uwsm`（Hyprland を uwsm の下で動かしていること）・`gtk3`（`gtk-launch`）を pacman で、`tauri-driver` を `cargo install tauri-driver --locked` で入れる。
- **ydotoold**: uinput は root が要るので、別の端末で `sudo ydotoold --socket-path=/run/user/$(id -u)/.ydotool_socket --socket-own=$(id -u):$(id -g)` を動かしておく。
- **keyd**: すべてのキーボード（`[ids]` の `*`）を掴む設定だと、ydotool の装置も掴まれてキーが届かない（マウスは届く）。`[ids]` に `-2333:6666` を足して `sudo systemctl restart keyd` する（`keyd reload` は落ちることがある）。足りなければ、始める前に止まる。
- **Deskflow**: サーバーのポインターがほかの機に移っていると、ydotool の入力もそちらへ送られる。始める前に ydotool でポインターを少し動かして確かめ、動かなければ止まる。
- **キーボードとフォーカスを使う**。回している間（全部で1分ほど）は、キーボードとマウスに触らない。

## GPUI 版の Linux の確認

GPUI 版（`crates/app`）の Linux の確認。見る項目は上の「Linux の確認」と同じで、配る形（.deb）を vm-checks の VM に入れて、WebDriver を使わずに見る。切り替えたら、上の Tauri 版の節と入れ替える。

```
just gpui-deb                                   # 先に .deb を作る
just gpui-linux-check-vm arch-hyprland          # VM の Hyprland で linux-gpui/*.test.mjs を全部
just gpui-linux-check-vm ubuntu-2604 tray       # VM の GNOME 50 で tray だけ
just gpui-linux-check-vm ubuntu-2404            # GNOME 46 の Wayland と、続けて Xorg のセッション
```

- **VM は vm-checks の流し手の共通の VM**（ユーザー `e2e`。`~/.claude/skills/vm-checks/scripts/linux/vm.sh run`）。流し手が VM の鍵を取って起動し、終わったら止める。`e2e/vm/` の VM は使わない。
- **配る形で見る**: `scripts/gpui-linux-vm-check.sh` が、.deb を Ubuntu では `apt-get install`、Arch では AUR の PKGBUILD（`packaging/aur/PKGBUILD-gpui.in`）の `depends` を入れてから展開して入れ、`ldd` で足りないライブラリが無いことを見てから、`MAWOK_E2E_APP=gpui` で `e2e/linux-run.mjs` を流す。`/usr/bin/mawok` を起動するのは Tauri 版と同じ。
- **テスト**は `e2e/linux-gpui/`。トレイ・ホットキー・起動と終了の入口は、Tauri 版の `linux/*.test.mjs` をそのまま読み込む（WebDriver を使う所は、`lib/linux.mjs` が `MAWOK_E2E_APP=gpui` のときにログと窓の一覧で見る形に替える）。クリップボード・ファイルの窓・テキストウィンドウは、入力欄の中身を外から読めないので、打った文字をコピーしてクリップボードで読む形で書き直した。ログイン時の起動は、設定のファイルを書いて起動し、autostart の .desktop を読む形にした（GPUI 版は、起動したときに設定と登録をそろえる）。
- **タイトルバー**: GNOME Wayland では、設定とテキストウィンドウの閉じるボタンを ydotool で押し、窓が消えることを見る。
- **窓とフォーカス**: Hyprland は hyprctl。GPUI 版の窓はアクセシビリティ（AT-SPI）に出ないので、GNOME では vm-checks の GNOME Shell の拡張（`org.yorozuya.VmChecks`）で読む。拡張は、確認の初めに VM に入れて GDM を起こし直して読み込ませる。
- **ファイルの窓**は portal（FileChooser）が出す。Hyprland は GTK の窓、GNOME 50 は Nautilus で、Nautilus はパスを打った最初の Enter でファイルを選ぶだけなので、窓が残っていればもう一度押す。保存の窓は、Nautilus の名前の欄が絶対パスを受け付けないので、名前だけを打ち、Mawok が渡す既定の場所（ドキュメントのフォルダー）に保存させる。
- **X11**: `ubuntu-2404` では、Wayland の後に Xorg のセッションに替えて同じテストを流し直し、`xprop` で WM_CLASS と「常に最前面に表示」（`_NET_WM_STATE_ABOVE`）を見る。
- **記録**: テストの出力・落ちた時点の窓の一覧・Mawok のログ・テキストウィンドウと設定の画面を、`src-tauri/target/vm-checks/<VM>/<日時>-gpui/<wayland|x11>/` に置く。GNOME の Wayland では VM の中から確かめなしに画面を撮れないので、画面はホストから QMP で撮る。
- **画面の状態を撮る**: `just gpui-shots` は、窓を出さずに画面を描いて PNG に撮る（`crates/app/src/ui_tests/shots.rs`。Linux の wgpu で描く）。フォーカスリングやダイアログの余白など、目で見る所を確かめるときに使う。

## 育て方

手で確かめる項目に、技術的に自動で見られないものだけが残るよう、E2E を広げていく。

貼り付け先に実際に届くところは、貼り付け先のアプリに Ctrl+V を送り、UI Automation で本文を読んで確かめる (`lib/paste-target.mjs`)。
貼り付け先は、テキストボックスを1つだけ持つ WPF のウィンドウを、PowerShell でテストごとに別のプロセスとして起動する。
メモ帳を使わないのは、Windows 11 のメモ帳が閉じても書きかけのタブを次の起動で戻し、1つのプロセスに複数のタブをまとめるので、まっさらな貼り付け先を用意して確実に片付けるのが難しいため。
WinForms でないのは、複数行のテキストボックスが UI Automation の ValuePattern も TextPattern も持たず、中身を読めないため。
前面にするのも Ctrl+V を送るのも、WebDriver ではなく本物の入力 (`SendInput`、`lib/input.mjs`) で行う。WebDriver の操作は DOM に届くだけで、OS から見たクリックやキー入力は起きないため。
戻り先へのフォーカスは、テキストウィンドウを隠した後の前面のウィンドウ (`GetForegroundWindow`) が貼り付け先であることで見る。

移した項目は、チェックリストから外す。OS ごとに作りが分かれている所 (フォーカスの戻し方、クリップボードの印など) は Windows の作りしか見ていないので、macOS の側を「macOS: 〜」の行として残す。
