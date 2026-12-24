# T723 — Summons: the items T722 left open (pictures, flashes, camera reset, widgets, the limit's end)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-15, burba in the project thread: "continue" (after T722's report of what was left).
Gate: none advanced. Prerequisites: T722. Build identity: branch `wt/summons-2` in a private clone, from local
`main` at `04dfce27`. Source: the selected Steam KH2FM build, validated by each run; the install was only read.

Evidence, private and outside the checkout: decompiles in the research folder `summons-20261114` (`out\d20`,
`d21`, `r20`); the summon scripts' listings in `rc-enemies-20261107\lst`; unattended `--summon-tour` runs with
captures and logs in `%USERPROFILE%\kh2-summon-out\` (`map1`, `map2` in Hollow Bastion on the development
build, `r10` in the arena, `rel1` in Hollow Bastion on the release build).

## What the executable does

- `obj_show_picture` (1:285 `FUN_14042beb0` -> `FUN_1403db2a0`): `FUN_1403a6420` finds an entry of the object's
  archive and `FUN_140167870` makes a `dk::Layout` of it (`FUN_1401677d0` with priority 0x12c0, the scene the
  call names, no next scene): the scene plays once and the layout deletes itself, as an event's SeqLayout does.
  Peter Pan's archive holds a 2LD as its BAR entry of type 46 (an IMGZ and a LAYD); his limit's start shows its
  scenes 0 and 8.
- `camera_reset` (1:295 `FUN_140430b60` -> `FUN_140165a40`) sets the field camera's +0x41; `FUN_140165110`
  takes it on its next update exactly as the recentre press (pad bit 17): the heading behind the followed
  object (`FUN_140164e90`), the default pitch (+0xcc) and the eye snapped. Stitch's script calls it when his
  limit's camera event ends.
- `func_screen_whiteout` / `func_screen_whitein` (0:31 / 0:32) are called by Stitch's and Peter Pan's scripts as
  by the bosses'.
- HUD layers (`FUN_140166bd0` sets flag 2 on every object of a layer): 1 and 2 the command menu
  (`FUN_14015d0c0`), 3..6 the gauges (`FUN_14016c680`), 7..10 the objects of the module that makes
  `dk::COUNTER` and `dk::TIMER` (0x14017b500, 0x14017b660): the limit's and the mission's widgets.
  `FUN_1403de610` turns only 7..10 off during `appear`.
- The reaction slot's held request (+0xdd8, `FUN_1403a89a0`) is offered again by the search only while the
  command can be decided (`FUN_1403b6950`).
- A summon's call sets bit 0 of the mission's +0x6a0 (`FUN_1403a3f20(1)`) until the summon is out
  (`FUN_1403a3e70(1)`); the mission's gauge sets want that word 0.

## What the rewrite does

- `test_room/summon_picture.rs`: the scenes a summon's script asks for, read from the object archive's 2LD
  (`visual::menu_screen::load_object_layout`) the first time, played once each and drawn over the scene, under
  the field HUD.
- `summon::carry_out_requests`: the white fades as a boss's, the camera reset through the rig's recentre, the
  picture requests.
- `Hud::widgets_hidden`: the limit's gauge and counter and the mission's gauges, counters and timers are not
  drawn while a summon's `appear` event runs.
- The members a summon's call sends away stay in sight for the 15 frames of their fade.
- `obj_jump_direct` in a limit ends a captured motion, so Peter Pan's limit ends with his script (3 ticks after
  its last routine in the tour; it was 63).
- A held follow-up of a summon's limit is dropped once that limit is over ("Rave" no longer stays on the menu).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo build --locked --release -p main --bin KH2RW` | PASS |
| `cargo test --locked` | NOT RUN (project rule: no suite runs; no unit test covers this change) |
| Unattended `--summon-tour`, release build, Hollow Bastion (`rel1`) | exit 0, no faults: 4 summons, 6 camera events started and ended, 45 voice lines, 9 script and motion sounds, 4 limits started and ended, 9 screen and camera requests carried out, Peter Pan's scenes 0 and 8 read and started, all 4 summons left |
| Unattended `--summon-tour`, development build, arena (`r10`) | exit 0, no faults; each limit's reaction offer clears at the limit's end; Peter Pan's limit ends at tick 5874 (its script's end 5871) |
| Captures `map2`: an entrance in a mission room | the TIME and FORMS widgets are gone during Chicken Little's entrance and back after it; Peter Pan's limit shows his picture with its sparkles |
| A controller in hand, the launcher's sandbox | NOT RUN |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] The 2LD's remastered pictures are taken as the last `-<N>` pictures of the archive (its `-11.dds`, twice
  the IMGD's size); the scene is drawn under the whole field HUD.
- [I] The layers' flag 0x20 (no update, `FUN_1401673b0`) is not carried out: the widgets go on counting unseen.
- [I] The members' fade is shown as 15 frames in sight, not as a fading alpha (as a Drive form's).
- [I] The held follow-up is dropped by the limit's end, not by the search's own test of the command.
- [Open] A summon struck by an enemy should drain the summon gauge (`FUN_1403ddb50`): enemies do not target or
  strike a summon in the room. The mission's +0x6a0 hold during a call is not carried out. The made objects'
  own motion sounds are not scanned.
- T722's notes on the camera base's side and on object flag 13 stand.
- No comparison against the installed game's frames, timings or sound; no owner playtest.

## Verdict

PARTIAL. What T722 listed as reported and not carried out now plays, and the release build runs the whole tour
in a real map; the gauge drain and the comparison with the installed game remain.

## Next task

A side-by-side of each entrance and limit with the installed game; then enemies striking a summon and the gauge
drain.
