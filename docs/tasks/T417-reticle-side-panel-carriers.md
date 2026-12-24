# T417 — The lock-on reticle's side panel over medal and present carriers

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("keep working on them", then "yes keep going"). Issue #53 (the reticle's side panel). Gate: development of the lock-on HUD in the test room; no final gate is inferred.
Prerequisites: T170, T382. Build identity: branch `issue-53-side-panel` from local `main` at `446cf1a` plus this change, rebased onto `main`, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra 12.1.4 headless on a read-only project copy.

Private evidence (outside the checkout): `research\issues-20261106\out\` (`d13\1403dd770_FUN_1403dd770.c`; `d14\` FUN_1403b3080, FUN_1403b4bd0, FUN_1403f8310, FUN_1403f8770; `fd20.txt` every +0xd20 user); a scan of the installed spawn records for byte +0x31 (a throwaway variant of `boss_placements`, not kept); runs `c1` (ca area 9) and `n1` (nm area 0) under `%USERPROFILE%\kh2-issues-out\i53\`.

## What the executable does

- FUN_1403dd770 shows the reticle's side panel (group 20, T170's open item) when the target is a battle object (+0x6c8 bit 1) and its +0xd1c or +0xd20 is at least 1.
- FUN_1403b3080 (and FUN_1403b4bd0) give an object those counters from its spawn record's byte +0x31, by the current world (`DAT_140717008`): in Halloween Town (0x0e) +0xd20, the presents it carries (FUN_1403f8310 drops them as object 0x883, FUN_1403f8770 counts one picked up); in Port Royal (0x10) a battle object's +0xd1c, its medals; a Port Royal object that isn't a battle object scatters that many medals at itself instead (FUN_14040b6c0).
- In the installed records only the Gambler (M_EX950) in ca09, ca10 and ca12 to ca15 and M_EX200_NM in nm00 carry a nonzero byte among enemies.

The reticle drew the panel when told to (T170), but no actor ever had the counters, so it never showed.

## Changes

- `enemy_script::Carried` (`of(world, byte)`), carried from the spawn record through the gallery's summon request and `Spawned` to the script object: +0xd20 is the new `Sysobj::presents`, and +0xd1c the existing `medal`.
- `enemy_target`: the held target is flagged when it is a battle object carrying medals or presents, so the side panel shows over it.
- The placement log records each object's medals and presents.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | PASS before the rebase. On the rebased base one wall-clock test, `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time`, failed in the full run and passed and failed on reruns while another program ran on the PC; `source/visual` has no change here. Every other test passed |
| Unit test `the_spawn_byte_is_presents_in_halloween_town_and_medals_in_port_royal`; T170's reticle test for the flagged panel | PASS |
| Sandbox ca area 9 and nm area 0 `--enemy-combat-tour`, 2400 ticks each (`c1`, `n1`) | PASS as runs (exit 0): the sandbox's programs there place the Grim Reaper and Pirates, and an M_EX200_NM whose record has byte 0, so every placement logged 0 medals and 0 presents |
| The panel over a carrier, in a run | NOT RUN: the programs that place the carriers aren't the sandbox's for those areas |
| Against the installed game | NOT RUN |

## Uncertainty

- A Port Royal non-battle object's scattered medals (FUN_14040b6c0) aren't built.
- The lock manager's hide flag is still never set: nothing the room runs sets it.

## Verdict

PASS for the rule; no run has shown the panel yet.

## Next

#53: dynamic camera-collision objects, secondary HP pools on the Scan gauge, camera modes 6 and 8, the HUD popups' heights.
