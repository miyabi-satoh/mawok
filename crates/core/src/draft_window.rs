//! テキストウィンドウの出し入れの判断（窓の枠組みに触れない分）。出すときに入力欄を空から始めるか、
//! フォーカスが外れたときに隠すか

use std::time::Duration;

/// 出すときに入力欄を空から始めるか。`hidden_at` は隠した時刻、`now` は今（どちらもミリ秒）。
/// 設定のために隠したときは時刻を残さないので、設定を開いている間・閉じた後の出し直しでは空にしない。
/// 設定を見ている間も、書きかけから離れたわけではないため。時計が戻っていれば、たっていないとみる
pub fn should_clear_on_show(
    capture_return_target: bool,
    visible: bool,
    hidden_at: Option<u64>,
    clear_after: Option<Duration>,
    now: u64,
) -> bool {
    capture_return_target
        && !visible
        && hidden_at
            .zip(clear_after)
            .is_some_and(|(at, after)| now.saturating_sub(at) >= after.as_millis() as u64)
}

/// フォーカスが外れた後に、下書きを隠すかを決める材料
#[derive(Debug, Clone, Copy)]
pub struct BlurCheck {
    /// 設定のテキストウィンドウの「ほかのアプリに移ったら非表示にする」
    pub enabled: bool,
    pub visible: bool,
    /// 出してから一度でもフォーカスが入ったか。Windows で前面に出せなかったとき（前面の制限）など、
    /// 一度も入っていないのに外れた知らせが届いても、ユーザーがほかへ移ったわけではない
    pub focused_since_shown: bool,
    /// 待つ間にフォーカスが戻っていないか
    pub focused: bool,
    /// 設定ウィンドウにフォーカスが移ったか
    pub settings_focused: bool,
    /// 設定ウィンドウを作っている最中か
    pub settings_opening: bool,
    /// 「開く」「保存」のファイルの窓を出しているか
    pub file_dialog_open: bool,
    /// アプリのタイトルバーで窓を動かしている途中か。デスクトップが窓を動かす間はフォーカスを外すことがある（GNOME の Wayland）
    pub moving_window: bool,
}

/// 出ていて、フォーカスが外れたままで、それが設定ウィンドウやファイルの窓、窓の移動のためではない
pub fn left_for_elsewhere(check: BlurCheck) -> bool {
    check.visible
        && !check.focused
        && !check.settings_focused
        && !check.settings_opening
        && !check.file_dialog_open
        && !check.moving_window
}

/// 隠すのは、出ていて、一度フォーカスが入った後に外れたままで、それが設定ウィンドウやファイルの窓、窓の移動のためではないときだけ
pub fn should_hide_on_blur(check: BlurCheck) -> bool {
    check.enabled && check.focused_since_shown && left_for_elsewhere(check)
}

/// 隠さない設定で、ほかへ移ったか。自分のほかの窓へ移ったかどうかは見ない（呼ぶ側が確かめる）
pub fn kept_while_elsewhere(check: BlurCheck) -> bool {
    !check.enabled && left_for_elsewhere(check)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 隠す条件がそろった状態。各テストで1つずつ崩す
    fn blurred() -> BlurCheck {
        BlurCheck {
            enabled: true,
            visible: true,
            focused_since_shown: true,
            focused: false,
            settings_focused: false,
            settings_opening: false,
            file_dialog_open: false,
            moving_window: false,
        }
    }

    #[test]
    fn hides_when_focus_moved_to_another_app() {
        assert!(should_hide_on_blur(blurred()));
    }

    #[test]
    fn keeps_draft_when_setting_is_off() {
        assert!(!should_hide_on_blur(BlurCheck {
            enabled: false,
            ..blurred()
        }));
    }

    #[test]
    fn does_nothing_when_already_hidden() {
        // 隠す操作そのものが、フォーカスが外れた知らせを起こす
        assert!(!should_hide_on_blur(BlurCheck {
            visible: false,
            ..blurred()
        }));
    }

    #[test]
    fn keeps_draft_that_never_got_focus() {
        // Windows で前面に出せなかったとき（初めての起動やホットキーで出した直後など）は、ユーザーがほかへ移ったわけではない
        assert!(!should_hide_on_blur(BlurCheck {
            focused_since_shown: false,
            ..blurred()
        }));
    }

    #[test]
    fn keeps_draft_when_focus_came_back_while_waiting() {
        // ウィンドウの中のクリックで、知らせが外れて戻ることがある
        assert!(!should_hide_on_blur(BlurCheck {
            focused: true,
            ..blurred()
        }));
    }

    #[test]
    fn keeps_draft_for_settings_window() {
        assert!(!should_hide_on_blur(BlurCheck {
            settings_focused: true,
            ..blurred()
        }));
        assert!(!should_hide_on_blur(BlurCheck {
            settings_opening: true,
            ..blurred()
        }));
    }

    #[test]
    fn keeps_draft_while_the_file_dialog_is_open() {
        assert!(!should_hide_on_blur(BlurCheck {
            file_dialog_open: true,
            ..blurred()
        }));
    }

    #[test]
    fn keeps_draft_while_moving_the_window_by_the_title_bar() {
        assert!(!should_hide_on_blur(BlurCheck {
            moving_window: true,
            ..blurred()
        }));
    }

    #[test]
    fn counts_a_kept_draft_as_elsewhere_only_when_the_setting_is_off_and_focus_moved_away() {
        let kept = BlurCheck {
            enabled: false,
            ..blurred()
        };
        assert!(kept_while_elsewhere(kept));
        // 一度もフォーカスが入っていなくても、ほかへ移ったとみる
        assert!(kept_while_elsewhere(BlurCheck {
            focused_since_shown: false,
            ..kept
        }));
        assert!(!kept_while_elsewhere(blurred()));
        for check in [
            BlurCheck {
                visible: false,
                ..kept
            },
            BlurCheck {
                focused: true,
                ..kept
            },
            BlurCheck {
                settings_focused: true,
                ..kept
            },
            BlurCheck {
                settings_opening: true,
                ..kept
            },
            BlurCheck {
                file_dialog_open: true,
                ..kept
            },
            BlurCheck {
                moving_window: true,
                ..kept
            },
        ] {
            assert!(!kept_while_elsewhere(check));
        }
    }

    #[test]
    fn clears_on_show_only_when_shown_by_the_user_after_the_set_time() {
        let minute = Some(Duration::from_secs(60));
        assert!(should_clear_on_show(
            true,
            false,
            Some(1_000),
            minute,
            61_000
        ));
        assert!(!should_clear_on_show(
            true,
            false,
            Some(1_000),
            minute,
            60_999
        ));
        // 設定を閉じた後の出し直し
        assert!(!should_clear_on_show(
            false,
            false,
            Some(1_000),
            minute,
            61_000
        ));
        // 出ている
        assert!(!should_clear_on_show(
            true,
            true,
            Some(1_000),
            minute,
            61_000
        ));
        // 設定のために隠した（時刻を残さない）
        assert!(!should_clear_on_show(true, false, None, minute, 61_000));
        // 空にしない設定
        assert!(!should_clear_on_show(
            true,
            false,
            Some(1_000),
            None,
            61_000
        ));
        // 時計が戻った
        assert!(!should_clear_on_show(
            true,
            false,
            Some(61_000),
            minute,
            1_000
        ));
    }
}
