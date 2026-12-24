# T592 — Sounds an object owns: weapon-bank sounds at the weapon, sounds that follow their object, per-request keys

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba through the project's coordinator (issue #182, the items T571 left
open). Gate: development of the test room's sound; no final gate is inferred. Prerequisites: T472, T522, T571.
Build identity: detached worktree at local `main` `d2f08288` plus this change, package 0.1.2. Source: the selected
Steam KH2FM build (Steam build 15194255), validated at each run; the install was only read. Plain Ghidra 12.1.4
headless on a private read-only project copy (no Ghidra MCP).

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111b\t592\`
(`t592-sound-owner-notes.md`, runner `gh.cmd`, `out\refs1.txt`, `out\refs2.txt`, `out\dc1`..`out\dc4`,
`out\fo_6a0.txt`, `out\fo_16c.txt`), on top of `research\issues-pass-20261111\sound-guard-placement-spec.md`.
Runs and check logs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261111b\t592\` (`snd2`, `snd3` party-hit tours;
`ecb1`, `ecb2` enemy combat tours; each with its `.jsonl`, `.err`; `fmt*.txt`, `clippy*.txt`, `test.txt`).

## What the executable does

- **Weapon-bank sounds** (FUN_1403dadf0): an id in 500000..500999 asked by a WEAPON object (+0x6c8 bit 6, set
  by the weapon constructor FUN_1403ef750) or a PARTY-class object (bit 2, FUN_1403d5840; then its slot-0 weapon
  at obj+0xd60) takes that weapon's bank thousand and plays at FUN_1403b5b40(weapon). The weapon is attached to
  its owner's hand bone (FUN_1403d9fe0, obj+0x6a0), so that is its world matrix's translation (obj+0x70). Other
  ids, other classes, or a party object with no weapon play as asked at the caller's point (a hit: the target).
- **A motion start fades the slots** (correcting T571): FUN_1403c8a40 runs FUN_1403c7300 before the new motion's
  start-frame triggers, which fades every slot request over 10 units (FUN_1401de500) and clears the slots.
  FUN_1403c8cd0 starts the same motion on every linked controller (FUN_1403c8e90 links the weapon's to its
  owner's), so Sora's motion start also clears his Keyblade's slots. A loop wrap clears nothing. The object's
  release or hiding (FUN_1403dabe0, FUN_1403da6c0, FUN_1403b4700) runs FUN_1403c7300 too.
- **Following** (FUN_1403c73c0, each update): a live slot request moves to the object (FUN_1401deee0), or is
  muted while the object is stopped (FUN_1403baad0, FUN_1401df020). A voice line (FUN_1403ce260) moves to its
  speaker while the speaker is in the object list and not hidden (FUN_1403ba720); otherwise the link is dropped
  and the line plays on. Voices are never muted. Deleting the object stops its line (FUN_1403da540 ->
  FUN_1403cd8e0, fade 0).
- Each request has its own handle (FUN_1401de150); the slots and the voice keep handles, not ids.

## Changes

- `test_room::motion_sound`: owned mixer keys (`OWNED_KEY` + counter), `Owner`, `Link` (slot or voice), `Seen`,
  `step` (move, mute, unlink, fade, stop), slots that hold (key, id) pairs and `clear` (FUN_1403c7300).
- `play_sounds`: owned requests start under their own key; each tick the playing ones follow their owner (Sora,
  his Keyblade slots, a member, a gallery actor, the room's enemy) or are muted, let go, faded or stopped. Slot
  fades are logged (`slot_sound_fade`), as are the first move of a request (`sound_moved`) and an owner leaving
  (`sound_owner_left`).
- Trigger 8 through per-object slots and followed: Sora's own motion, his Keyblade's (the swing, now guarded on
  the Keyblade's own slots and played at the Keyblade), each gallery actor's, the room enemy's. A new motion
  fades the last one's slot sounds first.
- Voices followed: Sora's motion and spell voices, members' voices, the gallery actors' voice slots
  (`VoiceSlot` now keeps its line's key). A deleted gallery actor's slot sounds fade and its line stops
  (`Game::forget_actor`, from the gallery's removal). Its stop requests mute its slot sounds; so does the summon
  appearing, for non-party, non-weapon objects.
- Weapon-bank hit sounds at the weapon with its bank (`object_sound`, `SoundWeapon`): Sora's hits on the room's
  enemy and on gallery enemies at the Keyblade slot that owns the window (his own windows: slot 0), members'
  melee and spell volumes (the 12 that were centred) at their weapon, limits at the owner's weapon, the wall
  clank at the Keyblade. Members' weapon banks (W_EX020 535, W_EX030 560 in this install) are read from the
  weapon archive and registered, so their 500xxx ids become 535xxx / 560xxx. Enemy hits on Sora in the gallery
  now play at Sora (they were centred).
- `enemy` crate: `obj_play_se` follows the class rule (weapon or party object only; `class_flag::WEAPON`,
  `PARTY_OBJECT`) instead of swapping for any object with a bank.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (`fmt4.txt`, `clippy4.txt`) | PASS |
| `cargo test --locked` (`test.txt`) | PASS (the `frame_limit` wall-clock test passed too) |
| `cargo build --locked --release -p main` (`build-release4.txt`) | PASS |
| Unit tests: slots by key (two owners of one id), overflow, `clear`, key wrap, `step` rules, voice slot keys, `object_sound`, `sound_weapon` / `swap_bank` | PASS |
| Party-hit tour `snd3` (arena 07) | PASS: 103 member voice lines owned by `Member(0/1)`, 88 logged moving with their member; 88/88 `party_hit` placed (T571's run had 12 of 58 centred), ids 535000 ×54, 560000 ×22, 560009 ×12, all found in the weapon banks |
| Enemy combat tour `ecb2` | PASS: 12 swings owned by `Keyblade(0)` and followed; 6 gallery trigger-8 sounds owned by their actor and followed; 16/16 Keyblade hits at the Keyblade (heights 47–208) rather than the victim's origin; 13 slot fades at motion starts (11 swings, 2 enemy sounds) |
| Mute while stopped, a deleted actor's fade and stop, the summon-appearing mute | NOT RUN (code path and unit tests only) |
| Gallery voice lines placed and followed in a run | NOT RUN (no enemy line was asked in `ecb2`) |
| Listening against the installed game | NOT RUN |

## Uncertainty and what is not built

- [I] The fade units: 10 is taken as 1/24 s at the rewrite's 0x78 = 0.5 s.
- [I] A new (start, action) pair of Sora's is taken as one FUN_1403c8cd0 start; a gallery actor's new motion
  serial likewise.
- [I] The weapon's place is the rewrite's hand matrix for the slot (the matrix the weapon is drawn with).
- [I] The owner of Sora's spell volumes and of a summon's is taken as not of the PARTY or WEAPON class (a 500xxx
  id would play at the target); a member's spell is taken as owned by the member. Not checked in data.
- [U] FUN_1403baad0's +0x120 bit 10 and FUN_14038ee40 terms are not modelled; Sora and members are never muted.
- Members' trigger-8 sounds are still not played; Sora's and members' voice players do not keep the VOICE
  priority rules (only the gallery's slots do); Keyblades other than the Kingdom Key keep bank 500.
- The exact XAudio2 reverb is not reproduced.

## Verdict

PASS for the change: weapon-bank sounds play at the weapon with its bank, owned sounds follow their object under
their own keys, motion starts fade the slots, and the guard is per request; no listening check.

## Next

Members' own trigger-8 sounds through their slots; each Keyblade's own bank; the VOICE priority for Sora and the
members; an ear check in arena 07 and Twilight Town.
