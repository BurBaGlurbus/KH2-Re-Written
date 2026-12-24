<h1 align="center">Compatibility samples</h1>

<p align="center">
  <b>Small made-up mods that prove old and new mods keep loading.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../../docs/mods.md">Mods</a> ·
  <a href="../../docs/modding/README.md">Modding</a> ·
  <a href="../../docs/modding/tutorial.md">Tutorial</a> ·
  <a href="../../docs/modding/cookbook.md">Cookbook</a> ·
  <a href="../../docs/modding/api-reference.md">API reference</a> ·
  <a href="../../docs/modding/testing.md">Testing</a> ·
  <a href="../../docs/modding/publishing.md">Publishing</a> ·
  <a href="../../docs/modding/MOD-TERMS.md">Terms</a>
</p>

Small synthetic mods, one or more per kind, that the compatibility check reads to prove
mods keep loading ([docs/modding/compatibility.md](../../docs/modding/compatibility.md)):

```powershell
cargo run -p main --example mod_compat_check --locked
```

- `load/`: each must load (OK, or WARN with notes). Includes mods written before
  `format_version` and before minor API versions, to prove the oldest path.
- `refuse/`: each must be refused with a clear message (a newer format, a newer API, a
  missing host function, a wrong signature).

No game data is in them. The code mods' `mod.wasm` files are written by `make_wasm.py`
(`python modding/samples/make_wasm.py`); their text form is in its comments. These are
not built with the SDK, so they are not members of the `modding` workspace.
