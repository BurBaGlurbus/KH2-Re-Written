# T1499: No bone-line mesh for a model of one bone ("Use-after-free" in the log) (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1499 |
| **Gate** | P11 story progression (#221, bugs seen in long runs); the log line comes from any room |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | none |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 369a0211 plus T1495 to T1498 and this change (test builds `binDiag`, `binF`); Bevy 0.19.1 |

## Question

Long runs log `bevy_render::slab_allocator: Use-after-free: attempted to copy element data for an
unallocated key` about a hundred times (2229 times in the run stopped at step 688). Is something
freed and used again? Does a player hit it?

## Finding

Nothing is freed and used again. Bevy 0.19.1's mesh allocator stores nothing for a mesh whose
vertex buffer is empty, but still asks its slab allocator to copy that mesh's data when the mesh
is extracted; the slab allocator finds no slot and logs the line. Nothing is copied or drawn. A
player gets the line in the log and nothing else.

The empty meshes are the room actors' bone-line overlays (`enemy_gallery.rs`): every placed actor
gets a hidden line mesh joining each joint to its parent, for the debug skeleton view. A model of
one bone has no such pair, so its mesh had no vertices. A temporary diagnostic (a system that
printed every added mesh without vertices, its attributes and the components of the entity holding
it; not committed) named this overlay for all 27 empty meshes of a short chain run, the same count
as that run's log lines.

## Change

`enemy_gallery.rs`: the overlay is spawned only when its line mesh has vertices.

## Steps and evidence

- `em1` (build `binDiag`, the diagnostic on, a chain run from step 26 with rooms and events): 27
  empty meshes, all held by the bone-line overlay; 27 "Use-after-free" lines.
- The fix's count is taken from the unbroken run on build `binF` (its record).

## Checks

| Check | Verdict |
| --- | --- |
| The empty meshes' maker found, counts agreeing with the log lines | PASS (`em1`) |
| No "Use-after-free" line with the fix | see the unbroken run's record |
| The debug skeleton view of a model with bones still shows | NOT RUN |
| `rustfmt --check` on `enemy_gallery.rs` | PASS |
| `cargo clippy` | NOT RUN |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- `em1` covered a few rooms and events. Another maker of empty meshes elsewhere in the game would
  show as lines left in the long run.

## Verdict

PASS for the cause; the fix's own check is in the unbroken run's record.

## Next

The unbroken run's record.
