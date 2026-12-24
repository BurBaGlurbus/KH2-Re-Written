# T571 — Sounds at their source for party members, enemies and victims; the motion-sound same-id guard

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba in the project thread ("work through more issues on the github"),
briefed by the coordinator. Issue #182. Gate: development of the test room's sound; no final gate is inferred.
Prerequisites: T472, T522 (placed sounds, spot sounds, reverb), T570. Build identity: local `main` after
`a28dd789`, package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255), validated each run; the
install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111\`
`sound-guard-placement-spec.md` and `sound\out` (plain Ghidra 12.1.4 headless, read-only project copy e4, no MCP).
Run: `%USERPROFILE%\kh2-issues-out\issues-pass-20261111\snd1` (party-hit tour).

## What the executable does

- **Motion sounds (trigger 8, FUN_1403c8280):** each object's motion controller (obj+0x158) keeps eight (request,
  id) slots at +0x16c. A trigger-8 id (p0 × 1000 + p1, before the 500xxx bank swap) still live in one of the
  object's slots is skipped; the playing sound is neither stopped nor restarted. A new sound takes the last empty
  slot; with all eight busy it plays unrecorded. The refresh at the end of the object's update (FUN_1403c73c0) frees
  a slot whose request ended, so a finished sound blocks its id one more frame; a motion change or loop wrap frees
  nothing. The gate (+0x6c8 bit 0) is set in STDOBJ's init, so every object class runs it.
- **Where sounds play:** trigger 8, footsteps and voices at the object's origin (obj+0x670); every class's voice
  slot ends in the object's voice player, party members' battle voices included. A hit sound plays at the struck
  target, except 500xxx ids from a weapon or party-class attacker, which play at the weapon. `obj_play_se` (1:318)
  plays at the object.
- **Victim sounds (FUN_140410d60)** are reached only from enemy-type classes: Sora, party members and Mickey have
  none.

## Changes

- `test_room::motion_sound`: `MotionSoundSlots` (admit / refresh) with unit tests. Sora's trigger-8 sounds and each
  gallery enemy's go through their own slots (`Game::motion_sounds`); `play_sounds` refreshes them after this
  tick's requests started (all free when there is no audio output).
- Gallery enemies' trigger-8 sounds and `obj_play_se` now play at the object (`sound_at`), not centred.
- Party members: voices (`say`, motion voices) and the blows they take go to `MemberRt::sounds_out` and play at the
  member; a member's blow on the room's enemy plays at the enemy (500xxx at the member, [I] for its weapon).
  `party_room::receive` lost its now-unused sound queue.
- Victim sounds play at the victim (the gallery actor, or the room's enemy); Sora's victim sound is gone.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS |
| `motion_sound` unit tests (live id skipped, one more frame after it ends, last empty slot, overflow unrecorded) | PASS |
| Party-hit tour (`snd1`, arena 07) | PASS: 73 `party_voice`, 46 `party_hit` and 46 `victim_hit` requests logged with a place; 12 `party_hit` from spell volumes (`land_volume`) still centred |
| Gallery enemy motion and script sounds placed in a run | NOT RUN (code path only) |
| Listening against the installed game | NOT RUN |

## Uncertainty and what is not built

- The mixer keys a request by its sound id, so "live" means some request with that id plays; the exe's slots hold
  their own request handles. Owner-tagged keys would be needed for a strict match.
- Placed voices are not followed while they play, and a stopped owner's slot sounds are not muted.
- 500xxx hit sounds play at the member's origin, not its weapon; Sora's Keyblade hits (500xxx) still play at the
  enemy; `play_se`'s bank swap ignores the class rule; spell-volume hits (`land_volume`) are still centred.
- The p3 bank gate of enemy trigger 8 is not applied.

## Verdict

PASS for the change: the guard is in for Sora and gallery enemies, and party, enemy-script and victim sounds play
at their source; no listening check.

## Next

Owner-tagged mixer keys so guarded voices can be followed and muted; weapon positions for 500xxx sounds.
