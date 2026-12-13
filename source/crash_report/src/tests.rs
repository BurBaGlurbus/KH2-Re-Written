use super::*;

/// The code ignores digits (the same fault on another run or at another
/// address keeps its code), and the log carries the crash and each section.
#[test]
fn log_text_and_error_code() {
    let crash = |message: &str| Crash {
        kind: Kind::Panic,
        message: message.to_owned(),
        location: "source/main/src/area.rs:12:5".to_owned(),
        thread: "main (ThreadId(1))".to_owned(),
        code_seed: format!("source/main/src/area.rs:12:5|{message}"),
        backtrace: vec!["   0: area::load".to_owned()],
        frames: Vec::new(),
    };
    let a = crash("index 7 out of range\nfor a list of 3");
    let b = crash("index 9 out of range\nfor a list of 4");
    let code = a.code();
    assert_eq!(code, b.code());
    assert_ne!(code, crash("another message").code());
    assert!(code.starts_with("KH2-") && code.len() == 13, "{code}");

    let build = Build {
        name: "KH2 Re:Written",
        version: "1.1.0",
        commit: Some("abc123"),
    };
    let sections = [("Build".to_owned(), vec!["Version: 1.1.0".to_owned()])];
    let text = report_text(&a, &build, &sections);
    assert!(text.starts_with("KH2 Re:Written crash log\n"), "{text}");
    assert!(text.contains(&format!("Error code: {code}\n")), "{text}");
    assert!(
        text.contains("Message: index 7 out of range\n    for a list of 3\n"),
        "{text}"
    );
    assert!(text.contains("\n-- Build --\nVersion: 1.1.0\n"), "{text}");

    assert_eq!(
        utc_text(UNIX_EPOCH + Duration::from_secs(1_765_660_000)),
        "2025-12-13 21:06:40 UTC"
    );
    assert_eq!(strip_ansi("\u{1b}[2m2026\u{1b}[0m INFO hi"), "2026 INFO hi");
}
