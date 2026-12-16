//! src/lib/guidance.ts と対応する。Tauri 版がある間は両方を一緒に変更する。
//! テキストウィンドウの入力欄に出す案内を作る。

use super::keys::format_keys;
use crate::{
    draft_keys::{DraftKeys, Platform},
    i18n::Lang,
    messages::Msg,
};

/// 下書きの入力欄に出す案内の文。設定が None なら既定の案内を、今の表示言語とキーで作る。
/// コピー・設定のキーやホットキーを外していたら、そのキーを書かない文にする。
/// ホットキーを登録できていなければ、呼び出せると書かずに、登録できないことを書く。ほかに気づく手がかりがトレイの ⚠ だけで、Windows 11 ではトレイのアイコンが既定で隠れているため。
/// 自分で書いた文（空文字を含む）は、キーを差し込まずにそのまま返す。空文字は案内を出さないという意味。
pub fn draft_guidance(
    setting: Option<&str>,
    hotkey: &str,
    keys: &DraftKeys,
    platform: Platform,
    hotkey_unavailable: bool,
    lang: Lang,
) -> String {
    if let Some(setting) = setting {
        return setting.into();
    }
    let write = if keys.copy.is_empty() {
        Msg::DraftGuidanceWriteNoCopy.text(lang).into()
    } else {
        Msg::DraftGuidanceWrite.fmt(lang, &[("copy", &format_keys(&keys.copy, platform))])
    };
    let summon = if hotkey.is_empty() {
        String::new()
    } else {
        let msg = if hotkey_unavailable {
            Msg::DraftGuidanceHotkeyUnavailable
        } else {
            Msg::DraftGuidanceSummon
        };
        msg.fmt(lang, &[("hotkey", &format_keys(hotkey, platform))])
    };
    let change = if keys.settings.is_empty() {
        Msg::DraftGuidanceChangeNoSettings.text(lang).into()
    } else {
        Msg::DraftGuidanceChange.fmt(
            lang,
            &[("settings", &format_keys(&keys.settings, platform))],
        )
    };
    [write, summon, change]
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// 案内に書くホットキー。デスクトップで割り当てるときは、portal で付いて読めたキーだけを書く。
/// キー設定から呼ぶ形では、どのキーかを Mawok は知らない。
pub fn guidance_hotkey<'a>(
    hotkey: &'a str,
    hotkey_by_desktop: bool,
    desktop_hotkey_keys: Option<&'a str>,
) -> &'a str {
    if hotkey_by_desktop {
        desktop_hotkey_keys.unwrap_or("")
    } else {
        hotkey
    }
}

/// 設定の今のキー・ホットキー・OS で作る、入力欄の案内の文。設定画面で打っている途中の値を渡せるよう、案内の設定は分けている。
#[allow(clippy::too_many_arguments)]
pub fn view_guidance(
    setting: Option<&str>,
    hotkey: &str,
    hotkey_by_desktop: bool,
    desktop_hotkey_keys: Option<&str>,
    keys: &DraftKeys,
    platform: Platform,
    hotkey_unavailable: bool,
    lang: Lang,
) -> String {
    draft_guidance(
        setting,
        guidance_hotkey(hotkey, hotkey_by_desktop, desktop_hotkey_keys),
        keys,
        platform,
        hotkey_unavailable,
        lang,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const HOTKEY: &str = "CommandOrControl+Shift+Space";
    #[test]
    fn builds_default_guidance_with_current_keys() {
        assert_eq!(draft_guidance(None,HOTKEY,&DraftKeys::default(),Platform::MacOs,false,Lang::Ja),"ここに書いて ⌘Enter を押すと、コピーして閉じます。\n⇧⌘Space でいつでも呼び出せます。\nこの案内は設定 (⌘,) で変えたり消したりできます。");
    }

    #[test]
    fn separates_english_sentences_and_uses_windows_keys() {
        assert_eq!(draft_guidance(None,HOTKEY,&DraftKeys::default(),Platform::Windows,false,Lang::En),"Write here and press Ctrl+Enter to copy it and close.\nBring this back anytime with Ctrl+Shift+Space.\nChange or remove this hint in Settings (Ctrl+,).");
    }

    #[test]
    fn omits_unassigned_keys() {
        let mut k = DraftKeys::default();
        k.copy.clear();
        assert_eq!(draft_guidance(None,HOTKEY,&k,Platform::MacOs,false,Lang::Ja),"ここに書いて「コピー」を押すと、コピーして閉じます。\n⇧⌘Space でいつでも呼び出せます。\nこの案内は設定 (⌘,) で変えたり消したりできます。");
        k = DraftKeys::default();
        k.settings.clear();
        assert_eq!(draft_guidance(None,HOTKEY,&k,Platform::MacOs,false,Lang::Ja),"ここに書いて ⌘Enter を押すと、コピーして閉じます。\n⇧⌘Space でいつでも呼び出せます。\nこの案内は設定で変えたり消したりできます。");
        k.copy.clear();
        assert_eq!(draft_guidance(None,"",&k,Platform::MacOs,false,Lang::Ja),"ここに書いて「コピー」を押すと、コピーして閉じます。\nこの案内は設定で変えたり消したりできます。");
    }

    #[test]
    fn describes_unavailable_hotkey() {
        assert_eq!(draft_guidance(None,HOTKEY,&DraftKeys::default(),Platform::MacOs,true,Lang::Ja),"ここに書いて ⌘Enter を押すと、コピーして閉じます。\nホットキー (⇧⌘Space) を登録できません。設定の「キー操作」で別のキーにします。\nこの案内は設定 (⌘,) で変えたり消したりできます。");
    }

    #[test]
    fn preserves_custom_guidance_including_empty() {
        for text in ["自分用のメモ {copy}", ""] {
            assert_eq!(
                draft_guidance(
                    Some(text),
                    HOTKEY,
                    &DraftKeys::default(),
                    Platform::MacOs,
                    false,
                    Lang::En
                ),
                text
            );
        }
    }

    #[test]
    fn view_uses_keys_platform_and_hotkey_status() {
        let keys = DraftKeys::default();
        assert_eq!(
            view_guidance(
                None,
                HOTKEY,
                false,
                None,
                &keys,
                Platform::Windows,
                true,
                Lang::En
            ),
            draft_guidance(None, HOTKEY, &keys, Platform::Windows, true, Lang::En)
        );
    }

    #[test]
    fn view_uses_desktop_assigned_hotkey() {
        let keys = DraftKeys::default();
        assert_eq!(
            view_guidance(
                None,
                HOTKEY,
                true,
                Some("Ctrl+Alt+M"),
                &keys,
                Platform::MacOs,
                false,
                Lang::Ja
            ),
            draft_guidance(None, "Ctrl+Alt+M", &keys, Platform::MacOs, false, Lang::Ja)
        );
    }

    #[test]
    fn view_preserves_custom_guidance() {
        assert_eq!(
            view_guidance(
                Some("メモ"),
                HOTKEY,
                false,
                None,
                &DraftKeys::default(),
                Platform::MacOs,
                false,
                Lang::En
            ),
            "メモ"
        );
    }
}
