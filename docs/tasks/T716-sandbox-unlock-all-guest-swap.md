# T716 — The sandbox starts with everything unlocked and each world's guest to swap in

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba (through the project coordinator): all abilities for the Drive forms, Donald,
Goofy, the party members, items and weapons should be unlocked, and in each world the player should be able to
switch party members when that member is in the world. Reading taken: a test setup (the sandbox the launcher
starts, plus a debug menu row), not a change to the story's progression. Gate: none advanced; this is a
development aid. Prerequisites: the 1.0 sandbox (T381), the field Party change (T702), the camp's Party page
(T325). Build identity: local `main` after `d2b159f9`. Source: the selected Steam KH2FM build, validated by each
run; the install was only read.

Evidence, private and outside the checkout: a one-off example (removed) that opened the sandbox's areas and
printed each area's memt member objects and ARD op 0x0f presets, and one room run (log
`%USERPROFILE%\kh2-unlock-out\he05.jsonl`).

## What the tables say

- memt's member type 3 is a world's guest: Beast (bb), Auron (he), Aladdin (al), Mulan (mu), Simba (lk), Jack
  Skellington (nm), Jack Sparrow (ca), Tron (tr) and Riku (eh). Every other world's type 3 is the default row's
  object (Riku's), which no preset there brings in.
- At the story's end (the sandbox's programs) the op 0x0f presets put the guest in the row in some areas (preset
  `00 03 02 01`, e.g. bb02, he14, al03, mu02, nm01, ca03, tr01, eh18) and take them out again in others (preset
  `00 01 02 12`, e.g. he03, bb09, nm02, ca04). Pride Lands has no op 0x0f at all. So in the sandbox the guest was
  in reserve only after passing an area of the first kind, and gone again after one of the second.

## Change

- `sandbox::offer_guest`: in a guest world, a row with no guest, an empty reserve slot and a member beside Sora
  takes the guest (type 3) in slot 3. `chest::sync_holdings` applies it each sandbox tick before
  `keep_reserve`, so the camp's Party page and the field's Party list (T702) can swap the guest in anywhere in
  their world. Rows that hold the guest already, also locked (bit 7), stay as they are.
- `unlock_all::grant` (new): every Drive form owned, given its starting abilities when its record has none and
  raised to its top level through `Forms::add_exp` (the form's and Sora's growth move up as the game moves
  them); Sora's slots get the development inventory plus every bonus level's abilities
  (`ability_inventory::load_full`), and his AP covers them; Donald, Goofy and the reserve get every ability their
  plrp templates, lvup rows and bonus levels hold (`ability_inventory::member_full`, 48 slots) with the AP bonus
  to equip them; the stock is raised (never lowered) to 99 of every named consumable, boost and material, one of
  every weapon, four of every armor and accessory, one of each summon charm, and each spell at its third tier.
  Key items stay out. Abilities go in unequipped. It only adds, so it runs again harmlessly.
- The sandbox runs the grant once on each room's first field tick (`unlock_all::sandbox_start`), after the
  hand-off save is applied; a guest made from the save as a reserve (`make_reserve`) gets it too.
- F3 > Sora > "Unlock everything" runs the same grant in any room.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy -p main --locked -- -D warnings`, release build | PASS |
| `sandbox::tests::a_guest_world_keeps_its_guest_in_reserve` | PASS |
| Sandbox room he05 (`--sandbox --frames 900`, `KH2RW_PARTY_CHANGE_TOUR=1`): tick 1 logs the grant (30 form levels, 156 stock entries, 31 party abilities, 1 more for Sora) and the row `[0,1,2,3]` with Auron (character 5) in reserve before the tour's own row step; Donald's KO swaps Auron in, then Goofy is swapped for Donald from the Party list | PASS |
| The other eight guest worlds in play, an area whose preset strips the guest, Pride Lands' Simba swap | NOT RUN |
| The world map's camp before the first room (it shows the hand-off save, so the grant appears there only after a room has run) | NOT RUN, open |
| Full unit suite | NOT RUN by the owner's rule (two tests only) |

Verdict: PASS for the grant and the Olympus swap. Uncertainty: which areas' presets the original keeps for a
finished save was not compared with a real save; the guest list is read from this build's memt. Next: grant on
the world map's camp too, if burba wants the map's menu to show it before the first room.
