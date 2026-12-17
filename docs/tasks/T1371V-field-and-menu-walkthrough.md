# T1371V — Narrated field and menu walkthrough

- **Owner** Codex, local working copy
- **Gate** Field controls, travel and presentation regression checks only. No change to a gameplay or fidelity gate or the progress ledger.
- **Prerequisites** T490 and T1361 skateboard logic, T960 effect binding, T1370 title composition, local launcher selections and a validated KH2FM PC session.
- **Build and source** KH2RW 1.1.0 in the shared checkout, initially at `3828d4a5`, integrated with `abc83dd3`. Each game run used the existing selected Steam KH2FM folder and manifest with session validation. The install stayed read-only. Private captures and isolated rewrite saves stayed outside the checkout. The submitted recording shows the rewrite and gives the owner's preferences. It cannot establish original PC timing or behavior.
- **Evidence** Paths below are relative to the private review directory containing `review.mp4` and `gate7.jsonl`. Each named run has a sibling `.jsonl` log, `.err` startup log and capture directory. The original recording is 469.79 s. The smaller viewing copy retained the audio and timeline. No reference media or save image is included here.

## Walkthrough and work

| Time | Finding and disposition |
| --- | --- |
| 0:32–1:17 | Anchor the title rows and credit to the left on wide displays, extend the strip, and keep the right accent at the right. Hide the Game Settings hint. Keep the shortcut. |
| 1:20–1:58 | Give the file menu sole ownership of the opening sound. Fit the file panels to the view. A world point uses the red layout with a SAVE heading. A regular point retains the green layout. The same backend and slot selection survive layout changes. |
| 2:01–2:48 | Use black during the loading handoff, cover the widened view and start the arrival fade from opaque black. The goal is to remove the clear-color flash. |
| 2:50–3:29 | Missing floor shadows, portal appearance and a possible Cornerstone interaction remain open. No verified interaction rule was available from the recording. |
| 3:31–3:50 | Dispatch a cross-world door once from the transition system at black. The paused field cannot process it there. The crest and door material still need investigation. |
| 3:53–4:33 | Center command text vertically in its scaled cell. Reject vertical shadow receivers while retaining ramps. Frame pacing and shadow coverage on the floor still need a measured comparison. |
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
