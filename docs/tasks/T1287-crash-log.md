# T1287: crash log and crash dialog

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | owner request 2026-12-13: "a comprehensive crash log system, with a Windows dialog and a copy error code, with also a crash log.txt with all the info on why it crashed". A rewrite feature, not part of the original game; no gameplay gate moves. |
| **Owner** | crash log thread, 2026-12-13. |
| **Prerequisites** | T433 (one window host: the parts run in the launcher's process or its child), T1160 (Graphics API setting). |
| **Build/source identity** | dev build of local main at 9c175274 plus this change; the installed Steam KH2FM PC build, selected-source validated by the room run (source manifest 02, arena config 07). |

## What was built

- New package `source/crash_report` (no game data; the Windows calls sit
  in its `windows` module, the only place unsafe code is allowed, as in
  `audio` and `movie`).
- `KH2RW.exe`'s `main` installs it first and runs every program inside
  `crash_report::run`:
  - Every panic is recorded by the panic hook (message, file:line:column,
    thread, the std backtrace, and the return addresses as
    `module+offset` for builds without symbols); the previous hook still
    prints as before. A panic that reaches `main` is the crash; panics a
    part catches itself (load threads, the early GPU device) are listed
    under "Earlier panics this run (caught)".
  - Native faults no handler takes (access violation, illegal instruction,
    divide by zero...) go through an unhandled-exception filter, reported
    from a thread of its own (the faulting one may be short of stack). The
    process then ends with the fault's code, as before.
  - The double-clicked launcher (no arguments) also reports a failure exit
    (the launcher part rejected), as "stopped with an error".
  - stdout and stderr are copied: each standard handle points at a pipe
    whose thread passes every byte on to the old handle (console, the
    launcher's pipe to a child, a file, or nothing) and keeps the last 200
    lines (colour codes stripped). At exit or crash the old handles go
    back and a marker sent down each pipe tells when everything before it
    was passed on (asking the pipe how full it is waits behind the
    thread's own read, which hung the first try).
- `crash log.txt` holds: error code, what happened, message, where, thread;
  local and UTC time and run length; version, the commit the build was
  made from (`KH2RW_COMMIT`, set by `tools/Build-Launcher.ps1`, with
  `+changes` when the checkout had edits), the commit checked out in the
  Git folder above the executable now (read from `.git`, no Git needed),
  profile, target, executable path, date and size; arguments, process id,
  working folder, `WGPU_BACKEND` / `KH2RW_SETTINGS_FILE` /
  `KH2RW_UNDER_LAUNCHER` / `RUST_LOG`; game state (program, part last
  loaded, Graphics API setting, GPU name, backend, device type and
  driver); Windows edition, release and build, CPU, memory and this
  program's memory; backtrace from the panic site; return addresses;
  earlier panics; last 200 output lines.
- Where: beside the executable, else the data folder
  (`launcher::install::data_dir`), else the temporary folder. A newer
  crash overwrites it. The last stderr line names the file, so the
  launcher's problem screen shows it for a child.
- Error code `KH2-XXXX-XXXX`: FNV-1a of where it happened and the message
  with digits left out, so the same fault keeps its code across runs and
  addresses.
- Dialog: the common-controls 6 task dialog (borrowed through an activation
  context, since the executable has no manifest), error icon, "KH2
  Re:Written crashed", the code, the message, the place and the log's
  path; buttons Copy error code (stays open, footer says it was copied),
  Open crash log (opens it in the .txt program), Close. A plain message
  box (OK copies) if the task dialog cannot load. Copy puts one line on
  the clipboard: code, name, version, commit, first line of the message,
  place.
- No dialog for unattended runs (`--autoplay`, `--*-tour`, `--soak`,
  `--room-survey`), the chain test (`KH2RW_CHAIN`) or
  `KH2RW_CRASH_DIALOG=0`; the log is written either way.
- `KH2RW_TEST_CRASH=panic` / `native` crashes on purpose at start.

## Evidence (local, not committed)

- `cargo test -p crash_report`: 1 passed (code ignores digits, log layout,
  UTC date, colour-code strip).
- `cargo clippy -p crash_report --all-targets -- -D warnings`: clean.
- `cargo clippy -p main -p crash_report --no-deps --all-targets --locked -- -D warnings`:
  two findings, `test_room/room_simulate.rs` and `world_map/made.rs`, both
  outside this change; none in it.
- `KH2RW.exe --version` with `KH2RW_TEST_CRASH=panic`,
  `KH2RW_CRASH_DIALOG=0`: exit 101, `target\debug\crash log.txt` with every
  section, code KH2-3958-79B7, backtrace from `test_crash_from_env`.
- Same with `native`: exit 0xC0000005, log "ACCESS_VIOLATION
  (0xC0000005)", "Tried to write to address 0x10".
- With the dialog: found by UI Automation, screenshot taken, Copy pressed
  with TDM_CLICK_BUTTON: clipboard held `KH2-3958-79B7 | KH2 Re:Written
  1.1.0 (commit not recorded) | test crash requested by
  KH2RW_TEST_CRASH=panic | source\crash_report\src\lib.rs:152:24`, footer
  changed; the process waited until Close.
- `KH2RW.exe --version` and a usage error: same output and exit codes (0,
  1) as before, no log written.
- Unattended room (`--autoplay`, arena 07) for 75 s: Bevy's log reached
  the redirect file, captures written, no crash log.

## Checks

| Check | Result |
| --- | --- |
| crash_report unit test | PASS |
| clippy, crash_report | PASS |
| clippy, main lib (`--no-deps`): nothing in the changed files; two findings in other threads' uncommitted files stopped it before the `KH2RW` binary | PASS for own files; binary NOT RUN |
| dev build of KH2RW | PASS |
| forced panic, native fault, dialog Copy/Close | PASS |
| ordinary output and exit codes | PASS |
| short unattended room run | PASS |
| release build through `build.bat` (commit recorded) | NOT RUN |
| a real crash in play, the child-under-launcher path | NOT RUN |
| stack overflow and abort (Windows ends those without the filter) | not covered |

## Uncertainty

- Release builds have no symbols, so the std backtrace shows fewer names;
  the module+offset list is there to symbolize against the same build.
- Output from C code writing straight to the C runtime's stderr is not in
  the last lines (it never reaches the standard handle).

## Verdict

PASS at unit, build and forced-crash level; a crash in real play NOT RUN.

## Next task

Turn on line tables for release builds if names in release backtraces are
wanted (costs build time); same system for Mythril Studio and KHC.
