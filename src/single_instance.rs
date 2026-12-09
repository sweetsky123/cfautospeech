//! 单实例锁。lock 文件带心跳，进程崩溃后 30 秒自动失效。

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const STALE_AFTER: Duration = Duration::from_secs(30);

pub enum LockOutcome {
    Acquired(LockGuard),
    AlreadyRunning,
    Unavailable(String),
}

pub struct LockGuard {
    path: PathBuf,
}

impl LockGuard {
    pub fn acquire(path: &Path) -> LockOutcome {
        if let Some(parent) = path.parent() {
            if let Err(error) = fs::create_dir_all(parent) {
                return LockOutcome::Unavailable(error.to_string());
            }
        }
        match create_lock(path) {
            Ok(()) => LockOutcome::Acquired(LockGuard {
                path: path.to_path_buf(),
            }),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if is_stale(path) {
                    let _ = fs::remove_file(path);
                    match create_lock(path) {
                        Ok(()) => LockOutcome::Acquired(LockGuard {
                            path: path.to_path_buf(),
                        }),
                        Err(second) => LockOutcome::Unavailable(second.to_string()),
                    }
                } else {
                    LockOutcome::AlreadyRunning
                }
            }
            Err(error) => LockOutcome::Unavailable(error.to_string()),
        }
    }

    pub fn touch(&self) {
        if let Ok(file) = File::open(&self.path) {
            let _ = file.set_modified(SystemTime::now());
        }
    }
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn create_lock(path: &Path) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let _ = writeln!(file, "{}", std::process::id());
    Ok(())
}

fn is_stale(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .map(|modified| {
            SystemTime::now()
                .duration_since(modified)
                .map(|age| age > STALE_AFTER)
                .unwrap_or(false)
        })
        .unwrap_or(false)
}
