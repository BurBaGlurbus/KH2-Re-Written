# T805 — A mission's start banner leaves when it has played (#174, #175)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T805 |
| **Gate** | G-HUD, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25) |
| **Prerequisites** | T556 (the mission start banner) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): the sa::COUNTDOWN vtable dump in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\vtc\`. Runs: `%USERPROFILE%\kh2-issues-out\pass-20261125\letter*`.

## Found

In the T800 letter-job run the READY / GO! banner was still on screen at ticks 280, 330 and 400. `visual::mission_banner` drew the banner's group at its age for as long as the start overlay ran, holding its last frame once the group had played out.

The original's sa::COUNTDOWN (vtable 0x1405b9128) has its update at slot +8, FUN_1402dbb60: it steps its sprite (FUN_14016b3c0) and, once the sprite has played out (FUN_140166e90), calls its owner's slot +0x20, which deletes it. A group that loops never plays out and stays.

## Changes

- `visual::mission_banner::quads` draws nothing once the banner's group has finished (the round digits go with it).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p visual --locked` | PASS |
| Letter job run after the change (`letter3`) | PASS: the countdown's "1" on screen at tick 150; no banner at 330 or 400 (it was there at both before) |
| Side by side with the installed game | NOT RUN |

## Verdict

PASS for the trace and the change; installed-game comparison NOT RUN.
