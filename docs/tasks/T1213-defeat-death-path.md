# T1213: the defeat command goes through the game's own death path; 23 of the skipped story fights now end by themselves

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1213 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1211, T1212 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main after 7d659897 |

## Problem

In T1211's sweep, 58 story fights moved on only when the mission end was
forced. The fight-skip aid dropped a boss to 1 HP and waited for Sora's
blow, which the unattended player didn't land.

The development command behind it, F3's "Defeat this enemy"
(`ScriptBrain::defeat`), set HP to 0 and started the `dead` act by
itself. That skipped the rest of BTLOBJ vt+0xb0 (`Object::die`): the
dead mark, the boss death effect, and the event signal that the death
posts. For a boss that signal is 4 with its entry id, and the mission
script turns it into the clear. For an ordinary enemy it is 0x4b with its
serial.

T1211 also said the Beast's Castle bb03 fight (BB03_MS103) "places no
boss". That was wrong. Program 69's battle set b_40 places the Beast,
P_BB000_BTL: objentry 718, type 3, spawn type 3.

## Change

- `ScriptBrain::defeat` (`test_room/enemy_script.rs`): pool 0 is set to
  0, then `Object::die` runs, as a killing hit's `apply_damage` does. The
  brain's events, player queue and faults are then drained, as after a
  hit. This covers F3's command and the tour aid.
- `KH2RW_TOUR_DEFEAT` (`test_room/area_enemies.rs`): bosses are now
  defeated like other enemies, no longer dropped to 1 HP.

No game rule changed. Only the development command and the tour aid
behave differently.

## Sweep again

The script is `msweep.py`, with `EXE=KH2RW10.exe` and 900 frames, three
runs at a time. It covered the 58 steps that T1211 forced:

| Result | Steps |
| --- | --- |
| Mission ends by itself (boss death or kill count) and the story's entry runs | 23 |
| Still no mission end | 35 |

These now end by themselves:

- BB03_MS103, BB05_MS104A, BB11_MS102
- HE19_MS205
- MU01_MS103C, MU02_MS103A
- CA18_MS202
- TR04_MS104, TR09_MS204, TR09_MS205
- HB01_MS601, HB04_MS403, HB33_FM_LEX
- AL03_MS103
- LK02_MS102, LK14_MS103
- NM07_MS204
- EH14_MS103, EH15_MS104, EH19_MS105, EH20_MS113, EH23_MS112, EH24_MS110

These are still skipped. They are not fights the defeat aid can end:
gimmicks, protect and gauge missions, timed and minigame missions.

- BB08_GIMMICK, BB12_GIMMICK
- HE00_MS104A, HE00_MS104B, HE07_MS103, HE17_MS105, HE18_MS108
- MU01_MS102, MU07_MS106, MU08_MS204
- DC00_MS101, DC02_MS100
- CA03_MS106, CA09_MS104
- PO06_MS101, PO07_MS201, PO08_MS301
- A_SCT_GIMMICK, TR01_MS101, TR02_MS102B, TR02_MS102_FREE, TR03_MS103
- HB16_MS404B, HB16_MS404C, HB17_MS405, HB22_FM_SWITCH, HB24_CONFINE,
  HB24_CONFINE_2
- AL09_GIMMICK, AL13_TRAP, AL13_TRAP_FREE
- NM00_MS202, NM10_MS201, NM10_MS203
- EH22_MS111

None of the 35 runs reached a mission end, so a longer run would not
change the result.

## Other open step from T1211

hb21's FM_MAP1_ROCK_OFF (0x10a4) waits for signal 7. The flag is also set
by the rock object's own script: F_HB070 calls trap 0:14 with 0x10a4 when
it breaks. Breaking the rock in the field is NOT RUN.

## Checks

| Check | Result |
| --- | --- |
| BB03_MS103 with `KH2RW_TOUR_DEFEAT`: the Beast defeated at tick 200, mission end 0x10 at 201, entry event 115 | PASS |
| 3 steps T1211 passed (TT10_WORK_MIRROR at 1500 frames, SHIP_BATTLE, TT40_MS002) still pass | PASS |
| `cargo fmt` check of both files | PASS |
| `cargo clippy -p main --locked -- -D warnings` on 7d659897 plus this change in a clean worktree | PASS (HEAD alone does not build: `gummi_flight/hud.rs` needs `data::gummi_table` functions still uncommitted in the shared checkout, so the working copy's `gummi_table.rs` was copied in for the check; the shared checkout's own clippy stops at another thread's untracked `creator/src/area.rs`) |
| The 35 unforced fights won by a person | NOT RUN |

## Evidence

Private, outside the checkout, in `%USERPROFILE%\kh2-story-flags-out\`:

- `msweep2all.txt` and `msweep3*.txt`: the sweep results
- `runs\m*`: the runs
- `ard\bb03_sets.txt`: bb03's spawn sets

## Uncertainty

A forced death skips any HP floor or kill veto a boss's script relies on
for its phases. For the tour that is acceptable; it is not how the fight
plays. The 0x4b signal of an ordinary enemy that F3 defeats is now
posted, as a killing hit posts it.

## Next

- Drive the gimmick, protect and gauge missions in tours (their own
  objects or signals), world by world.
- Rebuild the launcher for burba.
