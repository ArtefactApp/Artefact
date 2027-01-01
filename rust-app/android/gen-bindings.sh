#!/usr/bin/env bash
# Generates the engine's Kotlin bindings (UniFFI library mode) from the library build.sh made:
# the engine is linked into libartefact_android.so, whose UniFFI symbols the Kotlin Quick Preview
# calls over JNA. Usage: gen-bindings.sh path/to/libartefact_android.so
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
lib="${1:?usage: gen-bindings.sh path/to/libartefact_android.so}"
dest="$here/android/src/main/java/com/chethan616/clearpdf/core"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
# the bindgen is the engine workspace's (same uniffi release as the engine's lock file)
(cd "$here/../../engine" && cargo run --quiet --locked -j "${JOBS:-4}" -p artefact-mobile-bindgen -- \
    generate "$lib" --language kotlin --out-dir "$tmp" --no-format --config "$here/uniffi.toml")
mkdir -p "$dest"
# only touch the file when it changed (the bindings are checked in)
for f in "$tmp"/com/chethan616/clearpdf/core/*.kt; do
    cmp -s "$f" "$dest/$(basename "$f")" || cp "$f" "$dest/"
done
