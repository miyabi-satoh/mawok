//! エクスポートとインポート。PC 版の「設定の保存先」と同じ形のファイルを、ZIP にまとめて受け渡す

use std::{
    collections::HashSet,
    fs,
    io::{self, Read as _, Write as _},
    path::{Path, PathBuf},
    sync::Arc,
};

use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use mawok_core::{
    atomic_file,
    backup_restore::{self, BackupValue},
    config::{Config, key},
    device::Device,
    hex,
    history_store::{self, History},
    settings_files,
    ui::backup_changes::restore_change_text,
};

use crate::{
    app::{OS, State},
    types::{Lang, MawokError, io_error},
};

/// 読み終えた、インポートするファイル。すべて読めたものだけを作るので、途中まで入れて止まることがない
#[derive(uniffi::Object)]
pub struct ImportFile {
    /// 設定のファイルの名前と中身
    settings: Vec<(&'static str, Vec<u8>)>,
    /// 設定のファイルから読んだ設定。入っていない種類の項目は既定のまま
    config: Config,
    /// 「ほかのデバイスに渡さない」がファイルに書いてあるか
    has_keep_clipboard: bool,
    histories: Vec<History>,
}

/// インポートすると変わるもの。画面に出す行の並びで、変わるものがなければ空
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct ImportChanges {
    pub lines: Vec<String>,
}

#[uniffi::export]
impl ImportFile {
    /// `path` の ZIP を読む
    #[uniffi::constructor]
    pub fn read(path: String) -> Result<Arc<Self>, MawokError> {
        read(Path::new(&path)).map(Arc::new).map_err(|error| {
            log::warn!("couldn't read the file to import: {error}");
            MawokError::UnreadableImport
        })
    }
}

/// 設定のファイルと `history/` のファイルを ZIP にする。展開すれば、そのまま PC 版の「設定の保存先」に置ける
pub(crate) fn export(settings_dir: &Path, path: &Path) -> Result<(), MawokError> {
    let run = || -> io::Result<()> {
        let mut zip = ZipWriter::new(fs::File::create(path)?);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut add = |name: String, contents: &[u8]| -> io::Result<()> {
            zip.start_file(name, options)?;
            zip.write_all(contents)
        };
        for name in settings_files::FILE_NAMES {
            match fs::read(settings_dir.join(name)) {
                Ok(contents) => add(name.into(), &contents)?,
                // 何も変えていないときも、インポートできる ZIP にする
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    if name == settings_files::SETTINGS {
                        add(name.into(), b"")?;
                    }
                }
                Err(error) => return Err(error),
            }
        }
        let histories = match fs::read_dir(settings_dir.join(history_store::DIR_NAME)) {
            Ok(files) => files.collect::<io::Result<Vec<_>>>()?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        for file in histories {
            if history_store::is_device_file(&file.path()) {
                let name = file.file_name();
                add(
                    format!("{}/{}", history_store::DIR_NAME, name.to_string_lossy()),
                    &fs::read(file.path())?,
                )?;
            }
        }
        zip.finish()?.sync_all()
    };
    run().map_err(io_error("couldn't export"))
}

fn read(path: &Path) -> Result<ImportFile, String> {
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|error| error.to_string())?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| error.to_string())?;
        if entry.is_file() {
            let name = entry.name().map_err(|error| error.to_string())?;
            names.push((index, name.replace('\\', "/")));
        }
    }
    // フォルダーごと圧縮した ZIP は、ファイルの名前の前にフォルダーの名前が付く
    let root = names
        .iter()
        .filter_map(|(_, name)| data_root(name))
        .min_by_key(|root| root.len())
        .ok_or("no data files")?
        .to_owned();
    let mut settings = Vec::new();
    let mut histories = Vec::new();
    for (index, name) in &names {
        let Some(name) = name.strip_prefix(&root) else {
            continue;
        };
        let setting = settings_files::FILE_NAMES
            .into_iter()
            .find(|setting| *setting == name);
        if setting.is_none() && !is_history(name) {
            continue;
        }
        let mut contents = Vec::new();
        archive
            .by_index(*index)
            .map_err(|error| error.to_string())?
            .read_to_end(&mut contents)
            .map_err(|error| format!("{name}: {error}"))?;
        match setting {
            Some(setting) => settings.push((setting, contents)),
            None => {
                let text =
                    std::str::from_utf8(&contents).map_err(|_| format!("{name}: not UTF-8"))?;
                histories
                    .push(history_store::parse(text).map_err(|error| format!("{name}: {error}"))?);
            }
        }
    }
    let (config, has_keep_clipboard) = read_settings(&settings)?;
    Ok(ImportFile {
        settings,
        config,
        has_keep_clipboard,
        histories,
    })
}

/// データのファイルなら、その前に付いたフォルダーの名前（`Mawok/` など。無ければ空）。macOS の圧縮が足す `__MACOSX/` の中は除く
fn data_root(name: &str) -> Option<&str> {
    if name.starts_with("__MACOSX/") {
        return None;
    }
    let (folder, file) = name.rsplit_once('/').map_or(("", name), |(folder, _)| {
        let split = folder.len() + 1;
        (&name[..split], &name[split..])
    });
    if settings_files::FILE_NAMES.contains(&file) {
        return Some(folder);
    }
    let root = folder.strip_suffix(&format!("{}/", history_store::DIR_NAME))?;
    ((root.is_empty() || root.ends_with('/')) && is_history(&name[root.len()..])).then_some(root)
}

/// デバイスの履歴のファイルか。読めずに退けた写しは入れない
fn is_history(name: &str) -> bool {
    name.strip_prefix(history_store::DIR_NAME)
        .and_then(|name| name.strip_prefix('/'))
        .is_some_and(|name| {
            !name.contains('/')
                && !name.starts_with('.')
                && history_store::is_device_file(Path::new(name))
        })
}

/// 設定のファイルを、PC 版の保存先と同じ読み方で読む。ファイルから読む処理なので、一時フォルダーに置いて読ませる。
/// 「ほかのデバイスに渡さない」が書いてあるかも返す
fn read_settings(files: &[(&'static str, Vec<u8>)]) -> Result<(Config, bool), String> {
    let dir = TempFolder::new()?;
    for (name, contents) in files {
        fs::write(dir.0.join(name), contents).map_err(|error| error.to_string())?;
    }
    let loaded = settings_files::load_config(&dir.0, OS, &Device::default(), &Config::default());
    let failed = [loaded.unreadable, loaded.not_read].concat();
    if !failed.is_empty() {
        return Err(format!("unreadable: {}", failed.join(", ")));
    }
    let has_keep_clipboard = settings_files::read(&dir.0, OS)
        .entries
        .contains_key(key::KEEP_CLIPBOARD_ON_DEVICE);
    Ok((loaded.config, has_keep_clipboard))
}

struct TempFolder(PathBuf);

impl TempFolder {
    fn new() -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!("mawok-import-{}", hex::random_hex::<8>()?));
        fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
        Ok(Self(dir))
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// インポートした後の設定と履歴
pub(crate) struct Merged {
    pub config: Config,
    pub history: History,
}

pub(crate) fn merged(state: &State, file: &ImportFile) -> Merged {
    let has = |name| file.settings.iter().any(|(file, _)| *file == name);
    let current = &state.config;
    // 履歴の件数は、減るなら今のままにする（docs/config.md「バックアップ」と同じ）
    let imported = backup_restore::restore(current, true, &file.config);
    let mut config = if file.has_settings() {
        imported.clone()
    } else {
        current.clone()
    };
    // PC 版の画面にはない項目なので、PC 版のファイルには書いていない。既定に戻すと、知らないうちにほかのデバイスへ渡してしまう
    if !file.has_keep_clipboard {
        config.keep_clipboard_on_device = current.keep_clipboard_on_device;
    }
    config.snippets = if has(settings_files::SNIPPETS) {
        imported.snippets
    } else {
        current.snippets.clone()
    };
    config.replacements = if has(settings_files::REPLACEMENTS) {
        imported.replacements
    } else {
        current.replacements.clone()
    };
    let history = file
        .histories
        .iter()
        .fold(state.stored.clone(), |merged, history| {
            history_store::merge(&merged, history)
        })
        .truncated(config.text_history_size.into());
    Merged { config, history }
}

pub(crate) fn changes(state: &State, file: &ImportFile, lang: Lang) -> ImportChanges {
    use crate::texts::{Wording, wording_with};
    let merged = merged(state, file);
    let differences: Vec<_> = backup_restore::differences(&state.config, &merged.config)
        .into_iter()
        .filter(|difference| {
            let used = BackupValue::is_used_on_phone;
            used(&difference.current) && used(&difference.restored)
        })
        .collect();
    let text = restore_change_text(&differences, lang, true);
    let now: HashSet<String> = state.stored.texts().into_iter().collect();
    let then: HashSet<String> = merged.history.texts().into_iter().collect();
    let pinned_now: HashSet<String> = state.stored.pinned_texts().into_iter().collect();
    let pinned_then: HashSet<String> = merged.history.pinned_texts().into_iter().collect();
    let repinned = pinned_now
        .symmetric_difference(&pinned_then)
        .filter(|text| now.contains(*text) && then.contains(*text));
    let count = |message, count: usize| {
        (count > 0).then(|| {
            wording_with(
                message,
                lang,
                [("count".to_owned(), count.to_string())].into(),
            )
        })
    };
    ImportChanges {
        lines: [
            text.changes,
            text.removes,
            text.brings_back,
            count(Wording::ImportHistoryAdds, then.difference(&now).count()),
            count(Wording::ImportHistoryRemoves, now.difference(&then).count()),
            count(Wording::ImportHistoryRepins, repinned.count()),
        ]
        .into_iter()
        .flatten()
        .collect(),
    }
}

/// 設定のファイルを、インポートしたファイルの中身のまま置き換える。手で書いたコメントと、PC 版だけの項目も運ぶため。
/// 途中で書けなくなったら、書いた分を元に戻す
pub(crate) fn write_settings(
    state: &mut State,
    file: &ImportFile,
    target: &Config,
) -> Result<(), MawokError> {
    let mut written = Vec::new();
    let result = copy_settings(&state.settings_dir, file, &mut written).and_then(|()| {
        // ファイルの中身はもう入れた。違うのは、減らさずに残す履歴の件数と、ファイルになければ残す「ほかのデバイスに渡さない」
        // だけなので、その項目だけが書かれる
        let mut on_disk = target.clone();
        if file.has_settings() {
            on_disk.text_history_size = file.config.text_history_size;
            on_disk.keep_clipboard_on_device = file.config.keep_clipboard_on_device;
        }
        let before = std::mem::replace(&mut state.config, on_disk);
        state
            .write_config(target)
            .inspect_err(|_| state.config = before)
    });
    if result.is_err() {
        for (path, before) in written {
            let restored = match before {
                Some(contents) => atomic_file::write(&path, &contents),
                None => atomic_file::remove(&path),
            };
            if let Err(error) = restored {
                log::warn!("couldn't put a settings file back: {error}");
            }
        }
    }
    result
}

/// `written` には、書いたファイルと、その前の中身（無かったら None）を足す
fn copy_settings(
    settings_dir: &Path,
    file: &ImportFile,
    written: &mut Vec<(PathBuf, Option<Vec<u8>>)>,
) -> Result<(), MawokError> {
    let failed = io_error("couldn't import");
    for (name, contents) in &file.settings {
        let path = settings_dir.join(name);
        let before = match fs::read(&path) {
            Ok(contents) => Some(contents),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(failed(error)),
        };
        atomic_file::write(&path, contents).map_err(&failed)?;
        written.push((path, before));
    }
    Ok(())
}

impl ImportFile {
    fn has_settings(&self) -> bool {
        self.settings
            .iter()
            .any(|(name, _)| *name == settings_files::SETTINGS)
    }
}
