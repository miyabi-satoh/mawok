//! GPUI のキー入力を、設定で使うキーの表現に変える。
use gpui_kit::{Context, KeyDownEvent, Subscription, Window};
use mawok_core::ui::keys::KeyEvent;

/// この窓で押したキーを、入力欄などに割り当てた操作より先に画面で受ける
pub fn intercept<T: 'static>(
    window: &Window,
    cx: &mut Context<T>,
    key_down: impl Fn(&mut T, &KeyDownEvent, &mut Window, &mut Context<T>) + 'static,
) -> Subscription {
    let handle = window.window_handle();
    let view = cx.entity().downgrade();
    cx.intercept_keystrokes(move |event, window, cx| {
        if window.window_handle() != handle {
            return;
        }
        let Some(view) = view.upgrade() else {
            return;
        };
        let event = KeyDownEvent {
            keystroke: event.keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        };
        view.update(cx, |view, cx| key_down(view, &event, window, cx));
    })
}

/// OS から位置を取れないときは、US 配列のキー名から位置を推定する。
pub fn fallback_code(key: &str) -> Option<String> {
    let lower = key.to_ascii_lowercase();
    let key = lower.as_str();
    if key.len() == 1 {
        let byte = key.as_bytes()[0];
        if byte.is_ascii_lowercase() {
            return Some(format!("Key{}", (byte as char).to_ascii_uppercase()));
        }
        if byte.is_ascii_digit() {
            return Some(format!("Digit{}", byte as char));
        }
    }
    let code = match key {
        "`" | "~" => "Backquote",
        "\\" | "|" => "Backslash",
        "[" | "{" => "BracketLeft",
        "]" | "}" => "BracketRight",
        "," | "<" => "Comma",
        "=" | "+" => "Equal",
        "-" | "_" => "Minus",
        "." | ">" => "Period",
        "'" | "\"" => "Quote",
        ";" | ":" => "Semicolon",
        "/" | "?" => "Slash",
        " " | "space" => "Space",
        "!" => "Digit1",
        "@" => "Digit2",
        "#" => "Digit3",
        "$" => "Digit4",
        "%" => "Digit5",
        "^" => "Digit6",
        "&" => "Digit7",
        "*" => "Digit8",
        "(" => "Digit9",
        ")" => "Digit0",
        "backspace" => "Backspace",
        "capslock" => "CapsLock",
        "enter" => "Enter",
        "tab" => "Tab",
        "delete" => "Delete",
        "end" => "End",
        "home" => "Home",
        "insert" => "Insert",
        "pagedown" => "PageDown",
        "pageup" => "PageUp",
        "escape" => "Escape",
        "up" | "arrowup" => "ArrowUp",
        "down" | "arrowdown" => "ArrowDown",
        "left" | "arrowleft" => "ArrowLeft",
        "right" | "arrowright" => "ArrowRight",
        _ => {
            if let Some(n) = key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok())
                && (1..=24).contains(&n)
            {
                return Some(format!("F{n}"));
            }
            return None;
        }
    };
    Some(code.into())
}

/// GPUI のキーの名前を、画面のルール（crates/core/src/ui/keys.rs）が見る名前にする
fn key_name(key: &str) -> String {
    let name = match key.to_ascii_lowercase().as_str() {
        "escape" => "Escape",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "enter" => "Enter",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "delete" => "Delete",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "space" => " ",
        _ => return key.to_string(),
    };
    name.into()
}

/// 押したキー。OS が知らせたキーの位置を使う。
/// macOS と Windows では、位置は読むと消えるので（platform の `physical_code`）、1回の打鍵に1回だけ呼ぶ
/// GPUI は、Shift で打つ数字や記号のキーから Shift を外して渡すので、Shift は OS が知らせたものも見る
pub fn pressed(event: &KeyDownEvent, composing: bool, window: &Window) -> KeyEvent {
    let shift = event.keystroke.modifiers.shift || crate::platform::shift_pressed(window);
    let code = crate::platform::physical_code(&event.keystroke, shift);
    KeyEvent {
        shift,
        ..from_gpui(event, code, composing)
    }
}

pub fn from_gpui(event: &KeyDownEvent, physical_code: Option<&str>, composing: bool) -> KeyEvent {
    let key = &event.keystroke.key;
    let modifiers = event.keystroke.modifiers;
    KeyEvent {
        key: key_name(key),
        code: physical_code
            .map(str::to_owned)
            .or_else(|| fallback_code(key))
            .unwrap_or_default(),
        meta: modifiers.platform,
        ctrl: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        composing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn us_配列の文字と特殊キーを位置に変える() {
        for (key, expected) in [
            ("a", "KeyA"),
            ("Z", "KeyZ"),
            ("!", "Digit1"),
            ("+", "Equal"),
            ("enter", "Enter"),
            ("left", "ArrowLeft"),
            ("f24", "F24"),
        ] {
            assert_eq!(fallback_code(key).as_deref(), Some(expected));
        }
        assert_eq!(fallback_code("f25"), None);
        assert_eq!(fallback_code("あ"), None);
    }
}
