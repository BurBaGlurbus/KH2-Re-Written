# T610 — Sound owners: the members' own motion sounds, each Keyblade's bank, the voice priority, the "stopped" terms

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-12, briefed by the coordinator for burba's issue pass. Issue #182 (the list T592 left open).
Gate: development of the test room's sound; no final gate is inferred. Prerequisites: T472, T522, T571, T592. Build
identity: detached worktree from local `main` `b50a00fb`, package 0.1.2. Source: the selected Steam KH2FM build
(Steam build 15194255), validated at each run; the install was only read. Plain Ghidra 12.1.4 headless on T592's
read-only project copy (`ghidra-kh2-t592`), no MCP.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t610\`
(`t610-sound-notes.md`, runner `gh.cmd`, decompiles `out\dc1`..`out\dc4`, references `out\refs1.txt`..`refs3.txt`,
`out\fo_120.txt`, logs `logs\`). Runs and check logs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t610\`
(`phit2` party-hit tour, `gear1` gear tour (quick), `ecb1` enemy combat tour, each with its `.jsonl`, `.err`,
`.out`; `phit1` is an empty failed start (the flag was not passed); `fmt.txt`, `clippy.txt`, `test.txt`,
`build-release.txt`, `run-tour.ps1`).

## What the executable does

- **Voice priority** (FUN_1403cdb60, FUN_1403d69b0 / FUN_1403d5180, FUN_1403dad90, FUN_1403ce580): every battle
  line of Sora (SORA, PLAYER) and of a party member (FRIEND, PARTY) is picked from its 00battle `vtbl` row, and the
  pick also returns the row's priority (byte 2). The line is then asked of the speaker's own YS::VOICE, which takes
  it only when nothing waits or plays, or when its priority is at least the one held. Its update (FUN_1403ce260)
  stops the line playing and starts the new one at the speaker. This is the rule the gallery enemies already
  followed (T472).
- **Motion trigger 8 of the members**: the same FUN_14040dd70 case 8 and FUN_1403c8280 as for every object (T592):
  the member's body motion through the member's slots, its weapon object's motion through the weapon's slots
  (FUN_1403c8cd0 starts the owner's motion on the weapon's controller, so both fade at a motion start). The bank
  gate (more than three parameters, p3 set) compares p0 with the trigger's own object's bank. A member is PARTY
  class and its weapon WEAPON class, so a 500xxx id plays at the weapon in the weapon's bank (FUN_1403dadf0).
- **Object update** (FUN_1403bfd30): a hidden object (+0x120 & 0x10080000) is not updated; a stopped one
  (FUN_1403baad0) runs only the slot refresh, so its triggers do not fire. A weapon put away only sets +0x124 bit 8.
- **Each Keyblade's bank**: a Keyblade is its own WEAPON object with its archive's sound bank (obj+0xbb0): the
  gear tour read 500 for the Kingdom Key and 501 and 502 for the first two others.
- **The two other "stopped" terms**: obj+0x120 bit 10 is set only by the minigame manager's object pool
  (DAT_142b59840, objects with +0x6c8 bit 27) when it parks a removed object, and cleared when it reuses one.
  FUN_14038ee40 is true while the world map's event player (DAT_140bf2ac8) shows a character scene
  (worldmap::ObjWidget in one of its four slots), the system `world_map::widgets` already ports.

## Changes

- `test_room::voice_slot` (new): Sora's and each member's YS::VOICE (`Game::party_voices`, the gallery's
  `VoiceSlot`): `request` (logged as `voice_request` with the priority and whether it was taken) and `update`.
  Sora's frame-trigger 14 lines, his death line, his spell lines and the members' lines go through it; Sora's
  hand-made "the death line wins" rule is gone (the priorities decide it).
- `drive_room::Voices::pick_line`: the pick with the row's priority.
- `test_room::member_sound` (new): the members' body and weapon trigger 8, scanned like their trigger 1, with the
  bank gate; played through `Owner::Member` and the new `Owner::MemberWeapon` slots (`party_motion_se`,
  `party_weapon_se`), placed and followed; a new member motion fades both. MotionData keeps the weapon clip's
  trigger 8 (`weapon_sounds`); the member's body bank is read and registered (none in this install's Donald and
  Goofy).
- Keyblade banks: a kit reads each Keyblade's own bank (`Kit::weapon_banks`, registered by `play_sounds`); the
  weapon clip's bank gate uses it; `Game::keyblade_banks` swaps with the kit, so swings, Keyblade hits and the wall
  clank (`wall_hit`, now through `object_sound`) play the equipped Keyblade's sounds. Sora's own trigger-8 500xxx ids play at his Keyblade (PARTY rule).
- `motion_sound::stopped` / `StopTerms`: FUN_1403baad0 with all four terms; the room's owners use it, with the
  bit-10 and world-map-scene terms clear (no owner is a minigame pool object; the world map's scenes do not run
  with the field).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` (`fmt.txt`, `clippy.txt`) | PASS |
| `cargo test --locked` (`test.txt`) | PASS (every binary, the `frame_limit` wall-clock test included) |
| `cargo build --locked --release -p main` (`build-release.txt`) | PASS (the runs used this build; the wall-clank change came after it and is covered by clippy and tests only) |
| Unit tests: the bank gate, the vtbl priority and the death-line order, the four "stopped" terms | PASS |
| Party-hit tour `phit2` (arena 07) | PASS: 86 member motion sounds (84 weapon, 2 body), all owned, all in banks 535 / 560 and resolved, played at the weapon (not the member's feet), 84 logged moving with their weapon; 107 member voice requests with priorities 1, 2 and 4, 3 refused by a higher held line, 104 played (84 member-owned requests, voices and the 2 body sounds, logged moving with their member); 40 slot fades at motion starts |
| Gear tour (quick) `gear1` | PASS: the kit's Keyblade banks 501, 502, then 500 for the Kingdom Key; one swing each: 501043, 502035, 500035, all resolved |
| Enemy combat tour `ecb1` | PASS: 14 Sora voice requests (priorities 1 and 3), all taken and played; 12 swings, 17 Keyblade hits |
| A Sora line refused by priority in a run | NOT RUN (none collided in `ecb1`; the unit test covers it) |
| Hits and the wall clank with a non-Kingdom-Key Keyblade in a run | NOT RUN (the gear tour has no enemy; same code path as the swing) |
| Listening against the installed game | NOT RUN |

## Uncertainty and what is not built

- [U] A vtbl sound index of -3 (the partner's name line: the partner object at obj+0xbf8 and story flags 0x184c /
  0x180c / 0x182e) is still skipped like any negative index; obj+0xbf8 is not identified.
- [I] The member's weapon is placed at the rewrite's hand matrix (as T592). Whether anything sets +0x120's hidden
  bits on a put-away weapon was not searched beyond its own update.
- [U] Sora's body clip's bank gate still compares with 500; the exe compares with Sora's own bank record, and his
  archive carries no se/obj bank.
- Slot-1 Keyblade (a form's) motion trigger 8 is still not played (as before); the reverb is still a stand-in.

## Verdict

PASS for the change: the members' own motion sounds play at them and their weapons with the weapons' banks, each
Keyblade uses its own bank, Sora's and the members' lines keep the voice priority, and FUN_1403baad0 is modelled with
all four terms; no listening check.

## Next

#182: the partner (-3) voice lines; slot-1 Keyblade trigger 8; the reverb; an ear check in arena 07.
