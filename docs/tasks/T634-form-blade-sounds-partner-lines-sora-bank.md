# T634 — Sound owners: the form's second Keyblade's sounds, the partner's name lines, Sora's bank record

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #182 (the list T610 left open).
Gate: development of the test room's sound; no final gate is inferred. Prerequisites: T522, T592, T610. Build
identity: detached worktree from local `main` `d3937e2d`, package 0.1.2. Source: the selected Steam KH2FM build
(Steam build 15194255), validated at each run; the install was only read. Plain Ghidra 12.1.4 headless on T592's
read-only project copy (`ghidra-kh2-t592`), no MCP.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t634\`
(`t634-sound-notes.md`, runner `gh.cmd`, scripts `scripts\FindOps.java`, `scripts\SymAt.java`, decompiles
`out\dc1`..`out\dc10`, references `out\refs1.txt`..`refs6.txt`, `out\fo1.txt` (every `+0xbb0]`, `+0xbf8]`,
`+0xbb4]` instruction), `gate_census.py` (trigger-8 census of private mset copies), logs `logs\`). Runs and check
logs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t634\` (`drv1` drive tour, `phit1`..`phit3` party-hit tours, each with its `.jsonl`, `.err`, `.out`,
`.args.txt`; `fmt.txt`, `clippy.txt`, `test.txt`,
`build-release.txt`, `checks.ps1`, `run-tour.ps1`).

## What the executable does

- **The partner (-3) sound** (FUN_1403cdb60 with FUN_1403d69b0 / FUN_1403d5180): the partner is the object of the
  speaker's target struct (obj+0xbf8: handle, collision index, a second handle, kind at +0xc04; cleared by
  FUN_1403bda50, made in the battle-object constructor FUN_1403d2da0) when it is in the field and not the speaker,
  its character the objentry's +0x4c (FUN_1403b5b20: 1 Sora in every form, 2 Donald, 3 Goofy, 4..15 the world
  partners, 5 Auron, 15 Ping; enemies 1000 and up). Rejected for the speaker itself, for character 5 on either
  side while none of story flags 0x184c / 0x180c / 0x182e is set, and outside 1..15; 1..3 give sound 0..2, 4..14
  sound 3, 15 sound 4. A rejected -3 is skipped without drawing against its weight. In this install's `vtbl` every
  character's line 3 starts with (-3, weight 100), and Sora's line 22 too.
- **What fills the target struct**: a member's item use (FUN_1401b7d90) and spell act (FUN_1401b7e50) put their
  target object there (FUN_1403bee60); the member AI's search (FUN_1401b8070) an enemy. Sora's command
  (FUN_1403d6fc0) copies the command's target struct there, and a limit's start fills an empty one with the
  nearest target shape (FUN_1403c5170 -> FUN_1403aa560 -> FUN_1403be4b0). A Drive form's swap moves every battle
  object's struct from the old Sora to the new one (FUN_1403bd2e0).
- **Sora's bank record**: obj+0xbb0 is made only by the standard-object constructor FUN_1403da940: a handle to
  FUN_14039da60(obj+0x928), the resource entry whose data is the object's archive (+0x58), record at +0x68 (its
  +2 is the bank the sound system registered, FUN_14039e900 -> FUN_1401dcef0); without an archive the handle is
  null and the gate compares with -1. The other writers (FUN_1403f8010 / FUN_1403f8170) are the prize class's.
  Sora's archive registers no bank, so his gated triggers never pass. A census of the private mset copies found no
  gated trigger 8 at all in Sora's body sets (base, Valor, Wisdom, Limit, Master, Final, the KH1 outfit) nor in the
  Keyblade sets (W_EX010 and the forms' left and right ones). The obj+0x6c8 bit 0 gate is set by the same
  constructor on every standard object.
- **The second Keyblade**: a WEAPON object linked to Sora's controller like slot 0's (T592: FUN_1403ef750 ->
  FUN_1403c8e90; FUN_1403c8cd0 starts the owner's motion slot on every linked controller). The forms' second
  Keyblade sets carry trigger 8 (Valor's left 11, Master's left 10, Final's left 15 in the census).
- **Reverb**: the per-room level and preset were traced in T522; what is left is XAudio2's own reverb algorithm,
  which is in the system library, not the game. Not attempted.

## Changes

- `test_room::form_blade_sound` (new): slot 1's Keyblade's weapon-motion trigger 8 plays at that Keyblade
  (slot 1's hand matrix) through `Owner::Keyblade(1)`'s slots, a weapon-bank id in that Keyblade's own bank
  (`Game::keyblade_banks[1]`), logged with cause `swing2`; a Sora motion start fades those slots too.
  `ClipPoses::sounds2` keeps them, gated by the second Keyblade's bank (`KitInputs::weapon2_bank`).
- `test_room::voice_partner` (new): FUN_1403cdb60's -3 case (`sound`), the member's target struct as its act sets it
  (`aim_member`: the Cure's or item's party slot while that act runs, otherwise 0: the member's targeting,
  FUN_1401b8910, clears the struct or holds an enemy there), and the story flags from the area's progress
  (`story_flags`, a system beside `chest::sync_holdings`). `Voices` carries `partner` and `story`; `pick_line`
  resolves -3 through them. Sora's partner stays 0 [I: in the room his commands aim at enemies or himself], so his
  -3 lines are still skipped. `party_cast` logs `voice_partner`; a change is logged as `voice_partner`.
- Sora's clip gate comment states the traced rule; behaviour unchanged (no gated trigger in his sets).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (`fmt.txt`, `clippy.txt`) | PASS |
| `cargo test --locked` (`test.txt`) | PASS (every binary) |
| `cargo build --locked --release -p main` (`build-release.txt`) | PASS |
| Unit tests: the -3 rule by character, Auron and the story flags, a `vtbl` row naming the partner or falling through to its unweighted sounds | PASS |
| Drive tour `drv1` (hb08, `area-hb08-01.json`, `--enemy-combat-tour`, `KH2RW_AREA_ENEMIES=1`, `KH2RW_PARTY_COMBAT=1`, `KH2RW_TOUR_DRIVE=1,4,5`, `KH2RW_TOUR_DRIVE_FILL=1`, `--frames 3600`; first build, the form-Keyblade code unchanged since) | PASS: Valor 200-1128, Master 1463-2391, Final 2615-3543, each reverted from the deck (`drive_tour_done`); kit banks [500, 500] in each form, [500, none] after; second-Keyblade sounds `swing2` at `Keyblade(1)`: Valor 14 (500048 ×10, 500044, 500049, 500052), Master 18, Final 24, all resolved, 56 logged following that Keyblade; slot-0 swings 16 / 18 / 24 as before. Exit code 1 is the frame limit (no panic). |
| Party-hit tour `phit3` (arena 07; `phit1`, `phit2` were the earlier builds) | PASS: Donald's Cure on Goofy (1461, `voice_partner` 3) said Donald's sound 2 (Goofy's name); the members' AI item uses named the receiver (Donald to Goofy at 2604, Goofy to Donald at 2769 and 3028), each partner back to 0 when the act ended; all four lines played, resolved. 107 voice requests (3 refused by priority), 104 played, none unresolved; 86 member motion sounds as in T610 |
| `phit2` before the last fix | Showed the act's target kept after the act (the earlier "kept between acts" rule); the `voice_partner` log in `phit3` showed those were item uses, and the rule was changed to the act's lifetime |
| Sora's -3 lines in a run | NOT RUN (always skipped in the room; unit tests only) |
| Auron as a member with and without the story flags in a run | NOT RUN (unit test only) |
| Listening against the installed game | NOT RUN |

## Uncertainty and what is not built

- [I] Sora's target struct is taken as never holding a party character in the room: his item use targets himself
  and his attacks and spells aim at enemies; the command menu's choice of a member as an item's target is not
  built.
- [I] A member's struct outside a Cure or item act is taken as never naming a party character: FUN_1401b8910
  clears it or fills it with an enemy; exactly when it takes the struct back after an act was not traced.
- [U] The other users of `clip_for` (enemies, townspeople) still compare gated triggers with 500, not with their
  own records.
- The XAudio2 reverb itself; listening against the installed game.

## Verdict

PASS for the change: the second Keyblade of Valor, Master and Final plays its own motion's sounds at itself in its
own bank; a member's partner line names the member or Sora it heals or gives an item to, under the exe's rule;
Sora's bank check is traced (his own record, which never matches) and no data of his depends on it. The reverb is
left (its settings were traced in T522; the algorithm is XAudio2's); no ear check.

## Next

#182: the reverb algorithm (if ever wanted, a measured impulse response rather than the exe); an ear check in
arena 07 and in a form.
