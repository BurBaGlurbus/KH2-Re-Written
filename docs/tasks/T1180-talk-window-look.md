# T1180 — The talk and balloon windows' original look: dark text, window codes 0x06 / 0x08 / 0x13

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator, with two screenshots of the installed
game (a balloon over a speaker's head in Twilight Town, and Olette's talk box beside the command menu). Gate: none
moves. Prerequisites: field talk (T326, 82344cd), the field scripts' balloons (T452 era), the event balloons (T500).
Build identity: local `main` at `4b35a8ef` plus this change, Rust 1.99.0 Windows MSVC, a release build (other threads'
uncommitted edits were in the working tree and in the build; this change touches none of their files). Source: the
selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy ghidra-kh2-c5): FUN_1403b0a30, FUN_1403b0280, FUN_1403bb270,
  FUN_1403bb2d0, FUN_1403bb0e0, FUN_1403bb700, FUN_1403bcd80, FUN_1403bcdd0, FUN_1403bbeb0, FUN_1403bc3b0 and the
  YS::WINDOW_* vftables (`research\npc-talk-look-20261204\out`, `vft.txt`);
- ps 027 (0x14059b6a0) from the earlier shader disassembly (`playable-room-20261008\shader-01`);
- the runs `%USERPROFILE%\kh2-npctalk-out\run2` (talk) and `run3` (balloon); the screenshots, with the owner's
  references, in `.local\npc-dialogue-look\` (after-bottom-box.png, after-bubble.png).

## What was left

T326 drew window text white with a black edge (`ftst` 3) by the owner's order then. The owner now asked for the
original look. The text codes 0x06, 0x08 and 0x13 were not applied, so a field balloon never moved over its speaker
or showed its tail.

## What the game does

- WINDOW_TALK (FUN_1403bb700) and WINDOW_BALLOON (FUN_1403bb270) ask the base ctor for font 3 and `ftst` colour 5 of
  the world (0x80050520 in Twilight Town). The event font draws with program 5, ps 027: alpha = texel red × 1.992 ×
  vertex alpha, colour = vertex colour × 0.502 after the VS's 1.992, so 0x20 reads 32/255 and the font art's black
  edge drops out.
- FUN_1403b0a30, at each page start (first from the base ctor through FUN_1403b0be0, again in FUN_1403bb700 after
  the talk window turns its tail on), scans the page: 0x06 t calls vt+0x40 = FUN_1403bcdd0 (window type: the type's
  open group while opening, else its idle group); 0x08 e k p calls vt+0x48 = FUN_1403bcd80 (tail enable, kind,
  position); 0x13 x y writes the window position (+8, +0xc), x the i16 at +1 and y at +3.
- The base window is centred on its position (alignment 3, FUN_1403bb0e0 / FUN_1403bc3b0). The balloon's tail is
  off until a 0x08 turns it on.
- Twilight Town's balloons place themselves with these codes, e.g. 0x3392 `{13:12 01 38 00}{08:01 01 06}`: centre
  (274, 56), a bottom tail at +0.15 of the width. The owner's screenshot of it matches that place.

## Changes

- `visual::dialogue`: `WINDOW_COLOUR_ID` 5; `event_font_rgba` (program 5's font image: white, alpha from red);
  `TalkWindow::with_event_font` (glyph colour × 128/255); `page_window_codes` and `TalkWindow::apply_page_codes`,
  applied in the ctors and at each page; `set_tail` (FUN_1403bcd80).
- Field talk (`field_npcs`, `room_load`) and the field scripts' balloons (`field_tutorial`, `room_hud`) draw with the
  event font as program 5 samples it. The tutorial window keeps its font.
- Event balloons (`cutscene::stage`): colour 0x80050520 instead of white, still drawn with the subtitles' font.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p visual --all-targets --locked -- -D warnings`, `cargo clippy -p main --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `cargo test -p visual --lib window_codes_and_event_font` (synthetic bytes) | PASS |
| release build | PASS |
| `run2`: `test-room-tt.json` (tt08), `--npc-tour`, `KH2RW_TALK_PRESS=36,40,44,48`, capture 100 | PASS. The talk box at (256, 336) with its tail top left and the key arrow bottom right, text 32,5,5 with no edge, as in the owner's Olette screenshot |
| `run3`: the same room, `KH2RW_TOUR_BALLOON=40,13202`, capture 100 | PASS. Message 0x3392's balloon sits top centre-right with its tail down at +0.15, as in the owner's Hayner screenshot |
| An event balloon in a cutscene | NOT RUN |
| A side-by-side capture of the installed game | NOT RUN (the owner's screenshots stand in) |

## Uncertainty

- DAT_14074d020, which picks program 5 for the event font, defaults to 1; its PC value is not traced. The owner's
  screenshots show no black edge and text at about (21..44, 0, 0), which fits program 5.
- Event balloons keep the subtitles' font and program 3, so their text keeps the font's black edge, and their colour
  is Twilight Town's and Hollow Bastion's `ftst` 5 for every world, not read from the event's world.
- A balloon with no 0x13 keeps the rewrite's earlier place (top centre, alignment 2), as the world map's widget does;
  the ctor's own (128, 104) is not used for event and field balloons.
- World jumps still reuse the talk window art loaded with the room (T326's open item).

Verdict: PASS at run level for field talk and field balloons. Next: event balloons on program 5 with the event's
world colour (the cutscene loader, now being edited by another thread).
