//! 起動したときの判断。引数で頼まれたことと、初めての起動として出すか、ログイン項目の扱い

/// テキストウィンドウを出す・隠す引数。ホットキーを押したのと同じ動きにする
pub const TOGGLE_ARG: &str = "--toggle";

/// 引数に `--toggle` があるか
pub fn toggle_requested(args: &[String]) -> bool {
    args.iter().any(|arg| arg == TOGGLE_ARG)
}

/// 初めての起動としてテキストウィンドウを出すか。このデバイスの設定のファイルがなかったうえで、作れたときだけ。
/// 作れなかったら、次の起動でもファイルがなく、起動のたびに出てしまうため。設定の置き場は見ない。
/// ほかのデバイスと同期した置き場を選んでいても、このデバイスで初めて起動したなら、使い方を伝えるため
pub fn is_first_launch(device_missing: bool, device_saved: bool) -> bool {
    device_missing && device_saved
}

/// 起動したときに、ログイン項目をどうするか
#[derive(Debug, PartialEq)]
pub enum AutostartAtLaunch {
    Register,
    Unregister,
    /// OS の側で切られていたので、設定もオフとして扱う
    TurnOffSetting,
    /// OS の側で入れられていたので、設定もオンとして扱う
    TurnOnSetting,
    /// 登録が有効なまま残っている。登録先が今の実行ファイルでなければ登録し直す（`autostart_is_current`）
    Refresh,
    Nothing,
}

/// 起動したときのログイン項目の扱いを、設定（configured）と OS の登録（registered）から決める。
/// 初めての起動では設定のとおりに登録し、前に使っていたときの登録が残っていれば外す。2回目からは、設定を OS の状態にそろえる。
/// タスクマネージャーやシステム設定で切り替えたのを、起動のたびに元へ戻さないため（利用者が OS で選んだ状態を尊重する）。
/// どちらもオンなら、登録先を今の実行ファイルにそろえる
pub fn autostart_at_launch(
    configured: bool,
    registered: bool,
    first_launch: bool,
) -> AutostartAtLaunch {
    match (configured, registered) {
        (true, false) if first_launch => AutostartAtLaunch::Register,
        (true, false) => AutostartAtLaunch::TurnOffSetting,
        (false, true) if first_launch => AutostartAtLaunch::Unregister,
        (false, true) => AutostartAtLaunch::TurnOnSetting,
        (true, true) => AutostartAtLaunch::Refresh,
        (false, false) => AutostartAtLaunch::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_is_requested_only_by_its_own_argument() {
        let args =
            |list: &[&str]| -> Vec<String> { list.iter().map(|arg| arg.to_string()).collect() };
        assert!(toggle_requested(&args(&["mawok", "--toggle"])));
        assert!(!toggle_requested(&args(&["mawok"])));
        assert!(!toggle_requested(&args(&["mawok", "--toggled"])));
    }

    #[test]
    fn shows_draft_only_when_the_device_file_was_created() {
        assert!(is_first_launch(true, true));
        // 2回目以降の起動
        assert!(!is_first_launch(false, true));
        // 作れなかったら、次の起動でもファイルがないので出さない
        assert!(!is_first_launch(true, false));
    }

    #[test]
    fn follows_the_os_after_the_first_launch() {
        use AutostartAtLaunch::*;
        for (configured, registered, first_launch, expected) in [
            (true, false, true, Register),
            (false, true, true, Unregister),
            (true, true, true, Refresh),
            // macOS の既定（オフ）で初めて起動した。利用者がオンにするまで登録しない
            (false, false, true, Nothing),
            // タスクマネージャーやシステム設定で切った
            (true, false, false, TurnOffSetting),
            // タスクマネージャーやシステム設定で入れた
            (false, true, false, TurnOnSetting),
            (true, true, false, Refresh),
            (false, false, false, Nothing),
        ] {
            assert_eq!(
                autostart_at_launch(configured, registered, first_launch),
                expected,
                "{configured} {registered} {first_launch}"
            );
        }
    }
}
