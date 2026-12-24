# T738 — Creator Kit: the ability that unlocks an attack, `list abilities`, `preview`

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-19. Third part of burba's creator tool ("adding new attacks, magic and abilities, animation").
Gate: none advanced; rewrite design. Prerequisites: T736, T737. Build identity: branch `wt/creator-tool` at
`c314f869`, package 0.1.2, Rust 1.99.0, development profile. Source: the owner's Steam KH2FM, read only.

Private evidence, outside Git: `%USERPROFILE%\kh2-mods-out\` (`abilities.txt`: the listing; `items-raw.txt`: the
installed item rows, Sora's starting lists and the message id range; `kit-unlock\mods\sky`: the test mod;
`unlock-off`, `unlock-on`, `preview-run` with their `.jsonl` logs; `unlock-menu` and `unlock-menu-sheet.png`: the
Abilities menu captures).

## What the installed game holds (read through the rewrite's own readers)

- An ability is a row of the item table (`03system.bin`, entry `item`) of kind 0x13. Its bit in a battler's ability
  set is the row's +4; +6 is the type (0 support, 2 action, 3 growth; 1 is also present) and +7 the AP cost; +8 and
  +0xa are the name's and help text's message ids with the top bit set. Every other field is the same in all 171
  ability rows.
- The ability rows use bits up to 198, and the set has 256, so 57 bits above them are free. Item ids end at 601.
  The English system messages end at id 22061.
- An attack record's +0x40 is the ability bit it needs (`source/game/player/src/ptya.rs`).
- Sora has six starting ability lists in `plrp` (member 1), each of 32 places with free ones.

## Changes

- `data::creations`: `Unlock` on an attack creation and `AbilityNumbers` in its numbers. Numbering takes the next
  item id, the next bit above the highest an ability row uses, and two message ids above the highest of every
  language file the game has; attacks of one mod naming the same ability share the numbers. `apply` adds the item
  row (a copy of the game's first action ability, placed after the last one), the two messages in each language's
  `sys.bar`, the item in the first free place of each of the member's starting lists, and the bit in the attack's
  record. `Set::numbered` gives the numbers once a file has been read.
- `source/creator`: the recipe's `unlock` block (`ability`, `help`, `ap`), text checked against the game's
  characters; the schema and `CREATING.md`; `game::abilities` and `kh2create list abilities`; `list attacks` names
  the ability an attack needs; `kh2create preview` (checks the mod, copies it into a temporary mods folder, starts
  the game beside the command with only that mod on; arguments after `--` go to the game and the command waits);
  `check` skips the message files of languages the installed game does not have.
- `source/main`: `mods::created_abilities`; with `KH2RW_EQUIP_CREATED` set (the preview sets it) a room's starting
  inventory has the created abilities turned on.
- The one recipe test now carries an `unlock` and synthetic item, message and starting-list tables.

## Checks

The full suite was not run, per the project's instruction.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p main --locked --lib an_attack_recipe` (extended: item 6, bit 10, messages 5 and 6, the row, the list place, the record's bit) | PASS (1 test) |
| `kh2create check` on the test mod against the installed game: good, exit 0; with a name holding a character the font lacks: the field, the character and what is expected, exit 1 | PASS |
| `kh2create list abilities`: 171 abilities with name, kind, AP, bit and help text | PASS |
| Level-up tour, mod on, ability off: the first swing is the game's own (record 5, motion 151) | PASS |
| Level-up tour, mod on, ability on (`KH2RW_EQUIP_CREATED`): the created attack is chosen (record 60, motion 210) and hits with row 2066 for 70 | PASS |
| Abilities menu tour: "Sky Breaker", AP 2, listed with the action abilities between Auto Summon and Trinity Limit | PASS |
| `kh2create preview <mod> -- room ... --growth-tour ...`: the game starts with only that mod on ("Mods on: Sky Test"), the created attack is chosen and hits, the command ends with code 0 | PASS |
| The help text read with the cursor on the new ability; turning it on by hand in the menu and then attacking | NOT RUN |
| `kh2create preview` with no game arguments (a person at the title screen), and a continued save gaining the ability through the sandbox's grant | NOT RUN |
| Two mods' abilities together, two attacks sharing one ability, a language other than English | NOT RUN |
| Linux, Android, a packaged build (`kh2create` is not copied beside the launcher by `build.bat` yet) | NOT RUN |

## Uncertainty

- The free bits were found from the item table alone. Whether the executable reads a bit above 198 with no item
  row behind it has not been checked.
- The item, bit and message numbers come from the installed game only; an OpenKH mod adding its own row under the
  same number would clash.
- A created ability is in Sora's starting lists, so only a new game and the sandbox's grant give it. That the
  grant gives it follows from the code (`ability_inventory::load_full` unions the lists), not from a run.
- In a game continued from a save the saved slots replace the room's starting inventory, so the preview's
  turned-on state holds in rooms started fresh.

Next: magic recipes on the six existing spell behaviours; names in place of numbers; `kh2create` beside the launcher
in `build.bat`.
