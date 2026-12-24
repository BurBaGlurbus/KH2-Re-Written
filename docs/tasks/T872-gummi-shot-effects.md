# T872 — Gummi flight: the enemies' shots and their guns' flashes drawn from `60gb_effect.bar` (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T872 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 34) |
| **Prerequisites** | T871 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126d` |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r34a`, `r34b` (the shots' draw lists and their writers: FUN_14021f140 / FUN_14021f2a0 / FUN_14021f210 / FUN_14021e970 for kind 0x21, FUN_14021fad0 / FUN_14021fd40 for 0x22, FUN_140220c60 for 0x24);
- `r34c`, `r34d` (FUN_1401f0020 / FUN_1401efea0, the kind → category bit; FUN_14023d4d0, a shot keeps the container);
- `r34e`, `r34f`, `r34g` (FUN_1401f1110, the gun's flash, category 0x2_0000_0000 | the kind's bit).

Run: `%USERPROFILE%\kh2-issues-out\pass-20261125\g48*` (route 1-1, captures 285/300/330/1115). A temporary log listed the container's elements with their categories and programs.

## What the original does

- **The container's shot elements** carry category 0x1_0000_0000 plus the kind's bit (FUN_1401efea0):

  | Kind | Element | Programs |
  | --- | --- | --- |
  | 0x21 | 7 | 239 (a point list) |
  | 0x23 | 9 | particle programs |
  | 0x22 | 0x1a | 240 |
  | 0x24 | 0x1b | 240 |
  | 0x25 | 0x1c | 241 |

- **Kind 0x21's shots share one instance.** FUN_14021ea80 starts element 7 with a 0x300-point list. Each shot's point is its place, with look 0x05000080 (FUN_14021f2a0: alpha 0x80, size 0.5). FUN_14021f140 fades the alpha near the end.
- **Every gun's shot starts its kind's flash** (FUN_1401f1110: category 0x2_0000_0000 | the bit; elements 0x36 / 0x37 / 0x38 / 0x39 / 0x3d).
- **The ship's basic gun (kind 0x26)** has no shot or flash element in this container (no 0x40 bit).
- **The ship's own effects** (FUN_1402c6e00(container, n, matrix)):
  - 0 from state functions FUN_1401fe060 / FUN_1401ff630;
  - 1 from FUN_1401fdf90;
  - 2 at the knock-back (FUN_1401fe240, released after 30 frames in state 5's FUN_140200290);
  - 3 / 4 / 6 from the ship's update FUN_1401fd1e0 (FUN_1401fecd0, FUN_1401fedf0, FUN_1401fdd50);
  - 5 at the recovery after the knock-back (FUN_140200150).

## Changes

- `gummi::ship::Shot`: `kind` and `serial`. Enemy shots take kind 0x21 + their record. The ship's are 0x26.
- The flight records each gun's flash (kind, muzzle) as it fires.
- `gummi_flight::fx::shots`:
  - kind 0x21 as points of element 7 (first 0x300);
  - the other kinds as an element each by category, started at the shot, moved with it, and stopped when it ends;
  - each flash as its element at the muzzle.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p gummi -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main` | PASS |
| Route 1-1 autoplay (`g48`) | PASS: element 7 ran for kind 0x21; 166 flashes of 0x36 and 384 of 0x37; 384 elements 0x1a for kind 0x22's shots. At tick 285 a kind 0x21 shot shows as a red glow. Kind 0x22's element reports program 240, which the effect player lacks, so those shots are stepped but not shown |
| Flashes seen in a capture | NOT RUN (none fell on a captured frame) |
| Side by side with the installed game | NOT RUN |

## Uncertainty

- [I] A shot's own element is moved to the shot's place each frame. The exe's binding of it to the shot was not read.
- [I] The flash stands at the muzzle, unbound.
- [U] Not built:
  - program 240 (kinds 0x22, 0x24) and 241 (0x25);
  - kind 0x21's alpha fade;
  - the ship's effects 0..6 (no ship model is drawn in the flight).
- [U] The ship's hit effect and sound: still not found. The ship's hit (FUN_1401ff340) and the shots' hit tests start none.

## Verdict

PASS for the slice.

## Next

#142:
- programs 240 / 241;
- the ship model and its effects;
- the hit effect.
