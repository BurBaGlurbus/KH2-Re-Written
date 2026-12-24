# T1296: the musical prompts' buttons (#192)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #192 (Atlantica) |
| **Owner** | issues pass 2026-12-14 |
| **Prerequisites** | T1295 |
| **Build/source identity** | local main after 560d6bbd; KH2FM Steam PC exe, selected source validated at every run |

## Why

Each note prompt showed its ring only. In the game it also shows a mark and the button to press.

## What the executable does

- FUN_1402da0b0 (op 0x33) maps the note's kind to a prompt type: kind 2 → 0, 5 → 1, 0 → 2, 1 → 3, 3 → 4. Kind 6 uses another class (FUN_1402dfd10).
- FUN_1402ddd10 builds the prompt by type:

  | type | prompt | mark (+0x1560) | button group (+0x1758) | glyph | size | offset | +0x1978 |
  |---|---|---|---|---|---|---|---|
  | 0 | 0x67 | 0x7f | 0xb1 | 0xda | 0x28 | (-20, -20) | 0xbe |
  | 1 | 0x68 | 0x82 | 0xb4 | FUN_1402ebe70(0x1000) | 0x28 | (-20, -20) | 0xbe |
  | 2, 4 | 0x69 | 0x61 | 0xad | FUN_1402ebe70(0x8000) | 0x17 | (-6, -12) | none |
  | 3 | 0x6a | 0x62 | 0xae | FUN_1402ebe70(0x8000) | 0x17 | (-6, -12) | none |

- The button is a SpriteMessage (FUN_14016aa50). Its text is `09 glyph 00`, centred (+0x214 = 2), with flag 0x10 cleared (FUN_140166ba0). Each piece is hung on the prompt (FUN_140159650).

## What changed

- `cutscene::musical`: each prompt gets its mark, the button text and, for types 0 and 1, group 0xbe. The prompts' draw now hands back the font and icon quads as well as the art.
- `cutscene::load`: a musical event (900..905) loads the font's icon plane, as an event with a message window does.

## Evidence

- Run `mu907` (private, `kh2-issues-out/pass-20261214/runs`): `event --event lm:01:902 --autoplay`, capture at frame 1500. Donald's Triangle prompt shows the mark and the button (the Xbox Y, pad kind 1). Song 902 cleared.
- `cargo build -p main --release --locked`: PASS. rustfmt on the touched files: PASS.

## Uncertainty

- [I] The pieces do not take the prompt's alpha. With it, the button drew at alpha ~0.1 and could hardly be seen. Which of the flags 0x200 / 0x400 the exe's pieces carry was not read.
- The rings' countdown (three CIRCLE_MASK_INPUT pieces at 200 / 600 / 800 and their FUN_14017ed10 groups) is not built.
- The pad kind is 1, as everywhere else in the rewrite's HUD.
- No comparison with footage of the game was made.

## Verdict

PASS at build and unattended-run level; a comparison with the game NOT RUN.

## Next

#192: the rings' countdown, GAUGE3 / GAUGE4, the song select.
