//! Wayland のホットキーを portal に登録し、GPUI のスレッドへ通知する。
use crate::Command;
use gpui_kit::base::async_util::Sender;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, Ordering},
};

struct State {
    portal: Arc<mawok_core::portal_hotkey::PortalHotkey>,
    runtime: tokio::runtime::Handle,
}

static STATE: OnceLock<State> = OnceLock::new();

pub fn desktop_hotkey() -> Option<crate::hooks::DesktopHotkey> {
    let state = STATE.get()?;
    let trigger = state.portal.trigger.lock().unwrap().clone()?;
    Some(crate::hooks::DesktopHotkey {
        keys: mawok_core::portal_hotkey::accelerator_from_trigger(&trigger),
        trigger,
        configurable: state.portal.configurable.load(Ordering::Relaxed),
    })
}

pub fn configure() {
    if let Some(state) = STATE.get() {
        let portal = state.portal.clone();
        state.runtime.spawn(async move {
            if let Err(error) = mawok_core::portal_hotkey::configure(&portal).await {
                log::warn!("couldn't configure the desktop hotkey: {error}");
            }
        });
    }
}

pub fn start(
    identifier: String,
    description: String,
    hotkey: String,
    show_after: bool,
    commands: Sender<Command>,
) {
    std::thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                log::warn!("couldn't start portal runtime: {error}");
                if show_after {
                    let _ = commands.send_blocking(Command::Show);
                }
                return;
            }
        };
        runtime.block_on(async move {
            let shown = Arc::new(AtomicBool::new(!show_after));
            let show_once = |shown: &AtomicBool, commands: &Sender<Command>| {
                if !shown.swap(true, Ordering::Relaxed) {
                    let _ = commands.send_blocking(Command::Show);
                }
            };
            if show_after {
                let (shown, commands) = (shown.clone(), commands.clone());
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                    show_once(&shown, &commands);
                });
            }
            let portal = Arc::new(mawok_core::portal_hotkey::PortalHotkey::default());
            let _ = STATE.set(State {
                portal: portal.clone(),
                runtime: tokio::runtime::Handle::current(),
            });
            let changed_portal = portal.clone();
            let sender = commands.clone();
            let changed_commands = commands.clone();
            let result = mawok_core::portal_hotkey::start(
                &portal,
                &identifier,
                &description,
                &hotkey,
                move |token| {
                    // FIX: 受け取った activation token は使えない。gpui-fast-linux は、起動時の環境変数のトークンしか窓に渡さず、
                    // 実行中に受けたトークンを渡す口がない。窓を毎回作成し直すので、トークンがなくてもフォーカスが入る
                    // （GNOME と Hyprland で確認。knowledge の gpui-migration.md「試作で決まった作り」）
                    if token.is_some() {
                        log::info!("received an activation token");
                    }
                    log::info!("hotkey pressed");
                    let _ = sender.send_blocking(Command::Toggle);
                },
                move || {
                    let portal = changed_portal.clone();
                    let commands = changed_commands.clone();
                    tokio::spawn(async move {
                        if let Err(error) = mawok_core::portal_hotkey::refresh(&portal).await {
                            log::warn!("couldn't read the desktop hotkey: {error}");
                        }
                        let _ = commands.send_blocking(Command::DesktopHotkeyChanged);
                    });
                },
            )
            .await;
            match result {
                Ok(()) => {
                    log::info!("hotkey registered with the desktop portal");
                    let _ = commands.send_blocking(Command::DesktopHotkeyChanged);
                }
                Err(error) => log::info!("hotkey not registered with the desktop portal: {error}"),
            }
            show_once(&shown, &commands);
            std::future::pending::<()>().await;
        });
    });
}
