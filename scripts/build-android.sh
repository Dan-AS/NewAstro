#!/usr/bin/env bash
# Build the Android APK (arm64) on this machine, as the GitHub workflow does,
# signed with the project's release key so it installs over earlier builds.
#
#   scripts/build-android.sh            build target/release/apk/newastro_app.apk
#   scripts/build-android.sh --install  also install it on a phone over USB (adb)
#
# Needs (installed in the home folder, no root):
#   ~/Android/jdk   JDK 17            ~/Android/Sdk   SDK, build-tools 34, platform 34, NDK
#   rustup target aarch64-linux-android, and `cargo install cargo-apk --locked`
# and the signing key in android-signing/ (newastro-release.p12, password.txt),
# which is never committed. Override the locations with JAVA_HOME, ANDROID_HOME
# and ANDROID_NDK_ROOT.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

export JAVA_HOME="${JAVA_HOME:-$HOME/Android/jdk}"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
if [[ -z "${ANDROID_NDK_ROOT:-}" ]]; then
    # The newest NDK installed.
    ANDROID_NDK_ROOT="$(ls -d "$ANDROID_HOME"/ndk/*/ 2>/dev/null | sort -V | tail -1)"
    export ANDROID_NDK_ROOT="${ANDROID_NDK_ROOT%/}"
fi
export PATH="$JAVA_HOME/bin:$ANDROID_HOME/platform-tools:$PATH"

for need in "$JAVA_HOME/bin/java" "$ANDROID_HOME/build-tools" "$ANDROID_NDK_ROOT"; do
    [[ -e "$need" ]] || { echo "Missing: $need (see the comment at the top of $0)" >&2; exit 1; }
done
command -v cargo-apk >/dev/null || { echo "Missing cargo-apk: cargo install cargo-apk --locked" >&2; exit 1; }

keystore="$root/android-signing/newastro-release.p12"
password_file="$root/android-signing/password.txt"
[[ -f "$keystore" && -f "$password_file" ]] || { echo "Missing the signing key in android-signing/" >&2; exit 1; }
export CARGO_APK_RELEASE_KEYSTORE="$keystore"
CARGO_APK_RELEASE_KEYSTORE_PASSWORD="$(tr -d '\r\n' < "$password_file")"
export CARGO_APK_RELEASE_KEYSTORE_PASSWORD

echo "SDK: $ANDROID_HOME  NDK: $ANDROID_NDK_ROOT"
source scripts/hide-paths.sh
hide_paths
cargo apk build -p newastro --lib --release

apk="$root/target/release/apk/newastro_app.apk"
# The APK is compressed: check the library that went into it.
check_paths "$root/target/aarch64-linux-android/release/libnewastro_app.so"
echo "APK: $apk"

if [[ "${1:-}" == "--install" ]]; then
    adb install -r "$apk"
fi
