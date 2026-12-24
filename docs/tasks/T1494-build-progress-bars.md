# T1494 — Progress bars in build.bat

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1494 |
| **Gate** | none moved (build tooling; no game code changes) |
| **Owner** | Claude (project thread; the owner's request, 2026-12-20: "make a progress bar appear for each compiling thing on the build.bat") |
| **Prerequisites** | T126 (`tools/Build-Launcher.ps1`) |
| **Build/source identity** | local `main` at `c0056963` with this change (and other threads' uncommitted work in the checkout at build time); pinned toolchain 1.99.0. No game data read. |

## What changed

`build.bat` has one compile step, the `cargo build` in `tools/Build-Launcher.ps1`. In a console window that step now draws, at the bottom of the window, one line with a bar for each crate being compiled and one line for the whole build:

```
   Compiling visual v0.1.0 [=========>              ] 0:12 of about 0:31
   Compiling main v1.1.0   [=>                      ] 0:02 of about 2:10
    Building whole build   [======================> ] 425/427, 0:44
```

1. New `tools/Cargo-Progress.ps1` (`Invoke-CargoWithProgress`). It starts Cargo with both output streams piped, reads "Compiling ..." from standard error (a crate starts) and the JSON messages from standard output (a step of a crate is done), and redraws ten times a second. Each finished crate leaves `Compiled <name> in <time>`; warnings, errors and Cargo's `Finished` line are printed as Cargo wrote them, in colour.
2. Cargo does not report how far a crate is. A crate's bar is its time so far against the time the same steps took the last time they were compiled; a package's build script, library and program are timed apart, so a build that only links the program again is not measured against one that compiled the library. The times and the number of steps in the whole build are kept in `.local/build-progress/launcher-<profile>.json` (not in Git). With no time on record (a first build, a new crate) the bar is a moving marker with the time so far, and the whole-build line counts steps without a total.
3. `Build-Launcher.ps1` uses it unless `-NoProgress` is given. When standard error is not a console (redirected output, another program capturing it) or the console refuses escape sequences, the function returns nothing and the script runs Cargo exactly as before. The JSON lines, the exit code test, the rename and the printed launcher path are unchanged.

## Checks

| Check | Result |
| --- | --- |
| Synthetic three-crate workspace with slow build scripts, first build (no history): moving markers, `Compiled` lines, a warning printed whole, exit 0 | PASS |
| Same workspace, second build after edits: `0:02 of about 0:05` style bars for two crates at once, whole build `2/7`; a rebuild of only a library measured against that step alone (`of about 0:04`) | PASS |
| Same workspace with a type error: the error printed whole, bars cleared, exit 101 | PASS |
| `build.bat` in a terminal, release, `main` recompiled: `Compiling main v1.1.0 [==========> ] 0:01 of about 0:03`, `426/427`, launcher path printed, "Build finished with exit code 0." | PASS |
| `build.bat` while the launcher was running (rename refused): "Build finished with exit code 1.", as before this change | PASS |
| `build.bat -NoProgress`, and `Build-Launcher.ps1` with output captured: Cargo's own output, exit 0, launcher path | PASS |
| A clean release build of the whole workspace (hundreds of crates on screen at once) | NOT RUN |
| The synthetic workspace in a console window of its own (120x30): bars drawn with no error, exit 0 | PASS |
| The bars in a window opened by double-clicking `build.bat`, looked at by eye (the bars above were read in a terminal tab) | NOT RUN |
| `cargo fmt`, `cargo clippy`, `cargo test` | NOT RUN (no Rust changed) |

## Uncertainty

- The times are estimates from the last build. A crate that waits for its dependencies between its build script and its library has that wait in its time.
- A package whose number of steps changes between builds (a dependency gained or lost a build script) can keep its line until the build ends; the next successful build corrects the record.
- Standard error and standard output are two pipes, so `Compiled` lines and a crate's warnings can swap places by a line.

## Verdict

PASS at the level of the runs above; a clean whole-workspace build and a look at a double-clicked window NOT RUN.

## Next task

None. `tools/Build-Android.ps1` (`build-mobile.bat`) still shows Cargo's own output; it can call the same function.
