# T1110 — What an object's stealth does when the game draws it (#163, #61)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: enemy AI (G-ENEMY) and the renderer; no gate moves. Prerequisites: T853 (stealth's part mask). Build identity:
local `main` at `427c3c93`; no code change. Source: the selected Steam KH2FM build (15194255), read only through a
plain-Ghidra headless pass on a read-only project copy.

Private evidence (outside the checkout): `research\issues-pass-20261202\out\g61b\` .. `g61m\` (the trap functions,
the model class vtables listed by name, the draw routines) and `out\g61d.txt` / `g61j.txt` (instruction searches).

No code changes. This record continues T853's trace of stealth, so the renderer work can start from it.

## What T853 left

1:194 / 1:195 (`obj_set_stealth` / `obj_reset_stealth`) set or clear flag 4 on parts of the object's model. What the
renderer does with that flag was not traced. Four boss scripts call them: B_BB110, B_BB120, B_EX370 and B_LK120.

## What the game does

**Which parts the flag goes on.** For a skinned model (kn::ModelSKL, vtable +0x80 / +0x88: FUN_1401c2990 /
FUN_1401c2760), the flag goes on each part whose group matches the script's third argument; -1 means every part.
- A part is a 0x20-byte record in the model's header, and its group is bits 6..10 of the record's first word.
- In the model's second half (header +0xc), the group is bits 0..4 instead.
- FUN_1401a8990 then sets bit 1 of the model's +0x14 while any part has flag 4, and clears it when none does.

**The ordinary draws skip those parts.**
- FUN_1401d0320 (vtable +0x90, opaque and translucent calls) and FUN_1401d13b0 (vtable +0x98) both leave out every
  part with flag 4.
- So a stealthed part is never drawn the normal way.

**A third draw shows them.**
- FUN_1401a61e0, after the opaque call, calls vtable +0xa0 when the model's +0x14 bit 1 is set. For a skinned model,
  that is FUN_1401d1730.
- FUN_1401d1730 draws only the parts with flag 4, each with draw command 0x342. Before them, it sets two things:
  - colour constants from the draw context's bytes +0x31..+0x33, with alpha 0x80;
  - command 0x341's two vectors, built from screen-size reciprocals (DAT_140623a80 and DAT_140623a4c over the values
    at DAT_140716608 / 60c, less DAT_1405b2c08's share).
- Screen-space vectors like these read the frame behind the model. So the stealthed parts are drawn as a tinted see-
  through shape rather than as their textures.
- [I] The colour bytes are taken to be the object's stealth colour (`obj_set_stealth_color`, +0x7e9..+0x7eb), which
  the enemy crate already keeps. The copy from the object into the draw context was not traced.

## Not traced

- Which pixel shader command 0x342 selects, and so the exact colour and offset math.
- Where the colour bytes come from (above).
- The same slots on kn::ModelMulti (+0x80 / +0x88: FUN_1401c3670 / FUN_1401c34a0, +0xa0 FUN_1401c3080) and on the
  map and object models (kn::Model, kn::ModelBG), which may differ.

## Checks

| Check | Result |
| --- | --- |
| Code change | NOT RUN (none) |
| Compared with the installed game | NOT RUN |

## Verdict

PASS for the trace: a stealthed part is taken out of the model's normal draws and drawn only by the model's +0xa0
draw, tinted, over the frame behind it. Building it is still open.

## Next task

In the renderer: keep a per-part stealth mask on enemy models, leave those parts out of the normal draw, and draw them
in a refraction-like pass with the stealth colour. First, find command 0x342's pixel shader.
