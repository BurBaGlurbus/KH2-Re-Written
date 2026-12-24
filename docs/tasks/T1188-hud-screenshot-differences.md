# T1188 — Field HUD against burba's original screenshot: navigation map and the debug line

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-05, requested by burba through the project's coordinator (two screenshots of the same Twilight
Town room, the installed game with Roxas and the rewrite with Sora: "find differences and fix them"). Gate: development
of the test room only; no gate moves. Prerequisites: T470 (the field HUD windows and the navigation map), T314 (the
command menu's second deck). Build identity: local `main` at `29f0c6f4` plus this change, Rust 1.99.0 Windows MSVC
(other threads' uncommitted edits were in the working tree; this change touches none of their files). Source: the
selected Steam KH2FM build, validated at the run; the install was only read.

Private evidence (outside the checkout):
- plain headless Ghidra 12.1.4 on the installed executable (project copy `ghidra-kh2-t1040`, read-only), outputs in
  `%LOCALAPPDATA%/KH2FinalRewrite/research/hud-compare-20261205/out` and `vft.txt`;
- `radar.tm2` and its remaster picture, decoded in `%USERPROFILE%/kh2-hud-compare`;
- the two screenshots (project library attachments) and the run captures in the same folder.

## Differences and what each is

| Difference | What it is | Done |
|---|---|---|
| Gold frame round the navigation map (the original's is a soft dark square) | HUD bug | Fixed |
| "F3 Debug menu / F2 Help / Enemies" line across the top | the rewrite's own debug line | Hidden unless inspection enemies are out |
| Sora, not Roxas | story state (the sandbox plays Sora) | Left |
| Magic, Items, Drive rows, not three "?" rows | story state: Roxas has only Attack | Left |
| The command menu's left pointer | story state: FUN_1403b2780 locks the second deck by progress flags (FUN_14039a800) | Left |
| DRIVE gauge with level 5 | story state: Roxas has no Drive | Left |
| MP bar about half full | game state: the MP bar is 1 px per MP and the same length in both, so Sora's MP was below his maximum | Left |
| Sora holds his Keyblade in a peaceful room | not HUD (the field model's weapon) | Left, reported |

## Findings (navigation map)

- FUN_140179c20 sets each piece's GS packet: the background (+0x270) PRIM 0x106 (sprite, no texture), the edges and
  corners PRIM 0x116 (textured), and FRAME_1 (packet +0x40, register 0x4c, FUN_140160560) to 0x00ffffff_000800d8 for
  all nine. FBMSK 0x00ffffff masks red, green and blue: these pieces write only destination alpha. The picture
  (+0x40 of the radar) is PRIM 0x156 with ALPHA_1 (packet +0x90, register 0x42) = 0x54, (Cs − Cd) × Ad + Cd.
- FUN_140179fe0 draws the background and the pieces at colour (0x80, 0x80, 0x80) and alpha +0xbe5 (0x60), then the
  picture, then the cursor. `radar.tm2` (64 × 16) holds gold texels whose alpha falls from 0x80 at the inner side to 0x0d
  at the outer; the remaster picture (512 × 128) is the same in shape. So the gold never shows: the picture shows at 0x60
  over the background and fades out over the 8-unit border.
- The rewrite drew the pieces' gold colour over the scene: the hard gold band in the rewrite shot.
- dk::Rect's draw (FUN_14015fae0) and the packet sender FUN_14015fee0 forward FRAME_1 with a non-zero base to
  FUN_1404730d0 [the write mask's PC handling inferred, not decompiled].

## Change

- `visual::radar`: the background and the frame pieces are no longer drawn. The picture is cut at the square's border
  (each band at the frame texture's eight texel centres, the background in one span) and each corner's alpha is 0x60 ×
  the destination alpha those pieces leave, sampled from `radar.tm2`'s alpha (remaster or original) at that place, with
  the pieces' flips. `Radar::set_frame` takes the texture; `room_hud` passes it when the radar loads.
- `room_hud`: the debug line draws only while the enemy inspection list (debug menu) has actors. F3 and F2 work as
  before; the window title still names F3.

## Checks

- `rustfmt --check` on the two files, `cargo clippy --locked -p visual -p main -- -D warnings`: PASS.
- `cargo build --locked --release -p main` in a private target folder: PASS.
- A run in tt07 (`test-room-tt07-95.json`, capture at tick 300, 2560 x 1440): the navigation map is a soft dark
  square with no gold edge, as in the original shot, and no debug line shows. PASS by eye on the capture (kept in
  `%USERPROFILE%/kh2-lighting-out/hud1188`). The shot's own room was not identified, so the same room was not compared.
- No unit test covers the radar or the debug line (the suite was cut to two tests in T706); none added, none run.

## Uncertain

- The picture's own alpha: the original's blend uses only destination alpha (C = Ad), so a transparent picture texel
  would still draw its colour; the rewrite's canvas multiplies the texture's alpha in. The shipped pictures read opaque
  where the shots compare, so this is left.
- The weights are linear between the texel centres on two triangles a cell; the GS samples the texture per pixel.
- The command menu's "?" rows for locked commands were not compared (Sora has none locked).

## Verdict

PASS at build, lint and capture level for the navigation map and the debug line. The other differences are story or
game state and were left. Next: the command menu's "?" rows and the second-deck lock by progress flags (FUN_14039a800)
for a story save, and the field Keyblade shown out of battle.
