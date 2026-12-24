# T1371V — Narrated field and menu walkthrough

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Owner** | Codex, local working copy |
| **Gate** | Field controls, travel and presentation regression checks only. No change to a gameplay or fidelity gate or the progress ledger. |
| **Prerequisites** | T490 and T1361 skateboard logic, T960 effect binding, T1370 title composition, local launcher selections and a validated KH2FM PC session. |
| **Build and source** | KH2RW 1.1.0 in the shared checkout, initially at `3828d4a5`, integrated with `abc83dd3`. Each game run used the existing selected Steam KH2FM folder and manifest with session validation. The install stayed read-only. Private captures and isolated rewrite saves stayed outside the checkout. The submitted recording shows the rewrite and gives the owner's preferences. It cannot establish original PC timing or behavior. |
| **Evidence** | Paths below are relative to the private review directory containing `review.mp4` and `gate7.jsonl`. Each named run has a sibling `.jsonl` log, `.err` startup log and capture directory. The original recording is 469.79 s. The smaller viewing copy retained the audio and timeline. No reference media or save image is included here. |

## Walkthrough and work

| Time | Finding and disposition |
| --- | --- |
| 0:32–1:17 | Anchor the title rows and credit to the left on wide displays, extend the strip, and keep the right accent at the right. Hide the Game Settings hint. Keep the shortcut. |
| 1:20–1:58 | Give the file menu sole ownership of the opening sound. Fit the file panels to the view. A world point uses the red layout with a SAVE heading. A regular point retains the green layout. The same backend and slot selection survive layout changes. |
| 2:01–2:48 | Use black during the loading handoff, cover the widened view and start the arrival fade from opaque black. The goal is to remove the clear-color flash. |
| 2:50–3:29 | Restore shadows on the outer floor in the Hall. Portal appearance and a possible Cornerstone interaction remain open. No verified interaction rule was available from the recording. |
| 3:31–3:50 | Dispatch a cross-world door once from the transition system at black. The paused field cannot process it there. Apply the effect's second depth transform. The streaks across the crest remain visible. |
| 3:53–4:33 | Center command text vertically in its scaled cell. Reject vertical shadow receivers while retaining ramps. Frame pacing still needs a controlled comparison. |
| 4:39–5:25 | Apply the requested sheathing behavior when out of battle and unarmed in locomotion. Keep a lowered weapon hidden. Use weapon-type icons in vacant form slots. Start base weapon decoding during equipment selection and preserve the current draw state on a same-body swap. A cold swap can still wait for the worker. |
| 5:26–6:14 | Ultima Weapon visibility at grazing angles remains open. Keep battle actors hidden until their first posed frame, including the gap before area placements request battle. Static previews and rejected battle loads can still display. |
| 6:15–6:54 | A fixed effect that stopped following during hit stop can resume its wait and fade once its owner resumes or leaves. Discard deleted actors' pose, bones, centers and scan state. The specific blue glow and the fluctuating prize brightness still need a matching replay. |
| 6:55–7:50 | Keep the mount press from also selecting Get Off. Clear the board's capture and queued riding motion when getting off. Preserve unrelated captures. |

## Checks and reproduction

1. Review the narration and inspect the indicated frames. Inspect both installed save layouts through a validated session. The private helper is `layout.rs`.
2. Run title `--autoplay-files` and `--autoplay-savepoint` with an isolated save directory. PASS for `title1` and `save1`. See `title1/title-01.png` and `save1/title-00.png`, `save1/title-03.png`. The Load selection at tick 760 issues one opening sound at 761. The next is for the later selection at 1060. A listening comparison against the original game and a live pair of green and red field points are NOT RUN.
3. Use `gatesolo.json` with no test enemy, the gate tour, a grounded placement and the room chain enabled. The earlier probes `gate1` through `gate6` did not complete a crossing. In `gate7.jsonl` Open The Door is taken at tick 729 and the handoff starts at 730. `rivergate7.jsonl` has a black first frame and a visible frame at 15. That run reports FAIL because the capture checker rejects any uniform frame. Its placement override also runs after the handoff.
4. Repeat in the release build with placement starting at tick 320, gate press from 480, and the destination replay ending before 320. PASS in `gate8.jsonl` and `rivergate8.jsonl`. Command 107 requests world 13, area 0, entrance 7 at tick 527. The destination runs, moves at ticks 60, 120 and 180, and crosses into area 1 at 237. Both stages exit 0. This checks one crossing. The entire Sandbox and world map route is NOT RUN.
5. Run the board tour in `tt03.json`. Initial runs `board1` and `board2` missed their scripted press while the starting kit loaded. Repeat with `KH2RW_RC_PRESS=*` and `KH2RW_BOARD_TOUR=1`. PASS in `board3.jsonl`. Hop On mounts once at 372, the rider moves, Get Off occurs at 420 and the player attacks at 480 and 540. Automated presses and a unit test cover the two input paths. A physical controller replay is NOT RUN.
6. Repeat the crossing on the first optimized build with `KH2RW_ROOM_STAY=1`. PASS for the initial Hall variant (`gate9.jsonl`, `rivergate9.jsonl`) and the bright Sandbox Hall from the walkthrough (`gateclear.json`, `hall.jsonl`, `riverhall.jsonl`). In both, command 107 at 635 starts a handoff at 636 and both stages exit 0. See `hall/test-room-01.png` and `riverhall/test-room-01.png`. This also reproduces the portal and incomplete shadow coverage for future comparison.
7. Use `KH2RW_SANDBOX=1` and title `--autoplay-settings` with default unattended settings and captures at 355, 540, 880 and 1230. PASS for the title credit, five rows and hidden hint at 16:9 in `credits2/title-02.png`. Wider placement passed a geometry test. Physical ultrawide output is NOT RUN.

## Build checks

The earlier integrated run stopped on a concurrent edit in `code_mods/src/net.rs`. The file changed independently and the checks below were repeated. No change to code mods was needed for this work.

- PASS `cargo test --locked` in `verifytests.log`, 115 passed, one existing ignored test. The new tests cover a consumed mount press, weapon fade, title geometry, shadow receivers and fixed effects after hit stop.
- PASS `cargo build --locked` in `verifybuild.log` and `cargo build -p main --bin KH2RW --locked --release` in `verifyrelease.log`. The release target is `target/release/KH2RW.exe`. The separately named launcher was left alone.
- PASS formatting for the 20 edited Rust files in `touched_fmt.log` and whitespace checks on their diffs. FAIL `cargo fmt --all --check` in `verifyfmt.log` on the separate `test_room/summon.rs` event logging block.
- FAIL `cargo clippy --all-targets --locked -- -D warnings` in `verifyclippy.log` at the two existing `source/data/src/worlds.rs` diagnostics.
- PASS `cargo run -p main --locked -- --frames 180` with the private log option. See `smoke.log` and `smoke.jsonl`.

## Follow-up on the Hall

The shared checkout incorporated the initial changes in `e0d693d4`. Follow-up builds include merged changes through `5b63f718`. The same PC session validation and isolated saves apply.

The private probes `mapcheck2.rs`, `surface.rs` and `runfx.rs` read the installed map geometry, texture alpha and effect draws. Their outputs are `mapcheck2.log`, `surface.log` and `runfx.log`. The outer floor uses the same opaque texture as the inner floor with a blend applied through vertex colors. The renderer omitted these panels from shadow reception. Separately, a triangle with even one vertex behind the eye lost the whole shadow, including on its visible portion. The fix leaves partially visible triangles for GPU clipping. Blended flat extensions of opaque panels at the walkable floor now reuse the shadow atlas after transparency. This is a presentation choice. The grounded-panel test uses a small numeric tolerance, and the result on overlapping transparent effects in other rooms is uncertain.

The crest still had streaks with glow disabled in `glowoff/test-room-03.png`. The door's model effects provide depth correction in addition to the visible transform. The effect presenter discarded it. It now adjusts view depth along the same projected ray, guarding against a correction crossing the eye. The method preserves projected vertex positions. It can change perspective interpolation within triangles and needs broader review across other effect presenters.

The prize records vary their color over their flip-book frames (`prizestats.rs`, `prizestats.log`). The intended amplitude has not been compared to the installed game. No brightness clamp was added.

The installed Ultima Weapon model has thin and planar parts (`blade.rs`, `blade.log`). This does not establish how much should remain visible edge-on. Culling was left unchanged.

## Repeat checks

1. Run `gateclear.json` with Sandbox and room stay enabled. Set `KH2RW_TOUR_SORA_AT=280:200:0:2140:430:2.8` and capture ticks 75, 315, 445 and 620. Compare the earlier release (`floor_old`) with the new release (`floor_new`). PASS for the shadow at the entrance and on the outer floor. See the matching `test-room-00.png` and `test-room-01.png` pairs. The logs match player and camera positions at ticks 300 and 600. Both runs exit 0.
2. Repeat with `KH2RW_TOUR_SORA_AT=280:890:0:778:430:2.8`. FAIL for removing all crest streaks. Compare `shadow_a/test-room-03.png` before depth correction with `surface_b/test-room-03.png` after. See `fxmesh.rs` and `fxmesh.log` for the overlapping model layers.
3. Clear the placement override and run the same bright Hall with the board settings from step 5 above. PASS in `hall_board.jsonl`. Hop On at 279 mounts once at 280. The player moves across the room from 300 to 420, dismounts at 420 and attacks at 480 and 540. Exit 0 at 713. The log also contains long frames during startup and kit loading. A controlled performance comparison is NOT RUN.
4. PASS for the full locked test suite (120 passed, one ignored in `surfacetests.log`), debug and optimized builds (`surfacedebug.log`, `surfacebuild.log`), the 180-frame smoke run (`surface_smoke.log`, `surface_smoke.jsonl`) and formatting the 22 touched Rust files (`surface_touched_fmt.log`). The tested private executable `checkedSurface.exe` matched the release target byte for byte. Workspace formatting and strict Clippy still FAIL at the unrelated locations above (`surfacefmt.log`, `surfaceclippy.log`).

Another build later replaced the default release target in the shared checkout. The tested build is preserved as `target/release/KH2RW Walkthrough.exe`. Its contents match `checkedSurface.exe`. The existing launcher and the newer default build were left in place.

## Verdict

PASS for the tested door crossing, scripted skateboard controls, outer floor shadow, title and file menu checks. FAIL for the remaining crest streaks. Full PC visual and timing comparisons are NOT RUN. No gameplay gate advances.

## Next task

Compare the same Hall camera and combat sequence with the installed PC game. Isolate the map and effect layers on the crest and portal, check the Cornerstone command, and measure frame times and prize brightness without capture overhead. Repeat equipment swaps, the first enemy pose and hit effects at the angles in the recording. Verify the wider title and controller inputs on the relevant hardware.
