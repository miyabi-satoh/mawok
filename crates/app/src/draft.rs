//! テキストウィンドウの表示・非表示と、窓より長く生きる状態（入力欄・履歴・知らせ）。画面は draft_view.rs。
use std::time::Duration;

use gpui_kit::{component::input::TextareaState, *};
use mawok_core::{
    draft_window::{self, BlurCheck},
    i18n::Lang,
    messages::Msg,
    text,
    ui::history::DraftHistory,
};

use crate::{
    draft_view::DraftView,
    hooks::{Hooks, now_ms},
    settings::Settings,
};

/// テキストウィンドウの既定と最小の大きさ
pub(crate) const DRAFT_SIZE: (f32, f32) = (560., 360.);
pub(crate) const DRAFT_MIN_SIZE: (f32, f32) = (480., 300.);

/// テキストウィンドウの状態。窓は隠すたびに閉じて作り直すので、入力欄・取り消しの履歴・たどっている履歴・知らせは、窓より長く生きるここに持つ
#[derive(Default)]
pub struct DraftState {
    pub window: Option<AnyWindowHandle>,
    /// 窓を作っている途中。GPUI が窓を作るのは次の番なので、その間にもう1つ作らない
    pub(crate) opening: Option<crate::windows::Opening>,
    pub input: Option<Entity<TextareaState>>,
    /// 表示中の窓の画面。窓を閉じたら消える
    pub(crate) view: Option<WeakEntity<DraftView>>,
    /// コピーしたテキストの履歴。ディスクとの読み書きは history_file.rs
    pub history: DraftHistory,
    /// 入力欄の下に少しの間だけ出す知らせ（定型文に登録した、保存した など）
    pub notice: Option<String>,
    notice_generation: u64,
    /// エラーの帯の見出しと説明。何に失敗したかで見出しを分ける
    pub error: Option<(String, String)>,
    /// ファイルの窓を出している間。重ねて開かず、ほかのアプリに移ったとして隠さない
    pub file_dialog_open: bool,
    /// 設定のつまみを動かしている間の、背景の不透明度（%）。保存する前にテキストウィンドウに出す
    opacity_preview: Option<u8>,
    /// 知らせとエラーを作った言語。表示言語が変わったら消し、前の言語のまま残さない
    shown_lang: Option<Lang>,
    /// 閉じた後に出したエラーか。次に出したときに見せるので、そのときは消さない
    error_unseen: bool,
    hidden_at: Option<u64>,
    /// コピーして隠したか。入力欄は、次に出すときに空にする
    clear_on_show: bool,
    focused_once: bool,
    /// アプリが描くタイトルバーか窓の端で左ボタンを押してから、ドラッグの間に外れたフォーカスが戻るか、ボタンを離すまで。
    /// 窓を動かしているか、大きさを変えている途中とみる
    dragging_frame: bool,
    /// ドラッグの途中に、窓からフォーカスが外れたか
    blurred_while_dragging: bool,
    #[cfg(target_os = "linux")]
    last_size: Option<Size<Pixels>>,
}
impl Global for DraftState {}

/// 位置と大きさの記録のファイル
#[cfg(windows)]
const STATE_FILE: &str = "window-state.json";

/// テキストウィンドウの位置と大きさを書き出す（Windows）。ツールウィンドウなので、位置は画面の座標で返る（window_state::screen_bounds）
pub(crate) fn remember_bounds(window: &Window, cx: &App) {
    #[cfg(windows)]
    crate::window_state::save(
        &crate::windows::state_file(STATE_FILE, cx),
        window,
        window.window_bounds().get_bounds(),
        cx,
    );
    #[cfg(not(windows))]
    let _ = (window, cx);
}

/// 知らせを出しておく時間
const NOTICE_MS: u64 = 3000;

/// 背景を塗る濃さ（0〜1）。1 なら透かさない
pub(crate) fn background_alpha(cx: &App) -> f32 {
    let opacity = cx
        .try_global::<DraftState>()
        .and_then(|state| state.opacity_preview)
        .unwrap_or(cx.global::<Settings>().config.text_window_opacity);
    f32::from(opacity) / 100.
}

/// 設定のつまみを動かしている間、背景の不透明度をその場で見せる。None なら保存した値に戻す
pub(crate) fn preview_opacity(opacity: Option<u8>, cx: &mut App) {
    // 設定を閉じてから窓が消えるまでの間にも、つまみの動きが届くことがある。受けると、戻す機会がなく残る
    let opacity = opacity.filter(|_| crate::windows::settings_open(cx));
    let state = cx.global_mut::<DraftState>();
    if std::mem::replace(&mut state.opacity_preview, opacity) == opacity {
        return;
    }
    apply_background(cx);
    refresh(cx);
}

/// 出ているテキストウィンドウの中で `f` を行う。戻り値は、テキストウィンドウが出ているか。
/// テキストウィンドウを更新している途中で呼ぶと、出ていても `f` を行わない
pub(crate) fn with_window(cx: &mut App, f: impl FnOnce(&mut Window, &mut App)) -> bool {
    let Some(handle) = cx.global::<DraftState>().window else {
        return false;
    };
    let _ = handle.update(cx, |_, window, cx| f(window, cx));
    true
}

/// 出ている窓の背景の持ち方を、今の濃さに合わせる
pub(crate) fn apply_background(cx: &mut App) {
    with_window(cx, |window, cx| {
        window.set_background_appearance(background_appearance(cx));
    });
}

/// 窓を最前面に保つか。
/// ADR: 設定・使い方を開いている間は保たない。出したままにすると、その上に重なって操作も読むこともできなくなる。ファイルの窓を出している間も同じ
pub(crate) fn stays_on_top(cx: &App) -> bool {
    cx.global::<Settings>().config.text_window_always_on_top
        && !crate::windows::settings_open(cx)
        && !crate::windows::manual_open(cx)
        // ほかの OS は、ファイルの窓を出すときに層を下ろさない（platform/macos.rs の activate_for_dialog）
        && !(cfg!(target_os = "macos") && cx.global::<DraftState>().file_dialog_open)
}

/// 設定・使い方を開いた・閉じたとき・「常に最前面に表示」を変えたときに、出ている窓を最前面に保つかを合わせる
pub(crate) fn apply_topmost(cx: &mut App) {
    if !cx.global::<Hooks>().0.use_native_window() {
        return;
    }
    with_window(cx, |window, cx| {
        crate::platform::set_topmost(window, stays_on_top(cx), cx);
    });
}

/// 窓の背景の持ち方。ADR: 透かす間だけ透ける窓にする。不透明と伝えてあれば、OS は窓の後ろを描かずに済む
pub(crate) fn background_appearance(cx: &App) -> WindowBackgroundAppearance {
    if background_alpha(cx) < 1. {
        WindowBackgroundAppearance::Transparent
    } else {
        WindowBackgroundAppearance::Opaque
    }
}

/// 表示中のテキストウィンドウを描き直す。設定や履歴が窓の外で変わったときに呼ぶ
pub fn refresh(cx: &mut App) {
    let lang = crate::settings::lang(cx);
    let state = cx.global_mut::<DraftState>();
    if state.shown_lang.is_some_and(|shown| shown != lang) {
        state.notice = None;
        state.error = None;
    }
    state.shown_lang = Some(lang);
    with_window(cx, |window, _| window.refresh());
}

/// 知らせを出し、少したったら消す
pub fn show_notice(message: String, cx: &mut App) {
    let state = cx.global_mut::<DraftState>();
    state.notice = Some(message);
    state.notice_generation += 1;
    let generation = state.notice_generation;
    refresh(cx);
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(NOTICE_MS))
            .await;
        cx.update(|cx| {
            let state = cx.global_mut::<DraftState>();
            if state.notice_generation == generation {
                state.notice = None;
                refresh(cx);
            }
        });
    })
    .detach();
}

pub fn clear_notice(cx: &mut App) {
    let state = cx.global_mut::<DraftState>();
    state.notice = None;
    state.notice_generation += 1;
}

/// 前の書きかけの知らせとエラーの帯を消す。帯は閉じるボタンを持たず、残すと次にコピー・開く・保存がうまくいくまで消えない
pub(crate) fn clear_messages(cx: &mut App) {
    clear_notice(cx);
    cx.global_mut::<DraftState>().error = None;
}

/// 閉じる要求でテキストウィンドウを隠す。
pub(crate) fn close_requested(window: &mut Window, cx: &mut App) {
    if let Some(input) = cx.global::<DraftState>().input.clone() {
        log::info!("dismiss");
        hide(false, true, input, window, cx);
    }
}

/// エラーの帯を出す。説明が空なら見出しだけ
pub fn show_error(title: Msg, description: String, cx: &mut App) {
    let lang = crate::settings::lang(cx);
    let state = cx.global_mut::<DraftState>();
    state.error = Some((title.text(lang).into(), description));
    state.shown_lang = Some(lang);
    state.error_unseen = state.window.is_none();
    refresh(cx);
}

pub(crate) fn schedule_blur(cx: &mut App) {
    let Some(handle) = cx.global::<DraftState>().window else {
        return;
    };
    // 知らせは続けて2つ届くことがある。1つめの後始末で消えても2つめを見分けられるよう、届いた時点で覚える
    let settled_at = crate::windows::settled_at(cx);
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(150))
            .await;
        cx.update(|cx| {
            if cx.global::<DraftState>().window != Some(handle) {
                return;
            }
            // ほかのアプリを押したことは、フォーカスを失った知らせより後に届くことがあるので、待った後に見る
            let by_settling = settled_at
                .or(crate::windows::settled_at(cx))
                .is_some_and(|at| crate::windows::deactivated_by_settling(at, cx));
            log::info!("text window lost focus (by settling: {by_settling})");
            if !by_settling {
                crate::windows::settling_done(cx);
            }
            let settings_open = crate::windows::settings_open(cx);
            let _ = handle.update(cx, |_, window, cx| {
                let state = cx.global::<DraftState>();
                let check = BlurCheck {
                    enabled: cx.global::<Settings>().config.hide_text_window_on_blur,
                    visible: state.window.is_some(),
                    focused_since_shown: state.focused_once,
                    focused: is_front(window),
                    settings_open,
                    file_dialog_open: state.file_dialog_open,
                    dragging_frame: state.dragging_frame,
                };
                // FIX: macOS は、設定や使い方を閉じて常駐のアプリに戻す操作の非アクティブの知らせを、テキストウィンドウを前面にした後で
                // 届けることがある。ほかのアプリへ移ったのではないので、隠さずにもう一度前面にする
                if by_settling && draft_window::should_hide_on_blur(check) {
                    log::info!("refocus after settling");
                    crate::windows::settling_done(cx);
                    cx.defer(crate::windows::refocus_draft);
                    return;
                }
                if draft_window::should_hide_on_blur(check)
                    && let Some(input) = cx.global::<DraftState>().input.clone()
                {
                    log::info!("hide on blur");
                    hide(false, false, input, window, cx);
                }
            });
        });
    })
    .detach();
}

/// 窓を隠す。`copy` なら、入力欄の中身を整えてクリップボードへ渡し、履歴に覚えて、入力欄を次に出すときに空にする。
/// クリップボードへ渡せなかったら、隠さずにエラーを出し、入力欄へフォーカスを戻す
pub(crate) fn hide(
    copy: bool,
    return_focus: bool,
    input: Entity<TextareaState>,
    window: &mut Window,
    cx: &mut App,
) {
    // 窓は受け口から戻った後に消えるので、その前に届いた2つめの操作は無視する
    if cx.global::<DraftState>().window != Some(window.window_handle()) {
        return;
    }
    // FIX: Windows の IME は、変換を残したまま前面がほかのアプリへ移ると、残りを確定して入力欄へ送る。入力欄は窓を作り直しても残るので、
    // 変換中にコピーして空にした入力欄に、未確定だった文字が確定して戻る。前面を戻す前に変換を取り消す
    #[cfg(windows)]
    let cancel_composition = (copy && input.read(cx).is_composing())
        .then(|| crate::platform::composition_canceller(window))
        .flatten();
    if copy {
        // 変換中のホットキーは、未確定の文字も含めてコピーする（仕様のテキストウィンドウ 8）。未確定の文字は値に入っている。
        // 変換中のコピーのキーは、キーの受け口が変換の操作として扱い、ここへ来ない
        let value = input.read(cx).value().to_string();
        let config = &cx.global::<Settings>().config;
        let replaced = text::apply_replacements(&value, &config.replacements);
        let widened = text::convert_widths(&replaced, &config.char_widths);
        let unified = text::unify_punctuation(&widened, config.punctuation_style);
        let formatted = if config.trim_trailing_whitespace {
            text::trim_trailing_whitespace(&unified)
        } else {
            unified.as_ref()
        };
        let conceal = config.exclude_from_clipboard_history;
        let copied = !formatted.is_empty();
        if copied && let Err(error) = cx.global_mut::<Hooks>().0.copy(formatted, conceal) {
            log::error!("couldn't write to clipboard: {error}");
            show_error(Msg::CopyFailed, String::new(), cx);
            window.focus(&input.read(cx).focus_handle(cx), cx);
            return;
        }
        // クリップボードを変えたかどうかに関わらず、隠すので履歴をたどっていた状態は終える。覚えるのは整える前の中身
        let state = cx.global_mut::<DraftState>();
        state.history.stop_browsing();
        state.error = None;
        if copied && state.history.record(&value) {
            crate::history_file::save(cx);
        }
        // ADR: ここでは空にしない。窓が消えるまでの間に描き直されると、空の入力欄の案内文が見える
        cx.global_mut::<DraftState>().clear_on_show = true;
        log::info!("commit");
    }
    crate::windows::settling_done(cx);
    let at = now_ms(cx);
    remember_bounds(window, cx);
    #[cfg(target_os = "linux")]
    let last_size = window.bounds().size;
    let state = cx.global_mut::<DraftState>();
    state.window = None;
    state.hidden_at = Some(at);
    #[cfg(target_os = "linux")]
    {
        state.last_size = Some(last_size);
    }
    let handle = window.window_handle();
    // ADR: 窓を閉じて作り直し、IME の確定が隠した後に残るのを防ぐ。
    // FIX: 窓を閉じる操作で発生する OS の通知が GPUI を再入しないよう、受け口から戻ってから閉じる。
    cx.spawn(async move |cx| {
        #[cfg(windows)]
        if let Some(cancel) = cancel_composition {
            cancel();
        }
        #[cfg(not(target_os = "macos"))]
        if return_focus {
            give_focus_back(cx);
        }
        crate::windows::remove(handle, cx).await;
        #[cfg(target_os = "macos")]
        if return_focus {
            give_focus_back(cx);
        }
    })
    .detach();
}

/// 前のアプリにフォーカスを返す
fn give_focus_back(cx: &mut AsyncApp) {
    let effect = cx.update(|cx| cx.global_mut::<Hooks>().0.return_focus());
    effect();
}

/// 書きかけを履歴に入れて保存する
pub(crate) fn set_aside(text: &str, cx: &mut App) {
    if cx.global_mut::<DraftState>().history.set_aside(text) {
        crate::history_file::save(cx);
    }
}

/// アプリを終えるときに、書きかけを履歴に入れる。入力欄はアプリと一緒に消えるので、次に起動したときに履歴から戻せるようにする。
/// 続けて呼ばれても1回だけ行う（windows::quit と、GPUI の終了の処理の両方が呼ぶ）
pub(crate) fn keep_unfinished(cx: &mut App) {
    let state = cx.global_mut::<DraftState>();
    let input = state.input.take();
    // コピーした分は、コピーしたときに履歴に入れてある。その後に利用者が履歴から消していたら、ここで戻さない
    if state.clear_on_show {
        return;
    }
    if let Some(input) = input {
        let text = input.read(cx).value().to_string();
        set_aside(&text, cx);
    }
}

/// 窓を作るときに、窓より長く生きる入力欄を渡す。隠してから設定の時間がたっていれば、書きかけを履歴に入れて空から始める
pub(crate) fn prepare_input(window: &mut Window, cx: &mut App) -> Entity<TextareaState> {
    let input = cx
        .global::<DraftState>()
        .input
        .clone()
        .unwrap_or_else(|| cx.new(|cx| TextareaState::new(window, cx)));
    // コピーした分は履歴に入っているので、書きかけとしては入れない。窓が消える間に IME が確定した文字も、ここで一緒に消える
    if std::mem::take(&mut cx.global_mut::<DraftState>().clear_on_show) {
        input.update(cx, |input, cx| input.set_value("", window, cx));
    }
    let clear = draft_window::should_clear_on_show(
        cx.global::<DraftState>().hidden_at,
        cx.global::<Settings>().config.clear_text_after.duration(),
        now_ms(cx),
    );
    if clear {
        let current = input.read(cx).value().to_string();
        set_aside(&current, cx);
        input.update(cx, |input, cx| input.set_value("", window, cx));
    }
    if !std::mem::take(&mut cx.global_mut::<DraftState>().error_unseen) {
        clear_messages(cx);
    }
    let state = cx.global_mut::<DraftState>();
    state.input = Some(input.clone());
    // ファイルの窓を出したまま前の窓を閉じると、窓が返ったときに下ろす画面がもう無い。残すと、開く・保存が効かなくなる
    state.file_dialog_open = false;
    // 窓の通知は、開く処理から戻る前にも届く。通知の受け口が今の窓かを見分けられるよう、ここで覚える
    state.window = Some(window.window_handle());
    input
}

/// 窓が前面にあるか。X11 ではホットキーを押している間も前面として数える（platform/linux.rs の `holds_input_focus`）
fn is_front(window: &Window) -> bool {
    window.is_window_active() || crate::platform::holds_input_focus(window)
}

/// アプリが描くタイトルバーか窓の端で左ボタンを押した（`true`）・離した（`false`）。
/// ADR: デスクトップが窓を動かす間と大きさを変える間（GNOME の Wayland の interactive move・resize）はフォーカスが外れるので、
/// その間は隠さない。
/// 動かし始めるとデスクトップがポインターを掴み、離した知らせは届かないので、印は動かす間に外れたフォーカスが戻ったときにも下ろす。
/// 前面でない窓のタイトルバーを押したときは、押したことで前面になる知らせが動かす前に届くので、それでは下ろさない
/// 動かす間にフォーカスを外さないデスクトップでは、どちらも届かないので、動かし終えて届く、ボタンを押していないポインターの動きでも下ろす（title_bar.rs）
pub(crate) fn frame_pressed(pressed: bool, cx: &mut App) {
    // ボタンを押さないポインターの動きのたびに呼ばれるので、変わらないときは状態に触れない
    if !pressed && !cx.global::<DraftState>().dragging_frame {
        return;
    }
    let state = cx.global_mut::<DraftState>();
    if state.dragging_frame != pressed {
        log::info!(
            "window frame {}",
            if pressed { "pressed" } else { "released" }
        );
    }
    state.dragging_frame = pressed;
    state.blurred_while_dragging = false;
}

/// 窓が前面に出た・外れたときの扱い。閉じている途中の前の窓の通知は無視する
pub(crate) fn activation_changed(window: &Window, cx: &mut App) {
    if cx.global::<DraftState>().window != Some(window.window_handle()) {
        return;
    }
    let state = cx.global_mut::<DraftState>();
    if window.is_window_active() {
        state.focused_once = true;
        // ドラッグを終えて、デスクトップがフォーカスを戻した
        if std::mem::take(&mut state.blurred_while_dragging) {
            state.dragging_frame = false;
        }
    } else {
        state.blurred_while_dragging = state.dragging_frame;
        schedule_blur(cx);
    }
}

pub fn show(cx: &mut App) {
    let shown = with_window(cx, |window, cx| {
        if !is_front(window) {
            bring_back(window, cx);
        }
    });
    if !shown {
        open(cx);
    }
}

/// ほかの窓の後ろにあるテキストウィンドウを、利用者の操作で前面に出す
fn bring_back(window: &mut Window, cx: &mut App) {
    log::info!("show text window");
    cx.global_mut::<Hooks>().0.capture_return_target();
    crate::windows::bring_to_front(window, cx);
}

pub fn tray_toggle(cx: &mut App) {
    let shown = with_window(cx, |window, cx| {
        if let Some(input) = cx.global::<DraftState>().input.clone() {
            log::info!("dismiss (tray)");
            // フォーカスがなければ隠すだけにする。利用者はすでにほかのアプリを使っていて、戻すとそこから前面を奪うため
            // （docs/platform.md「常駐」のトレイの項）
            let return_focus = is_front(window);
            hide(false, return_focus, input, window, cx);
        }
    });
    if !shown {
        show(cx);
    }
}

pub fn toggle(cx: &mut App) {
    let shown = with_window(cx, |window, cx| {
        if is_front(window) {
            if let Some(input) = cx.global::<DraftState>().input.clone() {
                hide(true, true, input, window, cx);
            }
        } else {
            bring_back(window, cx);
        }
    });
    if !shown {
        open(cx);
    }
}

/// ほかの窓と同じ土台（windows.rs の `root`）で、塗りだけを外す。背景は draft_view.rs が塗る。
/// 土台はテーマの背景の色で窓の全体を塗るので、そのままでは背景を透かしても背後が見えない
fn open_window(
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<DraftView> + 'static,
) -> Task<Result<WindowHandle<gpui_kit::base::Root>>> {
    cx.open_window(options, |window, cx| {
        let view = build(window, cx);
        cx.new(|cx| crate::windows::root(view, window, cx).bg(transparent_black()))
    })
}

/// 窓を作って出し、戻り先を記録する。
/// 作っている途中にもう一度頼まれたら、その窓をそのまま出す（続けて押したキーも、これから出る窓を出す操作とみる）
fn open(cx: &mut App) {
    let state = cx.global_mut::<DraftState>();
    if state.opening.is_some() {
        log::info!("show text window: already opening");
        return;
    }
    state.opening = Some(Default::default());
    cx.global_mut::<Hooks>().0.capture_return_target();
    let state = cx.global_mut::<DraftState>();
    state.focused_once = false;
    state.dragging_frame = false;
    state.blurred_while_dragging = false;
    #[cfg(target_os = "linux")]
    let initial_size = cx
        .global::<DraftState>()
        .last_size
        .unwrap_or(size(px(DRAFT_SIZE.0), px(DRAFT_SIZE.1)));
    #[cfg(not(target_os = "linux"))]
    let initial_size = size(px(DRAFT_SIZE.0), px(DRAFT_SIZE.1));
    let initial = (Bounds::centered(None, initial_size, cx), None);
    #[cfg(windows)]
    let initial = crate::window_state::restore(
        &crate::windows::state_file(STATE_FILE, cx),
        DRAFT_MIN_SIZE,
        cx,
    )
    .unwrap_or(initial);
    let options = WindowOptions {
        kind: if cfg!(target_os = "macos") {
            WindowKind::PopUp
        } else {
            WindowKind::Normal
        },
        window_background: background_appearance(cx),
        ..crate::windows::base_options("Mawok", initial, DRAFT_MIN_SIZE, cx)
    };
    let opening = open_window(options, cx, move |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            close_requested(window, cx);
            false
        });
        let view = cx.new(|cx| DraftView::new(window, cx));
        let handle = window.window_handle();
        let opened_view = view.downgrade();
        cx.defer(move |cx| opened(handle, opened_view, cx));
        view
    });
    crate::windows::on_open_failed(opening, cx, |error, cx| {
        let state = cx.global_mut::<DraftState>();
        state.window = None;
        state.opening = None;
        log::error!("couldn't open the text window: {error:#}");
    });
}

/// できた窓を控え、OS の側の準備をして前面に出す
fn opened(handle: AnyWindowHandle, view: WeakEntity<DraftView>, cx: &mut App) {
    log::info!("show text window");
    let state = cx.global_mut::<DraftState>();
    state.window = Some(handle);
    state.view = Some(view);
    let opening = state.opening.take().unwrap_or_default();
    let topmost = stays_on_top(cx);
    let pointer_display = cx.global::<Settings>().config.text_window_display
        == mawok_core::config::TextWindowDisplay::Pointer;
    if cx.global::<Hooks>().0.use_native_window() {
        let _ = handle.update(cx, |_, window, cx| {
            crate::platform::after_open(window, topmost, pointer_display, cx);
            #[cfg(target_os = "macos")]
            crate::platform::bring_to_front(window, cx);
        });
    }
    #[cfg(not(target_os = "macos"))]
    cx.activate(true);
    if opening.refocus {
        crate::windows::refocus_draft(cx);
    }
}
