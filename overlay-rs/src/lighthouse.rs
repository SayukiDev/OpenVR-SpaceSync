// SPDX-License-Identifier: AGPL-3.0-only
// Linux lighthouse log & BLE stub (mirrors src/overlay/Lighthouse_linux.cpp).

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static LOG_MUTEX: OnceLock<Mutex<()>> = OnceLock::new();

pub fn data_dir() -> PathBuf {
    let dir = if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            PathBuf::from(xdg).join("SpaceSync")
        } else {
            default_data_dir()
        }
    } else {
        default_data_dir()
    };
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn default_data_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME")
        && !home.is_empty() {
            return PathBuf::from(home).join(".local/share/SpaceSync");
        }
    PathBuf::from("/tmp/SpaceSync")
}

pub fn note(message: &str) {
    let lock = LOG_MUTEX.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().ok();
    let path = data_dir().join("lighthouse.log");
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let (y, m, d, hh, mm, ss) = local_timestamp();
    let _ = writeln!(file, "{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02} app: {message}");
}

fn local_timestamp() -> (i32, i32, i32, i32, i32, i32) {
    // SAFETY: libc::time and libc::localtime_r with valid pointers.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        (
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec,
        )
    }
}

pub fn available() -> bool {
    false
}

pub fn availability_error() -> &'static str {
    "Base station power control is not available on Linux yet. Use Base Station Manager instead."
}
