# T1385: mods' menus flickered on the title screen

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | mods (code mods' HUD off the field); no gameplay gate advanced. |
| **Owner** | Claude (thread "Mirage Arena hub", for burba). |
| **Prerequisites** | T1076 (mods' HUD on the title and world map). |
| **Build/source identity** | local main after dbdc5e03; the selected install of 1.5+2.5 validated at each run. |

## What changed

burba (2026-12-18): the multiplayer mod's camp menu on the title "flickers and disappears a lot".

The mods' ticks off the field run in `FixedUpdate` (60 a second), and their presentation (`present_outside`) in `Update`, once a frame. The presentation took the last tick's draw list out of `OutsideMods` (`mem::take`), so a frame with no tick before it (frames and ticks do not line up one to one) drew no mod HUD at all: the whole menu and its dimming vanished for that frame.

Now the presentation draws a copy of the last tick's list, which stays until the next tick replaces it. When no mods run, the outside tick clears the list, so nothing stale is drawn; the field's case was already cleared.

## Evidence (private, outside the checkout)

`%SystemDrive%\kh2-codemods-scratch\arena\runs\f1\title` (before: the title's MULTIPLAYER menu captured every 4 frames, 3 of 26 frames show the bare title) and `...\f2\title` (after: every 2 frames, 0 of 101 frames without the menu; counted by mean brightness, the bare title being ~213 and the menu ~15).

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --check` (mod_hooks.rs) | PASS |
| `cargo build --locked --release -p main` | PASS |
| Title captures before/after (above) | PASS |
| World map with a mod's HUD | NOT RUN (same presentation path) |
| Clippy | NOT RUN for this two-line change |

## Uncertainty

A monitor faster than 60 Hz shows the same tick's drawing on more than one frame; that is how the field's mod HUD already behaved.

## Verdict

PASS for the flicker on the title.

## Next

None.
