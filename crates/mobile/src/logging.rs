//! ログを OS のログに渡す

use std::sync::OnceLock;

/// アプリの側の、OS のログへ書く口
#[uniffi::export(with_foreign)]
pub trait LogSink: Send + Sync {
    fn write(&self, is_problem: bool, message: String);
}

struct Logger(OnceLock<std::sync::Arc<dyn LogSink>>);

static LOGGER: Logger = Logger(OnceLock::new());

impl log::Log for Logger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info && metadata.target().starts_with("mawok")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata())
            && let Some(sink) = self.0.get()
        {
            sink.write(
                record.level() <= log::Level::Warn,
                record.args().to_string(),
            );
        }
    }

    fn flush(&self) {}
}

/// 起動したときに1回だけ呼ぶ
#[uniffi::export]
pub fn start_logging(sink: std::sync::Arc<dyn LogSink>) {
    if LOGGER.0.set(sink).is_ok() && log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}
