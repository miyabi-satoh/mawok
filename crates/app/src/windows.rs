//! 設定・使い方・第三者のソフトウェアのウィンドウの出し入れと、設定を開くときのテキストウィンドウの扱い
//! （knowledge の spec/07-settings.md「設定画面」）。画面は settings_window/ と info_window.rs。
use gpui_kit::*;
use mawok_core::i18n::Lang;

use crate::{
    draft::{self, DraftState},
    info_window::{InfoKind, InfoView},
    settings_window::SettingsView,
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
    /// 設定ウィンドウを作っている間。作るのは1つだけにする
    pub settings_opening: bool,
    pub manual: Option<(AnyWindowHandle, WeakEntity<InfoView>)>,
    pub licenses: Option<(AnyWindowHandle, WeakEntity<InfoView>)>,
    /// テキストウィンドウを出したまま、常駐のアプリに戻した時刻（macOS）。直後に届く非アクティブの知らせを、ほかのアプリへ移ったのと見分ける
    pub settled_at: Option<std::time::Instant>,
}
impl Global for Windows {}

/// 常駐のアプリに戻した後、OS の非アクティブの知らせが届きうる間
const SETTLE_GRACE: std::time::Duration = std::time::Duration::from_millis(500);

/// 常駐のアプリに戻した直後か
pub fn just_settled(cx: &App) -> bool {
    cx.try_global::<Windows>()
        .and_then(|windows| windows.settled_at)
        .is_some_and(|at| at.elapsed() < SETTLE_GRACE)
}

/// 設定・使い方・第三者のソフトウェアの、既定と最小の大きさ（spec/07-settings.md「設定画面」）
pub(crate) const SETTINGS_SIZE: (f32, f32) = (720., 520.);
pub(crate) const SETTINGS_MIN_SIZE: (f32, f32) = (560., 400.);
pub(crate) const MANUAL_SIZE: (f32, f32) = (800., 640.);
pub(crate) const LICENSES_SIZE: (f32, f32) = (640., 560.);
pub(crate) const INFO_MIN_SIZE: (f32, f32) = (480., 320.);

fn lang(cx: &App) -> Lang {
    crate::settings::lang(cx)
}

fn alive(handle: AnyWindowHandle, cx: &mut App) -> bool {
    handle.update(cx, |_, _, _| ()).is_ok()
}

pub fn settings_view(cx: &App) -> Option<Entity<SettingsView>> {
    cx.try_global::<Windows>()?
        .settings
        .as_ref()
        .and_then(|(_, view)| view.upgrade())
}

/// 設定ウィンドウにフォーカスがあるか。テキストウィンドウからフォーカスが移った先が設定なら、ほかのアプリへ移ったとして隠さない
pub fn settings_focused(cx: &mut App) -> bool {
    let Some(handle) = cx
        .try_global::<Windows>()
        .and_then(|windows| windows.settings.as_ref().map(|(handle, _)| *handle))
    else {
        return false;
    };
    handle
        .update(cx, |_, window, _| window.is_window_active())
        .unwrap_or(false)
}

pub fn settings_opening(cx: &App) -> bool {
    cx.try_global::<Windows>()
        .is_some_and(|windows| windows.settings_opening)
}

/// ウィンドウの大きさと位置の記録の置き場（Windows だけが使う。macOS は AppKit の記録、Linux は毎回既定の大きさ）
#[cfg(windows)]
fn state_path(name: &str, cx: &App) -> std::path::PathBuf {
    cx.global::<crate::settings::Settings>()
        .device_path
        .with_file_name(format!("{name}-window-state.json"))
}

/// 窓を作る途中でキーウィンドウにするか。
/// FIX: macOS の GPUI は、作る途中でキーウィンドウにすると、後から作る読み上げの木にフォーカスを伝えない。
/// macOS では、作った後に `bring_to_front` でキーウィンドウにする
pub(crate) fn focus_on_open(cx: &App) -> bool {
    !(cfg!(target_os = "macos") && cx.global::<crate::hooks::Hooks>().0.use_native_window())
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
    let initial = crate::window_state::load(&state_path(name, cx), size(px(min.0), px(min.1)))
        .map(|bounds| crate::window_state::to_workspace(bounds, cx))
        .unwrap_or(initial);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(initial)),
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

/// 閉じるときに、位置と大きさを書き出す（Windows）。落ちたり強制終了されたりしても残るよう、閉じるたびに書く
fn remember_bounds(name: &str, window: &Window, cx: &App) {
    #[cfg(windows)]
    crate::window_state::save(&state_path(name, cx), window.window_bounds().get_bounds());
    #[cfg(not(windows))]
    let _ = (name, window, cx);
}

/// macOS では、設定か使い方を開いている間だけ Dock と Cmd+Tab に出す。どちらも閉じたらメニューバーだけの常駐に戻す
fn settle_activation_policy(cx: &mut App) {
    #[cfg(target_os = "macos")]
    {
        let windows = cx.global::<Windows>();
        let open =
            windows.settings.is_some() || windows.settings_opening || windows.manual.is_some();
        // テキストウィンドウが出ているときだけ、直後の非アクティブの知らせを見分ける（draft.rs の schedule_blur）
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

fn ensure_global(cx: &mut App) {
    if !cx.has_global::<Windows>() {
        cx.set_global(Windows::default());
    }
}

/// トレイの「設定…」・テキストウィンドウの設定のボタン・⚠ の項目。開いていれば前面に出す
pub fn open_settings(cx: &mut App, category: Option<SettingsCategory>) {
    ensure_global(cx);
    log::info!("open settings");
    draft::hide_for_settings(cx);
    if let Some((handle, view)) = cx.global::<Windows>().settings.clone()
        && alive(handle, cx)
    {
        if let (Some(category), Some(view)) = (category, view.upgrade()) {
            view.update(cx, |view, cx| view.show_requested(category, cx));
        }
        let _ = handle.update(cx, |_, window, cx| {
            if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
                crate::platform::bring_to_front(window, cx);
            } else {
                window.activate_window();
            }
        });
        cx.activate(true);
        return;
    }
    if std::mem::replace(&mut cx.global_mut::<Windows>().settings_opening, true) {
        log::info!("open settings: already opening");
        return;
    }
    settle_activation_policy(cx);
    let lang = lang(cx);
    let options = options(
        "settings",
        lang.settings_title(),
        SETTINGS_SIZE,
        SETTINGS_MIN_SIZE,
        cx,
    );
    let result = gpui_kit::open_window(options, cx, |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            close_settings_requested(window, cx);
            false
        });
        follow_system_theme(window);
        let view = cx.new(|cx| SettingsView::new(window, cx));
        if let Some(category) = category {
            view.update(cx, |view, cx| view.show_requested(category, cx));
        }
        view
    });
    cx.global_mut::<Windows>().settings_opening = false;
    match result {
        Ok((handle, view)) => {
            cx.global_mut::<Windows>().settings = Some((handle, view.downgrade()));
            if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
                let _ = handle.update(cx, |_, window, cx| {
                    crate::platform::prepare_window(window, "settings", cx);
                    #[cfg(target_os = "macos")]
                    crate::platform::bring_to_front(window, cx);
                });
            }
            settle_activation_policy(cx);
            cx.activate(true);
        }
        Err(error) => {
            log::error!("couldn't open the settings window: {error:#}");
            // 設定は出ないので、閉じたときの出し直しも起きない。隠したテキストウィンドウをここで戻す
            settle_activation_policy(cx);
            draft::show_again(cx);
        }
    }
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

/// 窓を消す。Windows では先に隠し、前面から外れた知らせを受け終えてから消す（platform::hide_before_close）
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

/// アプリを終える。Windows では、出ている窓を消してから終える。
/// FIX: gpui-fast-windows は窓を捨てても入力の受け口を外さないので、窓を残したまま終えると、GPUI が終わった後に
/// 届いた入力で「app was released」の ERROR をログに出す
pub fn quit(cx: &mut App) {
    #[cfg(windows)]
    if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
        cx.spawn(async move |cx| {
            for handle in cx.update(|cx| cx.windows()) {
                remove(handle, cx).await;
            }
            // 窓を消す処理は、GPUI がこの前に積んでいる。終える処理はその後に動く
            cx.update(|cx| cx.quit());
        })
        .detach();
        return;
    }
    cx.quit();
}

/// 設定ウィンドウを閉じるときの後始末。打ちかけの欄を保存し、第三者のソフトウェアの窓も閉じ、隠したテキストウィンドウを出し直す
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
    // 第三者のソフトウェアの窓は設定から開くものなので、一緒に閉じる
    close_info(InfoKind::Licenses, cx);
    // Dock から外す・テキストウィンドウを出し直すのは、設定ウィンドウが消えてからにする
    cx.spawn(async move |cx| cx.update(settings_closed))
        .detach();
    // キーの記録中に閉じたら、止めていたホットキーを戻す
    if recording {
        crate::hotkey::resume(cx);
    }
}

/// 設定ウィンドウが消えた後の後始末。macOS では Dock から外してから、隠したテキストウィンドウを出し直し、アプリごと前面にする。
/// FIX: 常駐のアプリに戻す操作は、窓の無いアプリを非アクティブにする。テキストウィンドウを先に出すと、その後で非アクティブになって
/// 「ほかのアプリに移ったら非表示にする」が働き、すぐ隠れる
fn settings_closed(cx: &mut App) {
    // 消えるまでの間に開き直したら、そちらに任せる
    let reopened = cx
        .try_global::<Windows>()
        .is_some_and(|windows| windows.settings.is_some() || windows.settings_opening);
    if reopened {
        return;
    }
    settle_activation_policy(cx);
    if cx.global::<DraftState>().hidden_for_settings {
        draft::show_again(cx);
    }
    // 出ていれば（出し直したときも、設定を開いた後にホットキーで出したときも）、アプリごと前面にしてフォーカスを戻す
    refocus_draft(cx);
}

/// 出ているテキストウィンドウを、アプリごと前面にしてフォーカスを戻す
pub(crate) fn refocus_draft(cx: &mut App) {
    if let Some(handle) = cx.global::<DraftState>().window {
        let _ = handle.update(cx, |_, window, cx| {
            if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
                crate::platform::bring_to_front(window, cx);
            } else {
                window.activate_window();
            }
        });
        cx.activate(true);
    }
}

/// 使い方のウィンドウ。トレイの「使い方」と設定の「このアプリについて」から開く。開いていれば前面に出す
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

fn info_name(kind: InfoKind) -> &'static str {
    match kind {
        InfoKind::Manual => "manual",
        InfoKind::Licenses => "licenses",
    }
}

fn info_title(kind: InfoKind, lang: Lang) -> &'static str {
    match kind {
        InfoKind::Manual => lang.manual(),
        InfoKind::Licenses => lang.licenses_title(),
    }
}

fn open_info(kind: InfoKind, cx: &mut App) {
    ensure_global(cx);
    log::info!("open {}", info_name(kind));
    if let Some((handle, _)) = info_slot(kind, cx.global_mut::<Windows>()).clone()
        && alive(handle, cx)
    {
        let _ = handle.update(cx, |_, window, cx| {
            if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
                crate::platform::bring_to_front(window, cx);
            } else {
                window.activate_window();
            }
        });
        cx.activate(true);
        return;
    }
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
    let result = gpui_kit::open_window(options, cx, move |window, cx| {
        window.on_window_should_close(cx, move |window, cx| {
            close_info_requested(kind, window, cx);
            false
        });
        follow_system_theme(window);
        cx.new(|cx| InfoView::new(kind, window, cx))
    });
    match result {
        Ok((handle, view)) => {
            *info_slot(kind, cx.global_mut::<Windows>()) = Some((handle, view.downgrade()));
            if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
                let _ = handle.update(cx, |_, window, cx| {
                    crate::platform::prepare_window(window, info_name(kind), cx);
                    #[cfg(target_os = "macos")]
                    crate::platform::bring_to_front(window, cx);
                });
            }
            settle_activation_policy(cx);
            cx.activate(true);
        }
        Err(error) => {
            log::error!("couldn't open the {} window: {error:#}", info_name(kind));
            if kind == InfoKind::Licenses {
                update_settings_view(cx, move |view, _, cx| {
                    view.show_error(
                        mawok_core::messages::Msg::SettingsFailed.text(lang).into(),
                        cx,
                    )
                });
            }
        }
    }
}

fn info_closing(kind: InfoKind, window: &mut Window, cx: &mut App) {
    if info_slot(kind, cx.global_mut::<Windows>()).take().is_none() {
        return;
    }
    log::info!("{} window closed", info_name(kind));
    remember_bounds(info_name(kind), window, cx);
    settle_activation_policy(cx);
}

/// 使い方・第三者のソフトウェアの窓を、キー（Esc・Cmd+W）で閉じる
pub fn close_info(kind: InfoKind, cx: &mut App) {
    let Some((handle, _)) = cx.try_global::<Windows>().and_then(|windows| match kind {
        InfoKind::Manual => windows.manual.clone(),
        InfoKind::Licenses => windows.licenses.clone(),
    }) else {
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

/// 履歴が消えた・件数が替わったなど、設定画面の外で設定画面に出す値が変わった
pub fn notify_settings(cx: &mut App) {
    update_settings_view(cx, |view, window, cx| view.follow_config(window, cx));
}

/// 開いている設定ウィンドウ
pub fn settings_window(cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<Windows>()?
        .settings
        .as_ref()
        .map(|(handle, _)| *handle)
}
