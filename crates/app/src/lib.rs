//! 常駐してトレイとホットキーを持ち、テキストウィンドウを出し入れする。
//! 窓に触れないロジックは crates/core にある。

mod assets;
pub mod autostart;
pub mod backup;
pub mod draft;
mod draft_view;
#[cfg(target_os = "macos")]
mod e2e_log;
pub mod history_file;
pub mod hooks;
pub mod hotkey;
mod info_window;
#[cfg(target_os = "macos")]
mod key_log;
pub mod keys;
mod logging;
#[cfg(target_os = "macos")]
mod menu;
#[cfg(target_os = "macos")]
mod menu_tracking;
mod palette;
pub mod paths;
pub mod platform;
#[cfg(target_os = "linux")]
mod portal;
mod reveal;
pub mod settings;
pub mod settings_window;
#[cfg(target_os = "linux")]
mod single_linux;
#[cfg(target_os = "macos")]
mod single_macos;
#[cfg(windows)]
mod single_windows;
mod storage;
pub mod theme;
mod title_bar;
pub mod tray;
#[cfg(target_os = "linux")]
mod tray_linux;
pub mod tray_model;
#[cfg(any(target_os = "macos", windows))]
mod tray_native;
#[cfg(target_os = "macos")]
mod tray_press;
#[cfg(target_os = "macos")]
mod view_log;
#[cfg(windows)]
mod window_state;
pub mod windows;

#[cfg(test)]
mod ui_tests;

/// Linux の窓の app_id（Wayland）と WM_CLASS（X11）。.deb の .desktop の `StartupWMClass` と同じにし、
/// デスクトップが窓をアプリの .desktop（名前・アイコン）に結び付けられるようにする。ほかの OS では使われない
pub const WINDOW_APP_ID: &str = "mawok";

/// アプリの識別子。設定のフォルダー・単一起動の名前・トレイに使う
const IDENTIFIER: &str = "com.amiiby.mawok";

use gpui_kit::*;

/// OS から受けた表示の要求を GPUI のスレッドへ渡す。
#[derive(Debug, Clone)]
pub enum Command {
    Show,
    Toggle,
    Tray(String),
    HotkeyProblem,
    SettingsChanged,
    DesktopHotkeyChanged,
    HistoryChanged,
    Quit,
}
pub struct Commands(pub gpui_kit::base::async_util::Sender<Command>);
impl Global for Commands {}
#[cfg(target_os = "linux")]
struct SingleInstance {
    _connection: zbus::blocking::Connection,
}
#[cfg(target_os = "linux")]
impl Global for SingleInstance {}

pub fn run() {
    let identifier = mawok_core::profile::scoped(IDENTIFIER);
    #[cfg(target_os = "linux")]
    if mawok_core::toggle::forward_to_running(&identifier) {
        return;
    }
    let (commands, receiver) = gpui_kit::base::async_util::unbounded::<Command>();
    #[cfg(target_os = "linux")]
    let single = match single_linux::claim(&identifier, commands.clone()) {
        Ok(single_linux::Claim::First(connection)) => Some(connection),
        Ok(single_linux::Claim::Second) => return,
        Err(error) => {
            eprintln!("couldn't establish single instance: {error}");
            None
        }
    };
    #[cfg(target_os = "linux")]
    {
        let send = commands.clone();
        match signal_hook::iterator::Signals::new([
            signal_hook::consts::SIGTERM,
            signal_hook::consts::SIGINT,
        ]) {
            Ok(mut signals) => {
                std::thread::spawn(move || {
                    if let Some(signal) = signals.forever().next() {
                        log::info!("received signal {signal}: exit");
                        let _ = send.send_blocking(Command::Quit);
                    }
                });
            }
            Err(error) => eprintln!("couldn't install signal handler: {error}"),
        }
    }
    let Some(paths) = paths::Paths::resolve(&identifier) else {
        eprintln!("couldn't resolve application directories");
        return;
    };
    #[cfg(target_os = "macos")]
    let lock = match single_macos::claim(&paths.config) {
        Ok(Some(lock)) => Some(lock),
        Ok(None) => {
            // 動いている Mawok は、LaunchServices が開き直し (reopen) で前に出す。終わったことを同じログに残す
            // (macOS の確かめ (e2e/macos/launch.test.mjs) が読む)
            if logging::init(&paths.logs).is_ok() {
                log::info!("another instance is running; exiting");
            }
            return;
        }
        Err(error) => {
            eprintln!("couldn't check single instance: {error}");
            None
        }
    };
    #[cfg(windows)]
    match single_windows::claim(&identifier) {
        Ok(single_windows::Claim::First(listener)) => {
            single_windows::listen(listener, commands.clone())
        }
        Ok(single_windows::Claim::Second) => return,
        Err(error) => eprintln!("couldn't check single instance: {error}"),
    }
    if let Err(error) = logging::init(&paths.logs) {
        eprintln!("couldn't initialize logging: {error}");
    }
    log::info!(
        "Mawok {} started ({} {})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    #[cfg(windows)]
    {
        log::info!("packaged (MSIX): {}", mawok_core::package::packaged());
        mawok_core::package::register_restart_after_update();
    }
    let settings = settings::Settings::load(&paths);
    let first_launch = settings.first_launch;
    let show =
        first_launch || mawok_core::launch::toggle_requested(&std::env::args().collect::<Vec<_>>());
    #[cfg(target_os = "linux")]
    let show = if hotkey::uses_portal() {
        let lang = settings.lang();
        portal::start(
            identifier.clone(),
            lang.toggle_draft().into(),
            settings.config.hotkey.clone(),
            first_launch,
            commands.clone(),
        );
        show && !first_launch
    } else {
        show
    };
    #[cfg(target_os = "macos")]
    {
        // FIX: gpui#134。パネルの IME のため GPUI のアプリを先に作る。
        let class = objc2::runtime::AnyClass::get(c"GPUIApplication").expect("GPUIApplication");
        let _: *mut objc2::runtime::AnyObject =
            unsafe { objc2::msg_send![class, sharedApplication] };
    }
    let app = gpui_kit::application().with_assets(assets::AppAssets);
    #[cfg(target_os = "macos")]
    {
        let reopen = commands.clone();
        app.on_reopen(move |cx| {
            if !cx.has_global::<draft::DraftState>() {
                let _ = reopen.send_blocking(Command::Show);
            } else if storage::quitting(cx) {
                // 窓を消し、残りを書いている
            } else if cx.global::<draft::DraftState>().window.is_none() {
                draft::show(cx);
            }
        });
    }
    #[cfg(target_os = "macos")]
    {
        view_log::start_if_requested();
        key_log::start_if_requested();
    }
    app.run(move |cx| {
        platform::install_key_monitor();
        cx.set_quit_mode(QuitMode::Explicit);
        // Dock の「終了」・ログアウト・サインアウトなど、windows::quit を通らずに OS が終えるときも、書きかけを残す
        cx.on_app_quit(|cx| {
            windows::ended_by_os(cx);
            async {}
        })
        .detach();
        #[cfg(target_os = "macos")]
        platform::forward_accessibility_focus();
        #[cfg(target_os = "macos")]
        cx.set_activation_policy(ActivationPolicy::Accessory);
        #[cfg(target_os = "linux")]
        if let Some(connection) = single {
            cx.set_global(SingleInstance {
                _connection: connection,
            });
        }
        #[cfg(target_os = "macos")]
        if let Some(lock) = lock {
            cx.set_global(lock);
        }
        let os = hooks::RealOs::new(commands.clone());
        initialize_with_channel(cx, settings, Box::new(os), show, commands, receiver);
    });
}

#[cfg(test)]
fn initialize(cx: &mut App, settings: settings::Settings, os: Box<dyn hooks::OsHooks>, show: bool) {
    let (commands, receiver) = gpui_kit::base::async_util::unbounded::<Command>();
    initialize_with_channel(cx, settings, os, show, commands, receiver);
}

fn initialize_with_channel(
    cx: &mut App,
    settings: settings::Settings,
    os: Box<dyn hooks::OsHooks>,
    show: bool,
    commands: gpui_kit::base::async_util::Sender<Command>,
    receiver: gpui_kit::base::async_util::Receiver<Command>,
) {
    gpui_kit::init(cx);
    // FIX: Wayland の gpui-fast-linux 0.1.24 は、メニューやツールチップを別の面に出したまま窓を閉じると panic する。
    // Linux では窓の中に描く (docs/platform.md「Linux のそのほか」)
    #[cfg(target_os = "linux")]
    gpui_kit::base::set_popups_beyond_window(false, cx);
    cx.set_global(settings);
    cx.set_global(storage::Storage::default());
    cx.set_global(draft::DraftState::default());
    cx.set_global(hooks::Hooks(os));
    #[cfg(target_os = "macos")]
    menu::init(cx);
    settings::apply_language(cx);
    cx.set_global(theme::SystemAppearance::default());
    hotkey::initialize(cx);
    history_file::start(cx);
    let first_launch = cx.global::<settings::Settings>().first_launch;
    autostart::settle(cx, first_launch);
    cx.set_global(Commands(commands.clone()));
    // 終了の記録は、メニューの「終了」・シグナルと、Windows のサインアウト・シャットダウン（WM_ENDSESSION）の
    // どれで終わっても通る、GPUI の終了の処理で残す
    cx.on_app_quit(|_| {
        log::info!("exit");
        async {}
    })
    .detach();
    #[cfg(target_os = "linux")]
    if cx.global::<hooks::Hooks>().0.use_native_window() {
        let identifier = mawok_core::profile::scoped(IDENTIFIER);
        match tray::icon(cx) {
            Ok(icon) => {
                let updates =
                    tray_linux::start(identifier, tray::first(cx), commands.clone(), icon);
                cx.set_global(tray::Tray(updates));
            }
            Err(error) => log::warn!("couldn't load tray icon: {error}"),
        }
    }
    #[cfg(any(target_os = "macos", windows))]
    if cx.global::<hooks::Hooks>().0.use_native_window() {
        let model = tray::first(cx);
        if let Err(error) = tray_native::start(cx, &model, commands.clone()) {
            log::warn!("couldn't create tray: {error}");
        }
    }
    cx.spawn(async move |cx| {
        while let Ok(command) = receiver.recv().await {
            cx.update(|cx| match command {
                // 終える処理に入ったら、残りを書き終えるまでの間に窓を出し直さない
                _ if storage::quitting(cx) => {}
                Command::Show => draft::show(cx),
                Command::Toggle => draft::toggle(cx),
                Command::Tray(id) => tray::dispatch(&id, cx),
                Command::HotkeyProblem => {
                    cx.global_mut::<settings::Settings>().problems.hotkey = true;
                    tray::refresh(cx);
                }
                Command::SettingsChanged => settings::reload(cx),
                Command::DesktopHotkeyChanged => cx.refresh_windows(),
                Command::HistoryChanged => history_file::merge_from_other_devices(cx),
                Command::Quit => windows::quit(cx),
            });
        }
    })
    .detach();
    if cx
        .global::<settings::Settings>()
        .problems
        .folder_unavailable()
    {
        settings::wait(cx);
    } else {
        settings::watch(cx);
        // 今は読み出せない設定のファイルがあれば、読めるまで見回る
        if cx
            .global::<settings::Settings>()
            .problems
            .settings_not_read()
        {
            settings::wait(cx);
        }
    }
    backup::start(cx);
    #[cfg(target_os = "linux")]
    if cx.global::<hooks::Hooks>().0.use_native_window() {
        theme::watch_system(cx);
    }
    if show {
        let _ = commands.send_blocking(Command::Show);
    }
}
