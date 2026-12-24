<h1 align="center">Publishing a release</h1>

<p align="center">
  <b>The steps for a new version, and what the launcher needs to offer it to players.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="../fidelity-contract.md">Fidelity contract</a> ·
  <a href="../research/source-and-release-policy.md">Source policy</a> ·
  <a href="../research/supported-builds.md">Supported builds</a> ·
  <a href="provenance.md">Provenance</a> ·
  <b>Publishing</b>
</p>

The launcher offers players a new version when a GitHub release has all four of these:

| What | Rule |
|---|---|
| Tag | `v` and the version: `v1.2` or `v1.2.1`. It must be higher than the version the player has. |
| `KH2RW.Launcher.exe` | The launcher, under exactly this name. (GitHub turns the space of `KH2RW Launcher.exe` into a dot by itself.) |
| `KH2RW.Launcher.exe.sha256` | The SHA-256 of that same file. Without it nothing is offered. |
| Kind | The release GitHub marks "Latest". Drafts and pre-releases are never offered. |

Other files, such as the Android APK, can be in the release too.

## Steps

1. Make the two files, with the new version's number:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools/Prepare-Release.ps1 -Version 1.2.0
   ```

   This sets the version in `Cargo.toml` and `Cargo.lock`, builds the launcher, checks that it says that version, and puts both files in `dist/`.

2. Commit `Cargo.toml` and `Cargo.lock`, and push `main`. The tag is made from what is on GitHub.

3. Publish, in one of two ways:
   - **Website:** Releases, "Draft a new release", type the new tag (`v1.2`), drag in both files from `dist/`, check that "Set as the latest release" is on, Publish.
   - **Command line:** the `gh release create` line that the script printed.

Upload both files before you publish. If you replace the exe later, replace the `.sha256` too: a pair that does not match is refused by every launcher.

## What players see

- As the game starts, the launcher asks GitHub for the latest release, at most once an hour. The start waits 1.5 seconds at most; a later answer is used at the next start.
- A newer version opens "Update now?", with Update and Not now. Not now starts the game, and the question comes back at the next start.
- Update downloads the exe beside the running one, checks its size and hash, swaps the two and starts the new version. The one before is kept as `.old` until that start deletes it.
- The exe keeps the name and folder the player gave it. The game folder, saves, settings and mods are not touched.
- Settings (hold Shift as the game starts) has "Check for updates", on by default.

Versions up to 1.1 have no updater, so their players download the first release that has it by hand.

## Limits

- The hash proves the download is complete and is the file in the release. It cannot prove who made the release: anyone who can publish releases in this repository can send an exe to every player. Keep two-factor sign-in on for that account.
- The exe is not code-signed.
- Windows only. The Android app and Linux builds do not update themselves.
- A launcher inside its checkout (`target/release`) never asks, so a build of yours is not replaced by a release. Copy it to another folder to see the question.

The code is `source/main/src/launcher/update.rs`. A debug build can be pointed at a test server with `KH2RW_UPDATE_TEST_SERVER=http://127.0.0.1:<port>/`, which serves `/latest` (GitHub's JSON) and the files; a release build ignores it.
