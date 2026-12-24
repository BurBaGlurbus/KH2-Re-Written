<h1 align="center">Contributing</h1>

<p align="center">
  <b>How to build the project, check a change and keep game data out of Git.</b>
</p>

<p align="center">
  <a href="README.md">README</a> ·
  <b>Contributing</b> ·
  <a href="ARCHITECTURE.md">Architecture</a> ·
  <a href="CREDITS.md">Credits</a>
</p>

This repository rewrites Kingdom Hearts II Final Mix for Windows, reading the owner's own Steam installation at runtime.

> [!CAUTION]
> **Never commit game data:** assets, executable extracts, captures, saves, decompiled output, personal paths or secrets.
> See [Keeping private data out of Git](#keeping-private-data-out-of-git).

| Read this | For |
|---|---|
| [AGENTS.md](AGENTS.md) | The rules |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Where things are |
| [docs/folder-guide.md](docs/folder-guide.md) | Which file to open for a given change |
| [docs/fidelity-contract.md](docs/fidelity-contract.md) | What counts as established |

## Setup

1. Use Windows, or Linux with the packages in [docs/LINUX.md](docs/LINUX.md) (not yet tested on a Linux machine).
2. Install [Rust](https://rustup.rs). The toolchain is pinned in `rust-toolchain.toml` (Rust 1.99.0), and rustup installs it on first use.
3. Put the Cargo bin directory (`%USERPROFILE%\.cargo\bin`) on `PATH`.
4. To run the game, have your own legitimate Steam install of KH2 Final Mix. Nothing from it goes into the repository.

## Building

| Platform | Command | More |
|---|---|---|
| Windows | `build.bat` | Below |
| Linux | `./build.sh` | [docs/LINUX.md](docs/LINUX.md) |
| Android | `tools/Build-Android.ps1` | [docs/ANDROID.md](docs/ANDROID.md) |

On Windows, `build.bat` builds the optimized launcher and prints its path. It runs `powershell -NoProfile -File tools/Build-Launcher.ps1` and passes these options on:

| Option | What it does |
|---|---|
| `-Debug` | Uses the faster development profile |
| `-Timings` | Writes a Cargo report under `target/cargo-timings/` |
| `-NoProgress` | Shows Cargo's own output instead of the progress bars |
| `-Steam` | Builds in the player's Steam, as Valve's test app (App ID 480), and puts `steam_api64.dll` beside the launcher. For private tests of a party over the internet, never for a release |

Build the dependencies once, then keep the cache: deleting it before each build makes the next one cold again.

To publish a release that the launcher's updater offers to players, follow [docs/release/publishing.md](docs/release/publishing.md).

<details>
<summary><b>What the build script does</b></summary>
<br>

- It builds one binary instead of every research probe.
- In a console window it shows a progress bar for each crate being compiled and one for the whole build. A crate's bar is its time so far against the time it took in the last build (kept under `.local/build-progress/`), so a crate compiled for the first time shows a moving marker instead.
- Cargo cannot give a binary a name with a space, so the helper renames Cargo's `KH2RW.exe` to `KH2RW Launcher.exe`.
- It then removes every other `.exe` (with its `.pdb`/`.d`) that earlier Cargo builds left in `target/release/` or `target/debug/`, so only `KH2RW Launcher.exe` remains. `cargo build` or `cargo run` writes a probe again from its cache when asked.

The game and the model/image viewers run inside that one executable; [ARCHITECTURE.md](ARCHITECTURE.md#how-the-program-starts) explains how.

</details>

<details>
<summary><b>Debugging and profiles</b></summary>
<br>

- Development and test builds keep workspace file/line backtraces but omit full type/variable symbols and dependency symbols. Incremental compilation stays on for quick edits.
- For workspace variable/type debugging, use `cargo build -p main --bin KH2RW --profile dev-symbols --locked`. Its larger cache lives in `target/dev-symbols/`.
- Third-party debugging can opt in with `--config 'profile.dev-symbols.package."*".debug=2'` as well.
- Windows builds use Rust's bundled `rust-lld.exe`; the Windows SDK/MSVC libraries are still required.
- No native-CPU flags or floating-point rule changes are used. Release optimization settings are unchanged.

</details>

<details>
<summary><b>Measuring speed</b></summary>
<br>

- Use one build invocation at a time. Simultaneous release and development builds compete for CPU and memory even with separate caches.
- The generated-data CPU benchmark for animated mesh uploads is `cargo run -p main --example mesh_update_bench --release --locked`. Use the same feature set as your regular build to reuse dependency artifacts.
- That benchmark compares vertex-buffer replacement with allocation reuse and checks exact packed vertex bytes. It does not measure whole-game FPS.

</details>

<details>
<summary><b>Freeing disk space</b></summary>
<br>

- **Development and test outputs only:** close any running debug programs and run `cargo clean --profile dev --locked`. This removes `target/debug/`, including its executables, and preserves `target/release/`. Do not use a full `cargo clean` when you want to keep the release launcher.
- **Everything:** `cargo clean --locked` also removes release outputs, all dependency caches and timing reports.
- **A minimal runnable checkout:** copy the launcher outside the checkout and verify the copy, close running programs, clean, then restore `KH2RW Launcher.exe` to `target/release/`. This frees the most space, but the next compilation must rebuild dependencies.

Symbols, compiled libraries and incremental data are disposable compiler output. Gameplay data, source manifests and saves belong outside the checkout. Keep `.local` settings and private data separate from compiler cleanup.

</details>

## Checks

Run these before each commit. Each must pass.

```powershell
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo build --locked
cargo run -p main --locked -- --frames 180
```

The last command is the smoke run.

**Tests:** run only the one or two that cover your change, not the whole suite, which takes very long. GitHub runs all of them on every push.

```powershell
cargo test -p <package> --locked <test name>
```

- Report a check you did not run as NOT RUN, not as passing.
- Keep new tests to the one or two that cover the change.
- These commands build the workspace's default members, which leave out the Android app (`source/android`, built only by `tools/Build-Android.ps1`).
- Test-free CLI adapters omit empty unit-test/benchmark harnesses, but workspace builds and all-target Clippy still compile their code. If you add tests to one of them, remove its `test = false` entry in the crate manifest. The libraries, launcher and model inspector retain their actual tests.

## Making a change

1. **Find its home.** Use the [folder guide](docs/folder-guide.md) to choose a place for the edit and the [architecture](ARCHITECTURE.md) to check boundaries.
2. **Keep the layers apart.** Reading and decoding (`data`) stay separate from simulation (`player`, `effect`) and from presentation (`visual`). Renderer, window and input must not change progression.
3. **Name things plainly.** Prefer familiar nouns and descriptive snake_case filenames. When you move a file, update all references and current guides. Older records retain the names used at the time; the guide maps these.
4. **Add a crate only when a tested behaviour needs the boundary.** Do not add empty subsystems.
5. **Note where a routine came from.** Translated game routines keep the original function address in a comment or in the task record.
6. **Record nontrivial work** in `docs/tasks/`. The required fields are listed in [AGENTS.md](AGENTS.md#task-records): ID, gate, owner, prerequisites, build and source identity, steps, evidence locations, checks, uncertainty, verdict and next task.

Verdicts are PASS, FAIL, NOT RUN or BLOCKED. An unknown or skipped check does not pass a gate.

## Keeping private data out of Git

- **Tests** use generated synthetic bytes, never game files.
- **Private output** goes in `.local/` (ignored) or outside the checkout.
- **The default-deny `.gitignore`** allows only listed paths. A new allowlist entry needs a provenance review before it is added.
- **Before staging,** check `git status`, and check the file contents if anything looks like it could reveal a secret.
