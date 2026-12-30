# OS ごとの実装

## 常駐

- Windows と Linux はトレイ、macOS はメニューバーに常駐する。
- ログイン時に自動起動する。既定は Windows と Linux でオン、macOS でオフで、設定画面で切り替えられる。macOS をオフにするのは、Mac App Store が利用者の同意なしにログイン時に起動する設定を認めないため（App Review Guidelines 2.4.5(iii)。2026-11 に、初めての起動で登録したバージョンが審査で断られた）。
  - 初めての起動では、設定のとおりに OS のログイン項目へ登録する。2回目からは、起動のたびに設定を OS へ書き込み直さず、設定を OS の状態にそろえる。設定ウィンドウを開くか前面に出したときも、OS の状態にそろえる。
  - Windows のタスクマネージャー・macOS のシステム設定・Linux のデスクトップの設定で切り替えたら、切り替えたままにし、設定も同じにする。利用者が OS で選んだ状態を、アプリが断りなく元に戻さないため。
  - 初めての起動で、設定がオフなのに OS に登録が残っていたら（前に使っていたときのもの など）、OS の登録を外す。
  - MSIX 版を入れ直すと、OS の登録は一度も頼んでいない状態（`Disabled`）に戻る。利用者が切った状態（`DisabledByUser`）とは見分けられるので、設定がオンなら登録し直す。
  - macOS のシステム設定で切られていると（`RequiresApproval`）、アプリからは戻せない。設定でオンにしたときはシステム設定のログイン項目を開き、戻せなかったことを伝える。
  - OS へ登録し直すのは、設定画面でオンに切り替えたとき。
  - 設定がオンで登録も有効なら、登録先を現在の実行ファイルにそろえる。開発用のビルドや、前に別の場所へ入れたバージョンを指したまま残ると、ログインのたびにそちらが起動するため。Windows は、MSIX 版では StartupTask がパッケージに結びつくので書き直さず、MSIX でない版では起動のたびに書き直す（Run の値と、StartupApproved の「有効」を書くだけで、通知は出ない。登録が有効なときにしか書き直さないので、タスクマネージャーで切った状態を有効に戻すことはない）。macOS はログイン項目（`SMAppService`）に登録し、登録がアプリの束に結びつくので、書き直さない。Linux は `.desktop` の `Exec` が現在の実行ファイルと違うときだけ書き直す。

- トレイがあることを前提にしない。トレイを出さないデスクトップ（拡張を切った GNOME など）やアイコンが隠れている Windows でも使えるよう、設定・使い方・終了は、テキストウィンドウの右上のメニューにも置く。終了は、どちらのメニューからも同じ処理（`crates/app/src/windows.rs` の `quit`）を通す。
- 終わるときは、書きかけを履歴に入れる（`crates/app/src/draft.rs` の `keep_unfinished`）。入力欄はアプリと一緒に消えるため。ログアウトなどで OS が終えるときも同じ。
- トレイのメニューからテキストウィンドウの表示／非表示・設定・使い方・終了を操作する。ホットキー・設定・ログイン時の起動に問題があれば ⚠ を表示し、選ぶと該当する設定を開く（`crates/app/src/tray.rs`）。
  - 隠すとき、テキストウィンドウにフォーカスがあれば、Esc と同じく出す前のアプリへフォーカスを戻す。なければ、ウィンドウを隠すだけにする。ユーザーはすでにほかのアプリを使っていて、戻すとそこから前面を奪うため（フォーカスが外れたら隠すときと同じ）。macOS はメニューを開いてもフォーカスが移らないので、テキストウィンドウで書いていれば戻すほうになる。
  - 項目の右端に、現在のホットキーを OS の書き方で添える（macOS は ⇧⌘Space、Windows は Ctrl+Shift+Space の形。OS のメニューの仕組みで出すので、書き方は OS に任せる）。ホットキーを変えたら添えるキーも変わる。登録に失敗しているあいだは、押しても効かないので添えない。
  - macOS では、メニューを開いている間はホットキーの登録を外し、閉じたら登録し直す。登録したままだと、メニューの操作中にホットキーが溜まり、閉じた直後に続けて効いてしまうため（`crates/app/src/menu_tracking.rs`）。AppKit の NSMenuDidBeginTracking / NSMenuDidEndTracking の通知で開閉を知る。
    - どのメニューかは絞らない。テキストの入力欄の右クリックのメニューを開いている間も、ホットキーは効かない。サブメニューなどで開く・閉じるの通知が入れ子になっても、いちばん外のメニューを開いたときに外し、閉じたときに戻す。


- コピーするときは、クリップボードへの書き込みが完了してから隠す（`crates/app/src/draft.rs`）。書き込みに失敗したら、エラーを表示して入力欄にフォーカスを戻す。

## ログ

診断に必要な動きは UTC のログに記録する（`crates/app/src/logging.rs`）。ログの保存先は設定画面から開ける。macOS は `~/Library/Logs/<identifier>/` のコンテナ内、Windows は `%LOCALAPPDATA%\<identifier>\logs`、Linux は `~/.local/share/<identifier>/logs`（`crates/app/src/paths.rs`）。

## プロファイル

環境変数 `MAWOK_PROFILE` に名前（英小文字・数字・`-` の 32 文字まで）を入れて起動すると、アプリの識別子の後ろに `.<名前>` を付けて動く（`crates/core/src/profile.rs`）。常用の Mawok と分かれるのは、識別子で決まるもの。

- 設定・履歴・ログのフォルダー（`<identifier>.<名前>`）。設定の保存先を選んでいれば、その保存先はプロファイルごとのデバイスの設定（docs/config.md「デバイスごとに保存するもの」）で決まる。
- 単一起動の見分け。

自動の確認（`e2e/`）は `e2e`、開発版（デバッグビルド）は何も付けなければ `dev` で動く。常用の設定のまま動かすと、テストの設定や履歴が常用の保存先に書かれ、同期していればほかのデバイスへも届くため。開発版を常用の保存先で動かすときは、`MAWOK_PROFILE=` と空にする。

グローバルホットキー・ログイン項目は OS の上で1つなので、分かれない。常用の Mawok と同時には動かさない。

## クリップボードの履歴に残さない

- コピーするときに、クリップボードの履歴やほかのデバイスへの同期、クリップボード管理アプリに残さないよう、マークを付けて書き込む。設定で切り替えられ、既定はオン。テキストには API キーやトークンが紛れることがあり、それが履歴や同期に残るのを防ぐ。
  - コピーするときの整え（句読点・置き換え辞書など）とは別に、整えた結果を書き込むときに付ける。
  - macOS: `org.nspasteboard.ConcealedType` 形式を一緒に書き込む（[nspasteboard.org](http://nspasteboard.org/) の慣習）。効くかどうかは、履歴を持つ側がこの慣習に従うかしだい。
  - Windows: `ExcludeClipboardContentFromMonitorProcessing` 形式を一緒に書き込む。クリップボードの履歴（Win+V）にも、ほかのデバイスへの同期にも含まれず、クリップボードを監視するアプリにも処理しないよう伝わる。これを付けたら、履歴と同期だけを外す形式（`CanIncludeInClipboardHistory`・`CanUploadToCloudClipboard`）は重ねない。
  - オンのままだと、以前のテキストを履歴から貼り直すこともできない。そういう使い方をするならオフにする。
  - マークを付けられるのは、Mawok が書き込む分だけ。ほかのアプリがクリップボードへ書いた分は、Mawok からは外せない。例えば、音声入力ツールによってはテキストウィンドウへ入れるときにクリップボードへ書き、その場合はその分が履歴に残る（2026-09 に Windows 11 で、履歴に残った項目が Mawok のコピーより前の、使っている音声入力ツールが書いた分だったと確認した。macOS やほかのツールで同じとは限らない）。ほかのアプリでコピーしてテキストウィンドウに貼り付けた場合も、そのコピーは履歴に残っている。
  - OS が定めた形式と、クリップボード管理アプリに広く通じる慣習の形式を書くだけで、特定の製品の知識は持たないので、入力元や貼り付け先の製品の知識を持たない、という線には触れない。
- Linux: `x-kde-passwordManagerHint` 形式を一緒に書き込む。

## Linux のホットキー

Wayland では GlobalShortcuts portal に登録するか、デスクトップのキー設定から `mawok --toggle` を呼ぶ。X11 ではホットキーを登録する。`mawok --toggle` は実行中のアプリへ通知する（`crates/core/src/toggle.rs`）。

Wayland では、既にある窓を前に出すのに、呼んだ側（デスクトップ）が渡すトークン（xdg-activation）が必要になる。GPUI には実行中に受けたトークンを窓に渡す口がないので、出すたびに窓を作り直してフォーカスを得る。`mawok --toggle` の `XDG_ACTIVATION_TOKEN`（X11 は `DESKTOP_STARTUP_ID`）と、portal の `Activated` の `activation_token` は、届いたことをログに残すだけにする。

- GlobalShortcuts portal（`crates/core/src/portal_hotkey.rs`）には設定のホットキーを希望として渡し、どのキーにするかはデスクトップが決めて利用者が確認する。付いたキーは設定画面に出し、portal の version 2 以降ならデスクトップの割り当ての画面を開ける。GNOME 48 以降と KDE が持つ。
- 隠したときにフォーカスがどこへ戻るかは、デスクトップが決める。Wayland には、ほかのアプリの窓を前に出す要求がない。

## Linux のそのほか

設定・使い方・第三者のソフトウェアの窓は、毎回既定の大きさで開く。

- メニュー・選択肢の一覧・ツールチップは、Linux では窓の外へはみ出させず、窓の中に描く（`crates/app/src/lib.rs` の `set_popups_beyond_window`）。gpui-fast-linux 0.1.24 は、Wayland でこれらを出したまま窓を閉じると、借用が重なって panic し、Mawok ごと落ちるため（メニューから終了したときと、メニューを開いたままホットキーで隠したとき）。X11 では起きないが、Linux の中で動きを分けない。直し（longbridge/gpui-fast の #307）の入った版に上げたら、この設定を外す。
- 窓の装飾: ウィンドウマネージャーが装飾する環境ではその装飾を使い、GNOME Wayland のようにアプリが装飾する環境では GPUI のタイトルバーと枠を使う。影も含めてウィンドウの中に描くので、`viewport_size` は見える大きさより大きい。最小化・最大化ボタンはデスクトップの配置と機能に従う。アプリのタイトルバーで窓を動かす間と、窓の端で大きさを変える間は、デスクトップが窓のフォーカスを外す（GNOME の Wayland）ので、テキストウィンドウを「ほかのアプリに移ったら非表示にする」で隠さない。
- 窓の app_id（X11 では WM_CLASS）は `mawok`（`crates/app/src/lib.rs` の `WINDOW_APP_ID`）。アプリの一覧の .desktop の `StartupWMClass` と同じにして、デスクトップが窓を Mawok のアイコンにまとめるようにする。
- 「常に最前面に表示」: 設定か使い方のウィンドウを開いている間は、どの OS でも最前面に保たない（`crates/app/src/draft.rs` の `stays_on_top`）。X11 では、窓を開いたとき・設定を変えたとき・設定か使い方のウィンドウを開いたか閉じたときに、`_NET_WM_STATE_ABOVE` を窓に付け・外す（`crates/app/src/platform/linux.rs`）。GPUI は X11 の窓の状態を変える口を持たないので、窓のハンドル（`raw-window-handle` の XCB の窓）から、x11rb で別につないで送る。`_NET_WM_STATE` の属性を書き（ウィンドウマネージャーが管理する前の窓は、管理を始めるときに読む）、管理を始めた印（ICCCM の `WM_STATE`）が付くのを待ってから、同じ変更をクライアントメッセージでルートの窓へ送る（管理している窓は、EWMH の決まりでウィンドウマネージャーが受けて変える）。GPUI が窓を出すのとウィンドウマネージャーが管理を始めるのは非同期で、その間に送ったメッセージは捨てられ、書いた属性も上書きされることがあるため（GNOME 46 の Xorg で起きた）。Wayland には、アプリが窓を最前面に保つ仕組みがないので、反映せず、設定にもこの項目を出さない（`crates/app/src/hooks.rs` の `can_stay_on_top`）。
- X11 では、窓が前面にあるかを、GPUI のアクティブの印に加えて X の入力フォーカスでも見る（`crates/app/src/platform/linux.rs` の `holds_input_focus`）。GPUI はキーボードの掴み（grab）で届く FocusOut でも窓を非アクティブにするので、ホットキー（Mawok の登録もデスクトップのキー設定も、押している間はキーボードを掴む）で出ている窓を隠そうとすると、前面にないと見て出し直してしまうため。掴みの間も入力フォーカスは変わらない。
- 入力欄の案内は、Linux では斜体にならず、色だけで入力した文字と見分ける。GPUI は斜体の書体が無いときに斜めにして描くことをせず、Linux で使う書体（Noto Sans CJK など）は斜体を持たないため。書体は同梱しない。
- 日本語の書体: 窓の土台（`crates/app/src/windows.rs` の `root`）で、画面の書体にない文字を Noto Sans CJK JP で補うよう決めている。決めないと、cosmic-text は求めた太さの書体だけから選ぶので、太さ 600 の見出しやダイアログの題が、600 の書体を持つ Noto Serif CJK（明朝体）になる（Noto Sans CJK には 600 が無い）。Noto Sans CJK JP が入っていなければ、cosmic-text の選び方に任せる。
- 日本語入力: GPUI が、Wayland では text-input（v3）で、Xorg では XIM で日本語入力（IBus・fcitx5）とつなぐ。
  - Xorg の XIM は、変換中の文字と確定した文字を COMPOUND_TEXT で受ける。GPUI の XIM（zed-xim 0.3.0）が引く zed-xim-ctext は、元の xim-ctext 0.3.0 のままでは、半角カタカナ・ギリシャ文字・Latin-1 の文字などの符号を読めずに誤りを返し、zed-xim がそれで panic して Mawok が落ちる。復号を直した版に差し替えている（`vendor/xim-ctext/README.md`）。
  - GNOME の Wayland では、入力欄（Mawok のテキストウィンドウも、ほかのアプリの入力欄も）にフォーカスがあると、キーはデスクトップのキーの割り当てより先に IBus のエンジンへ渡り、エンジンが受けなかったキーだけが割り当てに届く（mutter の `src/core/events.c`）。portal のホットキーも、`mawok --toggle` を呼ぶカスタムショートカットも同じ。入力欄にフォーカスがないときと Xorg では、割り当てが先に取る。Mawok にはキーが届かないので、Mawok の側では直せない。
    - IBus の Mozc（Ubuntu 24.04 の 2.28・26.04 の 2.29）が「ひらがな」のときは、既定のホットキーの Ctrl+Shift+Space が届かない。Mozc の既定のキー設定（MS-IME）が、全角スペースの入力（`InsertFullSpace`）に使うため。Super との組み合わせ（Super+Y など）も、Mozc が受けて届かない（google/mozc の PR 1059 で直った。3.35 では届く）。Ctrl+Alt+M・Ctrl+Shift+J・Ctrl+Alt+Space・F9 は届く。
    - Mozc で変換している間は、Mozc がキーを受けるので、どのホットキーも届かない（3.35 でも、Super との組み合わせのほかは同じ）。
    - Mozc が直接入力のときと、IBus の Anthy（26.04 の 1.5.18）を使うときは、届く。Anthy は、変換中も自分が使うキー（F9 など）だけを受ける。
    - 確かめたのは ubuntu-2604（GNOME 50）と ubuntu-2404（GNOME 46）の VM。gnome-text-editor でも同じで、キーを ydotool（uinput）と VM のキーボード（QMP）のどちらで送っても同じ。
- 描画は wgpu（Vulkan）。GPU のドライバーが無い環境でも、Mesa のソフトウェアの描画（lavapipe）で動く。
- 配布は、amd64 の .deb と AUR。.deb は `cargo-deb` が作る（`crates/app/Cargo.toml` の `[package.metadata.deb]`。`just deb`）。依存（`Depends`）は、GPUI がつなぐライブラリ（xkbcommon・xcb・Wayland・EGL・Vulkan のローダー）と Vulkan のドライバーを手で書く。トレイのライブラリは要らない（トレイは ksni が D-Bus の StatusNotifierItem として出す）。
  - 支える中でいちばん古い Ubuntu（24.04）の glibc（2.39）で動くよう、ほかの Linux で作るときは zig でその版の glibc に向けてリンクする（`scripts/zig-cc-glibc.sh`）。CI の Ubuntu 24.04 では、そのまま作る。
  - AUR の PKGBUILD は `packaging/aur/PKGBUILD.in`。.deb を展開するだけで、`depends` は .deb の依存を Arch の名前にしたもの。
- 確認: `just linux-check-vm` が .deb を vm-checks の VM に入れて流す（mawok の `e2e/README.md`「Linux の確認」）。窓はアクセシビリティ（AT-SPI）に出ないので、GNOME では窓とフォーカスを vm-checks の GNOME Shell の拡張（D-Bus で窓の一覧を返す）で読む。

- クリップボードには arboard を使い、プロセスの間ずっと `Clipboard` を持つ（`crates/app/src/hooks.rs`）。書いたプロセスが求めに応じて内容を配り、最後の `Clipboard` を手放すと配るのをやめるため。
- ログアウトのとき、GNOME と uwsm はアプリの systemd scope を止めて SIGTERM を送る。書き込み中の履歴を書き切る終了の処理を通すため、SIGTERM と SIGINT を受けたらふつうの終了の処理に渡す（`crates/app/src/lib.rs`）。

## Linux の配布

- `.github/workflows/release-linux.yml` が、バージョンのタグの push で .deb を作成し、GitHub Releases に上げ、apt リポジトリと AUR を最新バージョンにする。PR でこの workflow か `packaging/` を変えたときは、使い捨ての鍵で公開の手前まで実行し、apt と pacman で実際に入れて確認する。
- 公開しているバージョン（GitHub Releases にある最新のバージョン）より古いバージョンのタグでは、.deb を作成するだけで公開しない。ストアの審査で断られたバージョンを直すブランチからは、main の新しいバージョンより後にタグを打つことがあり、公開すると apt・AUR・GitHub Releases の最新が古いバージョンに戻るため。
- apt リポジトリは GitHub Pages（`https://miyabi-satoh.github.io/mawok`）に置く（`packaging/apt/build-repo.sh`）。apt は Packages の `Filename` をリポジトリの URL からの相対で引くので、GitHub Releases の .deb は指せず、.deb も Pages に置く。置くのは現在のバージョンだけにし、前のバージョンは GitHub Releases に残す。apt が更新に使うのは最新バージョンだけで、バージョンを重ねると Pages の容量の上限（1 GB）に近づくため。
- 初めてタグを打つ前に、Pages の公開元を GitHub Actions にし、`github-pages` の環境の配備のルールに `v*` のタグを追加する（既定では main からしか配備できず、タグの push からの配備が止められる）。
- apt リポジトリの署名の鍵は GitHub の環境 `apt-signing` の secret（`APT_SIGNING_KEY`）に置く。この環境は `v*` のタグからだけ使える。公開鍵は workflow がその鍵から書き出して `mawok.gpg` として Pages に置き、利用者は `signed-by` でこのリポジトリにだけ結ぶ。
- AUR へは、`packaging/aur/PKGBUILD.in` にバージョンとハッシュを埋め、`.SRCINFO` を作成して、secret（`AUR_SSH_PRIVATE_KEY`）の鍵で push する。secret がなければ、警告を出して AUR だけを飛ばす。配るアプリはソースの `LICENSE` でなく利用規約で扱うので、ライセンスには利用規約の URL を書いたファイルを入れる。

## パネル

macOS のテキストウィンドウは前面のアプリを切り替えないパネルとして表示する。現在の Space とフルスクリーンの Space に出すため、`MoveToActiveSpace` と `FullScreenAuxiliary` を設定する。

- 付けないと、窓は最後にいたデスクトップに留まり、常駐のアプリなので Space も切り替わらない。ほかのアプリをフルスクリーンにしていると、ホットキーを押しても見えない。
- ふつうの窓のまま設定だけ付けると（`CanJoinAllSpaces` でも同じ）、フルスクリーンの Space には入らず、ほかのディスプレイの現在のデスクトップに出る。出すときにアプリが前面になるためとみられる。Spotlight のような入力窓と同じく、前面にしないパネルにすると、フルスクリーンのアプリの上に出る。

## macOS のサンドボックス

Mac 版はサンドボックスで動く。権限は `packaging/macos/Mawok.entitlements` にある。選択したファイルの読み書きと、選択したフォルダーのブックマークを権限に含める。選択したファイルへの保存は、同じフォルダーに一時ファイルを作らず、選択したファイルへ直接書く。URL を開く操作と Finder でファイルを選ぶ操作は NSWorkspace を使う（`crates/app/src/hooks.rs`）。利用者が選んだフォルダーへのアクセスはブックマークで保持する（[設定の保存先](config.md)）。

- `com.apple.security.app-sandbox`: サンドボックスで動かす。`~/Library` はコンテナ（`~/Library/Containers/com.amiiby.mawok/Data/Library/`）にリダイレクトされ、設定・ログ・バックアップ・ロックファイルはその中に置かれる。コンテナは署名の識別子で決まるので、プロファイル（「プロファイル」）を付けても同じコンテナの中で、フォルダー名だけが分かれる。
- `com.apple.security.files.user-selected.read-write`: 窓で選んだ設定の保存先・symlink の先のフォルダーと、テキストウィンドウで開く・保存するファイルを読み書きする。
  - 許されるのは選んだファイルだけで、同じフォルダーに一時ファイルを作成できない。そのため保存は、一時ファイルに書いて置き換えず、選んだファイルへ直に書く。
- `com.apple.security.files.bookmarks.app-scope`: 選んだフォルダーの許可を、起動し直しても戻せるようにブックマークに残す（docs/config.md「macOS のサンドボックス」）。

## macOS

テキストウィンドウの位置と大きさは AppKit の frame autosave で記録し、記録がなければ中央に置く（`crates/app/src/platform/macos.rs`）。

- `.app` は `scripts/bundle-macos.sh` が作る（`just bundle`）。配る版は `cargo build --release -p mawok-app` を aarch64 と x86_64 で作って `lipo` で1つにする。手元の版（`just bundle`・`just macos-check-vm`）は、その Mac の CPU の分だけを作る。`mawok` を `Contents/MacOS/mawok` の名前で入れる。識別子（`com.amiiby.mawok`）・版（`crates/app/Cargo.toml`）・メニューバーだけに出す `LSUIElement`・最低の macOS の版（13.0）を使う。アイコンは `crates/app/assets/icon.icns`（`just icons`）、依存のライセンス表示はビルドの前に `just licenses` と同じものを作り直す。出力は `target/bundle/<種類>/Mawok.app`。
- 署名と権限:
  - 権限は `packaging/macos/Mawok.entitlements`。
  - 手元の版も、Apple Development の証明書で署名する（無ければ ad-hoc）。hardened runtime はどの版にも付ける。
  - Store 版は、プロファイルを埋め込み、プロファイルと結ぶ権限と、Store が求める分類（`LSApplicationCategoryType`）を追加する。
- 配布: `just release-mas` が Store 版の pkg を作って上げ、`just release-mac` が Developer ID の DMG を作って公証する（`scripts/release-mac.sh`）。どちらも「Mac 版の配布」と同じ証明書・プロファイル・キーチェーンの認証情報を使う。`--no-upload`・`--no-notarize` は、上げずに・公証せずに作るだけにする。出力は `target/release-mas/<版>/`・`target/release-mac/<版>/`。
- サンドボックスでは、子のプロセスの `open`・`open -R` が LaunchServices に頼めずに何も開かないので、URL を開くのと Finder での表示は NSWorkspace（`openURL`・`activateFileViewerSelectingURLs`）に頼む（`crates/app/src/hooks.rs`）。
- 設定の保存先を選ぶパネルには、`identifier` を付ける（`crates/app/src/platform/macos.rs` の `prompt_for_folder`）。macOS は、パネルで前に開いた場所を `identifier` ごとにアプリの設定に残し、付けないパネルどうしは同じ項目を使う。付けないと、選んだフォルダーが後で移動したときに、テキストを保存するパネルが、渡した場所（`directoryURL`）の代わりに、そのフォルダーをまれに出しうる。「開く」のパネルは GPUI が出し、`identifier` を付ける口がない。
- テキストウィンドウはアプリを前面にしないパネルで、GPUI はファイルの窓（開く・保存）をシートでなく別の窓で出すので、出す前にアプリを前面にする（`crates/app/src/platform/macos.rs` の `activate_for_dialog`）。しないと、ファイルの窓が前に出ず、キーも前のアプリに届く。閉じた後は、テキストウィンドウを前に出して入力欄にフォーカスを戻す。
- テキストウィンドウの拡大のボタンは、押せないようにする。
- 設定・使い方・第三者のソフトウェアのウィンドウには、`collectionBehavior` に `FullScreenPrimary` を指定する。拡大のボタンは押せないので、全画面にするためではない。
  - 全画面の指定がないと、AppKit は全画面にできるかを読むたびに計算し直し、答えはアプリを Dock に出しているかなどで変わる。macOS 15 の Intel の Mac で、変わった後の最初の読み取りが、タイトルバーのビューを順に見ている途中にまれに当たり、その場で全画面のボタン（`_NSThemeFullScreenButton`）が足されて落ちた。指定があれば計算されない。値は、Dock に出ている間に計算される答えと同じにしている。
  - テキストウィンドウは `FullScreenAuxiliary` を指定しているので（「パネル」）、この計算を受けない。
- 窓の最小の大きさは、GPUI では中身（タイトルバーの下）の大きさなので、枠はタイトルバーの分（32 ポイント）高い。
- 2つ目の起動（`open -n`）は、すぐ終わる前にログに `another instance is running; exiting` を書く。
- アクセシビリティ（VoiceOver と System Events から見える所）は、GPUI の accesskit で出す。ID と役割（`role`）を付けた要素だけが出る。木は初めて聞かれてから作り始めるので、最初の1回は中身が空のことがある。
  - `.aria_label` だけの要素は出ない（どの OS でも）。まとまりの名前は `Group`、色や形だけの印は `Image` の役割を付けて出す。
  - 選んだ状態（`aria_selected`）は、役割が `Button` だと macOS と Windows では出ない。設定の分類は `Tab` の役割で出す。
  - フォーカスのある要素は中身のビューが答えるが、GPUI の窓はそこへ取り次がず、窓そのものを返す。取り次ぎは、起動のときに窓のクラスに入れる（`crates/app/src/platform/macos.rs` の `forward_accessibility_focus`）。
  - 窓を作る途中でキーウィンドウになると、その後に作られる読み上げの木にフォーカスが伝わらない。どの窓も、作った後にキーウィンドウにする（`crates/app/src/windows.rs` の `focus_on_open`）。
  - 見出しは `Heading` の役割だと macOS に無い名前で出るので、`AXHeading` になる `DocSubtitle` で出す（`crates/app/src/info_window.rs` の `HEADING`）。
  - テキストウィンドウの入力欄の案内は自前で描くので、`AXPlaceholderValue` でなく文（`AXStaticText`）で出す。
  - スクロールで見えていない要素は、`AXPress` を受けない。フォーカスを移すと見える所へスクロールし（`crates/app/src/reveal.rs`）、押せるようになる。

### macOS のアプリのメニュー

「Mawok」と「編集」のメニューを置く（`crates/app/src/menu.rs`）。メニューバーに出るのは、設定か使い方を開いている間だけ。

- ファイルの窓（開く・保存・フォルダーの選択）の入力欄は、⌘A・⌘C・⌘X・⌘V・⌘Z を「編集」のメニューの項目から受ける。メニューがないと、どれも効かない。メニューバーに出ていない間も、メニューがあれば届く。
- GPUI は、「取り消す」「やり直す」の項目に、GPUI の窓だけが受ける操作を付ける。ファイルの窓にも届くよう、AppKit の操作（`undo:`・`redo:`）を付けた見えない項目を足す。アプリに付いているメニューに同じキーの項目を足すと、AppKit がそのキーを消すので、メニューを外してから足す。見える項目は GPUI の操作のままなので、ファイルの窓に届くのはキーだけで、項目のクリックは届かない。見える項目を AppKit の操作に替えると、設定の入力欄に届かなくなる。
- Mawok の窓では、メニューより先に窓がキーを受けるので、変えたキー操作とぶつからない。
- 「Mawok を終了」には ⌘Q を付けない。付けると、⌘Q を受けないテキストウィンドウでも終わる。設定などの窓は、⌘Q を窓で受ける。

## Mac 版の配布

`scripts/release-mac.sh` は Mac App Store 向けの pkg の署名とアップロード、Developer ID で署名した DMG の公証を扱う。Store 版は Apple Distribution と Mac Installer Distribution の証明書、および `APPLE_PROVISIONING_PROFILE` で指定するプロビジョニングプロファイルを使う。Store 版にはプロファイルと結ぶ権限を追加する。Store 外の版は Developer ID Application の証明書を使う。認証情報は `just mac-credentials` で登録する。出力先は `target/release-mas/` と `target/release-mac/`。

- `just release-mas`: Apple Distribution で署名し、Mac Installer Distribution で署名した pkg にして、`altool` で App Store Connect に上げる。上げたビルドは、処理が完了すると TestFlight に出る。
  - pkg は `target/release-mas/<版>/` に置く。`just release-mas --no-upload` は、上げずに pkg までを作成する（作り方を変えたときに、上げ直さずに試す）。
  - ビルド番号（`CFBundleVersion`）は、配るビルド（`just release-mas`・`just release-mac`）では作成した時刻（UTC）を `<年月日>.<時分>` にする（`20261214.905`）。App Store Connect は、バージョンをまたいでも前に上げたどのビルドより大きいビルド番号しか受け付けない（Apple の TN2420 https://developer.apple.com/library/archive/technotes/tn2420/_index.html ）。バージョンと同じ値では、main から新しいバージョンを上げた後に `release/<バージョン>` から前のバージョンの直しを上げると、前に上げたものより小さくなる。1つの数にしないのは、32 ビットに収まらないため（「.」で区切った3つまでの数を使える）。スクリプトが `.app` に設定する。
  - 時刻にしたので、同じバージョンのビルドも上げ直せる（App Store Connect が受け付けないのは同じビルド番号）。
- `just release-mac`: Developer ID で署名・公証し、公証の結果が綴じてあり Gatekeeper が通すことを確認して、DMG を `target/release-mac/<版>/` に置く。
- 必要なもの:
  - キーチェーンの証明書。Store 版は Apple Distribution と Mac Installer Distribution（キーチェーンでは 3rd Party Mac Developer Installer と出ることがある。Xcode の「Manage Certificates…」で作成できる）。Store 外の配布版は Developer ID Application（作成できるのは Apple Developer の Account Holder だけで、作り方は Apple の「Create Developer ID certificates」 https://developer.apple.com/help/account/certificates/create-developer-id-certificates/ 。中間の認証局は G2 Sub-CA を選ぶ）。
  - `APPLE_PROVISIONING_PROFILE`（Store 版だけ）: Mac App Store Connect のプロビジョニングプロファイル（App ID `com.amiiby.mawok`、Apple Distribution の証明書と結ぶ）のパス。App ID が違えば、ビルドの前に止める。
  - キーチェーンの認証情報: 公証とアップロードに使う Apple Account のメールアドレスとアプリ用パスワード（`just release-mas --no-upload` では必要ない）。アプリ用パスワードは https://account.apple.com の「サインインとセキュリティ」で作成し、`just mac-credentials` で、ログインのキーチェーンの汎用パスワードの項目 `com.amiiby.apple-app-password`（アカウントはメールアドレス）に入れる。メールアドレスを聞いた後に、`security` がパスワードを2回聞く。入れ直すと前の項目と置き換わる。項目がないか複数あると、ビルドの前に止まる。スクリプトは公証のとき、このパスワードを `notarytool` の引数で渡すので、公証を待つ間は同じ Mac のほかのプロセスから見える。アップロードでは環境変数で渡す。

## Windows の MSIX 版

- Microsoft Store 向け。`just msix`（`scripts/msix.ps1`）が、`cargo build --release -p mawok-app` の `mawok.exe` とロゴを、`packaging/windows/AppxManifest.xml` と、makepri で作成する `resources.pri` と一緒に makeappx で固める。依存のライセンス表示（`just licenses`）はビルドの前に作り直す。出力は `target/msix/Mawok_<版>_x64.msix`。
- 識別子・StartupTask・最低の Windows の版は 1.0.2 以前の MSIX と互換で、Store では同じ製品の次の版として出す。識別子（Name・Publisher・PublisherDisplayName）は、Partner Center で予約した製品の「Product identity」の値を `scripts/msix.ps1` に書いてある。
- 試しに入れるには、先に管理者の PowerShell で `packaging/windows/new-test-cert.ps1` を1回実行し、自己署名の証明書を作成して信頼させておく。`just msix` はその証明書で署名する。証明書の Subject は Publisher と揃える。Store に上げるビルドは `just msix -Unsigned` で署名せずに作成する（Store が署名する）。
- 同じデバイスに入れ直すには、`just install-windows` を使う。Windows は、同じバージョンで中身の違う MSIX を上から入れさせず、先に外すと設定と履歴が消える。バージョンの4つ目をコミットの数にし、外さずに入れ替える。
- ログイン時の起動は、マニフェストの StartupTask（既定は無効）で行う。MSIX の中から HKCU の Run に書いても、パッケージごとの場所にリダイレクトされて効かないため。アプリは「常駐」のルールで、`RequestEnableAsync` で有効にし、`Disable` で外す。タスクマネージャーや Windows の設定の「スタートアップ アプリ」で切られていると（`DisabledByUser`）アプリからは戻せないので、設定でオンにしたときは Windows の設定の「スタートアップ アプリ」を開き、戻せなかったことを伝える。
- 設定・履歴・ログの置き場所: AppData の下に新しく作成するファイルは、パッケージごとの場所（`%LOCALAPPDATA%\Packages\<パッケージ ファミリー名>\LocalCache\{Roaming,Local}\com.amiiby.mawok`）にリダイレクトされ、アンインストールで消える（Microsoft の文書「Understanding how packaged desktop apps run on Windows」）。
  - Windows 11 では `%APPDATA%`（既定の設定の保存先）も `%LOCALAPPDATA%`（ログ・デバイスの設定・設定の控え）も回される。Windows 10（22H2 の VM で見た）では `%APPDATA%` だけが回され、`%LOCALAPPDATA%\com.amiiby.mawok` は実際の場所にできて、アンインストールの後も残る。
  - 実際の AppData にすでにファイルがある環境では、その場所をそのまま読み書きする。
  - リダイレクトされた先のファイルは、パッケージの外のエクスプローラーで元のパス（`%APPDATA%\com.amiiby.mawok` など）を開いても見えない。エクスプローラーで表示するときは、リダイレクトされた先にあればそのパスを渡す（`crates/core/src/package.rs` の `path_for_explorer`）。
- タスクバーに出すアイコンは、下地なし（`Square44x44Logo.targetsize-<大きさ>` の既定・`altform-unplated`・`altform-lightunplated` の3つ）で入れ、`resources.pri` に載せる。ないと、Windows はアクセントカラーの四角い下地に載せて出す。アイコンは自前の暗い下地を持つので、3つとも同じ画像にしている。ロゴは `crates/app/assets/icon.ico` の各大きさから作る。

## Windows

- リリースビルドの `mawok.exe` は、ソースの木なしで動く。シェーダーは gpui-fast-windows がリリースビルドに埋め込み、窓とタスクバーのアイコンは `crates/app/build.rs` が埋め込むリソース ID 1 の `icon.ico` を読む。入れた MSIX を VM で動かして見ている（`e2e/README.md`「Windows の確認」の `entry`）。
- MSVC の VC ランタイムは exe に静的にリンクする（`crates/app/build.rs` の `static_vcruntime`）。動的のままだと、Visual C++ の再頒布可能パッケージが無い Windows で「VCRUNTIME140.dll が見つからない」で起動しない（素の Windows 10 の VM で起きた）。OS に含まれる Universal CRT は動的のまま。
- テキストウィンドウはツールウィンドウなので最大化のボタンは出ないが、GPUI が付ける `WS_MAXIMIZEBOX` が残るとタイトルのダブルクリックで最大化するので外す。
- 窓を消すときは、先に `ShowWindow(SW_HIDE)` で隠し、GPUI がそれまでの入力と、ポインターや前面が外れた通知を受け終えてから `remove_window` する（`crates/app/src/platform/windows.rs` の `hide_before_close`）。gpui-fast-windows は窓を捨てても入力の受け口を外さず、非同期で隠すので、そのまま消すと、隠れるまでに届いたポインターの動きで、消えた窓を探して「window not found」の ERROR をログに出す。OS の閉じるボタンも、GPUI に消させずに同じ道を通す。
- 窓の位置と大きさは、画面の座標で保存する（`crates/app/src/window_state.rs`）。GPUI は窓を画面の座標で作るが、位置は `GetWindowPlacement` から読み、ツールウィンドウでない窓（設定・使い方・第三者のソフトウェア）では作業領域（タスクバーを除いた所）の座標が返るので、保存するときに直す。
- タイトルバーは OS が描く。gpui-fast-windows は、その明暗（`DWMWA_USE_IMMERSIVE_DARK_MODE`）を OS のテーマだけで決めるので、設定の「テーマ」を当てるたびにアプリが決め直す（`crates/app/src/platform/windows.rs` の `set_title_bar_dark`）。Windows 10 は属性を変えただけでは描き直さないので、前面かどうかの表示（`WM_NCACTIVATE`）を一度逆にして戻す。
- トレイとテキストウィンドウのメニューの「終了」では、出ている窓をすべて消してから GPUI を終える（`crates/app/src/windows.rs` の `quit`）。gpui-fast-windows は窓を捨てても入力の受け口を外さないので、窓を残したまま終えると、GPUI が終わった後に届いた入力で「app was released」の ERROR をログに出すことがある。
- サインアウト・シャットダウンの `WM_ENDSESSION` は、gpui-fast-windows が GPUI の終了の処理（`on_app_quit`）を呼んでから終わる。終了の記録（ログの `exit`）はそこで書くので、トレイの「終了」でもサインアウトでも1回だけ出る。
