//! テキストウィンドウの入力欄に出す案内を作る。

use super::keys::format_keys;
use crate::{
    draft_keys::{DraftKeys, Platform},
    i18n::Lang,
    messages::Msg,
};

/// テキストウィンドウの入力欄に出す案内の文。設定が None なら既定の案内を、今の表示言語とキーで作る。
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
    fn default_guidance_uses_the_hotkey_unless_the_desktop_assigns_it() {
        assert_eq!(guidance_hotkey(HOTKEY, false, None), HOTKEY);
        assert_eq!(guidance_hotkey(HOTKEY, false, Some("Ctrl+Alt+M")), HOTKEY);
    }

    #[test]
    fn default_guidance_uses_the_readable_desktop_hotkey() {
        assert_eq!(
            guidance_hotkey(HOTKEY, true, Some("Ctrl+Alt+M")),
            "Ctrl+Alt+M"
        );
        assert_eq!(guidance_hotkey(HOTKEY, true, None), "");
    }
}
