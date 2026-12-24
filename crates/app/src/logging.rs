//! 診断に必要な動きを UTC で残す。

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

const LIMIT: u64 = 1_000_000;
/// 上限を超えて名前を変えたログを残す数
const KEEP: usize = 3;
const NAME: &str = "Mawok";
/// 今書いているログのファイル。設定画面の「ログ」から開く
pub const FILE_NAME: &str = "Mawok.log";

struct RotatingFile {
    dir: PathBuf,
    keep: usize,
    file: Option<File>,
    size: u64,
    buffer: Vec<u8>,
}

impl RotatingFile {
    fn open(dir: &Path, keep: usize) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(FILE_NAME))?;
        let size = file.metadata()?.len();
        let mut this = Self {
            dir: dir.into(),
            keep,
            file: Some(file),
            size,
            buffer: Vec::new(),
        };
        if size >= LIMIT
            && let Err(error) = this.rotate()
        {
            eprintln!("couldn't rotate the log: {error}");
        }
        if let Err(error) = this.prune(keep) {
            eprintln!("couldn't prune old logs: {error}");
        }
        Ok(this)
    }

    fn prune(&self, keep: usize) -> io::Result<()> {
        let mut files: Vec<_> = fs::read_dir(&self.dir)?
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let suffix = name.strip_prefix("Mawok_")?;
                if suffix.ends_with(".log") || suffix.ends_with(".log.bak") {
                    Some((name, entry.path()))
                } else {
                    None
                }
            })
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, path) in files.iter().take(files.len().saturating_sub(keep)) {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        // 古い記録の削除と名前の変更に失敗しても、記録は止めない
        if let Err(error) = self.prune(self.keep.saturating_sub(1)) {
            eprintln!("couldn't prune old logs: {error}");
        }
        let stamp = mawok_core::atomic_file::utc_stamp(SystemTime::now());
        let date = format!(
            "{}-{}-{}_{}-{}-{}",
            &stamp[0..4],
            &stamp[4..6],
            &stamp[6..8],
            &stamp[9..11],
            &stamp[11..13],
            &stamp[13..15]
        );
        let mut suffix = 0;
        let target = loop {
            let tail = if suffix == 0 {
                String::new()
            } else {
                format!("_{suffix}")
            };
            let path = self.dir.join(format!("{NAME}_{date}{tail}.log"));
            if !path.exists() {
                break path;
            }
            suffix += 1;
        };
        // 開いたままでは名前を変えられない OS があるので、先に閉じる
        self.file = None;
        let renamed = fs::rename(self.dir.join("Mawok.log"), target);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(FILE_NAME))?;
        // 名前を変えられなかったら今のファイルに書き続け、上限の分だけ書いてからまた試す（1行ごとに試さない）
        self.size = if renamed.is_ok() {
            file.metadata()?.len()
        } else {
            0
        };
        self.file = Some(file);
        renamed
    }
}

impl Write for RotatingFile {
    /// 1行を書き終えたら、すぐファイルへ書き出す。simplelog の WriteLogger は行ごとに flush を呼ばないので、
    /// 溜めたままだと落ちたときや強制終了で直前の記録が残らない。1行ずつ書くのは、行の途中でファイルを替えないため
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(buf);
        if buf.ends_with(b"\n") {
            self.flush()?;
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        if self.size != 0
            && self.size + self.buffer.len() as u64 > LIMIT
            && let Err(error) = self.rotate()
        {
            eprintln!("couldn't rotate the log: {error}");
        }
        // 書けなかった行は捨てる。残すと、書けない間ずっと溜まり続ける
        let buffer = std::mem::take(&mut self.buffer);
        if self.file.is_none() {
            self.file = Some(
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(self.dir.join(FILE_NAME))?,
            );
        }
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| io::Error::other("log file is closed"))?;
        file.write_all(&buffer)?;
        self.size += buffer.len() as u64;
        file.flush()
    }
}

pub fn init(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "macos")]
    let keep = if crate::view_log::requested() {
        crate::view_log::KEEP_LOGS
    } else {
        KEEP
    };
    #[cfg(not(target_os = "macos"))]
    let keep = KEEP;
    let file = RotatingFile::open(dir, keep)?;
    // zbus（単一起動・トレイ・portal の D-Bus）は、つなぐたびに送ったバイト列まで Info で出し、記録が埋もれるので除く
    let config = simplelog::ConfigBuilder::new()
        .add_filter_ignore_str("zbus")
        // 日をまたいでも追えるよう、日付まで UTC で書く
        .set_time_format_rfc3339()
        .build();
    simplelog::WriteLogger::init(log::LevelFilter::Info, config, file)?;
    record_panics();
    Ok(())
}

/// 落ちた場所をログに残す。リリースのビルドは panic で止まり（`panic = "abort"`）、panic の文は標準エラーにだけ出るので、
/// 残さないと、マニュアルが添えるよう頼むログに落ちた理由が無い。止まる前に呼ばれるので、ここで書く。
/// panic の文は書かない。文字列を切り分ける所の panic は、文にその文字列（テキストの中身）を入れるため
/// （マニュアルの「ログにテキストの中身は残していません」）。リリースのビルドは記号を外すので、バックトレースも書かない
fn record_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info.location().map_or_else(
            || "an unknown location".to_string(),
            |location| {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            },
        );
        log::error!("panicked at {location}");
        log::logger().flush();
        default(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn 記録は改行で終わればflushを待たずにファイルへ書く() {
        let dir = mawok_core::test_support::TempDir::new("log-line");
        let mut file = RotatingFile::open(dir.path(), KEEP).unwrap();
        write!(file, "started").unwrap();
        assert_eq!(fs::read(dir.path().join("Mawok.log")).unwrap(), b"");
        writeln!(file).unwrap();
        assert_eq!(
            fs::read(dir.path().join("Mawok.log")).unwrap(),
            b"started\n"
        );
    }

    #[test]
    fn 上限を超えたログは日付を付けて三件まで残す() {
        let dir = mawok_core::test_support::TempDir::new("rotating-log");
        let mut file = RotatingFile::open(dir.path(), KEEP).unwrap();
        for _ in 0..5 {
            file.write_all(&vec![b'x'; LIMIT as usize]).unwrap();
            file.flush().unwrap();
        }
        let paths: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(paths.len(), 4);
        assert!(paths.contains(&"Mawok.log".to_string()));
        assert_eq!(
            paths
                .iter()
                .filter(|name| name.starts_with("Mawok_") && name.ends_with(".log"))
                .count(),
            3
        );
    }
}
