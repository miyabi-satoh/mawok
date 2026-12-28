//! 設定の保存先が遅い・応えないときに、画面の操作を待たせないことのテスト（docs/config.md「保存先を待たない」）。
//! 順番の札をテストが持ち、保存先に触れる処理がどれも進まないようにして、応えない保存先の代わりにする。
//! 書いた結果の混ぜ方は mawok_core::history_sync の単体テストで見る
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

use gpui_kit::{Task, TestAppContext, test::TestWindowExt};
use mawok_core::{
    config::{Snippet, Theme},
    history_store, history_sync,
    messages::Msg,
    test_support::TempDir,
};

use super::{
    Calls, advance, click, config, configure, copy, directory, history, lang, on, open_settings,
    open_text_window, press, primary, saved, saved_history, send, setup, text_window, texts,
    toggle,
};
use crate::{
    draft::DraftState,
    settings::{self, Settings},
    storage::{self, Turn},
};

/// 保存先が応えないようにする。戻り値を手放すと、応えるようになる
fn block(cx: &mut TestAppContext) -> Turn {
    // 起動のときの読み込みなど、始まっているものは終わらせておく
    cx.run_until_parked();
    let turn = cx.update(|cx| cx.background_executor().spawn(storage::turn(cx)));
    cx.run_until_parked();
    done(cx, turn)
}

/// 終わっているはずの処理の結果。終わっていなければ、待ち続けずに失敗する
fn done<R: 'static>(cx: &mut TestAppContext, task: Task<R>) -> R {
    assert!(task.is_ready());
    cx.foreground_executor().block_test(task)
}

/// アプリを始める。時刻は、ほかのデバイスの履歴より後にする
fn start(cx: &mut TestAppContext, dir: &TempDir) -> Rc<RefCell<Calls>> {
    let calls = setup(cx, dir);
    calls.borrow_mut().now = 10_000;
    calls
}

fn unblock(cx: &mut TestAppContext, turn: Turn) {
    drop(turn);
    cx.run_until_parked();
}

/// デバイスの手元に控えた、まだ書いていない操作の数
fn kept(dir: &TempDir) -> usize {
    history_sync::load(&dir.join("local").join(history_sync::FILE_NAME))
        .unwrap()
        .len()
}

/// 書いてコピーのキーで隠す
fn copy_and_close(cx: &mut TestAppContext, text: &str) {
    let handle = open_text_window(cx);
    on(cx, handle, |window, cx| {
        window.input(text, cx);
        window.press(&primary("enter"), cx);
    });
}

fn snippet(body: &str) -> Snippet {
    Snippet {
        body: body.into(),
        ..Snippet::default()
    }
}

fn snippet_bodies(cx: &mut TestAppContext) -> Vec<String> {
    config(cx, |c| {
        c.snippets
            .iter()
            .map(|snippet| snippet.body.clone())
            .collect()
    })
}

/// ほかのデバイスの履歴のファイルを置く
fn put_other_device(cx: &mut TestAppContext, entries: &str) {
    let directory = directory(cx);
    let path = history_store::path_in(&directory, "fedcba9876543210");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        path,
        format!(r#"{{"version":1,"entries":[{entries}],"cleared_at":0}}"#),
    )
    .unwrap();
}

/// 保存先を書けなくする（フォルダーの場所にファイルを置く）
fn break_folder(cx: &mut TestAppContext) -> PathBuf {
    let directory = directory(cx);
    std::fs::remove_dir_all(&directory).ok();
    std::fs::write(&directory, "").unwrap();
    directory
}

#[gpui_kit::test]
fn 保存先が応えなくても_コピーして閉じ_応えたら届いた順に保存する(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-copy");
    let calls = start(cx, &dir);
    let turn = block(cx);
    for (count, text) in ["一つ目", "二つ目"].into_iter().enumerate() {
        copy_and_close(cx, text);
        assert!(text_window(cx).is_none());
        assert_eq!(calls.borrow().copies.last().unwrap().0, text);
        assert_eq!(calls.borrow().returns, count + 1);
        assert_eq!(kept(&dir), count + 1);
    }
    assert!(saved_history(cx).is_empty());
    assert_eq!(history(cx), ["一つ目", "二つ目"]);
    // 待っている間に、ほかのデバイスが足した履歴も混ぜる
    put_other_device(cx, r#"{"text":"ほか","at":900}"#);
    unblock(cx, turn);
    assert_eq!(saved_history(cx), ["ほか", "一つ目", "二つ目"]);
    assert_eq!(history(cx), ["ほか", "一つ目", "二つ目"]);
    assert_eq!(kept(&dir), 0);
}

#[gpui_kit::test]
fn 保存先が応えない間の_ピン留めと削除と全消去を_応えてから順に書く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-ops");
    start(cx, &dir);
    for text in ["残す", "消す"] {
        copy(cx, text);
    }
    let turn = block(cx);
    let handle = text_window(cx).unwrap();
    press(cx, handle, &primary("alt-up"));
    click(cx, handle, "draft-delete");
    press(cx, handle, &primary("alt-up"));
    click(cx, handle, "draft-pin");
    press(cx, handle, &primary("alt-down"));
    assert_eq!(history(cx), ["残す"]);
    copy(cx, "全消去の前");
    cx.update(crate::history_file::clear);
    assert_eq!(history(cx), ["残す"]);
    copy(cx, "全消去の後");
    assert_eq!(saved_history(cx), ["残す", "消す"]);
    unblock(cx, turn);
    assert_eq!(saved_history(cx), ["残す", "全消去の後"]);
    assert_eq!(history(cx), ["残す", "全消去の後"]);
    assert!(cx.update(|cx| cx.global::<DraftState>().history.is_pinned("残す")));
}

#[gpui_kit::test]
fn 書けなかった履歴は預かり_次の操作のときに順に書き直す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-retry");
    start(cx, &dir);
    cx.run_until_parked();
    let directory = break_folder(cx);
    copy_and_close(cx, "一つ目");
    assert_eq!(kept(&dir), 1);
    std::fs::remove_file(directory).unwrap();
    copy_and_close(cx, "二つ目");
    assert_eq!(saved_history(cx), ["一つ目", "二つ目"]);
    assert_eq!(kept(&dir), 0);
}

#[gpui_kit::test]
fn 保存先が応えないまま終えても_決めた時間で終わり_次の起動で履歴を書く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-quit");
    let calls = start(cx, &dir);
    let turn = block(cx);
    copy_and_close(cx, "コピーした");
    let handle = open_text_window(cx);
    on(cx, handle, |window, cx| window.input("書きかけ", cx));
    cx.update(crate::draft::keep_unfinished);
    let finishing = cx.update(|cx| cx.spawn(async move |cx| storage::finish_in_time(cx).await));
    cx.run_until_parked();
    advance(cx, storage::QUIT_LIMIT - Duration::from_millis(1));
    assert!(!finishing.is_ready());
    advance(cx, Duration::from_millis(1));
    assert!(finishing.is_ready());
    assert_eq!(kept(&dir), 2);
    assert!(saved_history(cx).is_empty());
    // 終える処理に入ったら、残りを書く間に窓を出し直さない
    on(cx, handle, |window, _| window.remove_window());
    cx.update(|cx| cx.global_mut::<DraftState>().window = None);
    send(cx, crate::Command::Show);
    assert!(text_window(cx).is_none());
    drop(calls);
    // 起動し直す
    start(cx, &dir);
    cx.run_until_parked();
    assert_eq!(saved_history(cx), ["コピーした", "書きかけ"]);
    assert_eq!(history(cx), ["コピーした", "書きかけ"]);
    assert_eq!(kept(&dir), 0);
    // 前の起動で待っていた処理を、フォルダーを消す前に終わらせる
    unblock(cx, turn);
}

#[gpui_kit::test]
fn os_が終えるときも_応えない保存先を待ち続けない(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-storage-ended");
    start(cx, &dir);
    let turn = block(cx);
    let handle = open_text_window(cx);
    on(cx, handle, |window, cx| window.input("書きかけ", cx));
    cx.update(crate::windows::ended_by_os);
    assert_eq!(kept(&dir), 1);
    unblock(cx, turn);
}

#[gpui_kit::test]
fn 終えるときに_まだ書いていない設定と履歴を書く(cx: &mut TestAppContext) {
    let dir = TempDir::new("mawok-storage-finish");
    start(cx, &dir);
    let turn = block(cx);
    // 1つ目は書き始めていて、2つ目は終えるときにだけ書かれる
    configure(cx, |config| config.text_font_size = 21);
    copy_and_close(cx, "一つ目");
    configure(cx, |config| config.theme = Theme::Dark);
    copy_and_close(cx, "二つ目");
    cx.update(crate::windows::quit);
    unblock(cx, turn);
    assert_eq!(saved(&dir).text_font_size, 21);
    assert_eq!(saved(&dir).theme, Theme::Dark);
    assert_eq!(saved_history(cx), ["一つ目", "二つ目"]);
    assert_eq!(kept(&dir), 0);
}

#[gpui_kit::test]
fn 終える処理に入ってから_残りを書くまでに書き終えた分の控えも消す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-finish-late");
    start(cx, &dir);
    let turn = block(cx);
    copy_and_close(cx, "コピーした");
    cx.update(storage::start_quitting);
    unblock(cx, turn);
    let finishing = cx.update(storage::finish);
    cx.run_until_parked();
    done(cx, finishing);
    assert_eq!(saved_history(cx), ["コピーした"]);
    assert_eq!(kept(&dir), 0);
}

#[gpui_kit::test]
fn 設定はすぐに反映し_書いている間の変更と_ほかで変わった分も残す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-settings");
    start(cx, &dir);
    let turn = block(cx);
    configure(cx, |config| config.text_font_size = 21);
    configure(cx, |config| config.theme = Theme::Dark);
    assert_eq!(
        config(cx, |c| (c.text_font_size, c.theme)),
        (21, Theme::Dark)
    );
    assert_ne!(saved(&dir).text_font_size, 21);
    // エディターでの変更の知らせが、書き終える前に届いた
    let directory = directory(cx);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("settings.toml"), "text_history_size = 7\n").unwrap();
    send(cx, crate::Command::SettingsChanged);
    unblock(cx, turn);
    for config in [config(cx, Clone::clone), saved(&dir)] {
        assert_eq!(config.text_font_size, 21);
        assert_eq!(config.theme, Theme::Dark);
        assert_eq!(config.text_history_size, 7);
    }
}

#[gpui_kit::test]
fn 設定を書けなければ_書いてある値とホットキーに戻し_設定画面に出す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-settings-failed");
    let calls = start(cx, &dir);
    let handle = open_settings(cx);
    let turn = block(cx);
    let before = config(cx, Clone::clone);
    let hotkey = "CommandOrControl+Alt+KeyK";
    let failed = Rc::new(Cell::new(false));
    cx.update(|cx| {
        crate::hotkey::change(cx, hotkey).unwrap();
        let failed = failed.clone();
        settings::update_then(
            cx,
            |config| config.text_history_size = 0,
            move |result, _| failed.set(result.is_err()),
        )
        .unwrap();
    });
    copy(cx, "消さない");
    assert!(calls.borrow().registered.contains(hotkey));
    // 設定のファイルだけを読めなくする
    let directory = directory(cx);
    std::fs::create_dir_all(directory.join("settings.toml")).unwrap();
    unblock(cx, turn);
    // 待つ間に変えた分も、書けなかったことが伝わる
    assert!(failed.get());
    assert_eq!(config(cx, Clone::clone), before);
    assert!(!calls.borrow().registered.contains(hotkey));
    assert!(calls.borrow().registered.contains(&before.hotkey));
    let lang = lang(cx);
    assert!(texts(cx, handle).contains(&Msg::SettingsFileNotRead.text(lang).to_owned()));
    // 件数を 0 にできなかったので、履歴は残っている
    assert_eq!(history(cx), ["消さない"]);
}

#[gpui_kit::test]
fn 保存先を替えている間にコピーした分も_替えた先に書く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-move");
    start(cx, &dir);
    copy(cx, "替える前");
    let turn = block(cx);
    let next = dir.join("next");
    let moving = cx.update(|cx| {
        crate::settings_window::actions::set_folder(cx, Some(next.clone()), false, None)
    });
    configure(cx, |config| config.text_font_size = 21);
    copy(cx, "替えている間");
    unblock(cx, turn);
    assert_eq!(done(cx, moving), Ok(()));
    cx.run_until_parked();
    assert_eq!(directory(cx), next);
    assert_eq!(saved_history(cx), ["替える前", "替えている間"]);
    assert_eq!(history(cx), ["替える前", "替えている間"]);
    assert_eq!(saved(&dir).text_font_size, 21);
    assert_eq!(kept(&dir), 0);
}

#[gpui_kit::test]
fn 保存先を替え終える前に終えたら_替える前の保存先に残す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-move-quit");
    start(cx, &dir);
    let turn = block(cx);
    let previous = directory(cx);
    let next = dir.join("next");
    let moving =
        cx.update(|cx| crate::settings_window::actions::set_folder(cx, Some(next), false, None));
    copy_and_close(cx, "替えている間");
    let finishing = cx.update(storage::finish);
    unblock(cx, turn);
    done(cx, finishing);
    assert!(done(cx, moving).is_err());
    // 次の起動で読む保存先と、書いた先が同じ
    assert_eq!(
        cx.update(|cx| cx.global::<Settings>().device.settings_dir.clone()),
        None
    );
    assert_eq!(directory(cx), previous);
    assert_eq!(saved_history(cx), ["替えている間"]);
    assert_eq!(kept(&dir), 0);
}

#[gpui_kit::test]
fn 替えた先の設定を使うときも_替えている間に変えた分を残す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-move-existing");
    start(cx, &dir);
    let next = dir.join("next");
    std::fs::create_dir_all(&next).unwrap();
    std::fs::write(next.join("settings.toml"), "text_font_size = 25\n").unwrap();
    std::fs::write(
        next.join("snippets.toml"),
        "[[snippets]]\nbody = \"there\"\n",
    )
    .unwrap();
    let turn = block(cx);
    let moving = cx.update(|cx| {
        crate::settings_window::actions::set_folder(cx, Some(next.clone()), true, None)
    });
    configure(cx, |config| config.snippets.push(snippet("added")));
    unblock(cx, turn);
    assert_eq!(done(cx, moving), Ok(()));
    assert_eq!(config(cx, |c| c.text_font_size), 25);
    assert_eq!(snippet_bodies(cx), ["there", "added"]);
    let written = std::fs::read_to_string(next.join("snippets.toml")).unwrap();
    assert!(written.contains("there") && written.contains("added"));
}

#[gpui_kit::test]
fn 読めないファイルがあっても_待つ間に変えたほかのファイルの分は書く(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-one-file");
    start(cx, &dir);
    let before = config(cx, |c| c.text_font_size);
    let turn = block(cx);
    configure(cx, |config| config.text_font_size = 21);
    configure(cx, |config| config.snippets.push(snippet("added")));
    let directory = directory(cx);
    std::fs::create_dir_all(directory.join("settings.toml")).unwrap();
    unblock(cx, turn);
    assert_eq!(config(cx, |c| c.text_font_size), before);
    assert_eq!(snippet_bodies(cx), ["added"]);
    let written = std::fs::read_to_string(directory.join("snippets.toml")).unwrap();
    assert!(written.contains("added"));
}

#[gpui_kit::test]
fn 起動のときに設定をまだ読めなければ_読めるまで履歴を書かずに預かる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-start");
    let folder = dir.join("config");
    std::fs::create_dir_all(&folder).unwrap();
    // macOS 13 の iCloud Drive が、まだ落としていないファイルの代わりに置くもの
    let placeholder = folder.join(".settings.toml.icloud");
    std::fs::write(&placeholder, "").unwrap();
    start(cx, &dir);
    copy_and_close(cx, "一つ目");
    assert!(saved_history(cx).is_empty());
    assert_eq!(kept(&dir), 1);
    std::fs::remove_file(placeholder).unwrap();
    advance(cx, Duration::from_secs(5));
    assert_eq!(saved_history(cx), ["一つ目"]);
    assert_eq!(kept(&dir), 0);
    toggle(cx);
    assert!(text_window(cx).is_some());
}

#[gpui_kit::test]
fn 応えない保存先からは_待つ上限を過ぎたら別の保存先に替えられる(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-move-stuck");
    start(cx, &dir);
    copy(cx, "替える前");
    let turn = block(cx);
    // 応えない間に変えた設定と、コピーした分
    let result = Rc::new(Cell::new(None));
    cx.update(|cx| {
        let result = result.clone();
        settings::update_then(
            cx,
            |config| config.text_font_size = 21,
            move |written, _| result.set(Some(written.is_ok())),
        )
    })
    .unwrap();
    cx.run_until_parked();
    copy_and_close(cx, "待つ間");
    let next = dir.join("next");
    let moving = cx.update(|cx| {
        crate::settings_window::actions::set_folder(cx, Some(next.clone()), false, None)
    });
    cx.run_until_parked();
    advance(cx, storage::MOVE_LIMIT - Duration::from_millis(1));
    assert!(!moving.is_ready());
    advance(cx, Duration::from_millis(1));
    assert_eq!(done(cx, moving), Ok(()));
    cx.run_until_parked();
    assert_eq!(directory(cx), next);
    assert_eq!(saved(&dir).text_font_size, 21);
    // 書いた結果を待つ側にも、替えた先に書いた結果が届く
    assert_eq!(result.get(), Some(true));
    // まだ書いていなかった分は、替えた先に書く
    assert_eq!(saved_history(cx), ["待つ間"]);
    assert_eq!(kept(&dir), 0);
    // 前の保存先が後から応えても、替えた先の設定と履歴を変えない
    unblock(cx, turn);
    assert_eq!(directory(cx), next);
    assert_eq!(saved_history(cx), ["待つ間"]);
    // 替えた先には、続けて書ける
    configure(cx, |config| config.theme = Theme::Dark);
    copy_and_close(cx, "替えた後");
    assert_eq!(saved(&dir).theme, Theme::Dark);
    assert_eq!(saved_history(cx), ["待つ間", "替えた後"]);
}

#[gpui_kit::test]
fn 応えない保存先から替えられなければ_途中だった読み直しをやり直す(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-move-stuck-failed");
    start(cx, &dir);
    let folder = directory(cx);
    let turn = block(cx);
    // 応えない間に、ほかのデバイスの変更が届く
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("settings.toml"), "text_font_size = 23\n").unwrap();
    send(cx, crate::Command::SettingsChanged);
    let next = dir.join("next");
    std::fs::create_dir_all(&next).unwrap();
    std::fs::write(next.join("settings.toml"), "theme = \n").unwrap();
    let moving = cx.update(|cx| {
        crate::settings_window::actions::set_folder(cx, Some(next.clone()), true, None)
    });
    cx.run_until_parked();
    advance(cx, storage::MOVE_LIMIT);
    assert!(done(cx, moving).is_err());
    cx.run_until_parked();
    assert_eq!(directory(cx), folder);
    assert_eq!(config(cx, |c| c.text_font_size), 23);
    unblock(cx, turn);
}

#[gpui_kit::test]
fn 書き間違いのまま起動したら_直して読めるまで履歴を既定の件数に縮めない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-start-broken");
    let folder = dir.join("config");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("settings.toml");
    std::fs::write(&file, "text_history_size = \n").unwrap();
    start(cx, &dir);
    let default_size = config(cx, |c| c.text_history_size) as usize;
    let entries: Vec<String> = (1..=default_size + 5)
        .map(|at| format!(r#"{{"text":"{at}","at":{at}}}"#))
        .collect();
    let path = cx.update(|cx| crate::history_file::path(cx));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        format!(
            r#"{{"version":1,"entries":[{}],"cleared_at":0}}"#,
            entries.join(",")
        ),
    )
    .unwrap();
    copy_and_close(cx, "コピーした");
    assert_eq!(kept(&dir), 1);
    assert_eq!(saved_history(cx).len(), default_size + 5);
    // 既定の設定で動いているので、バックアップにも残さない
    assert!(cx.update(|cx| crate::settings_window::actions::back_up_now(cx).is_err()));
    std::fs::write(
        &file,
        format!("text_history_size = {}\n", default_size + 1000),
    )
    .unwrap();
    send(cx, crate::Command::SettingsChanged);
    assert_eq!(kept(&dir), 0);
    assert_eq!(history(cx).len(), default_size + 6);
    assert_eq!(history(cx).last().unwrap(), "コピーした");
    assert!(cx.update(|cx| crate::settings_window::actions::back_up_now(cx).is_ok()));
}

#[gpui_kit::test]
fn 今の設定を読めていなければ_替えた先の設定を上書きしない(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("mawok-storage-move-not-loaded");
    let folder = dir.join("config");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("settings.toml"), "theme = \n").unwrap();
    start(cx, &dir);
    let next = dir.join("next");
    std::fs::create_dir_all(&next).unwrap();
    let file = next.join("settings.toml");
    std::fs::write(&file, "text_font_size = 25\n").unwrap();
    let mut change = |use_existing| {
        let moving = cx.update(|cx| {
            crate::settings_window::actions::set_folder(cx, Some(next.clone()), use_existing, None)
        });
        cx.run_until_parked();
        done(cx, moving)
    };
    assert!(change(false).is_err());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "text_font_size = 25\n"
    );
    // 替えた先の設定を使うことはできる
    assert_eq!(change(true), Ok(()));
    assert_eq!(config(cx, |c| c.text_font_size), 25);
}
