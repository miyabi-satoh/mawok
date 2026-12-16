//! デバイス設定と保存先のファイルを読み、変更を保存する。
use std::path::PathBuf;

use gpui_kit::{App, Global};
use mawok_core::{
    config::{self, Config},
    device::{self, Device},
    draft_keys::Platform,
    launch,
    settings_files::{self, Unreachable},
};

use crate::paths::Paths;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigProblem {
    Unavailable(Unreachable),
    Unreadable(Vec<String>),
}

#[derive(Default)]
pub struct Problems {
    pub config: Option<ConfigProblem>,
    pub hotkey: bool,
    pub autostart: bool,
}

pub struct Settings {
    pub config: Config,
    pub problems: Problems,
    pub first_launch: bool,
    pub device: Device,
    pub device_path: PathBuf,
    pub directory: PathBuf,
}

impl Global for Settings {}

impl Settings {
    pub fn load(paths: &Paths) -> Self {
        let device_path = paths.local_data.join(device::FILE_NAME);
        let missing = !device_path.exists();
        let mut device = device::load_or_recover(&device_path);
        let made = device::ensure_id(&mut device).unwrap_or_else(|error| {
            log::warn!("couldn't make the device id: {error}");
            false
        });
        let saved = !made || device::save(&device_path, &device).is_ok();
        let bookmarks = device
            .settings_dir
            .clone()
            .zip(device.settings_dir_bookmark.as_mut())
            .into_iter()
            .chain(
                device
                    .granted_folders
                    .iter_mut()
                    .map(|folder| (folder.path.clone(), &mut folder.bookmark)),
            );
        let mut renewed = false;
        for (path, bookmark) in bookmarks {
            match mawok_core::folder_access::restore(bookmark) {
                Ok(Some(next)) => {
                    *bookmark = next;
                    renewed = true;
                }
                Ok(None) => {}
                Err(error) => log::warn!("couldn't restore access to {}: {error}", path.display()),
            }
        }
        if renewed && let Err(error) = device::save(&device_path, &device) {
            log::warn!("couldn't save the renewed bookmarks: {error}");
        }
        let directory = device
            .settings_dir
            .clone()
            .unwrap_or_else(|| paths.config.clone());
        let unavailable =
            settings_files::unavailable_place(&directory, device.settings_dir.is_some());
        let loaded =
            settings_files::load_config(&directory, &os_name(), &device, &Config::default());
        let problem = unavailable.map(ConfigProblem::Unavailable).or_else(|| {
            (!loaded.unreadable.is_empty()).then_some(ConfigProblem::Unreadable(loaded.unreadable))
        });
        Self {
            config: loaded.config,
            problems: Problems {
                config: problem,
                ..Default::default()
            },
            first_launch: launch::is_first_launch(missing, saved),
            device,
            device_path,
            directory,
        }
    }
}

fn os_name() -> String {
    config::choice_name(&Platform::current())
}

pub fn update(cx: &mut App, change: impl FnOnce(&mut Config)) -> Result<(), String> {
    let state = cx.global_mut::<Settings>();
    let mut next = state.config.clone();
    change(&mut next);
    let autostart = (next.autostart != config::DEFAULT_AUTOSTART).then_some(next.autostart);
    if state.device.autostart != autostart {
        let mut device = state.device.clone();
        device.autostart = autostart;
        device::save(&state.device_path, &device).map_err(|error| error.to_string())?;
        state.device = device;
    }
    let before = config::file_entries(&state.config);
    let after = config::file_entries(&next);
    if matches!(state.problems.config, Some(ConfigProblem::Unavailable(_))) {
        if before != after {
            return Err(mawok_core::error_codes::SETTINGS_FOLDER_UNAVAILABLE.into());
        }
    } else {
        settings_files::write(
            &state.directory,
            &os_name(),
            config::key::IN_FILES,
            settings_files::Scope::Changed(&before),
            &after,
        )?;
    }
    state.config = next;
    if let Some(window) = cx.global::<crate::draft::DraftState>().window {
        let _ = window.update(cx, |_, window, cx| crate::draft::apply_theme(window, cx));
    }
    crate::tray::refresh(cx);
    Ok(())
}
