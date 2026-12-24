# T1325: The Hostile Program stops and restarts the map's scrolls (`bg_set_animation_speed`)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (enemy script services the rewrite dropped). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | T1144 (UV scroll speed). |
| **Build/source identity** | local main after T1324; installed Steam KH2FM PC exe. |

## What the executable does

- `bg_set_animation_speed` (trap 1:326, FUN_14042ec80) calls FUN_1401a8700(bg model, 2, 0, 0, speed) and
  FUN_14016ef90(2, speed). FUN_1401a8700 walks the model's animation list (+0x68, next at +0x28, FUN_1401c13b0); each
  work whose match (vtable +0x10) takes kind 2 with mask 0 gets the speed at +0x24 (FUN_1401c1430). Kind 2 is
  kn::UVScrollWork (T1144). FUN_14016ef90 does the same for every map object's model (+0x1b8).
- Unlike `bg_set_uvscroll_speed` (1:159), it sets the speed at once, not through a task.
- The Hostile Program (B_TR000) sets 0 when it stops every enemy (7:0) and the mission gauge runs down, then 1 when
  they start again (7:1).

## Changes [Rewrite]

- `enemy_script`: `bg_set_animation_speed` sets the map's UV scroll speed, as `bg_set_uvscroll_speed` does.

## Checks

- cargo build --release -p main --locked: PASS.
- `hp1` (tr04 battle 55, bosses on, combat tour with every reaction pressed, 1800 ticks, private run folder): the
  Hostile Program runs with no script fault; its stop (a capture path) was not reached, so the speed change: NOT RUN.
- Compared with the installed game: NOT RUN.

## Uncertainty

- Map objects' own UV scrolls are not drawn as scrolls in the rewrite, so only the bg model's follow.
- The speed reaches the map when the boss requests are handled, the same tick or the next.

## Verdict

PASS at build level.

## Next

A Hostile Program run through its stop.
