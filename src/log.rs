//! Minimal append-only logger written next to the host executable.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static LOGGER: OnceLock<Mutex<Logger>> = OnceLock::new();

struct Logger {
    path: PathBuf,
    started: Instant,
}

pub fn init(path: PathBuf) {
    let _ = std::fs::write(&path, b"");
    let _ = LOGGER.set(Mutex::new(Logger {
        path,
        started: Instant::now(),
    }));
}

pub fn write(message: &str) {
    let Some(lock) = LOGGER.get() else {
        return;
    };
    let Ok(logger) = lock.lock() else {
        return;
    };
    let elapsed = logger.started.elapsed().as_millis();
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&logger.path)
    {
        let _ = writeln!(file, "[{unix}.{elapsed:05}] {message}");
    }
}
