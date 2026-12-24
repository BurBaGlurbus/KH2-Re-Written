# T720 — Drive forms without a wait: kits built ahead, the swap held only while a member is being removed

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba (through the project coordinator): "there shouldnt be a long load time for drive
forms". Reading taken: the time from pressing Drive to being in the form, without changing how the change looks.
Gate: none advanced. Prerequisites: the Drive forms (T108, T113), the change task port (drivefx-01/02), the
launcher's preload setting (T435). Build identity: local `main` after `4685b6b6`. Source: the selected Steam
KH2FM build, validated by each run; the install was only read.

Evidence, private and outside the checkout: timed soak runs (`--soak`, a form taken every 1600 ticks) in
`%USERPROFILE%\kh2-drive-load\` (`soak-before1/2`, `soak-preload1`, `soak-after1`, `soak-hold1`, each with
`.jsonl`, `.err` and a `.mem.csv` commit sample), and decompiles in the research folder `drive-load-20261114`.

## What took the time

Press to swap, at 60 ticks a second, in the arena with the room's Donald and Goofy:

| Form | Before | Where the time went |
| --- | --- | --- |
| Valor, Wisdom, Limit | 160 ticks (2.67 s) | the hold until motion 0x34 ends (its 160 ticks); the kit build (0.4-1.8 s) was hidden under it |
| Master, Final | 30 ticks on a quiet PC, 56-69 ticks on a busy one with a cold file cache | the kit build, when it outlasted the 30-tick wait |

The build, timed per part on the busy run (quiet run in brackets, about half): the form's model and its
textures 210-850 ms, the Keyblades with their effects and sound banks 80-390 ms, the form's own effects
16-100 ms, collision and parameters 10-50 ms, motion reads 60-160 ms, every clip's frames 90-310 ms. The swap
itself (`swap_kit`, the new body's meshes and materials) took 0.1-31 ms on the main thread, and the sound only
queues. So the slowest part was the hold, then the model.

## Change

- `DriveRt::preload` now runs in every room (it ran only with the launcher's Preload setting): each owned form's
  kit, Antiform's included, is built in the background, one at a time, before Drive is pressed. It skips the
  kit on screen (it used to rebuild the form you were in, 0.4-0.6 s of work and a second copy each time) and
  waits while a change loads its own kit.
- The hold before the swap follows FUN_140400840 as decompiled: it is true when a party slot's object has
  `+0x120 & 0x10080000` (FUN_1403baa80), the bits FUN_1403b4700 (bit 28, after the 15-frame fade of
  FUN_140400990) and FUN_1403b45c0 (bit 19) set on a member that was taken. The port had it the other way round
  (a member still on the field held the swap), so Valor, Wisdom and Limit waited out motion 0x34 while Master
  and Final did not. Limit takes no one, so in the original nothing holds it [O]. For the forms that take a
  member, the port counts the member as out of its slot once removed, which comes inside the 30-tick wait
  [I: FUN_1403c3470 clears the slot from the member's destructor; when the original runs it was not traced].
  Every form now swaps at the 30-tick wait.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --locked -- -D warnings`, release build | PASS |
| Soak with the build ahead (`soak-after1`): six kits built 0.29-0.45 s each in the first seconds, no rebuild after a change, no frame over 40 ms from them; Master and Final at 30 ticks | PASS |
| Soak with the hold rule (`soak-hold1`): Valor, Wisdom and Limit swap at 29 ticks (0.48 s, was 2.67 s); the drive voice (5113032), drive effects, Keyblade bank change and party sounds still logged | PASS |
| Commit: about +80 MiB at the end of a run that used every form (1,180 vs 1,100 MiB: Antiform's kit), +220 MiB in the first 20 s | measured |
| Side-by-side with the installed game, a capture of the shorter change, the camp's Drive, unit tests | NOT RUN (owner's rule: no full suite) |

Verdict: PASS for the timing. Uncertainty: the destroy time of a taken member in the original decides whether
Valor, Wisdom, Master, Final and Antiform show more of motion 0x34 there; if a capture of the installed game
shows the full motion, `PARTY_FADE` in the hold is the place to lengthen. Next: compare a Valor change with the
installed game.
