# T1281: wrapping gun reload as a reaction command (#195)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #195 (Wrapping Room gun, YS::NMPLAYER), follows T1242. |
| **Owner** | issues pass 2026-12-13. |
| **Prerequisites** | T1242 (gun built, fire/reload motions, shot count). |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02). |

## What changed

- `source/main/src/test_room/nm_gun.rs`: the reload (command 0x19c) is no
  longer automatic. While the shots count warns (count +0x18 bit 3) the gun
  offers 0x19c on the command manager's record 1 (FUN_1403b2850,
  priority 100), as FUN_140403f10 does; Triangle takes it and FUN_140404410
  plays motion 0xa1 and refills the count to its first value. The offer is
  made once per warning: a taken reload clears it on that tick. The deck's
  fire row 0x19b is unchanged (motion 0xc9, count -1). The tour still
  reloads an empty gun by itself, marked as a tour aid.
- `source/main/src/test_room/reaction_command.rs`: the gun's offer joins the
  record-1 chain (owner 0xffff_0800) and carry_out hands the press back to
  the gun. [I] Usability for the gun's own command is tested on a ready
  actor, not on the hidden Sora: the player is the gun there, and the hidden
  body's Hurt state refused every press in the first run.

## Evidence

- Private: decompiles of FUN_140403f10, FUN_140404410, FUN_1403b2850 in the
  pass research folder (outside the checkout).
- Runs (private, `kh2-issues-out/pass-20261213/runs`): story step 839
  (NM10_MS203), `KH2RW_TOUR_GUN=200,10`, 2500 frames.
  - gun2 (before the fixes): reload offered at 5 shots, but taken twice
    (ticks 922 and 923), and 132 presses ignored from tick 1681 while the
    hidden Sora was in Hurt.
  - gun3 (after): offered at 5 shots at ticks 921 and 1681, taken once each
    (922, 1682), refilled to 30, no ignored presses, 54 shots fired, mission
    sends CLEAR_GIMMICK. The run's exit code 1 is the same as gun2's (frame
    limit with the mission still open).

## Checks

- rustfmt --check on the two files: PASS.
- cargo build --release -p main --locked: PASS.
- cargo clippy -p main: NOT RUN clean for this change alone; the crate's
  clippy fails on two lints in other sessions' uncommitted files
  (room_simulate.rs, world_map/made.rs), as in T1280.
- Tests: none cover the room's reaction slot; the run above is the check.

## Uncertainty / left

- The deck row's drawing for the gun, effects 0xc (loaded) and 0xd (empty)
  with their show/hide calls, the turn about X, and the camera class are
  still not built.
- The ready-actor stand-in for the gun's usability is an inference [I].
- Hand play of the room not done.

## Verdict

PASS for the reload command as traced; #195 stays open for the items above.

## Next

#195 items above; #190 items outside the player crate.
