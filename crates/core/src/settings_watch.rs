//! 設定の置き場を見張る（docs/config.md「ほかで変わったとき」）。ほかのデバイスの同期やエディターで設定のファイルか
//! 履歴のファイルが変わったら、落ち着くのを待ってから知らせる

use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, SystemTime},
};

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};

use crate::{history_store, settings_files};

/// 変わってから知らせるまで待つ長さ。エディターの保存やクラウドストレージの書き込みは、一時ファイル・消す・差し替えの
/// 何回かの変化になるので、まとめて1回にする。待つ間は前の設定のままなので、長すぎない値にする
const SETTLE: Duration = Duration::from_millis(500);

/// OS の知らせが来ない置き場のために、ファイルを見に行く間隔（docs/config.md「ほかで変わったとき」）。置き場が現れるのを
/// 待つ間隔と同じく、気づくまでの遅れが気にならず、数個のファイルの属性を見る負荷も無視できる間隔にする
const POLL: Duration = Duration::from_secs(5);

/// 何が変わったか
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Changed {
    pub settings: bool,
    pub history: bool,
}

/// 見張りを止めるには手放す
pub struct Watch {
    /// OS の知らせ。始められなかった（Linux の inotify の上限に達したなど）ときは None で、見に行く分だけで気づく
    _watcher: Option<RecommendedWatcher>,
    /// 手放すと、見に行くスレッドが止まる
    _stop_polling: mpsc::Sender<()>,
    targets: Vec<PathBuf>,
}

impl Watch {
    /// 見張りを始めた後に、設定のファイルの symlink が張られた・張り替えられたか。`targets` は今の先。そうなら、新しい先を見張るよう始め直す
    pub fn targets_changed(&self, targets: &[PathBuf]) -> bool {
        targets != self.targets
    }
}

/// 設定のファイルの実体のパス。symlink なら先のファイル
pub fn targets(dir: &Path) -> Vec<PathBuf> {
    settings_files::FILE_NAMES
        .iter()
        .filter_map(|name| std::fs::canonicalize(dir.join(name)).ok())
        .collect()
}

/// `dir` の設定のファイルと、`history_dir` の履歴のファイルを見張る。履歴のフォルダーが無ければ作ってから見張る。
/// 作れなくても（先の無い symlink など）、設定のファイルは見張る。
/// `read_from` は、読む前に取った控え（`Seen::now`）。読んでから見張りが始まるまでに変わっていたら、始めてすぐに知らせる
pub fn start(
    dir: &Path,
    history_dir: &Path,
    read_from: Seen,
    on_change: impl Fn(Changed) + Send + 'static,
) -> Watch {
    start_polling_every(dir, history_dir, read_from, POLL, on_change)
}

/// `start` の、見に行く間隔を決められるもの。テストで、OS の知らせと見に行く分を見分けるのに使う
fn start_polling_every(
    dir: &Path,
    history_dir: &Path,
    read_from: Seen,
    every: Duration,
    on_change: impl Fn(Changed) + Send + 'static,
) -> Watch {
    if let Err(error) = std::fs::create_dir_all(history_dir) {
        log::warn!("couldn't make the history folder: {error}");
    }
    let (sender, receiver) = mpsc::channel::<Changed>();
    // 見張るのも比べるのも実体のパスにする。notify 9 の知らせは、どの OS も見張ったパスに名前を付けたパスで届く
    // （notify の CHANGELOG「Event paths preserve the registered path」）ので、揃えておけば比べられる。
    // symlink の先のファイルを選ぶのにも、実体のパスが要る
    let real = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let history = real(history_dir);
    let history_watched = history.clone();
    // symlink の先のフォルダーも見張り、先のファイルはパスで選ぶ（docs/config.md「ほかで変わったとき」）
    let settings_dir = real(dir);
    let targets = targets(dir);
    let mut watched = vec![settings_dir.clone()];
    for parent in targets.iter().filter_map(|target| target.parent()) {
        if !watched.iter().any(|dir| dir == parent) {
            watched.push(parent.to_path_buf());
        }
    }
    let classified = targets.clone();
    let notified = sender.clone();
    let watcher = (|| {
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                let Ok(event) = event else {
                    return;
                };
                if !is_change(&event.kind) {
                    return;
                }
                let changed = classify(&settings_dir, &classified, &history, &event.paths);
                if changed != Changed::default() {
                    let _ = notified.send(changed);
                }
            })?;
        // まだ無いファイルは見張れないので、フォルダーを見張って名前で選ぶ
        // 比べるのと同じ実体のパスで見張る。知らせは見張ったパスに名前を付けたパスで届くため
        for settings_dir in &watched {
            watcher.watch(settings_dir, RecursiveMode::NonRecursive)?;
        }
        if let Err(error) = watcher.watch(&history_watched, RecursiveMode::NonRecursive) {
            log::warn!("couldn't watch the history folder; polling only: {error}");
        }
        notify::Result::Ok(watcher)
    })()
    // 見張れなくても、見に行く分で気づける。止めると、起動し直すまでほかのデバイスの変更を読まない
    .inspect_err(|error| log::warn!("couldn't watch the settings folder; polling only: {error}"))
    .ok();
    // OS の知らせが来ない置き場（docs/config.md「ほかで変わったとき」）でも気づけるよう、見にも行く
    let stop_polling = poll(
        dir.to_path_buf(),
        history_dir.to_path_buf(),
        read_from,
        every,
        sender,
    );
    thread::spawn(move || {
        while let Ok(first) = receiver.recv() {
            let mut changed = first;
            while let Ok(next) = receiver.recv_timeout(SETTLE) {
                changed.settings |= next.settings;
                changed.history |= next.history;
            }
            on_change(changed);
        }
    });
    Watch {
        _watcher: watcher,
        _stop_polling: stop_polling,
        targets,
    }
}

/// 中身が変わったかもしれない知らせか。開いた・読んだ（Linux の inotify が知らせる）は除く。除かないと、
/// 変わったときの読み直しがまた知らせを呼び、読み直し続けるため。書いて閉じたのは、その場で書き換えるエディターのために拾う
fn is_change(kind: &notify::EventKind) -> bool {
    use notify::event::{AccessKind, AccessMode, EventKind};
    match kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write)) => true,
        EventKind::Access(_) => false,
        _ => true,
    }
}

/// ファイルの属性の控え。中身は読まない。置き場がクラウドストレージなら、読むとファイルを落とすことになるため
type Stamp = Vec<(PathBuf, Option<(u64, SystemTime)>)>;

fn stamp(paths: impl Iterator<Item = PathBuf>) -> Stamp {
    let mut stamp: Stamp = paths
        .map(|path| {
            // symlink なら先のファイルの属性を見る
            let attributes = std::fs::metadata(&path).ok().map(|metadata| {
                (
                    metadata.len(),
                    metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                )
            });
            (path, attributes)
        })
        .collect();
    stamp.sort();
    stamp
}

/// 設定と履歴のファイルの、ある時点の控え
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Seen {
    settings: Stamp,
    history: Stamp,
}

impl Seen {
    pub fn now(dir: &Path, history_dir: &Path) -> Self {
        Self {
            settings: settings_stamp(dir),
            history: history_stamp(history_dir),
        }
    }
}

fn settings_stamp(dir: &Path) -> Stamp {
    stamp(settings_files::FILE_NAMES.iter().map(|name| dir.join(name)))
}

fn history_stamp(history_dir: &Path) -> Stamp {
    let entries = std::fs::read_dir(history_dir)
        .into_iter()
        .flatten()
        .flatten();
    stamp(
        entries
            .map(|entry| entry.path())
            .filter(|path| history_store::is_device_file(path)),
    )
}

/// OS の知らせが来ない置き場のために、設定と履歴のファイルの大きさと更新時刻を見に行き、変わっていたら知らせる。
/// 返したものを手放すと止まる
fn poll(
    dir: PathBuf,
    history_dir: PathBuf,
    mut seen: Seen,
    every: Duration,
    sender: mpsc::Sender<Changed>,
) -> mpsc::Sender<()> {
    let (stop, stopped) = mpsc::channel::<()>();
    thread::spawn(move || {
        // 最初の1回は待たずに見る。読んでからここまでの変化は、OS の知らせには出ないため
        let mut wait = Duration::ZERO;
        while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(wait) {
            wait = every;
            let next = Seen::now(&dir, &history_dir);
            let changed = Changed {
                settings: next.settings != seen.settings,
                history: next.history != seen.history,
            };
            seen = next;
            if changed != Changed::default() && sender.send(changed).is_err() {
                return;
            }
        }
    });
    stop
}

fn classify(
    settings_dir: &Path,
    targets: &[PathBuf],
    history_dir: &Path,
    paths: &[PathBuf],
) -> Changed {
    let mut changed = Changed::default();
    for path in paths {
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            continue;
        };
        let name = name.to_string_lossy();
        if parent == history_dir && history_store::is_device_file(path) {
            changed.history = true;
        } else if (parent == settings_dir && settings_files::FILE_NAMES.contains(&name.as_ref()))
            || targets.contains(path)
        {
            changed.settings = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    // Windows は symlink を張るのに権限が要るので、Unix だけで確かめる
    #[cfg(unix)]
    #[test]
    fn notices_links_re_pointed() {
        use std::os::unix::fs::symlink;
        let root = crate::test_support::TempDir::new("settings-watch-links");
        let dir = root.join("Mawok");
        let dotfiles = root.join("dotfiles");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&dotfiles).unwrap();
        std::fs::write(dotfiles.join("a.toml"), "").unwrap();
        std::fs::write(dotfiles.join("b.toml"), "").unwrap();
        let link = dir.join(settings_files::SETTINGS);
        symlink(dotfiles.join("a.toml"), &link).unwrap();
        let watch = start(
            &dir,
            &dir.join("history"),
            Seen::now(&dir, &dir.join("history")),
            |_| {},
        );
        assert!(!watch.targets_changed(&targets(&dir)));
        std::fs::remove_file(&link).unwrap();
        symlink(dotfiles.join("b.toml"), &link).unwrap();
        assert!(watch.targets_changed(&targets(&dir)));
    }

    /// OS の知らせ（notify）が、見に行く間隔より先に届くか。見に行く分だけでも気づけるので、知らせが来なくなっても
    /// ほかのテストは落ちない。OS ごとの知らせの作りは notify の版で変わるので、CI がどの OS でもここで確かめる。
    /// `change` で設定の置き場と履歴のフォルダーを変え、`wanted` の知らせが届いたかを返す
    fn noticed_before_polling(
        name: &str,
        change: impl Fn(&Path, &Path, usize),
        wanted: fn(Changed) -> bool,
    ) -> bool {
        let dir = crate::test_support::TempDir::new(name);
        let history = dir.join("history");
        let (sender, receiver) = mpsc::channel();
        // 見に行く分は、始めてから `every` たって初めて見に行く。それより前に届いたものは OS の知らせ。
        // 混んだ CI で知らせが遅れても落ちないよう、間隔を長くして待てる時間を取る
        let every = Duration::from_secs(60);
        let deadline = std::time::Instant::now() + every / 2;
        let _watch = start_polling_every(
            dir.path(),
            &history,
            Seen::now(dir.path(), &history),
            every,
            move |changed| {
                let _ = sender.send(changed);
            },
        );
        // FIX: macOS の FSEvents は、見張りが付く前の変化を知らせない。付くまでに変えた分を取りこぼしても落ちないよう、
        // 変えてから知らせが落ち着いて届くまで待ち、届かなければまた変える
        let mut seen = Changed::default();
        for round in 0.. {
            change(dir.path(), &history, round);
            let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) else {
                return false;
            };
            if let Ok(changed) = receiver.recv_timeout(left.min(SETTLE * 2)) {
                seen.settings |= changed.settings;
                seen.history |= changed.history;
                if wanted(seen) {
                    return true;
                }
            }
        }
        unreachable!()
    }

    /// 設定のファイルをその場で書き換える
    #[test]
    fn os_notifications_report_settings_written_in_place() {
        assert!(noticed_before_polling(
            "settings-watch-os-settings",
            |dir, _, round| std::fs::write(
                dir.join(settings_files::SETTINGS),
                format!("a = {round}")
            )
            .unwrap(),
            |seen| seen.settings
        ));
    }

    /// 履歴のファイルを、一時ファイルに書いて差し替える（同期のアプリや、差し替えて保存するエディター）
    #[test]
    fn os_notifications_report_history_replaced() {
        assert!(noticed_before_polling(
            "settings-watch-os-history",
            |_, history, round| {
                std::fs::write(
                    history.join("a1b2.json.tmp"),
                    format!("{{\"round\":{round}}}"),
                )
                .unwrap();
                std::fs::rename(history.join("a1b2.json.tmp"), history.join("a1b2.json")).unwrap();
            },
            |seen| seen.history
        ));
    }

    /// 読んでから見張りを始めるまでの間に変わった分を、次に見に行くのを待たずに知らせる
    #[test]
    fn reports_changes_made_between_reading_and_watching() {
        let dir = crate::test_support::TempDir::new("settings-watch-gap");
        let history = dir.join("history");
        let before = Seen::now(dir.path(), &history);
        std::fs::write(dir.join(settings_files::SETTINGS), "a = 1").unwrap();
        let (sender, receiver) = mpsc::channel();
        let start = |read_from: Seen| {
            let sender = sender.clone();
            start_polling_every(
                dir.path(),
                &history,
                read_from,
                Duration::from_secs(600),
                move |changed| {
                    let _ = sender.send(changed);
                },
            )
        };
        let _watch = start(before);
        let changed = receiver.recv_timeout(Duration::from_secs(60)).unwrap();
        assert!(changed.settings);
        assert!(!changed.history);
    }

    #[test]
    fn polling_notices_changes_without_os_notifications() {
        let dir = crate::test_support::TempDir::new("settings-watch-poll");
        let history = dir.join("history");
        std::fs::create_dir_all(&history).unwrap();
        std::fs::write(dir.join(settings_files::SETTINGS), "a = 1").unwrap();
        // 続けて書くと、時刻の刻み (Windows は約 15 ms) の中に収まり、更新時刻が変わらないことがあるので、前の版を過去にしておく
        std::fs::File::options()
            .write(true)
            .open(dir.join(settings_files::SETTINGS))
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(10))
            .unwrap();
        let (sender, receiver) = mpsc::channel();
        let _stop = poll(
            dir.path().to_path_buf(),
            history.clone(),
            Seen::now(dir.path(), &history),
            Duration::from_millis(10),
            sender,
        );
        // 書き込みは切り詰めと書き足しの2回の変化に見えることがあるので、アプリと同じく続けて届いた分をまとめる
        let next = || {
            let mut changed = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
            while let Ok(more) = receiver.recv_timeout(Duration::from_millis(100)) {
                changed.settings |= more.settings;
                changed.history |= more.history;
            }
            changed
        };
        // 同じ長さの中身に書き換えても、更新時刻で気づく
        std::fs::write(dir.join(settings_files::SETTINGS), "a = 2").unwrap();
        assert_eq!(
            next(),
            Changed {
                settings: true,
                history: false
            }
        );
        std::fs::write(history.join("a1b2.json"), "{}").unwrap();
        assert_eq!(
            next(),
            Changed {
                settings: false,
                history: true
            }
        );
        // 設定でも履歴でもないファイルでは知らせない
        std::fs::write(dir.join("notes.txt"), "").unwrap();
        assert!(receiver.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn picks_only_the_settings_files_and_history_files() {
        let dir = PathBuf::from("/sync/Mawok");
        let targets = [PathBuf::from("/dotfiles/mawok/snippets-mac.toml")];
        let history = dir.join("history");
        let changed = |path: &str| classify(&dir, &targets, &history, &[PathBuf::from(path)]);
        assert!(changed("/sync/Mawok/settings.toml").settings);
        // symlink の先は、名前が違っても選び、先のフォルダーのほかのファイルは選ばない
        assert!(changed("/dotfiles/mawok/snippets-mac.toml").settings);
        assert_eq!(changed("/dotfiles/mawok/settings.toml"), Changed::default());
        assert!(changed("/sync/Mawok/history/a1b2.json").history);
        assert_eq!(changed("/sync/Mawok/settings.toml.tmp"), Changed::default());
        assert_eq!(changed("/sync/Mawok/notes.txt"), Changed::default());
        assert_eq!(
            changed("/sync/Mawok/history/a1b2.json.tmp"),
            Changed::default()
        );
        assert_eq!(
            changed("/sync/Mawok/history/a1b2.broken-20261107-000000.json"),
            Changed::default()
        );
    }

    #[test]
    fn ignores_opening_and_reading_but_not_writing() {
        use notify::event::{AccessKind, AccessMode, CreateKind, EventKind, ModifyKind};
        assert!(!is_change(&EventKind::Access(AccessKind::Open(
            AccessMode::Any
        ))));
        assert!(!is_change(&EventKind::Access(AccessKind::Close(
            AccessMode::Read
        ))));
        assert!(is_change(&EventKind::Access(AccessKind::Close(
            AccessMode::Write
        ))));
        assert!(is_change(&EventKind::Modify(ModifyKind::Any)));
        assert!(is_change(&EventKind::Create(CreateKind::File)));
    }
}
