# T1117 — Enemy and limit scripts pause and colour their effects (#61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) and effects in the test room only; no gate moves. Prerequisites: T1097 (the script effect
commands: fade, scale, rotation). Build identity: local `main` at `768ca7e6` plus this change, Rust 1.99.0 Windows
MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in
the working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout): the trap bodies of an earlier pass (`research\enemy-ai-20261016\out\
traps-all\traps\t0_066_*`, `t0_067_*`); a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g61u\` .. `g61aa\`: FUN_1402bed00, FUN_1402be1e0, FUN_1401a8e60, FUN_1402bd190,
FUN_1402c3590, FUN_1402c28e0, FUN_1402be840, and a scan for the bit's tests); the script listings
`%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\lst\`; the roster runs `enemy-rc-t1060\runs\fxp1` .. `fxp3`.

## What T1097 left

"Pause and colour on enemy effects": table 0's traps 66 and 67 were recorded and dropped.

## What the game does

- **0:66 `effect_pause(e, on)`** (FUN_14041e4f0 -> FUN_1402bed00) sets or clears bit 21 (0x200000) of the effect's
  +0xc.
  - The effects' update (FUN_1402bd190) then sets the instance's +0xc1 (FUN_1402c3590), as it does for a stopped
    object. In FUN_1402c28e0 that flag only holds the instance's start wait. A running instance keeps stepping.
  - Unlike the stop bits, bit 21 does not hold a fade's alpha ramp.
  - FUN_1402be840 counts it, so the element's sound is muted while it is paused.
- **0:67 `effect_set_color(e, colour)`** (FUN_14041e520) reads four floats from the script's memory, with NaN lanes
  set to 0, and copies them to the instance colour (FUN_1402be1e0 -> instance +0x30, FUN_1401a8e60).
- Scripts using them: 13 listings. B_EX100's thorns pause their effects; B_HE100's `call_dark_zako` fades an effect
  in with alpha rising from 0 to 1 by 0.05 a frame.

## Changes

- `enemy` system traps: 67's alpha (the fourth lane) is passed in the command's second word.
- `player::magic::Fx::Pause` and `Fx::Colour`. The enemy script host and the party-limit host turn traps 66 and 67
  into them.
- `effect::Instance::paused`: holds the start wait, as `held` does, but not a fade.
- `spell_fx`: a pause sets it and mutes the element's sound; a colour sets the instance colour. Logged as
  `spell_effect_pause` and `spell_effect_colour` when they change.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| Roster B_EX100 with `idle_thorn` / `footwork` swept every 200 ticks (`fxp2`) | PASS. The 10 effects started at 500 are paused between 531 and 564, then fade over 12 frames from 651 |
| Roster B_HE100 with `call_dark_zako` swept (`fxp3`) | PASS. Element 44 starts at 675 with colour (1, 1, 1, 0); its alpha rises by 0.05 a frame to 1.0 at 695. A second one starts at 735 the same way |
| Plain roster of both (`fxp1`) | Neither act was reached |
| The effects' look compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- A fade sets the instance alpha to its level each frame in the rewrite. In the game it multiplies the instance alpha
  by the level, so a script colour's alpha and a fade together may differ.
- Effects of other systems (the world map, summons) do not take these commands; only the enemy and party-limit
  script hosts do.

## Verdict

PASS for the change: traps 66 and 67 reach the effects they name.

## Next task

#61: positioned effects outside the enemy's own container.
