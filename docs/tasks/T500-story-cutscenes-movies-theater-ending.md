# T500 — Event opcodes, pre-rendered movies, the Theater, the ending and New Game's story start

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07/08, requested by burba in the project thread ("start working on the new github issues"; this thread took #177, #178, #179, #180 and #189). Gate: event playback, movies, title modes and story flow; no final gate is inferred.
Prerequisites: T099 (the Roxas and Axel event), T364–T368 (#25 story signals), T072 (New Game dialog), T433 (one window). Build identity: branch `story-cutscenes` from local `main` (rebased on `58415b5a`), package 0.1.2. Source: the selected Steam KH2FM build 15194255, validated each run; the install was only read (the movies included: the exe writes deciphered headers back into its movie files while playing; the rewrite never writes them).

Private evidence (outside the checkout): specs under `%LOCALAPPDATA%\KH2FinalRewrite\research\story-20261107\` (`opcodes\opcodes-spec.md`, `movies\movies-spec.md`, `theater\theater-spec.md`, `ending\ending-spec.md`, `newgame\story-start-spec.md`, plain headless Ghidra 12.1.4, read-only project copies), census and run outputs under `%USERPROFILE%\kh2-story-out\`.

## What was done

### #177 Event opcodes

- `data::event_script` decodes every opcode the 951 installed events use: the census (`cargo run -p data --release --example event_census`) reports 0 raw records and 0 undecodable events. New records: shadow (0x0B), map collision (0x0C), alpha (0x0E), the no-op 0x14, focus (0x18), cross-fade (0x1B), IK (0x1C), spline keys and points (0x1D, 0x1E), spline move (0x1F), game speed (0x20), texture fade (0x21), shake (0x27), scale (0x28), turn (0x29), balloon dialog (0x2D), object camera (0x31), Atlantica's header, prompts and seek (0x32–0x34), rumble (0x35), look-at (0x36), shadow alpha (0x37), mirror (0x3A), 0x3B, 0x3C, layout (0x3D, and the 0x3E preload), cache clear (0x40), 0x41, map sound (0x42), glow (0x43), movie (0x44), 0x45, camera collision (0x46), move (0x47), fog (0x48, 0x49), camera follow (0x4A), sky (0x4B), camera damping (0x4C), map objects (0x4D), light rigs (0x4E), mob spawn (0x4F), countdown (0x50), tag (0x51), wall clip (0x52) and voice fade (0x53).
- The event player acts on: moves, spline paths (the four curve types, percent curve, 0.025 walk of FUN_1402d66f0), turns, alpha fades, scale and mirroring, cache clears (`event::actor_motion`); camera shake, game speed, voice fades, pad rumble and the balloon windows whose wait holds the clock (`event::screen_effects`, `cutscene::stage`); focus and glow now read the decoded records.
- Decoded but not yet acted on: cross-fade, look-at, light rigs, texture fade, shadow on/off and alpha (the event player draws no shadows), fog, sky, map objects, wall clip, camera follow, the recap layouts (0x3D), mob spawns, tags, and Atlantica's prompts and seek (#166).

### #178 Movies

- `data::movie_cipher`: the cipher is AES-128's key schedule over the key at 0x1405ae6d8 with the S-box at 0x140713540, and its "decipher" only XORs round keys, so a movie's first 256 bytes are XORed with one 16-byte mask; the mask is worked out from the bound executable at run time. The schedule is checked against FIPS-197's published round keys.
- `ProbeSource::read_executable` (hashed against the manifest) and `ProbeSource::movie_path`.
- New crate `source/movie`: decodes through Windows' Media Foundation (H.264 High 1280×720, AAC 48 kHz stereo) from a read-only COM stream; pictures by time, the sound to the mixer as a stream that drives the clock.
- Event op 0x44 plays the movie in the event: its picture fills the window (the exe draws 570×348 of 640×416; no bars, at the owner's request), the event clock is the movie's, the event ends with it, the pause menu holds it, the title demo's "any button" skip is in (`--demo`).

### #180 Ending

- The staff roll is part of `ena.mp4` (es00 event 998); no credits are drawn by the engine.
- The last fight's jump (world 1, program 51) starts the ending chain: eh_event_140, es events 995, 998 (`ena`), 999 (`sec`) when `progress_is_secret_movie` holds (flags 0x1077, 0x2449, 0x2c3d), then the ending screen.
- `kh2fm ending`: `ending.2ld`'s picture by difficulty and Journal, `End_Piano` playing, the BATTLE REPORT values (difficulty, Gummi routes, heals, Mickey, forms, Antiform, summons). Save writes the clear (flags 0x4848/0x4849, eh18 entrance 99) and opens the save menu over the title; back returns to the title without saving.
- Not built: the report's placement from `ending.2ld` seq 1 (placed by hand), the OK and No/Yes dialogs, Jiminy's Journal completion (reads 0), `progress_is_fm_secret_movie` (`sec2` never plays), achievements.

### #179 Theater

- `data::event_viewer` reads `eventviewer.bar` (34 chapters, 660 scenes). The title shows THEATER once a saved file holds the clear flag (or with `KH2RW_THEATER=1` for tests), chapters lock by their flag over the union of every saved file's flags, the list follows the exe's pad rules (repeat, wrap on a fresh press, L1/R1 paging) and se000 sounds.
- A pick resolves the row's program through `07localset.bin`, runs the area's event program and plays its signal-0 event; "Play all" plays the chapter in turn; the pause list is definition 0x24 (Continue / Return to Menu); after the scene the title opens the Theater again on the same rows.
- Not built: the panel slides, scroll bar and picture timing of `eventviewer.2ld`, the voice toggle (JP builds only), the theater-only field-loader branches.

### #189 Story mode

- Confirming New Game (outside the sandbox) builds the fresh save at the traced start target (tt01, entrance 0, programs 52, difficulty at +0x2498, vibration in +0x41a4) and starts the field there with the story events on (`crate::story`); the arrival entry plays event 100 (`opn`).
- Not done: the rest of the fresh image (member records, items, stats — the field's own setup fills them), what sets world 2's landing set, the story beyond Twilight Town's existing signals (#25), world-map unlocks from flags.

## Checks

| Check | Result |
| --- | --- |
| Census over the 951 installed events | PASS: 0 raw records, 0 undecodable |
| `hca.mp4` headless decode (`movie_probe`) | PASS: 1280×720 at 30 fps, 826 pictures in 27.56 s, the clock from the sound |
| hb08 event 409 (`hca`) in the game window | PASS: plays to its end (frame 826), captures in `screens\movie-hb409` |
| Unit tests (event script, cipher, actor motion, screen effects, Theater list, ending, story) | PASS (`cargo test --locked`) |
| Theater in the window (`title … --autoplay-theater`, `KH2RW_THEATER=1`) | PASS for the list: logo, chapters, locked rows, cursor, scene list, help, and the chapter pictures (the HD pages `-<N>.png` of `menu/eventviewer.2ld`, the language-less file the exe loads); captures in `screens	heater` |
| A scene picked from the Theater, played and back on the same rows | NOT RUN unattended (the title's pick hands over to the event part only when not unattended) |
| tt02 event 204 (balloons) | PARTIAL: the event plays; its balloon text 0x47d3 is in neither tt.bar nor sys.bar, so no balloon shows |
| The ending screen (`ending … --autoplay 420 --capture`) | PASS for the picture (Beginner), the report rows and End_Piano; the picture covers only the right part of the screen and the hint's button icons are missing — not compared with the original |
| New Game into tt01 with story events | PARTIAL: the field starts at tt01 from the fresh image (`new_game_save` + `room … --load-image`, `KH2RW_STORY_EVENTS=1`), but the room's place-from-image path keeps the area's own programs instead of the save's program table (52), so the prologue's arrival event did not play |
| The ending chain from the last fight | NOT RUN (needs the eh20 fight won in story mode) |
| Comparison with the original game | NOT RUN |

## Later fixes (2026-11-08)

- The Atlantica musicals (another thread's T462) read ops 0x32/0x33/0x34/0x51 as raw records; they now read the decoded ones (0x33's +0x10 is the note's jump frame, as that trace found).
- Balloon text 0x47d3 (tt02 event 204) is in no world, sys, jm or title message file; the balloon looks in three loaded message slots (FUN_1403ad9a0, `DAT_142a11668`), the third of which is not traced.

## Second pass (2026-11-08)

- #189: a loaded place takes the save's program table when no jump overrides it (FUN_140152be0). From the New Game image the field arrives in tt01 with programs 52, the arrival entry sets flag 0x816 and starts event 100 (`opn`), and the jump to program 56 is queued — the traced prologue order. Event 100 plays the opening movie (`screens\opening`).
- #180: the BATTLE REPORT texts are placed by `ending.2ld`'s seq 1 groups: title group 2, labels group 5 stepped by the group's pitch (+0x1c), values group 10 at the label group's (+0x10, +0x14), hint group 8 (FUN_14031c410, FUN_140192de0/e40/e60). The entry groups 1/4/7 stay on their first frame with alpha 0 here, so the texts fade in after the picture instead [I]. Save asks 0xceca with OK, End Game asks 0xcecb with No / Yes (cursor on No); No or cancel returns to the prompt (FUN_14031b020 / FUN_14031b220); the dialog window art (groups 0xa/0xc/0xb) is a plain shade. The picture on the right with the report over black on the left is how the layout places it.
- #179: the panel slides in from the right (into a chapter) or the left (back to the chapters) over 16 frames (groups 11/12, then 13); the scroll bar draws its track (22/24) and a thumb of top cap, stretched body and bottom cap at the list's scroll. A Theater pick (`--autoplay-theater-play` with `KH2RW_CHAIN=1`) hands over to the scene's event: "Dreams Connected" played tt01 event 100.
- #177: event fog (0x49 colour/near/clamp, 0x48 black fog easing its far distance) is applied to the area's fogged materials.
- The balloon text 0x47d3: the third message slot is the next world's file, prefetched when an event's jump changes world (FUN_1402d8720 → FUN_1403adb30 / FUN_1403adbf0); the text is still not found.
- Jiminy's Journal completion (FUN_140348b30) sums every Journal category through FUN_140348e10 and FUN_1403451a0; not ported yet.

## Third pass (2026-11-08)

- #179: the panel slides out (group 14 to the left before the scene list, 15 to the right before the chapters or the title) for 16 frames, and input waits for it (FUN_1402ba0b0 phase 2). The way back to the title no longer needs the launcher: the title hands its config to the event (`--then-title`). Checked end to end with `KH2RW_CHAIN=1`: `--autoplay-theater-play` picked "Waking from a Dream", tt01's event played, and the title came back with the Theater open in the same chapter on the same row (`screens	p-back`).
- #178: the title's idle demo hands over to es01 event 994 (`lop`) with the any-button skip, then the title. A movie event now ends with its movie, not at its EndFrame (the demo stopped early before this).
- #180: `progress_is_fm_secret_movie` on Critical (the three items 0x251..0x253 held) uses the save's item stock, so `sec2` follows `sec` there; Standard and Proud still need the Journal completion. The report's colour codes (0x07) colour their runs ("Time(s)" in yellow).
- Event loads may decode up to 256 texture images across their actors (was 64; tt01's scenes need more).
- The room's program-table change is still held (`%USERPROFILE%\kh2-story-out\test_room-programs.patch`): another thread's edits to `test_room.rs` were still uncommitted in the shared folder.

## Fourth pass (2026-11-08)

- #189: the held program-table change is merged. From the New Game image, one unattended chain (`KH2RW_STORY_EVENTS=1 KH2RW_CHAIN=1`, no input) played tt01 event 100 (`opn`), tt01 event 101, tt02 event 102 and event 103 in turn, each handing over to the next field and its arrival entry, the traced prologue order. The run's 18-minute limit ended inside event 103, before tt07's first control.
- #177: SeqCrossFade (0x1B) runs through the blur pass: the picture of the moment is held unzoomed over the live scene, its weight falling over the fade (checked on tt01 event 101, frames 180..220). 0x4D (map objects) only hides field objects, which the event player does not spawn; 0x4E light rigs have nothing to light (event actors are drawn unlit); look-at (0x36) needs each actor's look bone (object collision type 20) and joint poses in the event player — not done.
- #180: Jiminy's Journal completion (`JournalData::completion`, FUN_140348b30 / FUN_140348e10): characters, reports, album, limits, missions, minigames, chests (only once their flag is set), maps, synthesis (four lines), puzzles (pieces, board slots, finished puzzles), the 15 story worlds and the `diag` rows; found / total x 100 truncated. A `diag` row of kind 2 now tests the item, as the exe does (it read false before). The ending chain works it out from the room's Journal tables and carries it (`--journal`) to the report, the picture choice (Proud and Critical at 100 %) and `sec2` on Standard (Journal and Gummi 100 %) and Proud (Journal 100 %).
- #178: the movie's sound is scaled by the movie volume slider, the u16 at 0x28 of `config1525.dat` (DAT_140715364 + 0x14, 1..10, default 10) over 10.

## Uncertainty

- Look-at axes, the depth-of-field math, the cross-fade modes and the light rigs are not known.
- The Theater's unlock uses the files on disk in place of the system record the original keeps.
- New Game's other fresh-image fields are left to the field's own setup.

## Verdict

PARTIAL. #177 decodes everything and acts on most visible records; #178 plays movies in events; #179 and #180 work end to end with simplified screens; #189 starts the story at its first area only.

## Next

The remaining opcodes (cross-fade, look-at, fog), the ending's dialogs and layout placement, the Theater's slides and scroll bar, the Journal completion, and the story beyond Twilight Town (#25, #189).
