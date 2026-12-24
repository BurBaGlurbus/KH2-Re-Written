# T563 — World map: decoded ahead from a save point's menu; the rings under the worlds

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba in the project chat ("when going into the world map it loads for 2
seconds before fading in it should be instant as this is a ps2 game"), continued at the coordinator's request after
T562 (the save point's path and the rings under Hollow Bastion and Twilight Town). Gate: development of the one-window
host and the world map; no final gate is inferred. Prerequisites: T433 (one window host and the title's decode-ahead),
T562. Build identity: local `main` after `f93c4cf7`, package 0.1.2; private release builds in a separate target
folder, then the release launcher with the `skate3` feature. Source: the selected Steam KH2FM build, validated each
run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\wm-fx-gummi-20261110\` (`out\probe5.txt`
the chunks near Hollow Bastion, `out\tex\` the map's textures, `tools\wm_probe5..7.rs`). Runs and traces:
`%USERPROFILE%\kh2-wmfx-out\` (`e2e-plain1/2`, `e2e-ahead1/2` with the scenery-only variant, `e2e-full1/2` with this
change; `trace-e2e-*.txt`; the ring hunt `ch-*`).

## The save point's path

- A field's save point hands over to the world map with a hand-over file (the running game as a save image) and
  `host::request`; the host decoded the world map only then. The title's Continue already decodes it ahead
  (`likely_next`); a save point did not, because the image is written when World Map is chosen.
- The save point's menu changes nothing in the game but the clock (Save writes a slot file, not the game). So when a
  world point's menu opens (`World Map` row present), `game_save::world_map_ahead` writes the hand-over file from the
  game as it stands and asks the host to decode the world map part with the same arguments
  (`host::decode_ahead`, a queued request the host starts as its prefetch). Choosing World Map writes the file again
  and asks for the same request, so the host takes the part decoded ahead (`prefetched wm`); any other choice drops it.
  As it enters, the world map reads the hand-over file again for the play time and per-world times
  (`refresh_clock`), the only fields the menu changes. `KH2RW_WM_NO_AHEAD` turns it off (measurement aid).
- First tried and dropped: decoding only the save-independent pieces ahead (the room and map objects, the object
  models). The rest (menus, event scenes, sounds, camp) kept 2.8 s at the hand-over.

Measured in one window (a measurement build hosting the room part, which the shipped launcher does through the title;
`KH2RW_SANDBOX=1` makes tt09's save point a world point; the save point tour's keys open the menu at tick 240 and choose
World Map and Yes; `KH2RW_TRACE` marks), from "world map chosen":

| Run | Decoded | First frame | First tick (fade starts) |
| --- | --- | --- | --- |
| Before (no decode-ahead), two runs | 4.7 / 5.1 s | 4.8 / 5.2 s | 5.2 / 5.6 s |
| Room and models ahead only, two runs | 2.9 / 2.8 s | 3.0 / 2.9 s | 3.6 / 3.3 s |
| This change, two runs (menu open 3.3 s before the choice) | 1.35 / 1.9 s | 1.5 / 2.0 s | 2.1 / 2.4 s |

The fade in (n = 15) ends 0.25 s after the first tick. The decode beside a running field takes about 4.6–5.2 s, so a
menu left open that long before choosing enters with no wait for the decode (install, first frames and the settled-frame
rule of T562 remain, about 0.5 s).

## The rings under the worlds

- The ring under Hollow Bastion is drawn by wm00's opaque chunks of texture 10 (found by hiding chunks per texture:
  `ch-*`). Texture 10 is a 128×128 page whose 32×32 region (REGION_REPEAT) is plain white; the ring's chunks carry one
  vertex colour, RGB (4, 150, 238), alpha 0xff, over UVs inside that region (probe5: c315, c370, c375, c452 around Hollow
  Bastion; c318, c329, c374 the grey ones near Disney Castle). So the band is flat cyan by the data, opaque, and with
  alpha over 0x80 it writes the glow stencil: its soft halo is the glow pass's (T291), as drawn.
- The PS3 footage's ring is thinner and further out. The rings are chosen by background groups (DOCT bits) that the
  story state switches, so the footage's early-game map likely shows other ring chunks than the rewrite's state; the
  rewrite draws the chunks it shows as the data gives them. Nothing changed here.

## Checks

| Check | Result |
| --- | --- |
| `cargo test --locked` (1605 with the new host test), `cargo build --locked`, smoke `--frames 180` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS with `test_room/magic_tour.rs` (T560) patched in the working tree only; that file still fails fmt and clippy on `main` |
| One-window field → world map timings (table) | PASS: 5.2–5.6 s → 2.1–2.4 s to the first tick |
| The world map entered from the part decoded ahead | PASS: `prefetched wm` in both traces, the map's ticks and fade run |
| A choice other than World Map after the menu opened | NOT RUN (the host drops a prefetch it is not asked for, as for the title) |
| Hand play | NOT RUN |

## Uncertainty

- [I] The menu changes nothing but the clock. Save writes a slot file from the same image; no row of the save point's
  menu changes progress. If another way out of the menu changed the game, the world map would start from the image of
  the menu's opening.
- The decode-ahead competes with the field for the CPU while the menu is open (no hitch was measured; not profiled).
- The rings: why the PS3 footage differs is not settled (story state vs. renderer).

## Verdict

PASS for the change on the timings and unit tests; no side-by-side with the PC game and no hand play.

## Next

Hand play from a save point; the rings and the bloom against the PC game.
