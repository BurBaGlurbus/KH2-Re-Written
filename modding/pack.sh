#!/bin/sh
# Builds a code mod and packs it for players (Linux, macOS, Git Bash).
#
#   ./pack.sh examples/stamina                -> examples/stamina/out/stamina.kh2mod
#   ./pack.sh mods/my-mod <mods dir>          -> also copies it there as a folder mod
#
# Needs `zip`. Terms for every code mod: docs/modding/MOD-TERMS.md (open
# source, always free).
set -e
here=$(cd "$(dirname "$0")" && pwd)
dir=$(cd "$here/$1" && pwd)
install=$2
crate=$(sed -n 's/^name *= *"\([^"]*\)".*/\1/p' "$dir/Cargo.toml" | head -n 1)
wasm=$(echo "$crate" | tr '-' '_').wasm
(cd "$here" && cargo build --release -p "$crate")
out="$dir/out/$crate"
rm -rf "$out"
mkdir -p "$out"
cp "$dir/mod.json" "$out/"
cp "$here/target/wasm32-unknown-unknown/release/$wasm" "$out/mod.wasm"
[ -e "$dir/logo.png" ] && cp "$dir/logo.png" "$out/"
[ -d "$dir/files" ] && cp -r "$dir/files" "$out/"
# The mod's own new files (pictures, sounds, ...) and its recipes.
[ -d "$dir/assets" ] && cp -r "$dir/assets" "$out/"
[ -d "$dir/create" ] && cp -r "$dir/create" "$out/"
package="$dir/out/$crate.kh2mod"
rm -f "$package"
(cd "$out" && zip -qr "$package" .)
echo "Packed $package"
if [ -n "$install" ]; then
    rm -rf "$install/$crate"
    cp -r "$out" "$install/$crate"
    echo "Installed as a folder mod: $install/$crate"
fi
