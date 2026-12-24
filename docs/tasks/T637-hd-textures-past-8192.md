# T637 — Remastered textures longer than 8192 load: the D3D11 bound, halved only for a smaller device

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #177 (Pride Lands events).
Gate: development of the event player and model loading; no final gate is inferred. Prerequisites: T237 (HD
textures), T632 (found lk00 119 rejected). Build identity: a detached worktree of local `main` at `cdd65249`,
package 0.1.2, with T636 and this change on top. Source: the selected Steam KH2FM build (Steam build 15194255),
validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t636\`
(`t636-notes.md`, section D3D11; decompile `out\d5`, symbols `out\sym1.txt`, references `out\refs1.txt`,
`out\refs2.txt`), plain Ghidra 12.1.4 headless on `ghidra-kh2-t590`, read-only, no MCP. Run:
`%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t637\` (`lk119`, `lk119.err`, `lk119.out`, `run-event.ps1`).

## What the exe does

- The PC exe creates its device with D3D11CreateDevice asking for feature levels 11_1 and 11_0 (FUN_14013ef00),
  whose 2D textures reach 16384 texels a side. So a 704 × 8960 remastered texture is within what its device takes;
  no step that shrinks a remastered texture before it reaches the device was found [U: not searched further].
- The rewrite rejected it in its reader: `hd_image::MAX_SIDE` was 8192, wgpu's default limit. The device itself is
  made with the adapter's limits (Bevy's Functionality priority): the run's log says 32768 on this machine.

## Changes

- `data::hd_image::MAX_SIDE` 8192 → 16384, the D3D11 feature level 11 bound; the RGBA budgets still bound the size.
- `visual::texture_limit` (new): the device's `max_texture_dimension_2d`, read once the renderer is built
  (`TextureLimitPlugin`, logged as `texture_limit`), and `fit`, which halves an image (2 × 2 averages) until both
  sides fit. Before the device is known it assumes wgpu's default 8192.
- `visual::room::rgba_image` and `static_rgba_image` pass their pixels through `fit`; an image that fits is unchanged.
- `host`: the plugin added beside the glow's.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked`, `cargo build --locked --release -p main` | PASS |
| `cargo test --locked --no-fail-fast` | PASS, 1752 passed (with T636; `..\t636\test-full.txt`) |
| New unit tests: an image that fits is unchanged; a tall strip halves to fit with averaged texels; the default limit | PASS |
| lk00 event 119 (`lk119`, frames 150–2100) | PASS: the event loads and plays (before: "replacement inspection dimensions outside bound (704x8960)"); `texture_limit` 32768; Simba and Scar on Pride Rock with the subtitle at 1500; 26 `event_collision` lines: snaps of −20 to +29 units, two leave-and-lands |
| A device below 8960 (the halving at runtime) | NOT RUN: only the unit tests cover it |
| Side by side with the game | NOT RUN |

## Uncertainty

- Which lk model carries the 704 × 8960 texture was not logged.
- On a device that takes less than the texture, it is drawn at half resolution (or less); the exe on such a device
  would not run at all (it needs feature level 11).
- A TEXA texture animation writing into an image that was halved would write past it; the animated environments
  bind the small original textures, so it does not arise in the runs [I].

## Verdict

PASS: Pride Lands event 119 loads and plays with the remastered textures at full size on this machine; the reader's
bound is now the exe's device's; a smaller device gets a halved image instead of a rejected event.

## Next

#177: the four-legged slope tilt (FUN_1403cd220), which the Pride Lands events need most; the other lk events.
