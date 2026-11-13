# Contributing

This repository rewrites Kingdom Hearts II Final Mix for Windows, reading the owner's own Steam installation at runtime. Read [AGENTS.md](AGENTS.md) for the rules, [ARCHITECTURE.md](ARCHITECTURE.md) for where things are, and [docs/fidelity-contract.md](docs/fidelity-contract.md) for what counts as established.

## Setup

- Windows, or Linux with the packages in [docs/LINUX.md](docs/LINUX.md) (not yet tested on a Linux machine). The Rust toolchain is pinned in `rust-toolchain.toml` (Rust 1.99.0); rustup installs it on first use.
- Put the Cargo bin directory (`%USERPROFILE%\.cargo\bin`) on `PATH`.
- Running the game needs your own legitimate Steam install of KH2 Final Mix. Nothing from it goes into the repository.

## Local builds and disk use

On Linux, `./build.sh` does what `build.bat` does; see [docs/LINUX.md](docs/LINUX.md). The Android test app has its own script, `tools/Build-Android.ps1`; see [docs/ANDROID.md](docs/ANDROID.md). The rest of this section describes Windows.

Use `build.bat` for the optimized launcher with the optional `skate3` feature;
it runs `powershell -NoProfile -File tools/Build-Launcher.ps1 -Skate3`. Without
`-Skate3` the helper builds the plain KH2FM launcher, and `-Debug` uses the
faster development profile. This builds one binary instead
of every research probe. The helper prints the launcher path;
add `-Timings` to write a Cargo report under `target/cargo-timings/`.
Cargo cannot give a binary a name with a space, so the helper renames Cargo's
`KH2RW.exe` to `KH2RW Launcher.exe`. The game and the model/image viewers run
inside it. The game's parts (launcher, title, world map, field, event) share one
process and window: a hand-over loads the next part behind the loading screen
(`source/main/src/host.rs`). The developer test list and the viewers still start
the executable again with a program name (`title`, `room`, `model_inspector`,
`image_inspector`, ...). The helper then removes every other
`.exe` (with its `.pdb`/`.d`) that earlier Cargo builds left in
`target/release/` or `target/debug/`, so only `KH2RW Launcher.exe` remains;
`cargo build` or `cargo run` writes a probe again from its cache when asked.

Development and test builds keep workspace file/line backtraces but omit full
type/variable symbols and dependency symbols. Incremental compilation stays on
for quick edits. For workspace variable/type debugging, use
`cargo build -p main --bin KH2RW --profile dev-symbols --locked`;
its larger cache lives in `target/dev-symbols/`. Third-party debugging can opt
in with `--config 'profile.dev-symbols.package."*".debug=2'` as well.

Windows builds use Rust's bundled `rust-lld.exe`; the Windows SDK/MSVC libraries
are still required. No native-CPU flags or floating-point rule changes are used.
Release optimization settings are unchanged. Build dependencies once, then keep
the cache: deleting it before each build makes the next build cold again.
Use one build invocation at a time when measuring speed; simultaneous release
and development builds compete for CPU and memory even with separate caches.

Test-free CLI adapters omit empty unit-test/benchmark harnesses. Their code is
still compiled by workspace builds and all-target Clippy. If you add tests to
one of these adapters, remove its `test = false` entry in the crate manifest.
The libraries, launcher and model inspector retain their actual tests.

The generated-data CPU benchmark for animated mesh uploads is
`cargo run -p main --example mesh_update_bench --release --features skate3 --locked`.
Use the same feature set as your regular build to reuse dependency artifacts.
It compares vertex-buffer replacement with allocation reuse and checks exact
packed vertex bytes. It does not measure whole-game FPS.

To reclaim obsolete **development/test build outputs only**, close any running
debug programs and run `cargo clean --profile dev --locked`. This removes
`target/debug/`, including its executables; it preserves `target/release/`.
Do not use a full `cargo clean` when you want to keep the release launcher.
Symbols, compiled libraries and incremental data are disposable compiler output;
gameplay data, source manifests and saves belong outside the checkout.

A complete `cargo clean --locked` also removes release outputs, all dependency
caches and timing reports. For a minimal runnable checkout, first copy the
launcher outside the checkout and verify the copy, close running programs, clean,
then restore `KH2RW Launcher.exe` to `target/release/`.
This frees the most space but the next compilation must rebuild dependencies.
Keep `.local` settings and private data separate from compiler cleanup.

## Checks

Run these before each commit. Each must pass.

```powershell
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --locked
cargo run -p main --locked -- --frames 180
```

The last command is the smoke run. These commands build the workspace's default
members, which leave out the optional Skate 3 crates
(`source/extras/skateboard/engine`). Those crates turn on extra features in
crates Bevy shares, so building them beside the launcher would compile Bevy a
second time. When a change touches the `skate3` feature or the skateboard
crates, also run:

```powershell
cargo clippy --workspace --features main/skate3 --all-targets --locked -- -D warnings
cargo test --workspace --features main/skate3 --locked
```

They use the same dependency builds as `tools/Build-Launcher.ps1 -Debug -Skate3`. Report a check you did not run as NOT RUN, not as passing.

## Finding and naming files

Use the [folder guide](docs/folder-guide.md) to choose a home for an edit and the
[architecture](ARCHITECTURE.md) to check boundaries. Prefer familiar nouns and
descriptive snake_case filenames. Update all references and current guides with
moves. Older records retain the names used at the time; the guide maps these.

## Making a change

- A nontrivial change gets a task record in `docs/tasks/`. The required fields are listed in AGENTS.md: ID, gate, owner, prerequisites, build and source identity, steps, evidence locations, checks, uncertainty, verdict and next task.
- Verdicts are PASS, FAIL, NOT RUN or BLOCKED. An unknown or skipped check does not pass a gate.
- Add a crate only when a tested behaviour needs the boundary. Do not add empty subsystems.
- Keep reading and decoding (`data`) separate from simulation (`player`, `effect`) and from presentation (`visual`). Renderer, window and input must not change progression.
- Translated game routines note the original function address in a comment or in the task record.

## Keeping private data out of Git

Never commit game data: assets, executable extracts, captures, saves, decompiled output, personal paths or secrets. Tests use generated synthetic bytes.

Private output goes in `.local/` (ignored) or outside the checkout. The default-deny `.gitignore` allows only listed paths. A new allowlist entry needs a provenance review before it is added. Check `git status` before staging, and check the file contents if anything looks like it could reveal a secret.
