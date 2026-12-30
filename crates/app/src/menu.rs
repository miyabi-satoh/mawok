//! macOS のアプリのメニュー（docs/platform.md「macOS のアプリのメニュー」）。
//!
//! OS のファイルの窓（開く・保存・フォルダーの選択）の入力欄は、⌘A や ⌘C を「編集」のメニューの項目から受けるので、
//! メニューバーに出ない間も置いておく。GPUI の窓では、メニューより先に窓がキーを受ける。

use crate::{Command, Commands, settings};
use gpui_kit::{component::input, *};
use mawok_core::i18n::Lang;

gpui_kit::actions!(mawok, [OpenSettings, OpenManual, Quit]);

/// 項目を選んだときの動き。トレイの同じ項目と同じ処理を通す
pub fn init(cx: &mut App) {
    fn send(id: &str, cx: &mut App) {
        let _ = cx
            .global::<Commands>()
            .0
            .send_blocking(Command::Tray(id.into()));
    }
    cx.on_action(|_: &OpenSettings, cx| send("settings", cx));
    cx.on_action(|_: &OpenManual, cx| send("manual", cx));
    cx.on_action(|_: &Quit, cx| send("quit", cx));
}

/// 今の表示言語で、メニューを作り直す。「編集」の項目のキーは入力欄の割り当てから付くので、部品の用意の後に呼ぶ
pub fn update(cx: &mut App) {
    cx.set_menus(menus(settings::lang(cx)));
    if cx.global::<crate::hooks::Hooks>().0.use_native_window() {
        send_undo_to_file_dialogs();
    }
}

fn menus(lang: Lang) -> [Menu; 2] {
    [
        // ADR: 「終了」に ⌘Q を付けない。付けると、⌘Q を受けないテキストウィンドウでも Mawok が終わる
        // （crates/core/src/ui/keys.rs の `is_quit_key`）
        Menu::new("Mawok").items([
            MenuItem::action(lang.settings(), OpenSettings),
            MenuItem::action(lang.manual(), OpenManual),
            MenuItem::separator(),
            MenuItem::action(lang.menu_quit(), Quit),
        ]),
        Menu::new(lang.menu_edit()).items([
            MenuItem::os_action(lang.menu_undo(), input::Undo, OsAction::Undo),
            MenuItem::os_action(lang.menu_redo(), input::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action(lang.menu_cut(), input::Cut, OsAction::Cut),
            MenuItem::os_action(lang.menu_copy(), input::Copy, OsAction::Copy),
            MenuItem::os_action(lang.menu_paste(), input::Paste, OsAction::Paste),
            MenuItem::os_action(
                lang.menu_select_all(),
                input::SelectAll,
                OsAction::SelectAll,
            ),
        ]),
    ]
}

/// ファイルの窓の入力欄でも、⌘Z と ⇧⌘Z を効かせる。
/// FIX: gpui-fast-macos は、カットなどの項目には AppKit の操作（`cut:`）を付けるのに、取り消す・やり直すには GPUI だけが
/// 受ける操作を付けるので、ファイルの窓に届かない。AppKit の操作を付けた見えない項目を前に足し、キーを先に受けさせる
fn send_undo_to_file_dialogs() {
    use objc2::sel;
    let Some(main) = objc2::MainThreadMarker::new() else {
        return;
    };
    let app = objc2_app_kit::NSApplication::sharedApplication(main);
    let menu = app.mainMenu();
    let Some(edit) = menu
        .as_ref()
        .and_then(|menu| menu.itemAtIndex(1))
        .and_then(|item| item.submenu())
    else {
        log::warn!("the Edit menu is missing");
        return;
    };
    // FIX: アプリに付いているメニューに、ほかの項目と同じキーの項目を足すと、AppKit が足した項目のキーを消す。外してから足す
    app.setMainMenu(None);
    for (shown_at, action) in [(0, sel!(undo:)), (2, sel!(redo:))] {
        let Some(shown) = edit.itemAtIndex(shown_at) else {
            break;
        };
        // SAFETY: `undo:`・`redo:` は、送り手を1つ受け取る AppKit の操作。
        let hidden = unsafe {
            objc2_app_kit::NSMenuItem::initWithTitle_action_keyEquivalent(
                main.alloc(),
                &shown.title(),
                Some(action),
                &shown.keyEquivalent(),
            )
        };
        hidden.setKeyEquivalentModifierMask(shown.keyEquivalentModifierMask());
        // 受ける相手がいないと GPUI に届くので、見える項目と同じ操作にする
        hidden.setTag(shown.tag());
        hidden.setHidden(true);
        hidden.setAllowsKeyEquivalentWhenHidden(true);
        edit.insertItem_atIndex(&hidden, shown_at);
    }
    app.setMainMenu(menu.as_deref());
}
