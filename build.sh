#!/bin/sh
# Builds the launcher on Linux, the same one build.bat builds on Windows:
# optimized, named "KH2RW Launcher" (Cargo cannot name a binary with a
# space). The game and the model/image viewers run inside it.
#   ./build.sh            optimized
#   ./build.sh --debug    the faster development profile
# System packages and the rest of the setup: docs/LINUX.md.
set -eu

cd "$(dirname "$0")"
PATH="$HOME/.cargo/bin:$PATH"

profile=release
folder=release
for arg in "$@"; do
    case "$arg" in
        --debug)
            profile=dev
            folder=debug
            ;;
        *)
            echo "unknown option: $arg (use --debug)" >&2
            exit 2
            ;;
    esac
done

if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo is not installed; get it from https://rustup.rs" >&2
    exit 1
fi
if command -v pkg-config >/dev/null 2>&1; then
    for library in alsa libudev wayland-client xkbcommon; do
        if ! pkg-config --exists "$library"; then
            echo "missing the $library development package; see docs/LINUX.md" >&2
            exit 1
        fi
    done
else
    echo "pkg-config is not installed; see docs/LINUX.md" >&2
    exit 1
fi

cargo build -p main --bin KH2RW --profile "$profile" --locked

output="${CARGO_TARGET_DIR:-target}/$folder"
mv -f "$output/KH2RW" "$output/KH2RW Launcher"
echo "Built $output/KH2RW Launcher"
