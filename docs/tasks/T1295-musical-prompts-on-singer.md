# T1295: the musical's prompts on the singer (#192)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #192 (Atlantica) |
| **Owner** | issues pass 2026-12-14 |
| **Prerequisites** | T1292 (the musical's field signals) |
| **Build/source identity** | local main after 2bcba9bd; KH2FM Steam PC exe, selected source validated at every run |

## Why

The note prompts and judgement popups sat at a fixed place on the screen. In the game they sit on the actor who sings the line.

## What the executable does

- FUN_1402deb20, the note task's step, runs each frame. It takes op 0x33's actor (`piVar9[9]` → FUN_1402cb300) and bone (`piVar9[10]`). FUN_1403b54f0(object, out, bone, 1.0) gives the point one bone length along the bone's x axis, from the matrix and length that FUN_1403b50f0 returns.
- A judgement popup takes that point (FUN_1402dc2e0 → FUN_14016b320, which copies it into the sprite's +0x1f8 position). The miss popup does the same (FUN_1402dd9b0).

## What changed

- `cutscene::fx::bone_point`: FUN_1403b54f0 for an event actor, in scene space.
- `cutscene::musical`:
  - op 0x33's actor and bone ride with each note;
  - the prompts follow that point every tick, and a popup is placed at it when it appears;
  - the point is projected through the event camera (`fx::camera_pose`, with the vertical field of view the event's projection uses) onto the layout's 512 × 416 screen;
  - the old fixed place is kept for an actor that is not posed.

## Evidence

- Run `mu903` (private, `kh2-issues-out/pass-20261214/runs`): `event --event lm:01:902 --autoplay`, captures at frames 900, 1500 and 2400. Song 902 cleared (max combo 12, score 3300). At 1500 the prompt ring sits on Donald, the line's singer. At 2400 the two prompts sit at different places on the screen, where they were both at one fixed point before.
- `cargo build -p main --release --locked`: PASS. rustfmt on the touched file: PASS.

## Uncertainty

- [I] The prompt sprite (`sa::MUSICAL_INPUT`) is taken to follow the same point as the popups. Its own position update was not traced; only the popups' FUN_14016b320 was.
- [I] SeqFollowPlayer's ride of the camera is not applied in the projection.
- No comparison with footage of the game was made.

## Verdict

PASS at build and unattended-run level; a comparison with the game NOT RUN.

## Next

#192: the button glyph, the rings' countdown, GAUGE3 / GAUGE4, the song select.
