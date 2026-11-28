# Compatibility samples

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
