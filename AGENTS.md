# KH2 Final Mix rewrite: rules for agents

These rules apply to every AI agent and contributor working in this repository.

**Read before work:** `docs/fidelity-contract.md`, `docs/milestones.md`, `docs/unknowns.md` and the latest `docs/tasks/` record.

**User authorization:** work through the roadmap from P00 using the local Steam files; KH2 Final Mix only. No other collection game belongs in this rewrite.

## The user's files

- Keep the installed source read-only. Never launch a writer/mod manager against it.
- Preserve user files and saves.
- Do not switch Steam editions, repair/update the installation, spend money, share data or publish releases without the corresponding user instruction. Local inspection/builds are authorized.
- Require selected-source validation at every gameplay session. A remembered path, matching cache, Steam manifest or filename is insufficient proof of a supported build. Unknown builds remain quarantined.

## What stays out of Git

- No game data, executable extracts, captures, user saves, secrets or personal paths in Git or distribution.
- Put manifests, extracted data, saves, captures and disassembly outside the checkout in private local storage. `.local/` is only for ignored development outputs; backups live outside the checkout.
- Tests use generated synthetic bytes.
- Review provenance as well as ignore rules.
- Do not push or publish private research.

## Evidence

- Do not invent game rules or advance gameplay gates without reference evidence.
- Resolve public technical claims against pinned primary sources and installed-build observations. A tool's README is not compatibility evidence.
- No claim of whole-game equivalence from finite opening tests.
- The zcroker PS2 decomp is a reading aid, never the source of truth for PC values. The remaster's 1.02 to 1.04 patches (https://openkh.dev/remasters/15plus25/updates.html) changed gauges, damage generation, player movement and actions, and Magnet's pull for 60 fps. For any of those, take values, rates and timings from the Steam PC exe; when the decomp disagrees, the exe wins.

## Code structure

- Separate detection, decoding, cache, authoritative simulation and presentation.
- Create crates as needed. Add folders/packages only for working code; do not scaffold empty subsystems.
- Read `docs/folder-guide.md` for the current layout and historical-name map.

| Put | In |
|---|---|
| Gameplay | `source/game/` |
| Display/menu code | `source/visual/` |
| Effect execution | `source/visual/effect/` |
| Application wiring | `source/main/` |
| Readers | `source/data/` |
| Validation | `validation/` |
| Mixing/output | `source/audio/` |

**Names**

- Use familiar nouns and descriptive snake_case names.
- Owned packages use `player`, `area`, `effect`, `audio` rather than `_sim`, `_vm` or `_out` suffixes.
- Preserve established format names and upstream attribution.

**Moves**

- Update imports, Cargo paths, assets/shaders, scripts, ignore rules and current guides together with moves.
- Historical records retain original command/path spellings; their index links the migration guide.

## Checks

The toolchain is pinned; ensure the Cargo bin directory is on PATH.

```powershell
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo build --locked
cargo run -p main --locked -- --frames 180   # smoke
```

- Do not run the full test suite before completing or committing work. Run only the one or two tests that cover the change: `cargo test -p <package> --locked <test name>`.
- Keep new tests to the one or two that cover the change.

## Task records

Nontrivial work requires a record in `docs/tasks/` with all of these:

- ID, gate, owner and prerequisites
- Build/source identity
- Steps and exact evidence locations
- Checks, uncertainty and verdict
- Next task

Start a record with `# T123 — Title`, then this line, then a small table of the ID, gate, owner, prerequisites and build:

```markdown
[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)
```

Use PASS, FAIL, NOT RUN and BLOCKED honestly. Unknown or skipped checks do not pass a gate.

## Progress ledger

- Maintain `docs/progress/coverage.json` when reviewed evidence changes coverage: retain every required unknown/failed unit, use opaque public IDs, and link public acceptance records.
- Only complete, qualified functions count as decompiled; only controlled installed/rewrite comparisons count as 1:1 behavior.
- Do not infer final gate PASS from task/build PASS or mark an incomplete inventory complete.
- Run `python tools/progress.py` and its synthetic tests after ledger/report changes. GitHub refreshes the report on pushes and daily.
- Keep all source bytes, addresses, pseudocode, source hashes and private evidence outside the public ledger.
