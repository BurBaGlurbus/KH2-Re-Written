//! The Android app (`docs/ANDROID.md`): Android starts it here, and it runs
//! the game from the launcher in this process (`kh2rw::android`). The player
//! copies the collection's folder into the app's external files folder
//! (`/Android/data/<package>/files/`); settings, manifests and saves go in
//! its internal one.
#![cfg(target_os = "android")]

use bevy::android::{ANDROID_APP, android_activity::AndroidApp};
use bevy::app::AppExit;
use std::ffi::CString;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

/// The engine's own messages (it prints them), beside the game's folder so a
/// player can copy the file off the phone over USB.
const LOG_FILE: &str = "KH2RW-log.txt";

/// Called by the activity glue (android-activity's NativeActivity) on its own
/// thread once the activity starts.
#[allow(unsafe_code)] // an exported, unmangled name is how the glue finds it
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let data = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp/kh2rw"));
    let games = app.external_data_path().unwrap_or_else(|| data.clone());
    let _ = ANDROID_APP.set(app);
    forward_output(&games.join(LOG_FILE));
    println!(
        "KH2 Re:Written {} for Android; game folder goes in {}",
        env!("CARGO_PKG_VERSION"),
        games.display()
    );
    let code = match kh2rw::android::run(data, games) {
        AppExit::Success => 0,
        AppExit::Error(code) => code.get().into(),
    };
    println!("exit {code}");
    // Leave the process: Android may keep it and start the activity again,
    // and a second run would find ANDROID_APP still holding this activity.
    std::process::exit(code);
}

/// Android throws away what a program prints. Route stdout and stderr (the
/// engine's messages and any panic) through a pipe to logcat and a file.
#[allow(unsafe_code)] // pipe and dup2: no safe wrapper in std
fn forward_output(path: &Path) {
    let mut fds = [0; 2];
    // SAFETY: `fds` has room for the two descriptors pipe writes.
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return;
    }
    // SAFETY: both are open descriptors; dup2 replaces 1 and 2 atomically.
    unsafe {
        libc::dup2(fds[1], libc::STDOUT_FILENO);
        libc::dup2(fds[1], libc::STDERR_FILENO);
    }
    // SAFETY: the read end was just made by pipe and nothing else owns it.
    let read = unsafe { <File as std::os::fd::FromRawFd>::from_raw_fd(fds[0]) };
    let mut file = File::create(path).ok();
    let tag = CString::new("KH2RW").unwrap_or_default();
    let _ = std::thread::Builder::new()
        .name("output".into())
        .spawn(move || {
            for line in BufReader::new(read).lines() {
                let Ok(line) = line else { break };
                if let Some(file) = file.as_mut() {
                    let _ = writeln!(file, "{line}");
                    let _ = file.flush();
                }
                if let Ok(text) = CString::new(line) {
                    // SAFETY: both strings are NUL-terminated and outlive the call.
                    unsafe {
                        android_log_sys::__android_log_write(
                            android_log_sys::LogPriority::INFO as _,
                            tag.as_ptr(),
                            text.as_ptr(),
                        );
                    }
                }
            }
        });
}
