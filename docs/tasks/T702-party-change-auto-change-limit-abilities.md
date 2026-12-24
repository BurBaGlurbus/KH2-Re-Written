# T702 — Party AI from the decomp review: the field party change, Auto Change, each member's limit ability, Sora's call

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, requested by burba through the project's coordinator ("improve Donald and Goofy's party AI toward 1:1 with KH2FM Steam PC, using the zcroker PS2 decomp as a reading reference only"). Brief: T702 of the private `decomp-guided-20261114/BRIEFS.md` (Donald/Goofy Limits, item-use rules and camp settings; guides kn::Friend, kn::FriendPersonality, YS::FRIEND, YS::PARTY, YS::LIMIT, ACTION_FRIEND_FLY*).

Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T186, T203, T207, T215, T221, T429, T574. Build identity: local `main` at `c5814988` plus this change, package 0.1.2, Rust 1.99.0 Windows MSVC, built in a private export of HEAD with my files (other threads' uncommitted edits in the shared folder left out).

Source: the selected Steam KH2FM build, validated at each run; the install was only read. Plain Ghidra 12.1.4 headless on a read-only project copy (no Ghidra MCP).

Private evidence (outside the checkout): `research\decomp-guided-20261114\t702\` (runner `gh.cmd`, decompiles
`out\d1`..`out\d6`, `out\refs1.txt`, `out\data1.txt`) and the runs under `%USERPROFILE%\kh2-t702\runs\`. The
PS2 decomp (`research\ps2-decomp-zcroker`, clone 8a991a20) was read for names and control flow only; no code,
address or offset from it is in the repository.

## Survey

The decomp's party classes named what the PC exe's routines are, but most of what they cover already ran in
the room from earlier PC traces (T186/T201/T203/T207/T215/T221/T429/T574): the friend AI's records and
choice, spells and specials, the item entries (`kn::FriendPersonality::hpItem` is the HP item runner the
rewrite already follows as FUN_1401cc970), MP use and charge, KO and revive (YS::FRIEND `_OVR__dead` and the
revive in its pre_exec match FUN_1403c33d0 and the room's revive), the KO effect, and the five party limits.
YS::PARTY::use_mp / use_item and the MP Charge pause during a limit (FUN_1403d68b0: only an object with
+0x6c8 bit 7, Sora, whose update the limit scene replaces) were checked and already match.

The gaps the review found, all confirmed in the PC exe:

1. The second deck's Party list did nothing when an entry was picked (T203 left execute 73 unknown).
2. The KO party change of ability 130 (T574's open item) was not built.
3. A party limit's ability was tested on Sora only; the other limits' abilities counted as held.
4. Sora did not call the partner's name when a party limit starts.

## What the executable does

- YS::CHANGEIN (the decomp's `CHANGEIN::ThreadFinalizer` sits beside the routines below): FUN_1403e8f80 starts a
  task (FUN_1403e9020, ending in FUN_1403e9090) for a member, sets DAT_142a10504 bit 2 and the member's
  +0x120 bit 8. Its callers: FUN_1403c33d0 and FUN_1403c2a70 (a KO) and FUN_140405440 / FUN_140405870
  (execute 73).
- FUN_1403e8f30: no limit (FUN_1403d8ad0), the world row's slot 3 is not 0x12 (FUN_1403e3670), and DAT_142a10504
  is 0 (a summon sets it as well: FUN_1403de3d0 / FUN_1403de460 reference it).
- FUN_1403c3950 (the decomp's YS::FRIEND::can_limit path): counted in the field (FUN_1403ba720), +0x18c bit 14
  clear (a limit's motion), FUN_1403baad0 false, and no object holding it (+0x6a0). FUN_1403c38f0 adds the dead
  bit (+0x9b8 bit 2) and FUN_1403e37f0 (the row lock: slot 0, bit 7, or FUN_140400880's form/summon list; a
  member the row does not hold is not locked).
- A KO (FUN_1403c33d0): with the struck member's own block +0x10 bit 2 (ability 130), FUN_1403e8f30,
  FUN_1403c3950, the dead bit still clear and the row not locking it, the change starts; then the dead bit and
  the revive timer as before.
- Execute 73 (FUN_140405440 case 0x49): Sora plays motion 0x89 with blend 0 and an emptied queue
  (FUN_1403c86a0 / FUN_1403c8310), says the reserve's name (FUN_1403d7ec0: FUN_1403cdaa0 — the same pick as
  `voice_partner::sound` — then FUN_1403dad90 at priority 0), and the command's target member changes.
  The list (FUN_1403f3000) greys an entry unless FUN_1403e8f30 and FUN_1403c38f0 hold.
- The task (FUN_1403e90e0 mode 0): +0x9b8 bit 4 and an alpha fade 1 → 0 over 8 ticks (FUN_1403b7810,
  DAT_140623bac = 8.0), a wait until the object has left the list (FUN_1403bfb70), the reserve's object made
  and placed by FUN_1403c2fc0 (100 up, 200–300 from Sora when the line is blocked). FUN_1403e9090: the row
  swaps the leaver into slot 3 (FUN_1403e33f0) and the flag clears. The camp's swap is mode 1 (FUN_14036b400).
- The Limit list (FUN_1403e7b30 → FUN_1403e81a0): the row's ability (+0x2a, an item of kind 0x13) is tested on
  the first participant's own block (FUN_1403d5c70(p1) → FUN_1403d7470): Goofy's rows (p1 = 3) need Goofy's
  ability, Donald's need Donald's, Trinity's need Sora's.
- A limit's start (FUN_1403d8b40): when the row's first participant is not Sora, FUN_1403d7ec0(Sora, p1).

## Changes

- `test_room::party_change` (new): YS::CHANGEIN as above — `can_start` (FUN_1403e8f30), `member_free` /
  `member_ready` (FUN_1403c3950 / FUN_1403c38f0 with the row lock), the Party list's request (Sora's motion
  0x89 and call), the KO request, the 8-tick fade, the swap through the camp's `start_replace` /
  `finish_replace`, the row's slot-3 swap, and `sora_calls` (FUN_1403d7ec0).
- `MemberRt::knock_out` asks for the change when the member's own block holds ability 130
  (`abilities::bit::AUTO_CHANGE`).
- `second_deck`: executing a Party entry asks `party_change` for that member; the Party list greys an entry
  as FUN_1403f3000 does; the Limit list tests each row's ability on its first participant's own block
  (`Room::held_bits`, replacing `sora_bits`).
- `party_limit::start`: Sora calls the first participant by name when it is not him.
- Sora's kit loads motion 0x89 beside the summon's 0x8a.
- `KH2RW_PARTY_CHANGE_TOUR=1` (`party_change_tour`): an unattended check ([Tour setup]: the world's guest put in
  slot 3, item 0x1a2 put in Donald's record, Donald's HP set to 0; later Goofy changed from the Party list).

## Checks

All in the private export of HEAD `c5814988` plus this change only.

- PASS `cargo fmt --all --check`.
- PASS `cargo clippy --locked -p main -p player --all-targets -- -D warnings`.
- PASS `cargo test --locked -p player -p main` (375 + 320; new or changed: `party_change`'s fade and row,
  the Party list's change gates, a member's limit needing its own ability, the limit rows).
- PASS `cargo build --locked --release -p main --bin KH2RW`.
- PASS release room run `KH2RW_PARTY_CHANGE_TOUR=1` in Olympus (`area-he05-n.json`, `--frames 900`, private
  `runs\change2`, exit 0, 26 s): item 0x1a2 sets bit 130 through the room's ability build; Donald's KO (tick
  150) starts the change, Auron (character 5) stands in Donald's place at tick 248 and the row reads
  `[0,3,2,1]`; the HUD's gauge shows Auron (capture 03). The Party list reads Auron and Goofy usable; the
  change of Goofy (tick 600) brings Donald in at tick 703, row `[0,3,1,2]`. Sora's call (tick 601, line 1 of his
  bank, priority 0) was refused by his voice player, which held a higher-priority line at that moment.
- PASS release `--party-limit-tour` (private `runs\limit1`, exit 0, 105 s): the list holds all five limits with
  the tour's abilities; each starts and ends with 0 faults and no missing trap; Sora names Goofy (line 2) at
  Whirli-Goof and Knocksmash, Donald (line 1) at Comet and Duck Flare, and no one at Trinity Limit.
- PASS release `--party-hit-tour` (private `runs\hit1`, exit 0, 162 s): the KO, revive, Cure and supports cases as
  in T574 (Donald 3600 then revived with 4 HP; Goofy 2700; Hyper Healing 2700, 339 ticks, 9 HP); no change starts
  without Auto Change and a reserve.
- First room run (`runs\change1`) FAILED and was fixed: the row was written only at the end, so the room's
  per-tick reserve bookkeeping rebuilt Auron as the reserve and the room put Donald back.
- NOT RUN: the Party list picked through the menu in a run (the check asks for the change as an executed entry
  does; the menu's own gate on Sora's state was not exercised, so the check's call cut into an air attack);
  comparison with the installed game's frames or timings; owner playtest.

## Uncertainty

- [I] Ability 130's item is 0x1a2 "Auto Change" by the item − 0x120 pattern (Hyper Healing 0x1a3 = 131); the
  tour logs whether item 0x1a2 sets bit 130 through the room's ability build.
- [I] The fade is not drawn (as the forms' and summons' departures): the leaver shows for its 8 ticks, then is
  gone until the reserve stands in its place.
- [U] The leaver's HP in the reserve's record after a KO change (0 here); what the executable writes there,
  and how a reserve at 0 HP comes back, was not traced. In the room such a member comes back at 0 HP and not
  down (the check's Donald then cast Cure on himself).
- [I] The row moves the leaver to slot 3 when the fade ends, not after the load (FUN_1403e9090), because the
  room's reserve follows the row each tick.
- [I] DAT_142a10504's other bits are taken as the summon's; FUN_1403baad0's states and an enemy holding a
  member (+0x6a0) are not modelled (the room has neither).
- The Party command's target is the list row's member (FUN_1403f3000 fills each row's target with it).

## Verdict

PASS for the changes above in the room's runs and tests. PARTIAL against the installed game: nothing was
compared frame by frame, the fade is not drawn, and the record of a member changed out at a KO is unknown.

## Next

The leaver's record after a KO change (the friend constructor FUN_1401b06e0's HP); the fade drawn on the member's body; the limit list's state-7 rule
(`+0xde0 == 7` drops Donald's and Goofy's rows) once that state is known.
