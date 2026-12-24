# T1480: World title logos in the arrival cutscenes

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1480 (first committed as T1450 in 5580ca8c; another record took that number the same day) |
| **Gate** | P11 story progression (event player fidelity) |
| **Owner** | Claude for burba (worktree `world-logo`) |
| **Prerequisites** | T500 (event player), T986/T988 (event effects) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at d289f824 plus this change |

## Question

burba: the world logo animations ("Agrabah", "Hollow Bastion", ...) do not appear when they should
during cutscenes. Where does the original draw them, and why does the rewrite not?

## What the game does

Found from the installed data and plain Ghidra (headless `DecompAt` / `RefsTo`, read-only project
copy):

- The logo is not a 2D layout. No 0x3D SeqLayout record of the 951 events names one, and the exe
  holds no logo path. It is an element of the arrival event's own effect file
  (`event/effect/<name>.pax`, loaded by the event's ReadEffect 0x39 record). Its DPD textures are
  the logo's pieces, and the PC remaster's pages replace them.
- The event starts it with SeqEffect 0x09 like any other event effect (FUN_1402d9760: end type 4
  declares, 0 starts through FUN_1402d9340 -> FUN_1402c6b30, 1 with fade 8 lets it go about 300
  frames later). Records are skipped while the player seeks (FUN_1402c87f0 / FUN_1402cfba0).
- Every logo element has element flag 0x20000. FUN_1402c58f0 tests the instance's +0x70 bit 1
  before any actor binding and then calls FUN_1402c4da0. That routine rebuilds the element's
  matrix from its own rotation, translation and scale (+0x1c..+0x3c), under the matrix of the
  camera in use (FUN_14019ce40), every tick. The logo's translation is a point in front of the
  lens, for example (-5, -1.4, 505) for Agrabah.
- None of the logo elements has a sound of its own (element sound -1). Whatever the scene plays
  with the logo comes from the event's own sound records, which the player already runs.

The logo's file and the event that plays it, per world:

| World | Effect file | Event | Frames (start .. let go) |
| --- | --- | --- | --- |
| Agrabah | al_event_101 | al00 101 | 66 .. 326 |
| Beast's Castle | bb_event_101 | bb00 101 | 1430 .. 1730 |
| Port Royal | ca_event_101 | ca00 101 | 636 .. 986 |
| Disney Castle | dc_event_103 | dc03 103 | 215 .. 515 |
| The World That Never Was | eh_event_101 | eh01 101 | 1 .. 173 (end type 6) |
| Hollow Bastion | hb_event_00 (with hb_event_01..03) | hb10 102 | 1241 .. 1541 |
| Olympus Coliseum | he_event_101 | he00 101 | from 95 |
| Pride Lands | lk_event_103 | lk06 103 | 24 .. 324 |
| Atlantica | lm_event_102 | lm02 102 | 22 .. 322 |
| The Land of Dragons | mu_event_101 | mu00 101 (also loaded by mu00 102) | 1 .. 201 |
| Halloween Town | nm_event_103 | nm00 103 | 3364 .. 3664 |
| 100 Acre Wood | po_event_003 | po02 003 | from 267 |
| Space Paranoids | tr_event_101 | tr01 101 | 2 .. 302 |
| Twilight Town | tt_event_101 | tt01 101 | 1137 .. 1457 |
| Timeless River | wi_event_103 | wi01 103 | from 2000 |

Other camera elements (screen flashes, sparkles, the mission-end effect and so on) take the same
path in about 50 more event effect files.

## Cause in the rewrite

`cutscene::fx` placed every unbound element at its own translation in the event's world space. A
camera element was put about 500 units from the world origin, out of the shot, so the logo ran but
was never seen. The field's Drive effects (`test_room::drive_fx`) already had the camera rule.

## Change

`main/src/cutscene/fx.rs`: an element with flag 0x20000 keeps its own matrix (`Running::camera`).
Each tick, before it steps, its world matrix becomes the event camera's matrix in the effect's game
space (the inverse of the view the VM runs with) times that matrix (FUN_1402c4da0). As in
FUN_1402c58f0, the camera rule wins over the actor binding. The start log line carries `"camera"`.

Skipping a scene: the player's Skip Scene ends the event, as before. The original skips SeqEffect
records while it seeks, and the logo belongs to the event, so a skipped scene shows no logo. The
rewrite does the same. What the exe's own skip runs after the pick was not traced further.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check source/main/src/cutscene/fx.rs` | PASS |
| `cargo clippy -p main --no-deps --all-targets --locked -- -D warnings` | FAIL on 3 lints already on local main at d289f824 (`test_room/boss.rs:59`, `test_room/reaction_command.rs:570`, `world_map/made.rs:222`); none in `cutscene/fx.rs`. Left for those files' threads |
| Release build (`cargo build --locked --release -p main`), then `KH2RW event --event al:0:101 --autoplay <dir> --captures 80,120,180,240,300,330` | PASS: Agrabah's lamp, cloud and name play over the city, then go |
| The same for tt:1:101, lk:6:103, hb:10:102, bb:0:101 | PASS: Twilight Town, Pride Lands, Hollow Bastion and Beast's Castle logos show and fade |
| Before the change, al:0:101 at the same frames | no logo (the fault reproduced) |
| The other 10 worlds' logo scenes | NOT RUN (same file kind and path; census only) |
| Side-by-side comparison with the original game | NOT RUN (no save at those scenes on this PC) |
| Tests | NOT RUN: no kept test covers event effects (owner's rule: no full suite) |

Captures and the texture sheets are in the owner's private output folder, not in Git.

## Uncertainty

- Size and place on screen depend on the event camera's field of view and the window's shape. They
  were not measured against the original.
- In Agrabah's capture at frame 240 the cloud shows but the name does not; at 300 the name shows
  while it fades. That may be the effect's own timing. It was not compared with the original.
- A free replay viewer (`super::replay`) puts camera elements under the viewer's camera, not the
  event's.

## Verdict

PASS for the cause and the fix: the logos are found, and five worlds' logos are seen playing in the
rewrite. The other ten worlds and a side-by-side check against the original are NOT RUN.

## Next

Check the remaining ten logo scenes and compare one against a recording of the original.
