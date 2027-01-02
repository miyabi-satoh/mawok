//! アプリから呼ぶ口を、起動し直しも含めて通す。整え・履歴・ファイルの読み書きの場合分けは crates/core のテストが見る

use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    sync::Arc,
};

use mawok_core::test_support::{TempDir, replacement};
use mawok_mobile::{ImportFile, Lang, Mawok, MawokError, PunctuationStyle, Snippet};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn open(root: &Path) -> Arc<Mawok> {
    Mawok::open(root.to_str().unwrap().into())
}

fn titles(app: &Mawok) -> Vec<String> {
    rows(app, "").into_iter().map(|row| row.0).collect()
}

/// 見出しとピン留め
fn rows(app: &Mawok, query: &str) -> Vec<(String, bool)> {
    app.history_rows(query.into())
        .into_iter()
        .map(|row| (row.title, row.pinned))
        .collect()
}

fn id_of(app: &Mawok, title: &str) -> u64 {
    app.history_rows(String::new())
        .into_iter()
        .find(|row| row.title == title)
        .unwrap()
        .id
}

fn zip_file(dir: &Path, files: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join("import.zip");
    let mut zip = ZipWriter::new(fs::File::create(&path).unwrap());
    for (name, contents) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(contents).unwrap();
    }
    zip.finish().unwrap();
    path
}

fn read_zip(path: &Path) -> Result<Arc<ImportFile>, MawokError> {
    ImportFile::read(path.to_str().unwrap().into())
}

#[test]
fn copies_cleaned_up_text_and_keeps_what_was_written() {
    let dir = TempDir::new("mobile-copy");
    let app = open(dir.path());
    let mut settings = app.settings();
    settings.punctuation = PunctuationStyle::Comma;
    settings.replacements = vec![replacement("foo", "bar")];
    app.save_settings(settings).unwrap();

    app.save_draft("foo、です".into());
    assert_eq!(app.copy("foo、です".into()).as_deref(), Some("bar，です"));
    assert_eq!(app.copy(String::new()), None);
    assert_eq!(app.start(), "");

    // 起動し直しても、設定と履歴が残る
    let app = open(dir.path());
    assert_eq!(app.settings().punctuation, PunctuationStyle::Comma);
    assert_eq!(app.older(String::new()).as_deref(), Some("foo、です"));
}

#[test]
fn restores_the_draft_and_the_place_in_the_history() {
    let dir = TempDir::new("mobile-draft");
    let app = open(dir.path());
    app.copy("古い".into());
    app.leave("書きかけ".into());
    assert_eq!(app.come_back("書きかけ".into()), None);

    let app = open(dir.path());
    assert_eq!(app.start(), "書きかけ");
    let shown = app.older("書きかけ".into()).unwrap();
    app.leave(shown.clone());

    let app = open(dir.path());
    assert_eq!(app.start(), shown);
    assert!(app.browsing().can_go_newer);
    assert_eq!(app.newer().as_deref(), Some("書きかけ"));
}

#[test]
fn clears_the_draft_left_for_longer_than_the_setting() {
    let dir = TempDir::new("mobile-clear");
    let app = open(dir.path());
    let mut settings = app.settings();
    settings.clear_text_after = mawok_mobile::ClearTextAfter::Minutes1;
    app.save_settings(settings).unwrap();
    let draft = dir.path().join("device/draft.json");
    fs::write(&draft, r#"{"text":"書きかけ","behind":null,"left_at":1}"#).unwrap();

    let app = open(dir.path());
    assert_eq!(app.start(), "");
    assert_eq!(titles(&app), ["書きかけ"]);
}

/// 戻った後に急に止まっても、次の起動で、離れたままだったとは数えない
#[test]
fn forgets_when_it_left_after_coming_back() {
    let dir = TempDir::new("mobile-back");
    let left_at = || {
        let draft = fs::read_to_string(dir.path().join("device/draft.json")).unwrap();
        serde_json::from_str::<serde_json::Value>(&draft).unwrap()["left_at"].clone()
    };
    let app = open(dir.path());
    app.leave("書きかけ".into());
    assert!(left_at().is_u64());
    assert_eq!(app.come_back("書きかけ".into()), None);
    assert!(left_at().is_null());

    app.leave("書きかけ".into());
    assert_eq!(open(dir.path()).start(), "書きかけ");
    assert!(left_at().is_null());
}

#[test]
fn counts_replacement_matches_in_utf16() {
    let dir = TempDir::new("mobile-matches");
    let app = open(dir.path());
    let mut settings = app.settings();
    settings.replacements = vec![replacement("foo", "bar"), replacement("𠮷", "吉")];
    app.save_settings(settings).unwrap();
    let found: Vec<_> = app
        .replacement_matches("😀foo𠮷foo".into())
        .into_iter()
        .map(|found| (found.start, found.len, found.to))
        .collect();
    assert_eq!(
        found,
        [
            (2, 3, "bar".to_owned()),
            (5, 2, "吉".to_owned()),
            (7, 3, "bar".to_owned())
        ]
    );
}

#[test]
fn lists_pins_and_deletes_history() {
    let dir = TempDir::new("mobile-history");
    let app = open(dir.path());
    for text in ["一つめ\n\n  二行め\n三行め", "二つめ", "三つめ"] {
        app.copy(text.into());
    }
    let first = &app.history_rows("三行め".into())[0];
    assert_eq!(
        (first.title.as_str(), first.preview.as_str()),
        ("一つめ", "三行め")
    );
    assert!(first.at > 0);
    assert_eq!(app.history_rows(String::new())[2].preview, "二行め");

    assert!(app.toggle_pin(id_of(&app, "一つめ")));
    let pinned = |title: &str, pinned| (title.to_owned(), pinned);
    assert_eq!(
        rows(&app, ""),
        [
            pinned("一つめ", true),
            pinned("三つめ", false),
            pinned("二つめ", false)
        ]
    );

    // 入力欄に出している履歴を消すと、書きかけに戻る
    let id = id_of(&app, "二つめ");
    assert_eq!(
        app.choose_history(id, "書きかけ".into()).as_deref(),
        Some("二つめ")
    );
    assert_eq!(app.delete_history(id).as_deref(), Some("書きかけ"));

    app.clear_history();
    app.copy("四つめ".into());
    assert!(app.toggle_pin(id_of(&app, "四つめ")));
    let mut settings = app.settings();
    settings.history_size = 1;
    assert_eq!(
        app.save_settings(settings.clone()),
        Err(MawokError::HistorySizeBelowPinned { pinned: 2 })
    );
    let app = open(dir.path());
    assert_eq!(titles(&app), ["四つめ", "一つめ"]);

    // 0 にすると、ピン留めした履歴も消える
    settings.history_size = 0;
    app.save_settings(settings.clone()).unwrap();
    settings.history_size = 10;
    app.save_settings(settings).unwrap();
    assert!(titles(&open(dir.path())).is_empty());
}

#[test]
fn chooses_the_row_even_after_a_deletion_joins_the_same_text() {
    let dir = TempDir::new("mobile-joined");
    let app = open(dir.path());
    for text in ["A", "B", "A", "C"] {
        app.copy(text.into());
    }
    app.delete_history(id_of(&app, "B"));
    let chosen = app.choose_history(id_of(&app, "C"), String::new());
    assert_eq!(chosen.as_deref(), Some("C"));
    assert_eq!(app.older(String::new()).as_deref(), Some("A"));
    assert!(!app.browsing().can_go_older);
}

/// 履歴をたどっている間に、設定で件数を変えたり履歴を削除したりしても、書きかけを失わない
#[test]
fn keeps_the_draft_behind_when_the_history_changes() {
    let dir = TempDir::new("mobile-behind");
    let app = open(dir.path());
    for text in ["A", "B"] {
        app.copy(text.into());
    }
    let resize = |size| {
        let mut settings = app.settings();
        settings.history_size = size;
        app.save_settings(settings).unwrap()
    };
    assert_eq!(app.older("書きかけ".into()).as_deref(), Some("B"));
    assert_eq!(resize(10), None);
    assert_eq!(app.newer().as_deref(), Some("書きかけ"));

    app.older("書きかけ".into());
    assert_eq!(app.older(String::new()).as_deref(), Some("A"));
    // 出している A が入らない件数にすると、替わりに書きかけを出す
    assert_eq!(resize(1).as_deref(), Some("書きかけ"));
    assert_eq!(titles(&app), ["B"]);

    app.older("次の書きかけ".into());
    assert_eq!(app.clear_history().as_deref(), Some("次の書きかけ"));
    assert_eq!(titles(&app), Vec::<String>::new());

    app.copy("C".into());
    app.older("残る書きかけ".into());
    assert_eq!(resize(0).as_deref(), Some("残る書きかけ"));
    assert_eq!(titles(&app), Vec::<String>::new());
}

#[test]
fn registers_each_snippet_body_once() {
    let dir = TempDir::new("mobile-snippets");
    let app = open(dir.path());
    assert_eq!(
        app.register_snippet(" 挨拶 ".into(), "おはよう".into()),
        Ok(true)
    );
    assert_eq!(
        app.register_snippet("別名".into(), "おはよう".into()),
        Ok(false)
    );
    let app = open(dir.path());
    let mut settings = app.settings();
    assert_eq!(settings.snippets[0].name, "挨拶");
    settings.snippets.insert(
        0,
        Snippet {
            name: "使わない".into(),
            body: "x".into(),
            enabled: false,
        },
    );
    app.save_settings(settings).unwrap();
    let rows = app.snippet_rows(String::new());
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].index, rows[0].body.as_str()), (1, "おはよう"));
}

#[test]
fn starts_over_from_an_unreadable_settings_file_and_keeps_a_copy() {
    let dir = TempDir::new("mobile-unreadable");
    let settings_dir = dir.path().join("settings");
    fs::create_dir_all(&settings_dir).unwrap();
    fs::write(settings_dir.join("settings.toml"), "= broken").unwrap();
    let app = open(dir.path());
    let mut settings = app.settings();
    settings.text_font_size = 20;
    app.save_settings(settings).unwrap();
    assert_eq!(open(dir.path()).settings().text_font_size, 20);
    assert!(fs::read_dir(&settings_dir).unwrap().any(|file| {
        fs::read_to_string(file.unwrap().path()).is_ok_and(|text| text == "= broken")
    }));
}

#[test]
fn moves_settings_and_history_to_another_device() {
    let dir = TempDir::new("mobile-export");
    let from = open(&dir.path().join("from"));
    from.copy("向こう".into());
    from.register_snippet(String::new(), "定型文".into())
        .unwrap();
    let mut settings = from.settings();
    settings.text_font_size = 22;
    settings.history_size = 10;
    from.save_settings(settings).unwrap();
    let path = dir.path().join("export.zip");
    from.export(path.to_str().unwrap().into()).unwrap();
    // 展開すると、ZIP と同じ名前のフォルダーができる
    let zip = ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    assert!(
        zip.file_names()
            .all(|name| name.unwrap().starts_with("export/"))
    );

    let to = open(&dir.path().join("to"));
    to.copy("こちら".into());
    let size = to.settings().history_size;
    let file = read_zip(&path).unwrap();
    assert_eq!(to.import_changes(&file, Lang::Ja).lines.len(), 3);
    to.import(&file).unwrap();
    assert!(to.import_changes(&file, Lang::Ja).lines.is_empty());

    for app in [to, open(&dir.path().join("to"))] {
        assert_eq!(titles(&app), ["こちら", "向こう"]);
        assert_eq!(app.settings().text_font_size, 22);
        assert_eq!(app.settings().snippets.len(), 1);
        // 件数が減ると今ある履歴が消えるので、大きいほうを残す
        assert_eq!(app.settings().history_size, size);
    }
}

#[test]
fn imports_a_zipped_folder_and_leaves_the_missing_kinds() {
    let dir = TempDir::new("mobile-folder");
    let app = open(dir.path());
    app.register_snippet(String::new(), "残る".into()).unwrap();
    let path = zip_file(
        dir.path(),
        &[
            (
                "Mawok/settings.toml",
                "# メモ\ntext_font_size = 24\n".as_bytes(),
            ),
            ("__MACOSX/Mawok/._settings.toml", &[0xff, 0xfe]),
            ("Mawok/メモ.txt", "関係ないファイル".as_bytes()),
        ],
    );
    app.import(&read_zip(&path).unwrap()).unwrap();
    assert_eq!(app.settings().text_font_size, 24);
    assert_eq!(app.settings().snippets[0].body, "残る");
    let written = fs::read_to_string(dir.path().join("settings/settings.toml")).unwrap();
    assert!(written.contains("# メモ"), "{written}");
}

/// PC 版のファイルでは、「ほかのデバイスに渡さない」はいつもオフか、書いていない
#[test]
fn never_turns_off_keeping_the_clipboard_by_importing() {
    let dir = TempDir::new("mobile-keep");
    let app = open(dir.path());
    for (contents, kept) in [
        ("text_font_size = 24\n", false),
        ("keep_clipboard_on_device = true\n", true),
        ("text_font_size = 24\n", true),
        ("keep_clipboard_on_device = false\n", true),
    ] {
        let path = zip_file(dir.path(), &[("settings.toml", contents.as_bytes())]);
        app.import(&read_zip(&path).unwrap()).unwrap();
        for app in [&app, &open(dir.path())] {
            assert_eq!(app.settings().keep_clipboard_on_device, kept, "{contents}");
        }
    }
}

/// 本文が同じでピン留めだけが違うファイルも、変わるものとして挙げる
#[test]
fn imports_pins() {
    let dir = TempDir::new("mobile-pins");
    let from = open(&dir.path().join("from"));
    from.copy("同じ".into());
    from.toggle_pin(id_of(&from, "同じ"));
    let path = dir.path().join("export.zip");
    from.export(path.to_str().unwrap().into()).unwrap();

    let to = open(&dir.path().join("to"));
    to.copy("同じ".into());
    let file = read_zip(&path).unwrap();
    assert_eq!(to.import_changes(&file, Lang::Ja).lines.len(), 1);
    to.import(&file).unwrap();
    assert_eq!(rows(&to, ""), [("同じ".to_owned(), true)]);
    assert!(to.import_changes(&file, Lang::Ja).lines.is_empty());
}

/// ほかのデバイスで外したピン留めは、エクスポートで効き直さない
#[test]
fn exports_only_the_pins_in_effect() {
    let dir = TempDir::new("mobile-unpinned");
    let from = open(&dir.path().join("from"));
    for (kind, at) in [(r#""pinned""#, 1), (r#""unpinned""#, 2)] {
        let history = format!(
            r#"{{"version":1,"entries":[{{"text":"A","at":1}}],"cleared_at":0,{kind}:[{{"text":"A","at":{at}}}]}}"#
        );
        let path = zip_file(dir.path(), &[("history/pc.json", history.as_bytes())]);
        from.import(&read_zip(&path).unwrap()).unwrap();
        assert_eq!(rows(&from, ""), [("A".to_owned(), at == 1)]);
    }
    let path = dir.path().join("export.zip");
    from.export(path.to_str().unwrap().into()).unwrap();
    let to = open(&dir.path().join("to"));
    to.import(&read_zip(&path).unwrap()).unwrap();
    assert_eq!(rows(&to, ""), [("A".to_owned(), false)]);
}

/// 向こうで履歴を消していても、受け取った側に前からある履歴は消えない
#[test]
fn keeps_the_history_here_when_the_other_device_cleared_its_own() {
    let dir = TempDir::new("mobile-export-cleared");
    let to = open(&dir.path().join("to"));
    to.copy("こちら".into());
    to.copy("1件ずつ消す".into());
    let from = open(&dir.path().join("from"));
    from.copy("こちら".into());
    from.copy("消す".into());
    from.clear_history();
    from.copy("1件ずつ消す".into());
    from.delete_history(id_of(&from, "1件ずつ消す"));
    from.copy("向こう".into());
    let path = dir.path().join("export.zip");
    from.export(path.to_str().unwrap().into()).unwrap();
    to.import(&read_zip(&path).unwrap()).unwrap();
    assert_eq!(titles(&to), ["向こう", "1件ずつ消す", "こちら"]);
}

/// 履歴と設定の片方だけを書けなくても、両方を元のままにする
#[cfg(unix)]
#[test]
fn imports_nothing_when_a_file_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = TempDir::new("mobile-readonly");
    let from = open(&dir.path().join("from"));
    from.copy("向こう".into());
    let mut settings = from.settings();
    settings.text_font_size = 22;
    from.save_settings(settings).unwrap();
    let path = dir.path().join("export.zip");
    from.export(path.to_str().unwrap().into()).unwrap();

    for folder in ["to/settings/history", "to/settings"] {
        let to = open(&dir.path().join("to"));
        to.copy("こちら".into());
        let size = to.settings().text_font_size;
        let folder = dir.path().join(folder);
        let set_mode =
            |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
        set_mode(0o555);
        let imported = to.import(&read_zip(&path).unwrap());
        set_mode(0o755);
        assert_eq!(imported, Err(MawokError::Io), "{folder:?}");
        for app in [to, open(&dir.path().join("to"))] {
            assert_eq!(titles(&app), ["こちら"], "{folder:?}");
            assert_eq!(app.settings().text_font_size, size, "{folder:?}");
        }
    }
}

#[test]
fn refuses_files_it_cannot_read_completely() {
    let dir = TempDir::new("mobile-refuse");
    let not_zip = dir.path().join("not.zip");
    fs::write(&not_zip, "zip ではない").unwrap();
    assert_eq!(read_zip(&not_zip).err(), Some(MawokError::UnreadableImport));
    for files in [
        &[("メモ.txt", "x".as_bytes())][..],
        &[
            ("settings.toml", b"text_font_size = 24"),
            ("snippets.toml", b"= broken"),
        ],
        &[
            ("settings.toml", b""),
            ("history/0123456789abcdef.json", b"{"),
        ],
    ] {
        let path = zip_file(dir.path(), files);
        assert_eq!(
            read_zip(&path).err(),
            Some(MawokError::UnreadableImport),
            "{files:?}"
        );
    }
}
