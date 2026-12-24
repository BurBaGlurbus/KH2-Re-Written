# T1321: Zexion's looping sound, its fade and the muted ambient bed

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (enemy script services the rewrite dropped). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | T700 (enemy script services), T1299 (Zexion's book). |
| **Build/source identity** | local main after 4e0aa777; installed Steam KH2FM PC exe, selected source validated at the run. |

## What the executable does

- `obj_play_se_loop` (trap 6:70, FUN_14053f210) plays the sound as `obj_play_se` does: FUN_1403dadf0(object, id,
  FUN_1403b5b40(object)) → FUN_1401de150, a kind-1 positional request. FUN_1401de150 copies the place
  (FUN_1401a8e60), so the sound stays where it started. It returns the request's handle (+0x14, from the counter
  DAT_140728450, never 0), which the script keeps; ids 500000..500999 swap banks as for `obj_play_se`.
- `obj_fadeout_se` (6:71, FUN_14053f290, FUN_1401de500 inlined) finds the request by handle and fades it
  (FUN_1401de320 → FUN_1401df740) over the units given; 0 stops it at once.
- `sound_set_bgse_volume` (0:104, FUN_14041e840) clears (argument > 0) or sets bit 3 of +0x28 on every request whose
  kind (+0x35) is 2. Kind 2 is set only by FUN_1401ddde0, the room's ambient bed (FUN_140155340/FUN_140155380).
- Zexion (B_EX370): its start routine plays 391050, mutes the bed (0:104 with 0) and loops 391052 through 6:70; the
  book's end path plays 391051, lets the bed be heard again (0:104 with 1) and stops the loop (6:71 with 0).

## Changes [Rewrite]

- `enemy`: `Event::Sound` carries the 6:70 handle; `obj_play_se_loop` hands out a handle (the effect-handle counter,
  never 0) and returns it to the script; `play_se` and the loop share `sound_at_object`.
- `enemy_script`: the brain reports loops, fades (`obj_fadeout_se`) and the bed's state (`sound_set_bgse_volume`).
- `enemy_battle`: each loop is an owned room sound with its own key (`Link::Placed`: never moved or ended by its
  owner); a fade ends that key over units/240 s, 0 stops it.
- `room_sound`: the ambient bed's mixer key is muted or heard again.

## Runs

| Run | Result |
|---|---|
| `zx1` (hb34, program 151, 2400 frames, private run folder) | tick 517 `ambient_heard` false on bed 12007; 391050 once; 391052 under its own key owned by the actor. |
| `zx2` (6000 frames) | Same start; the acts stop before the book's end path. |

## Checks

- cargo build --release -p main --locked: PASS. cargo clippy -p enemy -- -D warnings: PASS.
- The end path (391051, bed heard again, loop stopped): NOT RUN (the tour did not reach it).
- Compared with the installed game: NOT RUN.

## Uncertainty

- The fade unit is taken as 1/240 s, as `motion_sound::SLOT_FADE` [I].
- The rewrite's start routine ran twice in `zx1` (tick 517 and 1007), T1299's first-catch issue, so two loops played.
- Spot sounds (kind 4) and other kinds are not touched by 0:104, as in the exe; the rewrite has only the bed to mute.

## Verdict

PASS at build and run level for the start; the end path NOT RUN.

## Next

A Zexion fight played to the book's end, to hear the loop stop and the bed return.
