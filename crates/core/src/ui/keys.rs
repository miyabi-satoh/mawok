//! キー入力と画面に出すキーの表記を扱う。

use super::font::FontSizeChange;
use crate::{
    draft_keys::{is_supported_code, DraftAction, DraftKeys, Platform},
    error_codes as codes,
    i18n::Lang,
    messages::Msg,
};

/// 画面のキー入力。フレームワークに依らない型で渡す。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyEvent {
    /// 押されたキーの文字。
    pub key: String,
    /// キーボード上のキーの位置。
    pub code: String,
    /// Meta（Cmd・Windows）キーを押しているか。
    pub meta: bool,
    /// Ctrl キーを押しているか。
    pub ctrl: bool,
    /// Alt キーを押しているか。
    pub alt: bool,
    /// Shift キーを押しているか。
    pub shift: bool,
    /// IME が処理したキーか。
    pub composing: bool,
}

/// IME が処理したキーか（変換中の Enter や Esc など）。変換の操作なので、アプリのキーとしては扱わない。
pub fn is_ime_key(event: &KeyEvent) -> bool {
    event.composing
}

/// 修飾キー（Cmd・Ctrl・Alt・Shift）をどれも押していないか。
pub fn has_no_modifiers(event: &KeyEvent) -> bool {
    !event.meta && !event.ctrl && !event.alt && !event.shift
}

/// テキストウィンドウを、コピーせずに隠すキーか（Esc）。うっかり押しても書きかけとクリップボードを失わないよう、コピーする操作とは分ける。IME の変換中の Esc は変換の取り消しなので対象外にする。
pub fn is_dismiss_key(event: &KeyEvent) -> bool {
    event.key == "Escape" && !is_ime_key(event)
}

/// テキストウィンドウの入力欄でタブ文字を入れるキーか（修飾キーの無い Tab）。フォーカスの移動に使わせると、ボタンは Tab の順から外してあるので、戻る先が無く打てなくなる。
pub fn is_tab_key(event: &KeyEvent) -> bool {
    event.key == "Tab" && has_no_modifiers(event) && !is_ime_key(event)
}

/// OS の主な修飾キー（macOS は Cmd、ほかは Ctrl）と、もう一方（macOS は Control、ほかは Super）を押しているか。
fn command_and_other(event: &KeyEvent, platform: Platform) -> (bool, bool) {
    if platform == Platform::MacOs {
        (event.meta, event.ctrl)
    } else {
        (event.ctrl, event.meta)
    }
}

/// 文字の大きさのキー（Cmd（Windows・Linux は Ctrl）と +・=・-・0）か。設定の「キー操作」には出さない。
/// ADR: キーの位置（code）でなく打った文字（key）で見る。JIS 配列の「+」は Shift+; で、位置で見ると刻印どおりに効かないため。Shift の有無は問わず、Alt つきと IME の変換中は受けない。
pub fn font_size_key_for(event: &KeyEvent, platform: Platform) -> Option<FontSizeChange> {
    if event.composing || event.alt {
        return None;
    }
    let (command, other) = command_and_other(event, platform);
    if !command || other {
        return None;
    }
    match event.key.as_str() {
        "+" | "=" => Some(FontSizeChange::Larger),
        "-" => Some(FontSizeChange::Smaller),
        "0" => Some(FontSizeChange::Reset),
        _ => None,
    }
}

/// 文字の大きさのキーの表示（⌘+・Ctrl++ など）。「+」のキーは無いので、修飾キーの表示に打つ文字を足す。
pub fn font_size_key_label(change: FontSizeChange, platform: Platform) -> String {
    let key = match change {
        FontSizeChange::Larger => "+",
        FontSizeChange::Smaller => "-",
        FontSizeChange::Reset => "0",
    };
    format!(
        "{}{}{}",
        if platform == Platform::MacOs {
            "⌘"
        } else {
            "Ctrl"
        },
        if platform == Platform::MacOs { "" } else { "+" },
        key
    )
}

/// 設定画面に並べる順。テキストウィンドウのボタンの並びに合わせる。重なったときの優先の順とは別に持つ。
pub const DRAFT_ACTIONS_IN_SETTINGS: [DraftAction; 11] = [
    DraftAction::HistoryOlder,
    DraftAction::HistoryNewer,
    DraftAction::HistorySearch,
    DraftAction::Delete,
    DraftAction::Pin,
    DraftAction::Snippets,
    DraftAction::Settings,
    DraftAction::New,
    DraftAction::Open,
    DraftAction::Save,
    DraftAction::Copy,
];

/// 押したキーに割り当てた操作。なければ None。IME の変換中は、変換の確定や取り消しを横取りしないよう対象外にする。
pub fn draft_action_for(
    event: &KeyEvent,
    keys: &DraftKeys,
    platform: Platform,
) -> Option<DraftAction> {
    if is_ime_key(event) {
        return None;
    }
    let key = to_draft_key(event, platform)?;
    keys.action_for(&key)
}

/// 押したキーを、テキストウィンドウの操作のキーの書き方にする。ホットキーと同じだが、テンキーの Enter は Enter とする（コピーの Cmd+Enter はテンキーの Enter でも効いていたため）。
pub fn to_draft_key(event: &KeyEvent, platform: Platform) -> Option<String> {
    to_accelerator(event, platform).map(|key| {
        if let Some(prefix) = key.strip_suffix("+NumpadEnter") {
            format!("{prefix}+Enter")
        } else {
            key
        }
    })
}

/// 設定画面に出す操作の名前。
pub fn draft_action_label(action: DraftAction, lang: Lang) -> &'static str {
    let msg = match action {
        DraftAction::Copy => Msg::SettingsKeyCopy,
        DraftAction::Settings => Msg::SettingsKeySettings,
        DraftAction::Snippets => Msg::SettingsKeySnippets,
        DraftAction::HistoryOlder => Msg::SettingsKeyHistoryOlder,
        DraftAction::HistoryNewer => Msg::SettingsKeyHistoryNewer,
        DraftAction::HistorySearch => Msg::SettingsKeyHistorySearch,
        DraftAction::New => Msg::SettingsKeyNew,
        DraftAction::Delete => Msg::SettingsKeyDelete,
        DraftAction::Pin => Msg::SettingsKeyPin,
        DraftAction::Open => Msg::SettingsKeyOpen,
        DraftAction::Save => Msg::SettingsKeySave,
    };
    msg.text(lang)
}

/// ボタンの説明に、割り当てたキーを添える。割り当てがなければ説明だけ。
pub fn key_hint(label: &str, key: &str, platform: Platform, lang: Lang) -> String {
    if key.is_empty() {
        label.into()
    } else {
        Msg::KeyHint.fmt(
            lang,
            &[("label", &label), ("keys", &format_keys(key, platform))],
        )
    }
}

/// キーを割り当てられなかった理由の符号か（draft_keys::Rejection::code）。
pub fn is_key_rejection(code: &str) -> bool {
    [
        codes::KEYS_INVALID,
        codes::KEYS_EDITING,
        codes::KEYS_FONT_SIZE,
        codes::KEYS_HOTKEY,
    ]
    .contains(&code)
        || code.starts_with(codes::KEYS_ACTION_PREFIX)
}

/// キーを割り当てられなかった理由を、画面に出す文にする。符号で判別できない失敗は、起きたことだけを出し、原文はログに残す。
pub fn key_rejection_message(code: &str, key: &str, platform: Platform, lang: Lang) -> String {
    let keys = format_keys(key, platform);
    let msg = match code {
        codes::KEYS_EDITING => Some(Msg::SettingsKeyEditing),
        codes::KEYS_FONT_SIZE => Some(Msg::SettingsKeyFontSize),
        codes::KEYS_HOTKEY => Some(Msg::SettingsKeyUsedByHotkey),
        codes::KEYS_INVALID => Some(Msg::SettingsKeyInvalid),
        _ => None,
    };
    if let Some(msg) = msg {
        return msg.fmt(lang, &[("keys", &keys)]);
    }
    if let Some(name) = code.strip_prefix(codes::KEYS_ACTION_PREFIX) {
        if let Some(action) = DraftAction::ALL
            .into_iter()
            .find(|action| crate::config::choice_name(action) == name)
        {
            return Msg::SettingsKeyUsedByAction.fmt(
                lang,
                &[
                    ("keys", &keys),
                    ("action", &draft_action_label(action, lang)),
                ],
            );
        }
    }
    super::errors::settings_failure(code, lang)
}

/// 設定・ライセンス・使い方のウィンドウを閉じるキーか。OS 標準の Cmd+W（Windows は Ctrl+W）と、このアプリで「閉じる」として定着している Esc の両方で閉じる。ホットキーの記録中の Esc は記録の中止なので、呼ぶ側で分ける。
pub fn is_close_window_key(event: &KeyEvent, platform: Platform) -> bool {
    if event.composing {
        return false;
    }
    if event.key == "Escape" {
        return has_no_modifiers(event);
    }
    if !event.key.eq_ignore_ascii_case("w") || event.alt || event.shift {
        return false;
    }
    let (command, other) = command_and_other(event, platform);
    command && !other
}

/// アプリを終える macOS のキー（Cmd+Q）か。メニューバーのメニューを出していないので、OS からは届かず、窓で受ける。
/// ADR: 設定・使い方・第三者のソフトウェアで受け、テキストウィンドウでは受けない。テキストウィンドウは Mawok を前面のアプリに
/// せずに出し、メニューバーには直前のアプリが残るので、そのアプリを終えるつもりで押すと、常駐が止まってホットキーが効かなくなる
pub fn is_quit_key(event: &KeyEvent, platform: Platform) -> bool {
    if platform != Platform::MacOs || event.alt || event.shift {
        return false;
    }
    let (command, other) = command_and_other(event, platform);
    command && !other && event.key.eq_ignore_ascii_case("q")
}

/// ホットキーの設定の文字列を、画面に並べるキーの表示に分ける。修飾キーはその OS の書き方の順に並べ替える。
pub fn key_labels(accelerator: &str, platform: Platform) -> Vec<String> {
    let order: &[&str] = if platform == Platform::MacOs {
        &["Control", "Alt", "Shift", "CommandOrControl", "Super"]
    } else {
        &["Super", "CommandOrControl", "Control", "Alt", "Shift"]
    };
    let parts: Vec<_> = accelerator.split('+').collect();
    let mut modifiers: Vec<_> = parts
        .iter()
        .copied()
        .filter(|part| order.contains(part))
        .collect();
    modifiers.sort_by_key(|part| order.iter().position(|candidate| candidate == part));
    modifiers.extend(parts.into_iter().filter(|part| !order.contains(part)));
    modifiers
        .into_iter()
        .map(|part| {
            let label = match part {
                "Comma" => ",",
                "Period" => ".",
                "Slash" => "/",
                "Backslash" => "\\",
                "Semicolon" => ";",
                "Quote" => "'",
                "Backquote" => "`",
                "BracketLeft" => "[",
                "BracketRight" => "]",
                "Minus" => "-",
                "Equal" => "=",
                "ArrowUp" => "↑",
                "ArrowDown" => "↓",
                "ArrowLeft" => "←",
                "ArrowRight" => "→",
                "CommandOrControl" if platform == Platform::MacOs => "⌘",
                "CommandOrControl" => "Ctrl",
                "Control" if platform == Platform::MacOs => "⌃",
                "Alt" if platform == Platform::MacOs => "⌥",
                "Shift" if platform == Platform::MacOs => "⇧",
                "Backspace" if platform == Platform::MacOs => "⌫",
                "Super" if platform == Platform::Windows => "Win",
                _ => part,
            };
            let stripped = label
                .strip_prefix("Key")
                .or_else(|| label.strip_prefix("Digit"));
            if let Some(key) = stripped {
                if key.chars().count() == 1 {
                    return key.to_string();
                }
            }
            label.to_string()
        })
        .collect()
}

/// キーの組み合わせを、文の中に書く形にする。macOS は記号を詰めて、Windows・Linux は + でつなぐ。
pub fn format_keys(accelerator: &str, platform: Platform) -> String {
    key_labels(accelerator, platform).join(if platform == Platform::MacOs { "" } else { "+" })
}

fn modifier_code(code: &str) -> bool {
    [
        "MetaLeft",
        "MetaRight",
        "ControlLeft",
        "ControlRight",
        "AltLeft",
        "AltRight",
        "ShiftLeft",
        "ShiftRight",
    ]
    .contains(&code)
}

/// キーの記録に使えないキーか（¥・変換・無変換など）。修飾キーは本体のキーを待つので含めない。押しても何も起きないと、ほかのアプリが使っているのと見分けが付かないので、画面は使えないことを出す。
pub fn is_unsupported_key(event: &KeyEvent) -> bool {
    !is_modifier(event) && !is_supported_code(&event.code)
}

/// 修飾キーだけを押したか。位置が分からないときは、キーの名前で見る
fn is_modifier(event: &KeyEvent) -> bool {
    modifier_code(&event.code)
        || matches!(
            event.key.to_ascii_lowercase().as_str(),
            "shift" | "control" | "alt" | "platform" | "function"
        )
}

/// 押したキーの組み合わせを、ホットキーの設定に書く文字列（例: CommandOrControl+Shift+Space）にする。
pub fn to_accelerator(event: &KeyEvent, platform: Platform) -> Option<String> {
    if modifier_code(&event.code) || !is_supported_code(&event.code) {
        return None;
    }
    let (command, other) = command_and_other(event, platform);
    let mut parts = Vec::new();
    if command {
        parts.push("CommandOrControl");
    }
    if other {
        parts.push(if platform == Platform::MacOs {
            "Control"
        } else {
            "Super"
        });
    }
    if event.alt {
        parts.push("Alt");
    }
    if parts.is_empty() {
        return None;
    }
    if event.shift {
        parts.push("Shift");
    }
    parts.push(&event.code);
    Some(parts.join("+"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(key: &str) -> KeyEvent {
        KeyEvent {
            key: key.into(),
            ..Default::default()
        }
    }

    fn code(code: &str) -> KeyEvent {
        KeyEvent {
            code: code.into(),
            ..Default::default()
        }
    }

    #[test]
    fn font_size_keys_use_typed_character() {
        for (k, c) in [
            ("+", FontSizeChange::Larger),
            ("=", FontSizeChange::Larger),
            ("-", FontSizeChange::Smaller),
            ("0", FontSizeChange::Reset),
        ] {
            for (p, meta, ctrl) in [
                (Platform::MacOs, true, false),
                (Platform::Windows, false, true),
                (Platform::Linux, false, true),
            ] {
                assert_eq!(
                    font_size_key_for(
                        &KeyEvent {
                            meta,
                            ctrl,
                            ..key(k)
                        },
                        p
                    ),
                    Some(c)
                );
            }
        }
    }

    #[test]
    fn font_size_keys_ignore_shift() {
        assert_eq!(
            font_size_key_for(
                &KeyEvent {
                    meta: true,
                    ..key("+")
                },
                Platform::MacOs
            ),
            Some(FontSizeChange::Larger)
        );
        assert_eq!(
            font_size_key_for(
                &KeyEvent {
                    ctrl: true,
                    ..key("=")
                },
                Platform::Windows
            ),
            Some(FontSizeChange::Larger)
        );
    }

    #[test]
    fn font_size_keys_require_platform_command_modifier() {
        for (e, p) in [
            (
                KeyEvent {
                    meta: true,
                    ..key("+")
                },
                Platform::Windows,
            ),
            (
                KeyEvent {
                    ctrl: true,
                    ..key("+")
                },
                Platform::MacOs,
            ),
            (
                KeyEvent {
                    meta: true,
                    ctrl: true,
                    ..key("+")
                },
                Platform::MacOs,
            ),
            (
                KeyEvent {
                    meta: true,
                    ctrl: true,
                    ..key("+")
                },
                Platform::Linux,
            ),
            (key("+"), Platform::MacOs),
        ] {
            assert_eq!(font_size_key_for(&e, p), None);
        }
    }

    #[test]
    fn font_size_keys_reject_alt_and_ime() {
        for e in [
            KeyEvent {
                meta: true,
                alt: true,
                ..key("+")
            },
            KeyEvent {
                meta: true,
                composing: true,
                ..key("+")
            },
        ] {
            assert_eq!(font_size_key_for(&e, Platform::MacOs), None);
        }
        assert_eq!(
            font_size_key_for(
                &KeyEvent {
                    ctrl: true,
                    composing: true,
                    ..key("+")
                },
                Platform::Windows
            ),
            None
        );
    }

    #[test]
    fn font_size_keys_reject_other_characters() {
        for k in ["k", ";"] {
            assert_eq!(
                font_size_key_for(
                    &KeyEvent {
                        meta: true,
                        ..key(k)
                    },
                    Platform::MacOs
                ),
                None
            );
        }
    }

    #[test]
    fn font_size_labels_follow_platform() {
        for (change, p, label) in [
            (FontSizeChange::Larger, Platform::MacOs, "⌘+"),
            (FontSizeChange::Smaller, Platform::MacOs, "⌘-"),
            (FontSizeChange::Reset, Platform::Windows, "Ctrl+0"),
            (FontSizeChange::Larger, Platform::Linux, "Ctrl++"),
        ] {
            assert_eq!(font_size_key_label(change, p), label);
        }
    }

    #[test]
    fn settings_include_each_action_once() {
        for action in DraftAction::ALL {
            assert_eq!(
                DRAFT_ACTIONS_IN_SETTINGS
                    .iter()
                    .filter(|candidate| **candidate == action)
                    .count(),
                1
            );
        }
    }

    #[test]
    fn mac_labels_command_shift_space() {
        assert_eq!(
            key_labels("CommandOrControl+Shift+Space", Platform::MacOs),
            vec!["⇧", "⌘", "Space"]
        );
    }

    #[test]
    fn windows_labels_command_as_ctrl() {
        assert_eq!(
            key_labels("CommandOrControl+Shift+Space", Platform::Windows),
            vec!["Ctrl", "Shift", "Space"]
        );
    }

    #[test]
    fn mac_labels_control_and_alt() {
        assert_eq!(
            key_labels("Control+Alt+Space", Platform::MacOs),
            vec!["⌃", "⌥", "Space"]
        );
    }

    #[test]
    fn windows_labels_super_as_win() {
        assert_eq!(
            key_labels("Super+Alt+Space", Platform::Windows),
            vec!["Win", "Alt", "Space"]
        );
    }

    #[test]
    fn modifiers_follow_platform_order() {
        for (key, p, expected) in [
            (
                "CommandOrControl+Shift+KeyN",
                Platform::MacOs,
                vec!["⇧", "⌘", "N"],
            ),
            (
                "CommandOrControl+Alt+ArrowUp",
                Platform::MacOs,
                vec!["⌥", "⌘", "↑"],
            ),
            (
                "CommandOrControl+Alt+Shift+KeyJ",
                Platform::MacOs,
                vec!["⌥", "⇧", "⌘", "J"],
            ),
            (
                "CommandOrControl+Control+Alt+Shift+KeyK",
                Platform::MacOs,
                vec!["⌃", "⌥", "⇧", "⌘", "K"],
            ),
            (
                "CommandOrControl+Alt+Shift+KeyJ",
                Platform::Windows,
                vec!["Ctrl", "Alt", "Shift", "J"],
            ),
            (
                "CommandOrControl+Super+Alt+Shift+KeyK",
                Platform::Windows,
                vec!["Win", "Ctrl", "Alt", "Shift", "K"],
            ),
            (
                "CommandOrControl+Super+Shift+KeyK",
                Platform::Linux,
                vec!["Super", "Ctrl", "Shift", "K"],
            ),
        ] {
            assert_eq!(key_labels(key, p), expected);
        }
    }

    #[test]
    fn letter_and_digit_labels_drop_prefix() {
        assert_eq!(
            key_labels("CommandOrControl+KeyK", Platform::Windows),
            vec!["Ctrl", "K"]
        );
        assert_eq!(
            key_labels("CommandOrControl+Digit1", Platform::MacOs),
            vec!["⌘", "1"]
        );
    }

    #[test]
    fn symbols_arrows_and_backspace_use_keycap_labels() {
        for (s, p, expected) in [
            ("CommandOrControl+Comma", Platform::MacOs, vec!["⌘", ","]),
            (
                "CommandOrControl+Alt+ArrowUp",
                Platform::Windows,
                vec!["Ctrl", "Alt", "↑"],
            ),
            (
                "CommandOrControl+Shift+Backspace",
                Platform::MacOs,
                vec!["⇧", "⌘", "⌫"],
            ),
            (
                "CommandOrControl+Shift+Backspace",
                Platform::Windows,
                vec!["Ctrl", "Shift", "Backspace"],
            ),
        ] {
            assert_eq!(key_labels(s, p), expected);
        }
    }

    #[test]
    fn accelerator_for_mac_command_shift_k() {
        assert_eq!(
            to_accelerator(
                &KeyEvent {
                    meta: true,
                    shift: true,
                    ..code("KeyK")
                },
                Platform::MacOs
            )
            .as_deref(),
            Some("CommandOrControl+Shift+KeyK")
        );
    }

    #[test]
    fn accelerator_for_windows_ctrl_shift_k() {
        assert_eq!(
            to_accelerator(
                &KeyEvent {
                    ctrl: true,
                    shift: true,
                    ..code("KeyK")
                },
                Platform::Windows
            )
            .as_deref(),
            Some("CommandOrControl+Shift+KeyK")
        );
    }

    #[test]
    fn accelerator_orders_mac_modifiers() {
        assert_eq!(
            to_accelerator(
                &KeyEvent {
                    meta: true,
                    ctrl: true,
                    alt: true,
                    shift: true,
                    ..code("Space")
                },
                Platform::MacOs
            )
            .as_deref(),
            Some("CommandOrControl+Control+Alt+Shift+Space")
        );
    }

    #[test]
    fn accelerator_uses_super_for_windows_key() {
        assert_eq!(
            to_accelerator(
                &KeyEvent {
                    meta: true,
                    alt: true,
                    ..code("KeyD")
                },
                Platform::Windows
            )
            .as_deref(),
            Some("Super+Alt+KeyD")
        );
    }

    #[test]
    fn accelerator_requires_more_than_shift() {
        assert_eq!(to_accelerator(&code("KeyK"), Platform::MacOs), None);
        assert_eq!(
            to_accelerator(
                &KeyEvent {
                    shift: true,
                    ..code("KeyK")
                },
                Platform::MacOs
            ),
            None
        );
    }

    #[test]
    fn accelerator_waits_for_main_key() {
        assert_eq!(
            to_accelerator(
                &KeyEvent {
                    meta: true,
                    ..code("MetaLeft")
                },
                Platform::MacOs
            ),
            None
        );
    }

    #[test]
    fn accelerator_rejects_unsupported_key() {
        assert_eq!(
            to_accelerator(
                &KeyEvent {
                    meta: true,
                    ..code("IntlYen")
                },
                Platform::MacOs
            ),
            None
        );
    }

    #[test]
    fn dismisses_on_escape() {
        assert!(is_dismiss_key(&key("Escape")));
    }

    #[test]
    fn does_not_dismiss_escape_during_composition() {
        assert!(!is_dismiss_key(&KeyEvent {
            composing: true,
            ..key("Escape")
        }));
    }

    #[test]
    fn does_not_dismiss_other_keys() {
        assert!(!is_dismiss_key(&key("Enter")));
    }

    #[test]
    fn recognizes_unsupported_keys_but_not_modifiers() {
        for (s, v) in [
            ("IntlYen", true),
            ("Convert", true),
            ("ShiftLeft", false),
            ("KeyA", false),
        ] {
            assert_eq!(is_unsupported_key(&code(s)), v);
        }
    }

    #[test]
    fn tab_without_modifiers_inserts_tab() {
        assert!(is_tab_key(&key("Tab")));
    }

    #[test]
    fn modified_or_composing_tab_does_not_insert_tab() {
        for e in [
            KeyEvent {
                shift: true,
                ..key("Tab")
            },
            KeyEvent {
                ctrl: true,
                ..key("Tab")
            },
            KeyEvent {
                composing: true,
                ..key("Tab")
            },
        ] {
            assert!(!is_tab_key(&e));
        }
    }

    #[test]
    fn mac_command_enter_copies_but_shift_changes_key() {
        let keys = DraftKeys::default();
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    meta: true,
                    ..code("Enter")
                },
                &keys,
                Platform::MacOs
            ),
            Some(DraftAction::Copy)
        );
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    meta: true,
                    shift: true,
                    ..code("Enter")
                },
                &keys,
                Platform::MacOs
            ),
            None
        );
    }

    #[test]
    fn windows_ctrl_calls_action_but_win_does_not() {
        let keys = DraftKeys::default();
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    ctrl: true,
                    ..code("KeyK")
                },
                &keys,
                Platform::Windows
            ),
            Some(DraftAction::Snippets)
        );
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    meta: true,
                    ..code("KeyK")
                },
                &keys,
                Platform::Windows
            ),
            None
        );
    }

    #[test]
    fn mac_control_differs_from_command() {
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    ctrl: true,
                    ..code("KeyK")
                },
                &DraftKeys::default(),
                Platform::MacOs
            ),
            None
        );
    }

    #[test]
    fn unmodified_and_unassigned_keys_do_not_call_action() {
        let k = DraftKeys::default();
        assert_eq!(draft_action_for(&code("Enter"), &k, Platform::MacOs), None);
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    meta: true,
                    ..code("KeyM")
                },
                &k,
                Platform::MacOs
            ),
            None
        );
    }

    #[test]
    fn changed_key_replaces_original_key() {
        let k = DraftKeys {
            copy: "CommandOrControl+KeyJ".into(),
            snippets: String::new(),
            ..Default::default()
        };
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    meta: true,
                    ..code("KeyJ")
                },
                &k,
                Platform::MacOs
            ),
            Some(DraftAction::Copy)
        );
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    meta: true,
                    ..code("Enter")
                },
                &k,
                Platform::MacOs
            ),
            None
        );
    }

    #[test]
    fn numpad_enter_is_enter() {
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    ctrl: true,
                    ..code("NumpadEnter")
                },
                &DraftKeys::default(),
                Platform::Windows
            ),
            Some(DraftAction::Copy)
        );
    }

    #[test]
    fn removed_assignment_does_not_call_action() {
        let k = DraftKeys {
            settings: String::new(),
            ..Default::default()
        };
        assert_eq!(
            draft_action_for(
                &KeyEvent {
                    meta: true,
                    ..code("Comma")
                },
                &k,
                Platform::MacOs
            ),
            None
        );
    }

    #[test]
    fn composing_does_not_call_action() {
        for (p, e) in [
            (
                Platform::MacOs,
                KeyEvent {
                    meta: true,
                    composing: true,
                    ..code("Enter")
                },
            ),
            (
                Platform::Windows,
                KeyEvent {
                    ctrl: true,
                    composing: true,
                    ..code("Enter")
                },
            ),
        ] {
            assert_eq!(draft_action_for(&e, &DraftKeys::default(), p), None);
        }
    }

    #[test]
    fn hint_includes_key_when_assigned() {
        assert_eq!(
            key_hint(
                "設定を開く",
                "CommandOrControl+Comma",
                Platform::MacOs,
                Lang::En
            ),
            Msg::KeyHint.fmt(Lang::En, &[("label", &"設定を開く"), ("keys", &"⌘,")])
        );
        assert_eq!(
            key_hint("設定を開く", "", Platform::MacOs, Lang::En),
            "設定を開く"
        );
    }

    #[test]
    fn recognizes_only_key_rejection_codes() {
        for (s, v) in [
            ("keys.hotkey", true),
            ("keys.action.snippets", true),
            ("keys.unknown", false),
            ("the shortcut is already registered", false),
        ] {
            assert_eq!(is_key_rejection(s), v);
        }
    }

    #[test]
    fn rejection_messages_name_key_and_conflict() {
        let lang = Lang::En;
        assert_eq!(
            key_rejection_message(
                "keys.action.snippets",
                "CommandOrControl+KeyJ",
                Platform::MacOs,
                lang
            ),
            Msg::SettingsKeyUsedByAction.fmt(
                lang,
                &[
                    ("keys", &"⌘J"),
                    ("action", &Msg::SettingsKeySnippets.text(lang))
                ]
            )
        );
        for (code, key, p, msg, display) in [
            (
                "keys.hotkey",
                "CommandOrControl+Shift+Space",
                Platform::Windows,
                Msg::SettingsKeyUsedByHotkey,
                "Ctrl+Shift+Space",
            ),
            (
                "keys.editing",
                "CommandOrControl+KeyV",
                Platform::MacOs,
                Msg::SettingsKeyEditing,
                "⌘V",
            ),
            (
                "keys.invalid",
                "Alt+KeyV",
                Platform::MacOs,
                Msg::SettingsKeyInvalid,
                "⌥V",
            ),
        ] {
            assert_eq!(
                key_rejection_message(code, key, p, lang),
                msg.fmt(lang, &[("keys", &display)])
            );
        }
    }

    #[test]
    fn unknown_rejection_reports_failure() {
        for s in ["keys.action.unknown", "saving failed"] {
            assert_eq!(
                key_rejection_message(s, "Alt+KeyV", Platform::MacOs, Lang::En),
                Msg::SettingsFailed.text(Lang::En)
            );
        }
    }

    #[test]
    fn escape_closes_window() {
        for p in [Platform::MacOs, Platform::Windows] {
            assert!(is_close_window_key(&key("Escape"), p));
        }
    }

    #[test]
    fn only_command_q_on_mac_quits() {
        let q = KeyEvent {
            meta: true,
            ..key("q")
        };
        assert!(is_quit_key(&q, Platform::MacOs));
        assert!(!is_quit_key(&q, Platform::Windows));
        assert!(!is_quit_key(&key("q"), Platform::MacOs));
        assert!(!is_quit_key(
            &KeyEvent {
                shift: true,
                ..q.clone()
            },
            Platform::MacOs
        ));
        assert!(!is_quit_key(&KeyEvent { ctrl: true, ..q }, Platform::Linux));
    }

    #[test]
    fn modifiers_alone_are_not_unsupported_even_without_a_position() {
        for name in ["shift", "control", "alt", "platform", "function"] {
            assert!(!is_unsupported_key(&key(name)), "{name}");
        }
        assert!(is_unsupported_key(&key("¥")));
    }

    #[test]
    fn mac_command_w_closes_window() {
        assert!(is_close_window_key(
            &KeyEvent {
                meta: true,
                ..key("w")
            },
            Platform::MacOs
        ));
    }

    #[test]
    fn windows_ctrl_w_closes_window() {
        assert!(is_close_window_key(
            &KeyEvent {
                ctrl: true,
                ..key("w")
            },
            Platform::Windows
        ));
    }

    #[test]
    fn uppercase_w_closes_window() {
        assert!(is_close_window_key(
            &KeyEvent {
                meta: true,
                ..key("W")
            },
            Platform::MacOs
        ));
    }

    #[test]
    fn unmodified_w_does_not_close_window() {
        assert!(!is_close_window_key(&key("w"), Platform::MacOs));
    }

    #[test]
    fn other_platform_modifier_does_not_close_window() {
        assert!(!is_close_window_key(
            &KeyEvent {
                ctrl: true,
                ..key("w")
            },
            Platform::MacOs
        ));
        assert!(!is_close_window_key(
            &KeyEvent {
                meta: true,
                ..key("w")
            },
            Platform::Windows
        ));
    }

    #[test]
    fn modified_escape_does_not_close_window() {
        assert!(!is_close_window_key(
            &KeyEvent {
                meta: true,
                ..key("Escape")
            },
            Platform::MacOs
        ));
    }

    #[test]
    fn composing_does_not_close_window() {
        assert!(!is_close_window_key(
            &KeyEvent {
                composing: true,
                ..key("Escape")
            },
            Platform::MacOs
        ));
    }

    #[test]
    fn unrelated_key_does_not_close_window() {
        assert!(!is_close_window_key(&key("Enter"), Platform::MacOs));
    }
}
