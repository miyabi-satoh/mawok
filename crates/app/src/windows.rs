//! 設定・使い方・第三者のソフトウェアのウィンドウの出し入れと、設定を開くときのテキストウィンドウの扱い。
//! 画面は settings_window/ と info_window.rs。
use gpui_kit::*;
use mawok_core::{i18n::Lang, messages::Msg};

use crate::{
    draft::{self, DraftState},
    info_window::{InfoKind, InfoView},
    settings::lang,
    settings_window::SettingsView,
    storage,
};

/// トレイの ⚠ の項目から開くときに出す分類。問題の行がある分類を出す
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsCategory {
    General,
    Keys,
}

/// 開いているウィンドウ。窓より長く生きるものは持たず、閉じたら消す
#[derive(Default)]
pub struct Windows {
    pub settings: Option<(AnyWindowHandle, WeakEntity<SettingsView>)>,
    /// 設定ウィンドウを作っている間。GPUI がウィンドウを作るのは次の番なので、その間にもう1つ作らない
    pub settings_opening: bool,
    pub manual: Option<(AnyWindowHandle, WeakEntity<InfoView>)>,
    pub licenses: Option<(AnyWindowHandle, WeakEntity<InfoView>)>,
    /// 使い方・第三者のソフトウェアのウィンドウを作っている間
    pub(crate) manual_opening: Option<Opening>,
    pub(crate) licenses_opening: Option<Opening>,
    /// テキストウィンドウを出したまま、常駐のアプリに戻した時刻（macOS）。その操作で届く非アクティブの知らせを、ほかのアプリへ移ったのと見分ける
    pub settled_at: Option<std::time::Instant>,
}
impl Global for Windows {}

/// 作っている途中のウィンドウに、できてから行うこと。
/// ADR: 作るのをやめることはしない。GPUI が返す Task を捨てても、ウィンドウを作る処理が先に動くとできてしまうため
#[derive(Default)]
pub(crate) struct Opening {
    /// すぐ隠す（消す）
    pub dismiss: bool,
    /// アプリごと前面にする
    pub refocus: bool,
}

/// 常駐のアプリに戻した操作の知らせを待つ上限。
/// ADR: 混んだマシンでも知らせが届く長さにし、利用者がほかのアプリへ移ったことは `deactivated_by_settling` で見分ける。上限がないと、
/// 知らせが届かなかったときに、後で操作スペースを移ったり、ほかのアプリが自分で前面に出たりしたのを、戻した操作と取り違える
pub(crate) const SETTLING_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

/// 非アクティブの知らせが、`settled_at` に常駐のアプリに戻した操作で起きたものか。
/// ADR: 戻してからの時間だけでなく、戻した後に利用者がほかのアプリへ移る操作（クリック・Cmd+Tab など）をしたかで見分ける。知らせが届くまでの時間は
/// マシンの混み具合で延び、利用者がほかのアプリへ移るまでの時間と重なる
pub(crate) fn deactivated_by_settling(settled_at: std::time::Instant, cx: &App) -> bool {
    !cx.global::<crate::hooks::Hooks>()
        .0
        .pressed_elsewhere_since(settled_at)
}

/// テキストウィンドウを出したまま、常駐のアプリに戻した時刻。その操作の知らせを待っている間だけある
pub(crate) fn settled_at(cx: &App) -> Option<std::time::Instant> {
    cx.try_global::<Windows>()
        .and_then(|windows| windows.settled_at)
        .filter(|at| at.elapsed() < SETTLING_LIMIT)
}

/// 常駐のアプリに戻した操作の知らせを待つのをやめる。知らせを受け取ったとき・利用者がほかのアプリへ移ったとき・使い方などの窓を開くとき・テキストウィンドウを隠すときに呼ぶ
pub(crate) fn settling_done(cx: &mut App) {
    if let Some(windows) = cx.try_global::<Windows>()
        && windows.settled_at.is_some()
    {
        cx.global_mut::<Windows>().settled_at = None;
    }
}

/// 設定・使い方・第三者のソフトウェアの、既定と最小の大きさ
pub(crate) const SETTINGS_SIZE: (f32, f32) = (720., 520.);
pub(crate) const SETTINGS_MIN_SIZE: (f32, f32) = (560., 400.);
pub(crate) const MANUAL_SIZE: (f32, f32) = (800., 640.);
pub(crate) const LICENSES_SIZE: (f32, f32) = (640., 560.);
pub(crate) const INFO_MIN_SIZE: (f32, f32) = (480., 320.);

fn alive(handle: AnyWindowHandle, cx: &mut App) -> bool {
    handle.update(cx, |_, _, _| ()).is_ok()
}

/// 開いている設定ウィンドウの画面
#[cfg(test)]
pub fn settings_view(cx: &App) -> Option<Entity<SettingsView>> {
    cx.try_global::<Windows>()?
        .settings
        .as_ref()
        .and_then(|(_, view)| view.upgrade())
}

/// 使い方のウィンドウを開いているか（作っている途中も）
pub fn manual_open(cx: &App) -> bool {
    cx.try_global::<Windows>()
        .is_some_and(|windows| windows.manual.is_some() || windows.manual_opening.is_some())
}

/// 設定ウィンドウを開いているか、作っている最中か
pub fn settings_open(cx: &App) -> bool {
    cx.try_global::<Windows>()
        .is_some_and(|windows| windows.settings.is_some() || windows.settings_opening)
}

/// ウィンドウの大きさと位置の記録の置き場（Windows だけが使う。macOS は AppKit の記録、Linux は毎回既定の大きさ）
#[cfg(windows)]
pub(crate) fn state_file(file_name: &str, cx: &App) -> std::path::PathBuf {
    cx.global::<crate::settings::Settings>()
        .device_path
        .with_file_name(file_name)
}

/// 設定・使い方・第三者のソフトウェアの、大きさと位置の記録のファイル
#[cfg(windows)]
fn state_path(name: &str, cx: &App) -> std::path::PathBuf {
    state_file(&format!("{name}-window-state.json"), cx)
}

/// 窓を作る途中でキーウィンドウにするか。
/// FIX: macOS の GPUI は、作る途中でキーウィンドウにすると、後から作る読み上げの木にフォーカスを伝えない。
/// macOS では、作った後に `bring_to_front` でキーウィンドウにする
fn focus_on_open(cx: &App) -> bool {
    !(cfg!(target_os = "macos") && cx.global::<crate::hooks::Hooks>().0.use_native_window())
}

/// どの窓でも同じ、窓を作るときの指定
pub(crate) fn base_options(
    title: &str,
    bounds: Bounds<Pixels>,
    min: (f32, f32),
    cx: &App,
) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(min.0), px(min.1))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.to_owned().into()),
            ..Default::default()
        }),
        is_minimizable: false,
        app_id: Some(crate::WINDOW_APP_ID.into()),
        focus: focus_on_open(cx),
        ..Default::default()
    }
}

fn options(
    name: &str,
    title: &str,
    size_value: (f32, f32),
    min: (f32, f32),
    cx: &App,
) -> WindowOptions {
    let _ = name;
    let initial = Bounds::centered(None, size(px(size_value.0), px(size_value.1)), cx);
    #[cfg(windows)]
    let initial = crate::window_state::restore(&state_path(name, cx), min).unwrap_or(initial);
    base_options(title, initial, min, cx)
}

/// 閉じるときに、位置と大きさを書き出す（Windows）。落ちたり強制終了されたりしても残るよう、閉じるたびに書く
fn remember_bounds(name: &str, window: &Window, cx: &App) {
    #[cfg(windows)]
    crate::window_state::save(
        &state_path(name, cx),
        crate::window_state::screen_bounds(window, cx),
    );
    #[cfg(not(windows))]
    let _ = (name, window, cx);
}

/// macOS では、設定か使い方を開いている間だけ Dock と Cmd+Tab に出す。どちらも閉じたらメニューバーだけの常駐に戻す
fn settle_activation_policy(cx: &mut App) {
    #[cfg(target_os = "macos")]
    {
        let open = settings_open(cx) || manual_open(cx);
        // テキストウィンドウが出ているときだけ、この操作の非アクティブの知らせを見分ける（draft.rs の schedule_blur）
        if !open && cx.global::<DraftState>().window.is_some() {
            cx.global_mut::<Windows>().settled_at = Some(std::time::Instant::now());
        }
        cx.set_activation_policy(if open {
            ActivationPolicy::Regular
        } else {
            ActivationPolicy::Accessory
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
}

/// 窓を前面に出す。UI テストの窓は OS の窓を持たないので、GPUI の中だけで前面にする
pub(crate) fn bring_to_front(window: &mut Window, cx: &mut App) {
    if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
        crate::platform::bring_to_front(window, cx);
    } else {
        window.activate_window();
    }
}

/// 開いている窓を、アプリごと前面にする
fn refocus(handle: AnyWindowHandle, cx: &mut App) {
    let _ = handle.update(cx, |_, window, cx| bring_to_front(window, cx));
    cx.activate(true);
}

/// 開いた窓に OS の側の準備をし、アプリごと前面にする
fn opened(handle: AnyWindowHandle, name: &str, cx: &mut App) {
    if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
        let _ = handle.update(cx, |_, window, cx| {
            crate::platform::prepare_window(window, name, cx);
            #[cfg(target_os = "macos")]
            crate::platform::bring_to_front(window, cx);
        });
    }
    settle_activation_policy(cx);
    cx.activate(true);
}

/// 窓を作る処理（`opening`）を最後まで動かし、失敗したら `failed` を行う。
/// ADR: できた窓は、`opening` の完了でなく、窓を作る番の `cx.defer` で控える。完了の知らせは後の番に届き、その前に窓を閉じられる
pub(crate) fn on_open_failed<T: 'static, E: 'static>(
    opening: Task<std::result::Result<T, E>>,
    cx: &mut App,
    failed: impl FnOnce(E, &mut App) + 'static,
) {
    cx.spawn(async move |cx| {
        if let Err(error) = opening.await {
            cx.update(|cx| failed(error, cx));
        }
    })
    .detach();
}

/// 窓の土台。`gpui_kit::open_window` が作るものに、Linux の日本語の書体を足す。
/// FIX: Noto Sans CJK には太さ 600（SEMIBOLD）の書体が無い。補う書体を決めておかないと、cosmic-text は太さの合う書体だけから
/// 選び、600 のある Noto Serif CJK で見出しやダイアログの題を描く（docs/platform.md「Linux のそのほか」）
pub(crate) fn root(
    view: impl Into<AnyView>,
    window: &mut Window,
    cx: &mut Context<gpui_kit::base::Root>,
) -> gpui_kit::base::Root {
    let mut root = gpui_kit::base::Root::new(view, window, cx);
    if cfg!(target_os = "linux") {
        root.text_style().font_fallbacks =
            Some(FontFallbacks::from_fonts(vec!["Noto Sans CJK JP".into()]));
    }
    root
}

fn ensure_global(cx: &mut App) {
    if !cx.has_global::<Windows>() {
        cx.set_global(Windows::default());
    }
}

/// トレイの「設定…」・テキストウィンドウのメニューの「設定...」・⚠ の項目。開いていれば前面に出す
pub fn open_settings(cx: &mut App, category: Option<SettingsCategory>) {
    ensure_global(cx);
    log::info!("open settings");
    if let Some((handle, view)) = cx.global::<Windows>().settings.clone()
        && alive(handle, cx)
    {
        if let (Some(category), Some(view)) = (category, view.upgrade()) {
            view.update(cx, |view, cx| view.show_requested(category, cx));
        }
        refocus(handle, cx);
        return;
    }
    if std::mem::replace(&mut cx.global_mut::<Windows>().settings_opening, true) {
        log::info!("open settings: already opening");
        return;
    }
    settle_activation_policy(cx);
    draft::apply_topmost(cx);
    let lang = lang(cx);
    let options = options(
        "settings",
        lang.settings_title(),
        SETTINGS_SIZE,
        SETTINGS_MIN_SIZE,
        cx,
    );
    let opening = cx.open_window(options, move |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            close_settings_requested(window, cx);
            false
        });
        follow_system_theme(window);
        let view = cx.new(|cx| SettingsView::new(window, cx));
        if let Some(category) = category {
            view.update(cx, |view, cx| view.show_requested(category, cx));
        }
        let entry = (window.window_handle(), view.downgrade());
        cx.defer(move |cx| {
            let handle = entry.0;
            let windows = cx.global_mut::<Windows>();
            windows.settings_opening = false;
            windows.settings = Some(entry);
            opened(handle, "settings", cx);
        });
        cx.new(|cx| root(view, window, cx))
    });
    on_open_failed(opening, cx, |error, cx| {
        log::error!("couldn't open the settings window: {error:#}");
        cx.global_mut::<Windows>().settings_opening = false;
        // 設定は出ないので、閉じたときの後始末も起きない。テキストウィンドウの最前面をここで戻す
        settle_activation_policy(cx);
        draft::apply_topmost(cx);
    });
}

/// テキストウィンドウの設定のキー。開いていれば閉じ、無ければ開く。作っている間に押しても閉じない
pub fn toggle_settings(cx: &mut App) {
    ensure_global(cx);
    let open = cx
        .global::<Windows>()
        .settings
        .as_ref()
        .map(|(handle, _)| *handle);
    // 閉じる後始末を通らずに無くなった窓を、開いているものとして数えない
    if open.is_some_and(|handle| alive(handle, cx)) {
        close_settings(cx);
    } else {
        open_settings(cx, None);
    }
}

/// キー（Esc・Cmd+W）やテキストウィンドウの設定のキーで、設定ウィンドウを閉じる。OS の閉じるボタンと同じ後始末を通す
pub fn close_settings(cx: &mut App) {
    let Some((handle, _)) = cx
        .try_global::<Windows>()
        .and_then(|windows| windows.settings.clone())
    else {
        return;
    };
    // FIX: 窓を閉じる操作の OS の通知が GPUI を再入しないよう、受け口から戻ってから閉じる（draft.rs の hide と同じ）。
    // 後始末も同じ所で行い、その続き（settings_closed）が窓を消した後に動くようにする
    cx.spawn(async move |cx| {
        cx.update(|cx| {
            let _ = handle.update(cx, |_, window, cx| settings_closing(window, cx));
        });
        remove(handle, cx).await;
    })
    .detach();
}

/// 窓を消す。受け口の中（OS の閉じるボタン）からは、戻ってから消す。
/// FIX: 窓を閉じる操作の OS の通知が GPUI を再入しないよう、受け口から戻ってから閉じる（draft.rs の hide と同じ）。
/// OS の閉じるボタンも GPUI に消させず（on_window_should_close で false を返す）、ここを通して Windows で先に隠す
fn remove_later(handle: AnyWindowHandle, cx: &mut App) {
    cx.spawn(async move |cx| remove(handle, cx).await).detach();
}

pub(crate) fn close_settings_requested(window: &mut Window, cx: &mut App) {
    settings_closing(window, cx);
    remove_later(window.window_handle(), cx);
}

pub(crate) fn close_info_requested(kind: InfoKind, window: &mut Window, cx: &mut App) {
    info_closing(kind, window, cx);
    remove_later(window.window_handle(), cx);
}

/// 窓を消す。受け口から戻った後に呼ぶ。Windows では先に隠し、届いていた入力を受け終えてから消す（platform::hide_before_close）
pub(crate) async fn remove(handle: AnyWindowHandle, cx: &mut AsyncApp) {
    #[cfg(windows)]
    crate::platform::hide_before_close(handle, cx).await;
    cx.update(|cx| {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    });
}

/// OS のテーマが変わったら、窓の配色とタイトルバーを当て直す。設定の「テーマ」を決めていても、OS の変更のたびに
/// gpui-fast-windows がタイトルバーを OS の明暗に変えるので、当て直しがいる
fn follow_system_theme(window: &Window) {
    window
        .observe_window_appearance(|window, cx| {
            crate::theme::apply(window, cx);
            window.refresh();
        })
        .detach();
}

/// アプリを終える。窓の画面を更新している間（ボタンの受け口など）からは、`cx.defer` で抜けてから呼ぶ。出ている窓を消し、
/// まだ保存先に書いていないものを `storage::QUIT_LIMIT` まで待って書いてから終える。
/// FIX: gpui-fast-windows は窓を捨てても入力の受け口を外さないので、窓を残したまま終えると、GPUI が終わった後に
/// 届いた入力で「app was released」の ERROR をログに出す
pub fn quit(cx: &mut App) {
    if storage::quitting(cx) {
        return;
    }
    storage::start_quitting(cx);
    save_open_windows(cx);
    draft::keep_unfinished(cx);
    cx.global_mut::<crate::hooks::Hooks>().0.quitting();
    let native = cx.global::<crate::hooks::Hooks>().0.use_native_window();
    cx.spawn(async move |cx| {
        if native {
            for handle in cx.update(|cx| cx.windows()) {
                remove(handle, cx).await;
            }
        }
        // 窓を消すときに保存するものもあるので、消した後に残りを書く
        storage::finish_in_time(cx).await;
        // 窓を消す処理は、GPUI がこの前に積んでいる。終える処理はその後に動く
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// Dock の「終了」・ログアウト・サインアウトなど、OS が終えるとき。`quit` を通った後にも呼ばれる
pub(crate) fn ended_by_os(cx: &mut App) {
    storage::start_quitting(cx);
    draft::keep_unfinished(cx);
    storage::finish_now(cx);
}

/// 開いたまま終える窓の、閉じるときに保存するもの（設定の打ちかけの欄と、窓の位置と大きさ）を保存する
fn save_open_windows(cx: &mut App) {
    let windows = cx.try_global::<Windows>();
    let settings = windows.and_then(|windows| windows.settings.clone());
    let infos = windows.map(|windows| {
        [
            (InfoKind::Manual, windows.manual.clone()),
            (InfoKind::Licenses, windows.licenses.clone()),
        ]
    });
    if let Some((handle, view)) = settings {
        let _ = handle.update(cx, |_, window, cx| {
            let _ = view.update(cx, |view, cx| view.commit_pending(window, cx));
            remember_bounds("settings", window, cx);
        });
    }
    for (kind, info) in infos.into_iter().flatten() {
        if let Some((handle, _)) = info {
            let _ = handle.update(cx, |_, window, cx| {
                remember_bounds(info_name(kind), window, cx)
            });
        }
    }
    if let Some(handle) = cx.try_global::<DraftState>().and_then(|state| state.window) {
        let _ = handle.update(cx, |_, window, cx| draft::remember_bounds(window, cx));
    }
}

/// 設定ウィンドウを閉じるときの後始末。打ちかけの欄を保存し、第三者のソフトウェアの窓も閉じ、出ているテキストウィンドウにフォーカスを戻す
fn settings_closing(window: &mut Window, cx: &mut App) {
    let Some((_, view)) = cx.global_mut::<Windows>().settings.take() else {
        return;
    };
    log::info!("settings window closed");
    let recording = view.upgrade().is_some_and(|view| {
        view.update(cx, |view, cx| {
            view.commit_pending(window, cx);
            view.is_recording()
        })
    });
    remember_bounds("settings", window, cx);
    // つまみを動かしている途中に閉じたら、保存した濃さに戻す
    draft::preview_opacity(None, cx);
    // 第三者のソフトウェアの窓は設定から開くものなので、一緒に閉じる
    close_info(InfoKind::Licenses, cx);
    // Dock から外す・テキストウィンドウにフォーカスを戻すのは、設定ウィンドウが消えてからにする
    cx.spawn(async move |cx| cx.update(settings_closed))
        .detach();
    // キーの記録中に閉じたら、止めていたホットキーを戻す
    if recording {
        crate::hotkey::resume(cx);
    }
}

/// 設定ウィンドウが消えた後の後始末。macOS では Dock から外してから、出ているテキストウィンドウをアプリごと前面にする。
/// FIX: 常駐のアプリに戻す操作は、アプリを非アクティブにすることがある。先に前面にすると、その後で非アクティブになって
/// 「ほかのアプリに移ったら非表示にする」が働き、すぐ隠れる
fn settings_closed(cx: &mut App) {
    // 消えるまでの間に開き直したら、そちらに任せる
    if settings_open(cx) {
        return;
    }
    settle_activation_policy(cx);
    draft::apply_topmost(cx);
    refocus_draft(cx);
}

/// 出ているテキストウィンドウを、アプリごと前面にしてフォーカスを戻す。作っている途中なら、できてから行う
pub(crate) fn refocus_draft(cx: &mut App) {
    if let Some(opening) = &mut cx.global_mut::<DraftState>().opening {
        opening.refocus = true;
    } else if let Some(handle) = cx.global::<DraftState>().window {
        refocus(handle, cx);
    }
}

/// 使い方のウィンドウ。トレイとテキストウィンドウのメニューの「使い方」と、設定の「このアプリについて」から開く。開いていれば前面に出す
pub fn open_manual(cx: &mut App) {
    open_info(InfoKind::Manual, cx);
}

/// 第三者のソフトウェアのウィンドウ。設定の「このアプリについて」からだけ開く
pub fn open_licenses(cx: &mut App) {
    open_info(InfoKind::Licenses, cx);
}

fn info_slot(
    kind: InfoKind,
    windows: &mut Windows,
) -> &mut Option<(AnyWindowHandle, WeakEntity<InfoView>)> {
    match kind {
        InfoKind::Manual => &mut windows.manual,
        InfoKind::Licenses => &mut windows.licenses,
    }
}

fn info_opening(kind: InfoKind, windows: &mut Windows) -> &mut Option<Opening> {
    match kind {
        InfoKind::Manual => &mut windows.manual_opening,
        InfoKind::Licenses => &mut windows.licenses_opening,
    }
}

fn info_name(kind: InfoKind) -> &'static str {
    match kind {
        InfoKind::Manual => "manual",
        InfoKind::Licenses => "licenses",
    }
}

pub(crate) fn info_title(kind: InfoKind, lang: Lang) -> &'static str {
    match kind {
        InfoKind::Manual => lang.manual(),
        InfoKind::Licenses => Msg::LicensesTitle.text(lang),
    }
}

fn open_info(kind: InfoKind, cx: &mut App) {
    ensure_global(cx);
    log::info!("open {}", info_name(kind));
    // この後にテキストウィンドウからフォーカスが外れるのは、開いた窓へ移るため
    settling_done(cx);
    if let Some((handle, _)) = info_slot(kind, cx.global_mut::<Windows>()).clone()
        && alive(handle, cx)
    {
        refocus(handle, cx);
        return;
    }
    if let Some(opening) = info_opening(kind, cx.global_mut::<Windows>()) {
        opening.dismiss = false;
        return;
    }
    *info_opening(kind, cx.global_mut::<Windows>()) = Some(Opening::default());
    draft::apply_topmost(cx);
    let lang = lang(cx);
    let size_value = match kind {
        InfoKind::Manual => MANUAL_SIZE,
        InfoKind::Licenses => LICENSES_SIZE,
    };
    let options = options(
        info_name(kind),
        info_title(kind, lang),
        size_value,
        INFO_MIN_SIZE,
        cx,
    );
    let opening = cx.open_window(options, move |window, cx| {
        window.on_window_should_close(cx, move |window, cx| {
            close_info_requested(kind, window, cx);
            false
        });
        follow_system_theme(window);
        let view = cx.new(|cx| InfoView::new(kind, window, cx));
        let entry = (window.window_handle(), view.downgrade());
        cx.defer(move |cx| {
            let handle = entry.0;
            let windows = cx.global_mut::<Windows>();
            if info_opening(kind, windows)
                .take()
                .is_some_and(|opening| opening.dismiss)
            {
                settle_activation_policy(cx);
                draft::apply_topmost(cx);
                remove_later(handle, cx);
                return;
            }
            *info_slot(kind, windows) = Some(entry);
            opened(handle, info_name(kind), cx);
        });
        cx.new(|cx| root(view, window, cx))
    });
    on_open_failed(opening, cx, move |error, cx| {
        log::error!("couldn't open the {} window: {error:#}", info_name(kind));
        *info_opening(kind, cx.global_mut::<Windows>()) = None;
        settle_activation_policy(cx);
        draft::apply_topmost(cx);
        if kind == InfoKind::Licenses {
            update_settings_view(cx, move |view, _, cx| {
                view.show_error(
                    mawok_core::messages::Msg::SettingsFailed.text(lang).into(),
                    cx,
                )
            });
        }
    });
}

fn info_closing(kind: InfoKind, window: &mut Window, cx: &mut App) {
    if info_slot(kind, cx.global_mut::<Windows>()).take().is_none() {
        return;
    }
    log::info!("{} window closed", info_name(kind));
    remember_bounds(info_name(kind), window, cx);
    settle_activation_policy(cx);
    draft::apply_topmost(cx);
}

/// 使い方・第三者のソフトウェアの窓を、キー（Esc・Cmd+W）で閉じる。作っている途中なら、できてから消す
pub fn close_info(kind: InfoKind, cx: &mut App) {
    ensure_global(cx);
    let windows = cx.global_mut::<Windows>();
    if let Some(opening) = info_opening(kind, windows) {
        opening.dismiss = true;
        return;
    }
    let Some((handle, _)) = info_slot(kind, windows).clone() else {
        return;
    };
    let _ = handle.update(cx, |_, window, cx| info_closing(kind, window, cx));
    remove_later(handle, cx);
}

/// 表示言語・テーマ・設定が変わったら、開いている窓の題名・配色・画面を新しい設定にする。
/// 設定画面の操作の中から呼ばれる（その窓を更新している最中）ので、受け口から戻ってから当てる
pub fn refresh(cx: &mut App) {
    cx.defer(|cx| {
        let Some(windows) = cx.try_global::<Windows>() else {
            return;
        };
        let lang = lang(cx);
        let entries: Vec<(AnyWindowHandle, &'static str)> = [
            windows
                .settings
                .as_ref()
                .map(|(handle, _)| (*handle, lang.settings_title())),
            windows
                .manual
                .as_ref()
                .map(|(handle, _)| (*handle, info_title(InfoKind::Manual, lang))),
            windows
                .licenses
                .as_ref()
                .map(|(handle, _)| (*handle, info_title(InfoKind::Licenses, lang))),
        ]
        .into_iter()
        .flatten()
        .collect();
        for (handle, title) in entries {
            let _ = handle.update(cx, |_, window, cx| {
                window.set_window_title(title);
                crate::theme::apply(window, cx);
                window.refresh();
            });
        }
    });
}

/// 設定画面を、その窓の中で更新する。設定画面の操作の中から呼ばれることがあるので、受け口から戻ってから行う
fn update_settings_view(
    cx: &mut App,
    f: impl FnOnce(&mut SettingsView, &mut Window, &mut Context<SettingsView>) + 'static,
) {
    cx.defer(move |cx| {
        let Some((handle, view)) = cx
            .try_global::<Windows>()
            .and_then(|windows| windows.settings.clone())
        else {
            return;
        };
        let Some(view) = view.upgrade() else {
            return;
        };
        let _ = handle.update(cx, |_, window, cx| {
            view.update(cx, |view, cx| f(view, window, cx));
        });
    });
}

/// 設定のファイルがほかで変わったか、バックアップから戻した・保存先を替えたことで設定が替わった。
/// 設定画面が自分で持っている一覧と欄を、新しい設定から写し直す
pub fn config_replaced(cx: &mut App) {
    update_settings_view(cx, |view, window, cx| view.recopy(window, cx));
    refresh(cx);
}

/// テキストウィンドウから定型文を足した。開いている設定画面の並びの末尾にも足す
pub fn snippet_added(snippet: mawok_core::config::Snippet, cx: &mut App) {
    update_settings_view(cx, move |view, window, cx| {
        view.snippet_added(snippet, window, cx)
    });
}

/// テキストウィンドウから足した定型文を保存できなかった。開いている設定画面の並びからも除く
pub fn snippet_not_added(snippet: mawok_core::config::Snippet, cx: &mut App) {
    update_settings_view(cx, move |view, window, cx| {
        view.snippet_not_added(&snippet, window, cx)
    });
}

/// 設定画面に知らせを出せるか。作っている最中は、まだ出せない
fn has_settings_view(cx: &App) -> bool {
    cx.try_global::<Windows>()
        .is_some_and(|windows| windows.settings.is_some())
}

/// 保存先を替えられなかった。設定画面に出す。開いていなければ、次に開いたときに出す
pub(crate) fn folder_failed(code: &str, cx: &mut App) {
    let code = code.to_owned();
    if has_settings_view(cx) {
        update_settings_view(cx, move |view, _, cx| view.folder_failed(&code, cx));
    } else {
        cx.global_mut::<crate::settings::Settings>().folder_error = Some(code);
    }
}

/// 設定を保存先に書けず、元の値に戻した。設定画面に出す。開いていなければ、次に開いたときに出す
pub(crate) fn save_failed(code: &str, cx: &mut App) {
    let code = code.to_owned();
    if has_settings_view(cx) {
        update_settings_view(cx, move |view, window, cx| {
            view.save_failed(&code, window, cx)
        });
    } else {
        cx.global_mut::<crate::settings::Settings>().save_error = Some(code);
    }
}

/// 履歴が消えた・件数が替わったなど、設定画面の外で設定画面に出す値が変わった
pub fn notify_settings(cx: &mut App) {
    update_settings_view(cx, |view, window, cx| view.follow_config(window, cx));
}

/// 開いている設定ウィンドウ
#[cfg(test)]
pub fn settings_window(cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<Windows>()?
        .settings
        .as_ref()
        .map(|(handle, _)| *handle)
}
