# T868 — Gummi flight: how the prizes are drawn (an effect of `60gb_effect.bar`), traced; not built (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T868 |
| **Gate** | G-GUMMI, no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25, round 32) |
| **Prerequisites** | T866 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261126b` (no code change) |

Private evidence (outside the checkout), in `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t174\out\`:
- `r32ab` (who reads the prize list);
- `r32ac` (FUN_14020dea0, FUN_14020ddf0, FUN_14020d3d0);
- `r32ad` (FUN_1401f00a0, FUN_1402c6b30, FUN_1402bebe0);
- `r32ae`–`r32aj` (the effect container and its loader);
- T865's `r31b`.

## What the original does

- **The pool and its two draw groups.** FUN_14020dea0 sets the prize pool up. It holds 0x110 entries, so T866's [I] of 272 holds. It also starts two effects of id 0x28 (40) from the container DAT_140aea388 (FUN_1402c6b30): DAT_140af7370 and DAT_140af7378. It registers FUN_14020d760 as the pool's frame.
- **The prize records.** After running the prizes, FUN_14020d760 writes one 16-byte record per live prize, sorted by depth, at most 256:
  - the place;
  - the kind (+0x95);
  - the alpha (+0x97);
  - the tint (+0x96);
  - +0x98.
  
  It hands the records to the first group as its instances (FUN_1402bebe0), shown or hidden by whether there are any.
- **The homing trails.** Homing prizes (state 3) draw their four-place trail into a second list (DAT_140af7388, 0x800 bytes) for the other group.
- **The container.** It is BAR type 0x12 (PAX) entry 0 of `60gb_effect.bar`. FUN_1401f00b0 loads that archive; FUN_1401f0180 takes its three PAX entries into DAT_140aea388 / 3e8 / 3b8.

## Findings

- The prizes are drawn by the same kind of effect the field plays (a PAX element), instanced at each prize's place. The field's effect reader (`data::object_effect::read_pax`) is the one to try on it.
- The flight is its own app and has none of the field's effect systems. Drawing the prizes (and the ship-hit effect) starts with wiring the effect host into the flight.
- Instanced drawing — one element at many given places, as FUN_1402bebe0 does — is not something the field host does today.

## Checks

| Check | Result |
| --- | --- |
| Reading | PASS |
| `60gb_effect.bar` read by the rewrite's PAX reader | NOT RUN |
| Prizes drawn | NOT RUN (not built) |

## Uncertainty

- [I] The archive's folder is not traced (only its name).
- [U] FUN_1402bebe0's instance record layout beyond the fields named above (+0x98), and what the second group draws from the trails.

## Verdict

PASS as a trace. Drawing remains.

## Next

#142:
- read `60gb_effect.bar`'s PAX with the field reader;
- add the effect host to the flight;
- draw effect 40 per prize (place, tint, alpha);
- then the ship-hit effect.
