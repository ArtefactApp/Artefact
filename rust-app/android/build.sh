#!/usr/bin/env bash
# Builds the Artefact (rust-glass UI) APK for arm64 phones: the native
# library with cargo-ndk, then the app with Gradle. Usage:
#
#   rust-app/android/build.sh            # release
#   rust-app/android/build.sh install    # and install with adb
#   ABIS="arm64-v8a x86_64" rust-app/android/build.sh   # and for the emulator
#
# Quick Preview is Kotlin (Compose): Gradle compiles it with the rest.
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
# PROFILE=fastdebug: far quicker to build, a little bigger and slower to run.
profile="${PROFILE:-release}"

# One build at a time: two builds writing the same APK leave it broken (no code in it).
lock="$here/.build.lock"
until mkdir "$lock" 2>/dev/null; do echo "another build is running; waiting..."; sleep 15; done
trap 'rmdir "$lock" 2>/dev/null' EXIT

cd "$root"
targets=""
for abi in ${ABIS:-arm64-v8a}; do targets="$targets -t $abi"; done
cargo ndk $targets -P 29 -o "$here/android/src/main/jniLibs" build --profile "$profile" -p artefact-android -j "$jobs"

# cargo-ndk also copies the dylibs cargo left behind (the engine's own libartefact.so and a few
# dependencies'); the app's library links all of that statically, so only it ships.
find "$here/android/src/main/jniLibs" -type f ! -name libartefact_android.so -delete

# Quick Preview (Kotlin) reaches the engine inside libartefact_android.so: its bindings come from
# the library just built (the same for every ABI, so the first one's will do).
first_abi="${ABIS:-arm64-v8a}"; first_abi="${first_abi%% *}"
JOBS="$jobs" "$here/gen-bindings.sh" "$here/android/src/main/jniLibs/$first_abi/libartefact_android.so"

# Only the ABIs built this time ship (no stale emulator libraries in a phone build), and their
# symbol tables go (the bindings were made above, from the unstripped library): the dynamic
# symbols JNA and JNI need stay.
for dir in "$here/android/src/main/jniLibs"/*/; do
    abi="$(basename "$dir")"
    case " ${ABIS:-arm64-v8a} " in *" $abi "*) ;; *) rm -rf "$dir" ;; esac
done
strip_tool="$(ls "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-strip* 2>/dev/null | head -1)"
if [ -n "$strip_tool" ]; then
    find "$here/android/src/main/jniLibs" -name '*.so' -exec "$strip_tool" --strip-unneeded {} \;
fi

# The library's Java part (GlassActivity) ships inside the rust-glass crate.
glass_dir="$(cargo metadata --format-version 1 --manifest-path "$root/Cargo.toml" | python3 -c "import json,sys,os; d=json.load(sys.stdin); print(os.path.dirname(next(p['manifest_path'] for p in d['packages'] if p['name']=='rust-glass')))")"

cd "$here/android"
./gradlew --no-daemon -q assembleRelease -PrustGlassJava="$glass_dir/android/java" \
    ${ARTEFACT_VERSION:+"-Partefact.version=$ARTEFACT_VERSION"}
apk="$here/android/build/outputs/apk/release/artefact-rustui-release.apk"
echo "$apk"

if [ "${1:-}" = "install" ]; then
    adb="${ADB:-$ANDROID_HOME/platform-tools/adb}"
    serial="${ANDROID_SERIAL:-}"
    "$adb" ${serial:+-s "$serial"} install -r "$apk"
    "$adb" ${serial:+-s "$serial"} shell cmd package compile -f -m speed-profile com.chethan616.artefact.rustui
fi
