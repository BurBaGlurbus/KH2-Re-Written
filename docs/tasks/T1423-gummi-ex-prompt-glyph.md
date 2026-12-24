# T1423: Gummi mission select's EX prompt glyph (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #164 (T1340's open item: "the EX prompt's button glyph"), #142. |
| **Owner** | Gummi finish thread, 2026-12-19. |
| **Prerequisites** | T1340 (pad mode 4, Triangle toggles EX), T1256-T1280 (mission select). |
| **Build/source identity** | worktree branch `gummi-finish` (after 115250dc); installed Steam KH2FM PC exe, selected source validated at each run; the install was only read. |

Private evidence (outside the checkout):
- plain-Ghidra decompiles on this thread's project copy (`research\gummi-finish-20261219\out\ex1` .. `ex4`):
  FUN_140278240, FUN_14024ed50, FUN_14024ee90, FUN_14012eb70 and its callers FUN_1402b4c60, FUN_140304ea0;
- throwaway examples (deleted, never committed) that printed messages 0x5014/0x5015, menu entries 0x262/0x263 with
  their groups' parts, and wrote the gumimenu HD pictures to `%USERPROFILE%\kh2-issues-out\gummi-finish\gm_tex*.png`;
- the run `%USERPROFILE%\kh2-issues-out\gummi-finish\runs\ex1` (`wm.sh`, T1340's `ships-ex.sav`, decide at 450),
  with temporary debug prints of the prompt's draw.

## What the executable does

- FUN_140278240 (mission select's info) opens menu entry 0x263 EXMISSION_SELECT when the mission's EX record is
  open, left-aligns its text (FUN_140271890 with 0) and sets message 0x5014 "EX Mission" or 0x5015 "Normal Mission"
  (FUN_140271850). It opens entry 0x262 EXMISSION_ICON (the EX badge) while EX is on. Nothing else is drawn for the
  prompt there.
- The messages have no button code: 0x5014 is `EX Mission`, 0x5015 `Normal Mission`, letters and a space only.
- Entry 0x263 plays groups 89 (appear), 90 (loop) and 84 (close) of the menu layout's sequence 4 on picture 4.
  Groups 89/90 draw a plate (sprites 85/86, black end caps and middle, alpha 0x5a) and one more part, sprite 123 at
  x −77..−53 of the plate: original texels (1, 121)-(25, 146). That part is where the PS2 art had the button.
- The remaster's picture 4 (`US_gummi_menu_lay` replacement 4, 1024×512) is blank in that rectangle: a small dark
  connector and a glow sit beside it, no button. The plate pieces are black, drawn on the menu's black.
- The PC's device-glyph pictures are registered by FUN_14012eb70 (root, picture, alternate). Its only callers,
  FUN_1402b4c60 and FUN_140304ea0, register `title_2ld8.png` → 9/10/11 and `camp_2ld0.png` → 1/2/3. No Gummi menu
  picture has alternates. (The gumimenu package's extra replacements 7 and 8 are the block-part icon sheets.)

## What changed

- Nothing in the drawing: the rewrite already opens 0x263 with those groups, and its draw list (`ex1`) holds the
  plate's and sprite 123's quads every frame (8 art quads, alpha 0.49 in the loop). They draw the remaster's blank
  texels, as the exe would.
- `visual::gummi_menu`'s module notes no longer list the glyph as not built.

## Checks

| Check | Result |
|---|---|
| `ex1`: mission select with the EX save; the prompt's draw list | PASS. Group 89 then 90; plate and sprite 123 quads each frame; the capture shows "EX Mission" with no glyph |
| `cargo fmt --all --check` on the touched file | PASS |
| Compared with the installed game | NOT RUN |
| Tests | NOT RUN (comment-only change) |

## Uncertainty

- [I] That the installed game shows no button glyph beside "EX Mission"/"Normal Mission". The layout and the
  picture say so, and no device-glyph path for this picture was found, but a PC draw that adds a glyph by code
  elsewhere was not ruled out. The owner can check it on mission select with an EX mission open.

## Verdict

PASS at trace and run level: the glyph is the layout's own part, and the remaster's picture is blank there.

## Next task

Teeny ships (formations FUN_14022cef0, the Teeny page, Retry and saved ships).
