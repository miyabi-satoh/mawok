//! Tauri 版が書いた設定の保存先とデバイスのフォルダーの見本（`tests/fixtures/tauri-settings/`）を読む。
//! GPUI 版に切り替えても、Tauri 版の利用者の設定・履歴・バックアップをそのまま読めることを、ここで確かめる
//! （置き場とファイルの形は docs/config.md）。
//!
//! 見本は、Tauri 版が書くのと同じ関数（settings_files::write・history_store::save・device::save・backup::write）で
//! 作った（`cargo test -p mawok-core --test tauri_settings_fixture -- --ignored` で作り直す）。動いているアプリから取ったものではない。
//! ファイルの形を変えるときは、この見本を作り直さずに残し、新しい形の見本は別のフォルダーに作る。前の版の利用者の
//! ファイルも読める必要があるため。

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use mawok_core::{
    backup,
    config::{self, ClearTextAfter, Config, Language, Snippet, TextWindowDisplay, Theme},
    device::{self, Device},
    draft_keys::{DraftAction, Platform},
    history_store::{self, History, HistoryOp},
    settings_files,
    text::{CharWidths, KatakanaWidth, PunctuationStyle, Replacement, WidthStyle},
};

/// このデバイスの見分け。履歴のファイルの名前になる
const DEVICE_ID: &str = "0123456789abcdef";
/// 同じ保存先を使う、ほかのデバイス
const OTHER_DEVICE_ID: &str = "fedcba9876543210";
/// バックアップを書いた時刻（2026-12-01T00:00:00Z）
const BACKED_UP_AT: u64 = 1_796_083_200;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tauri-settings")
}

/// 設定の保存先（settings.toml・snippets.toml・replacements.toml・history/）
fn settings_dir() -> PathBuf {
    fixture().join("settings")
}

/// デバイスの手元のフォルダー（device.json・backups/）
fn local_dir() -> PathBuf {
    fixture().join("local")
}

const PLATFORMS: [Platform; 3] = [Platform::MacOs, Platform::Windows, Platform::Linux];

/// 見本の設定。どの項目も既定と違う値にし、ホットキーとキー操作は OS ごとに違う値にする
fn expected_config(platform: Platform) -> Config {
    let mut config = Config {
        hotkey: match platform {
            Platform::MacOs => "Alt+Space",
            Platform::Windows => "CommandOrControl+Alt+KeyM",
            Platform::Linux => "Super+KeyM",
        }
        .to_string(),
        // 既定は OS で違うので、どの OS で読んでも置き場に書いた値と同じになるよう決めた値にする
        autostart: false,
        language: Language::Ja,
        theme: Theme::Dark,
        text_window_always_on_top: false,
        hide_text_window_on_blur: false,
        show_text_window_buttons: false,
        text_window_display: TextWindowDisplay::Pointer,
        clear_text_after: ClearTextAfter::Minutes5,
        text_history_size: 500,
        trim_trailing_whitespace: false,
        replacements: vec![
            Replacement {
                from: "よろしく".to_string(),
                to: "よろしくお願いします".to_string(),
                enabled: true,
            },
            Replacement {
                from: "teh".to_string(),
                to: "the".to_string(),
                enabled: false,
            },
        ],
        snippets: vec![
            Snippet {
                name: "署名".to_string(),
                body: "--\nよろしくお願いします\n".to_string(),
                enabled: true,
            },
            Snippet {
                name: String::new(),
                body: "git status".to_string(),
                enabled: false,
            },
        ],
        punctuation_style: PunctuationStyle::Kutouten,
        char_widths: CharWidths {
            alphabet: WidthStyle::Half,
            digit: WidthStyle::Half,
            space: WidthStyle::Full,
            symbol: WidthStyle::Half,
            katakana: KatakanaWidth::Full,
        },
        exclude_from_clipboard_history: false,
        text_font_family: "\"JetBrains Mono\", monospace".to_string(),
        text_font_size: 18,
        text_color_light: "#112233".to_string(),
        text_color_dark: "#ddeeff".to_string(),
        input_guidance: Some("ここに書く".to_string()),
        ..Config::default()
    };
    let keys = &mut config.text_window_keys;
    match platform {
        Platform::MacOs => {
            *keys.get_mut(DraftAction::Copy) = "CommandOrControl+Shift+Enter".to_string();
            *keys.get_mut(DraftAction::Snippets) = String::new();
        }
        Platform::Windows | Platform::Linux => {
            *keys.get_mut(DraftAction::Copy) = "CommandOrControl+Alt+Enter".to_string();
            *keys.get_mut(DraftAction::Settings) = String::new();
            *keys.get_mut(DraftAction::Pin) = "CommandOrControl+KeyP".to_string();
        }
    }
    config
}

/// このデバイスの履歴。覚えた・ピン留めした・1件消した記録を持つ
fn own_history() -> History {
    [
        (
            HistoryOp::Record {
                text: "一つ目".to_string(),
            },
            1_000,
        ),
        (
            HistoryOp::Record {
                text: "消す".to_string(),
            },
            2_000,
        ),
        (
            HistoryOp::Record {
                text: "二つ目\n二行目".to_string(),
            },
            3_000,
        ),
        (
            HistoryOp::Pin {
                text: "一つ目".to_string(),
            },
            4_000,
        ),
        (
            HistoryOp::Delete {
                text: "消す".to_string(),
            },
            5_000,
        ),
    ]
    .iter()
    .fold(History::default(), |history, (op, at)| {
        history.apply(op, *at)
    })
}

/// ほかのデバイスの履歴。このデバイスで消した本文を、消す前の時刻で覚えている
fn other_history() -> History {
    [
        (
            HistoryOp::Record {
                text: "消す".to_string(),
            },
            1_500,
        ),
        (
            HistoryOp::Record {
                text: "ほかのデバイス".to_string(),
            },
            6_000,
        ),
    ]
    .iter()
    .fold(History::default(), |history, (op, at)| {
        history.apply(op, *at)
    })
}

fn expected_device() -> Device {
    Device {
        id: DEVICE_ID.to_string(),
        autostart: Some(false),
        ..Device::default()
    }
}

/// 見本を作り直す。ファイルの形を変えたときだけ流す（`-- --ignored`）
#[test]
#[ignore = "writes the fixture; run only when the file format changes"]
fn writes_the_fixture() {
    let _ = std::fs::remove_dir_all(fixture());
    let settings = settings_dir();
    std::fs::create_dir_all(&settings).unwrap();
    // 3つの OS のデバイスが同じ保存先を同期して、それぞれ自分の OS の欄を書いた形にする
    for platform in PLATFORMS {
        settings_files::write(
            &settings,
            &config::choice_name(&platform),
            config::key::IN_FILES,
            settings_files::Scope::All,
            &config::file_entries(&expected_config(platform)),
        )
        .unwrap();
    }
    history_store::save(
        &history_store::path_in(&settings, DEVICE_ID),
        &own_history(),
    )
    .unwrap();
    history_store::save(
        &history_store::path_in(&settings, OTHER_DEVICE_ID),
        &other_history(),
    )
    .unwrap();
    let local = local_dir();
    std::fs::create_dir_all(&local).unwrap();
    device::save(&local.join(device::FILE_NAME), &expected_device()).unwrap();
    backup::write(
        &backup::dir_in(&local),
        &config::stored_entries(&expected_config(Platform::Linux)),
        SystemTime::UNIX_EPOCH + Duration::from_secs(BACKED_UP_AT),
    )
    .unwrap();
}

#[test]
fn reads_the_settings_of_every_os() {
    let device = device::load(&local_dir().join(device::FILE_NAME)).unwrap();
    for platform in PLATFORMS {
        let loaded = settings_files::load_config(
            &settings_dir(),
            &config::choice_name(&platform),
            &device,
            &Config::default(),
        );
        assert!(loaded.unreadable.is_empty(), "{platform:?}");
        assert_eq!(loaded.config, expected_config(platform), "{platform:?}");
    }
}

#[test]
fn reads_the_device_file() {
    assert_eq!(
        device::load(&local_dir().join(device::FILE_NAME)).unwrap(),
        expected_device()
    );
}

#[test]
fn merges_the_history_of_both_devices() {
    let own = history_store::path_in(&settings_dir(), DEVICE_ID);
    let merged = history_store::merge_others(history_store::load(&own).unwrap(), &own);
    // 消した本文は、ほかのデバイスのファイルから戻らない。ピン留めは残る
    assert_eq!(
        merged.texts(),
        ["一つ目", "二つ目\n二行目", "ほかのデバイス"]
    );
    assert_eq!(merged.pinned_texts(), ["一つ目"]);
}

#[test]
fn reads_the_backup() {
    let dir = backup::dir_in(&local_dir());
    let names = backup::names(&dir).unwrap();
    assert_eq!(names, ["20261201T000000Z.json"]);
    let entries: BTreeMap<_, _> = backup::read(&dir, &names[0]).unwrap();
    let restored = config::from_entries(&entries);
    assert!(restored.skipped.is_empty(), "{:?}", restored.skipped);
    assert_eq!(restored.config, expected_config(Platform::Linux));
}
