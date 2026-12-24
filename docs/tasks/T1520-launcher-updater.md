# T1520: The launcher updates itself from GitHub releases

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1520 |
| **Gate** | launcher / distribution; no gameplay gate |
| **Owner** | Claude, on the owner's request of 2026-12-22 (UTC) |
| **Prerequisites** | T435 (launcher menus), T118 (executable name) |
| **Build/source identity** | KH2RW 1.1.0 from local main at 4556ff22 plus this change; the original has no such thing, so all of it is rewrite design |

## Change

1. `launcher::update`: as the game starts, a thread asks GitHub for the latest release (`ureq` over Windows'
   own TLS), at most once an hour (`update-check.json` in the launcher's data folder). The start waits 1.5
   seconds at most.
2. A release is offered when its version is higher and it holds `KH2RW.Launcher.exe` and its `.sha256`. The
   question has Update and Not now; nothing is downloaded before Update.
3. The exe is written beside the running one as `.new` and its size and SHA-256 are checked. Then the running exe is
   renamed to `.old`, the new one takes its name and starts, and this one closes. The next start deletes
   `.old` and a cut-off `.new`. A failure leaves this version in place and says why.
4. Settings row "Check for updates", on by default. No check from a checkout's own build, in the
   developer's test list, in the story chain test, or off Windows.
5. `tools/Prepare-Release.ps1` and `docs/release/publishing.md` for making a release.

## Checks

The runs used the debug build in a private folder outside the checkout, one window at a time. The release came
from a server on this PC with a small stand-in program as the new exe.

| Check | Verdict |
| --- | --- |
| Unit test `launcher::update` (versions, GitHub's answer, hash file, the two renames) | PASS |
| Clippy and rustfmt on the changed files | PASS (older findings elsewhere in the workspace remain) |
| The real GitHub answer over HTTPS | PASS: v1.1 read, and not offered (it has no `.sha256`) |
| The question on a newer release | PASS (picture seen) |
| A hash that does not match | PASS: refused with the reason, download deleted, exe unchanged |
| A good update | PASS: exe replaced byte for byte, the one before kept as `.old`, new one started |
| A second start within the hour | PASS: GitHub not asked again |
| The next start deletes `.old` and a cut-off `.new` | PASS |
| `Prepare-Release.ps1 -SkipBuild`; the version change it makes, in a copy | PASS |
| `Prepare-Release.ps1 -Version` with its release build | NOT RUN |
| A download from a real GitHub release, and one real version replacing another | NOT RUN (no release has the `.sha256` yet) |
| Linux and Android builds | NOT RUN |

Verdict: PASS against a local server; the first real release is the remaining check.

Next: publish the first release that has the updater, then a second one to see it used.
