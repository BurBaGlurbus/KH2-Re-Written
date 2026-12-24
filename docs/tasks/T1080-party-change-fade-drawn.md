# T1080 — The field party change's fade is drawn (#206)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-02, requested by burba through the project's coordinator ("work through github issues").
Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T702 (the
party change, its 8-tick fade kept as a number but not drawn). Build identity: local `main` at `e8e9f719` plus
this change, Rust 1.99.0 Windows MSVC, release `KH2RW.exe` built in the shared main folder (another thread's
uncommitted made-cutscene edits were in the working tree; this change touches none of their files). Source: the
selected Steam KH2FM build, validated at the run; the install was only read.

Private evidence (outside the checkout): the T702 decompile of FUN_1403e90e0
(`research\decomp-guided-20261114\t702\out\d3\`) read again, and the run under
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\change206\` (captures, log, `strip.png`).

## What the executable does

FUN_1403e90e0 mode 0 (the change's task) starts FUN_1403b7810 on the leaver's `+0xa08`, from 1 to 0 over
DAT_140623bac (8.0) ticks, unless `+0x9b8` bit 4 is already set. `+0xa08` is the same object alpha the
townspeople's pop-in and pop-out write (`field_npcs`), drawn as the colour alpha. The task has no fade for the
newcomer: FUN_1403c2fc0 places the reserve's object and it stands there at once.

## Changes

- `party_room::bodies::present`: the leaver's body and weapon parts take the change's alpha (`change_fade`)
  as their material's colour alpha, blended below 1 and opaque at 1; a weapon multiplies it into its own
  draw-in alpha. A part skinned on the GPU sorts by its posed bounds while it fades, as the townspeople do.
  The material is written only when its alpha changes (`get_mut` marks it changed), and not for a member under
  Mickey's own fade (`mickey::friends_fade` writes those).
- `party_change`: the module notes say the fade is drawn and that FUN_1403e90e0 has no newcomer fade.

## Checks

| Check | Result |
|---|---|
| `cargo check -p main --locked` | PASS |
| `cargo build --locked --release -p main --bin KH2RW` | PASS |
| Release room run `KH2RW_PARTY_CHANGE_TOUR=1`, `area-he05-n.json`, `--autoplay`, captures at 149-156 and 600-607, `--frames 720` (exit 0, 18 s) | PASS: Donald's KO change (tick 150 to 212) and Goofy's Party-list change (tick 600); the captures at 603, 605 and 607 show Goofy and his shield going from nearly solid to faint, then gone |
| The KO change's fade in a picture | NOT RUN: Donald was behind the camera at 150-156 |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The weapon object is taken to follow its owner's alpha, as `mickey::friends_fade` takes it.
- A blended body draws without a depth pre-pass, so its far side shows through while it fades, as the
  townspeople's fade does.
- The actor shadow under the leaver is not faded.
- The leaver's HP in the reserve's record after a KO change is still not traced (T702).

## Verdict

PASS at run level for the fade-out. The newcomer appears at once, as FUN_1403e90e0 places it.

## Next task

Fade the actor shadow with its owner, if a capture of the installed game shows it fading.
