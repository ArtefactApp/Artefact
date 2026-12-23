#!/usr/bin/env bash
# Builds the Artefact (rust-glass UI) APK for arm64 phones: the native
# library with cargo-ndk, then the app with Gradle. Usage:
#
#   rust-app/android/build.sh            # release
#   rust-app/android/build.sh install    # and install with adb
#   ABIS="arm64-v8a x86_64" rust-app/android/build.sh   # and for the emulator
#
# Needs ANDROID_HOME (or the SDK at D:/Android/Sdk), an NDK, JDK 17+ and
# cargo-ndk. Builds with -j 4 to stay within memory on a 16 GB machine.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$here/.."
if [ -z "${ANDROID_HOME:-}" ] || [ ! -d "$ANDROID_HOME/ndk" ]; then
    export ANDROID_HOME="D:/Android/Sdk"
fi
if [ -z "${ANDROID_NDK_HOME:-}" ] || [ ! -d "$ANDROID_NDK_HOME" ]; then
    export ANDROID_NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)"
fi
jobs="${JOBS:-4}"

cd "$root"
targets=""
for abi in ${ABIS:-arm64-v8a}; do targets="$targets -t $abi"; done
cargo ndk $targets -P 26 -o "$here/android/src/main/jniLibs" build --release -p artefact-android -j "$jobs"

# The library's Java part (GlassActivity) ships inside the rust-glass crate.
glass_dir="$(cargo metadata --format-version 1 --manifest-path "$root/Cargo.toml" | python -c "import json,sys,os; d=json.load(sys.stdin); print(os.path.dirname(next(p['manifest_path'] for p in d['packages'] if p['name']=='rust-glass')))")"

cd "$here/android"
./gradlew --no-daemon -q assembleRelease -PrustGlassJava="$glass_dir/android/java"
apk="$here/android/build/outputs/apk/release/artefact-rustui-release.apk"
echo "$apk"

if [ "${1:-}" = "install" ]; then
    adb="${ADB:-$ANDROID_HOME/platform-tools/adb}"
    serial="${ANDROID_SERIAL:-}"
    "$adb" ${serial:+-s "$serial"} install -r "$apk"
    "$adb" ${serial:+-s "$serial"} shell cmd package compile -f -m speed-profile com.chethan616.artefact.rustui
fi
