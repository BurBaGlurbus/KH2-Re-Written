# T804 — Game Settings: held-key repeat, the Voices row and linear volumes (#188, #182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T804 |
| **Gate** | G-MENU (Game Settings overlay), no gate advanced |
| **Owner** | Claude (issues pass 2026-11-25) |
| **Prerequisites** | T611, T630, T647 (the overlay and its pages) |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `issues-pass-20261125` |

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261125\t188\t188-spec.md` with its decompiles (plain headless Ghidra, read-only project copy).

## What the original does

- **Repeat.** The overlay's pad word (FUN_1404efe10, built each overlay tick from FUN_1404edd60; per pad 0x28 bytes at 0x142b44f20) keeps a byte countdown per button bit: not held, 20; on the press the repeat bit is set and the count is 20; held, the count runs down by 1 a tick and at 0 sets the repeat bit and goes back to 4. So a held direction steps on the press, 20 ticks later, then every 4 ticks. The step is DAT_140623a80 = 1.0 a tick (ticks, not time). Lists (FUN_140507100) take the repeat but stop at either end (list+0x18), where only a new press moves on (and wraps). Sliders take press or repeat, one step each, silent at an end. Esc, Insert and Delete (FUN_1404ed1e0) act only on the press.
- **Sound page.** CSoundMenu (constructor FUN_14050a180, update FUN_14050b240) has four rows: Master Volume (record +0x14, file 0x28), BGM (+0x16, 0x2a), Sound Effects (+0x18, 0x2c) and Voices (+0x1a, 0x2e), each 1..10, default 10. Master sets the driver's master (FUN_140079b00), BGM bus 1 (FUN_140137d50), Sound Effects buses 2, 4, 5, 6, 7 and 8 (FUN_140138290), Voices bus 3 (FUN_140138440). Each level's gain is DAT_1405ab960[v] = v/10, a linear amplitude.
- **Which sounds are on bus 3.** The game never picks a bus: the SE player FUN_1401398e0 and the event voice player FUN_1401dfbb0 hand the engine the SCD sound header's +1 byte, which `data::scd` reads as `Sound::bus`.

## Changes

- `game_settings::Repeat` (FUN_1404efe10's 20 / 4 rule for up, down, left, right), `Press::repeat`, and `choices::list_step`: the overlay's lists, choice panels and the first run's rows stop at an end on a repeat; sliders step on it. Also for the mod screen, which reads the same presses.
- `audio::Clip::bus` and `audio::VOICE_BUS`; `Mixer::set_gains` takes a voices gain that clips on bus 3 get. Every clip built from an SCD sound carries its sound's bus (the cached streams take it from the request).
- `visual::settings::Settings::voice_volume` (default 10) and `voices_gain`; the camp's own Sound page has a Voice Volume row. The gains are now master × level, each v/10 (linear, as DAT_1405ab960), where they were squared.
- The Game Settings overlay's Sound page has the Voices row (label 0x338004), its slider, the restore-to-defaults and the log.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main -p visual -p enemy -p audio --locked` | PASS |
| An overlay run with held keys | NOT RUN (the scripted presses are single presses) |
| Listening check of Voices against the installed game | NOT RUN |

## Uncertainty

- [I] The overlay's tick is taken as the rewrite's frame; at the default 60 FPS, 20 and 4 ticks are 0.33 s and 67 ms.
- [I] The Voices row's help id 0x338104 follows the other rows' pattern.
- [U] Which bus the battle and field voice banks use was not counted over the installed SCDs; whatever their header says now decides.
- [U] The Sd engine's mix of master and bus volumes was not traced (taken as a product).
- The rewrite's own camp page keeps its 0..10 range (0 mutes).

## Verdict

PASS for the trace and the change at build level; no held-key run and no listening check, so no gate passes.
