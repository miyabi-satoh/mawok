//! 時刻（起動からのミリ秒）を付けて、標準エラーとファイルに1行ずつ書く

use std::{
    fs::File,
    io::Write,
    sync::{Mutex, OnceLock},
    time::Instant,
};

static START: OnceLock<Instant> = OnceLock::new();
static FILE: OnceLock<Mutex<Option<File>>> = OnceLock::new();

pub fn init(path: Option<&str>) {
    START.get_or_init(Instant::now);
    let file = path.and_then(|p| File::create(p).ok());
    let _ = FILE.set(Mutex::new(file));
}

pub fn line(text: String) {
    let t = START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.;
    let line = format!("[{t:>10.1}] {text}\n");
    eprint!("{line}");
    if let Some(lock) = FILE.get()
        && let Ok(mut file) = lock.lock()
        && let Some(file) = file.as_mut()
    {
        let _ = file.write_all(line.as_bytes());
        let _ = file.flush();
    }
}

macro_rules! log {
    ($($t:tt)*) => { $crate::log::line(format!($($t)*)) };
}
pub(crate) use log;
