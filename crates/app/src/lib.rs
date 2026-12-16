//! GPUI 版のアプリで使う OS に依らない部品。

pub mod draft;
pub mod hooks;
pub mod keys;
mod logging;
pub mod paths;
pub mod platform;
pub mod settings;
pub mod tray_model;
#[cfg(windows)]
mod window_state;

#[cfg(test)]
mod ui_tests;

use gpui_kit::*;

/// OS から受けた表示の要求を GPUI のスレッドへ渡す。
pub struct Commands(pub gpui_kit::base::async_util::Sender<()>);
impl Global for Commands {}

pub fn run() {
    let identifier = mawok_core::profile::scoped("com.amiiby.mawok");
    let Some(paths) = paths::Paths::resolve(&identifier) else {
        eprintln!("couldn't resolve application directories");
        return;
    };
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
    let show = first_launch || std::env::args().any(|arg| arg == "--toggle");
    #[cfg(target_os = "macos")]
    {
        // FIX: gpui#134。パネルの IME のため GPUI のアプリを先に作る。
        let class = objc2::runtime::AnyClass::get(c"GPUIApplication").expect("GPUIApplication");
        let _: *mut objc2::runtime::AnyObject =
            unsafe { objc2::msg_send![class, sharedApplication] };
    }
    gpui_kit::application().run(move |cx| {
        platform::install_key_monitor();
        cx.set_quit_mode(QuitMode::Explicit);
        #[cfg(target_os = "macos")]
        cx.set_activation_policy(ActivationPolicy::Accessory);
        initialize(cx, settings, Box::new(hooks::RealOs::default()), show);
        // TODO(step 2): 多重起動、トレイ、ホットキー、ログイン時の起動。
        // TODO(step 3): 設定の監視、バックアップ、終了シグナル。
    });
}

fn initialize(cx: &mut App, settings: settings::Settings, os: Box<dyn hooks::OsHooks>, show: bool) {
    let (commands, receiver) = gpui_kit::base::async_util::unbounded::<()>();
    gpui_kit::init(cx);
    cx.set_global(settings);
    cx.set_global(draft::DraftState::default());
    cx.set_global(hooks::Hooks(os));
    cx.set_global(Commands(commands.clone()));
    cx.spawn(async move |cx| {
        while receiver.recv().await.is_ok() {
            cx.update(draft::toggle);
        }
    })
    .detach();
    if show {
        let _ = commands.send_blocking(());
    }
}
