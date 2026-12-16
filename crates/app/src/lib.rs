//! GPUI 版のアプリで使う OS に依らない部品。

pub mod draft;
pub mod hooks;
pub mod keys;
pub mod paths;
pub mod settings;
pub mod tray_model;

#[cfg(test)]
mod ui_tests;

use gpui_kit::*;

pub fn run() {
    let identifier = mawok_core::profile::scoped("com.amiiby.mawok");
    let Some(paths) = paths::Paths::resolve(&identifier) else {
        eprintln!("couldn't resolve application directories");
        return;
    };
    if std::fs::create_dir_all(&paths.logs).is_ok()
        && let Ok(file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(paths.logs.join("Mawok.log"))
    {
        let _ = simplelog::WriteLogger::init(
            log::LevelFilter::Info,
            simplelog::Config::default(),
            file,
        );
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
    let (commands, receiver) = gpui_kit::base::async_util::unbounded::<()>();
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        cx.set_quit_mode(QuitMode::Explicit);
        #[cfg(target_os = "macos")]
        cx.set_activation_policy(ActivationPolicy::Accessory);
        cx.set_global(settings);
        cx.set_global(draft::DraftState::default());
        cx.set_global(hooks::Hooks(Box::new(hooks::RealOs::default())));
        cx.spawn(async move |cx| {
            while receiver.recv().await.is_ok() {
                cx.update(draft::toggle);
            }
        })
        .detach();
        // TODO(step 2): 多重起動、トレイ、ホットキー、ログイン時の起動。
        // TODO(step 3): 設定の監視、バックアップ、終了シグナル。
        if show {
            let _ = commands.send_blocking(());
        }
    });
}
