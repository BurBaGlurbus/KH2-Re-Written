//! The Android app (`docs/ANDROID.md`): Android starts it here, and it runs
//! the game from the launcher in this process (`kh2rw::android`). With the
//! All files access permission, the game copy, settings, manifests and saves
//! live in `Internal storage/KH2RW`, which uninstalling leaves alone; without
//! it, in the app's own folders (`kh2rw::app_storage`).
#![cfg(target_os = "android")]

use bevy::android::{ANDROID_APP, android_activity::AndroidApp};
use bevy::app::AppExit;
use jni::objects::{JObject, JValue};
use jni::{JavaVM, jni_sig, jni_str};
use kh2rw::app_storage::{self, OldFolders, SHARED_FOLDER};
use kh2rw::launcher::StorageNotice;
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
    let internal = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp/kh2rw"));
    let external = app.external_data_path().unwrap_or_else(|| internal.clone());
    // Checked at every start; the app closes whenever it leaves the screen,
    // so coming back from Android's settings page starts it (and checks)
    // again.
    let access = all_files_access(&app);
    let _ = ANDROID_APP.set(app);
    let shared = app_storage::shared_storage_root(&external)
        .unwrap_or_else(|| PathBuf::from("/storage/emulated/0"))
        .join(SHARED_FOLDER);
    let old = OldFolders { internal, external };
    let settled = app_storage::settle(&old, Some(&shared), access);
    forward_output(&settled.log_dir.join(LOG_FILE));
    println!(
        "KH2 Re:Written {} for Android; All files access {access:?}; data in {}; game folder goes in {}",
        env!("CARGO_PKG_VERSION"),
        settled.data.display(),
        settled.games.display()
    );
    for line in &settled.log {
        println!("storage: {line}");
    }
    let notice = (!settled.notice.is_empty()).then(|| StorageNotice {
        lines: settled.notice,
        allow: settled.ask.then_some(open_all_files_settings as fn()),
    });
    let code = match kh2rw::android::run(settled.data, settled.games, notice) {
        AppExit::Success => 0,
        AppExit::Error(code) => code.get().into(),
    };
    println!("exit {code}");
    // Leave the process: Android may keep it and start the activity again,
    // and a second run would find ANDROID_APP still holding this activity.
    std::process::exit(code);
}

/// This process's Java VM, from the activity glue.
#[allow(unsafe_code)] // the raw pointer android-activity hands out
fn java_vm(app: &AndroidApp) -> JavaVM {
    // SAFETY: android-activity's pointer to the process's JavaVM, valid for
    // the life of the process.
    unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }
}

/// Whether the app may read and write shared storage with plain file paths
/// (`Environment.isExternalStorageManager()`, the All files access
/// permission). None before Android 11, which has no such permission, or if
/// the call fails.
fn all_files_access(app: &AndroidApp) -> Option<bool> {
    java_vm(app)
        .attach_current_thread(|env| -> jni::errors::Result<Option<bool>> {
            let sdk = env
                .get_static_field(
                    jni_str!("android/os/Build$VERSION"),
                    jni_str!("SDK_INT"),
                    jni_sig!(jint),
                )?
                .i()?;
            if sdk < 30 {
                return Ok(None);
            }
            let granted = env
                .call_static_method(
                    jni_str!("android/os/Environment"),
                    jni_str!("isExternalStorageManager"),
                    jni_sig!("()Z"),
                    &[],
                )?
                .z()?;
            Ok(Some(granted))
        })
        .ok()
        .flatten()
}

/// Opens Android's All files access page for this app, or the general list
/// where a phone has no per-app page.
#[allow(unsafe_code)] // the activity's raw reference from the glue
fn open_all_files_settings() {
    let Some(app) = ANDROID_APP.get() else {
        return;
    };
    let vm = java_vm(app);
    let open = |with_package: bool| {
        vm.attach_current_thread(|env| -> jni::errors::Result<()> {
            // SAFETY: the glue's global reference to the activity, alive
            // while the app runs; JObject never deletes it.
            let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
            let intent = if with_package {
                let name = env
                    .call_method(
                        &activity,
                        jni_str!("getPackageName"),
                        jni_sig!("()Ljava/lang/String;"),
                        &[],
                    )?
                    .l()?;
                let prefix = env.new_string("package:")?;
                let text = env
                    .call_method(
                        &prefix,
                        jni_str!("concat"),
                        jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                        &[JValue::Object(&name)],
                    )?
                    .l()?;
                let uri = env
                    .call_static_method(
                        jni_str!("android/net/Uri"),
                        jni_str!("parse"),
                        jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                        &[JValue::Object(&text)],
                    )?
                    .l()?;
                let action =
                    env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
                env.new_object(
                    jni_str!("android/content/Intent"),
                    jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
                    &[JValue::Object(&action), JValue::Object(&uri)],
                )?
            } else {
                let action =
                    env.new_string("android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION")?;
                env.new_object(
                    jni_str!("android/content/Intent"),
                    jni_sig!("(Ljava/lang/String;)V"),
                    &[JValue::Object(&action)],
                )?
            };
            env.call_method(
                &activity,
                jni_str!("startActivity"),
                jni_sig!("(Landroid/content/Intent;)V"),
                &[JValue::Object(&intent)],
            )?;
            Ok(())
        })
    };
    if let Err(e) = open(true) {
        println!("storage: per-app All files access page failed ({e}); opening the list");
        if let Err(e) = open(false) {
            println!("storage: could not open the All files access settings ({e})");
        }
    }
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
