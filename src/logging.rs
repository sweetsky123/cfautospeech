//! 文件日志。按天滚动，只追加。`non_blocking` 用独立线程和有界队列，不阻塞界面。

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::util::SubscriberInitExt;

pub fn init(logs_dir: &Path) -> Option<WorkerGuard> {
    if std::fs::create_dir_all(logs_dir).is_err() {
        return None;
    }
    let appender = tracing_appender::rolling::daily(logs_dir, "cfautospeech.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing::Level::INFO)
        .finish()
        .init();
    Some(guard)
}
