#!/usr/bin/env bash
# Builds NewAstro.app for macOS (Apple Silicon + Intel) on your own Mac.
# Local version of .github/workflows/macos.yml.
#
# Usage:  scripts/build-macos.sh [--skip-tests] [--native-only]
#   --skip-tests    don't run the calculation tests first
#   --native-only   build only for this Mac's architecture (faster, no lipo)
#
# Output: target/macos/NewAstro.app and target/macos/NewAstro-macos-<version>.zip.

set -euo pipefail

skip_tests=0
native_only=0
for arg in "$@"; do
  case "$arg" in
    --skip-tests)  skip_tests=1 ;;
    --native-only) native_only=1 ;;
    -h|--help)     sed -n '2,10p' "$0"; exit 0 ;;
    *) echo "Unknown option: $arg" >&2; exit 1 ;;
  esac
done

# Run from the repository root, wherever the script is called from.
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

# --- Checks -----------------------------------------------------------------
[[ "$(uname)" == "Darwin" ]] || { echo "This script must run on macOS." >&2; exit 1; }
xcode-select -p >/dev/null 2>&1 || {
  echo "Xcode Command Line Tools missing. Run: xcode-select --install" >&2; exit 1; }
command -v cargo >/dev/null || {
  echo "Rust not found. Install it from https://rustup.rs" >&2; exit 1; }
[[ -f Cargo.toml && -d ephe && -f assets/icon/NewAstro_1024.png ]] || {
  echo "Run this from the NewAstro repository (Cargo.toml, ephe/, assets/icon/ expected)." >&2; exit 1; }

case "$(uname -m)" in
  arm64)  native=aarch64-apple-darwin ;;
  x86_64) native=x86_64-apple-darwin ;;
  *) echo "Unsupported architecture: $(uname -m)" >&2; exit 1 ;;
esac

if (( native_only )); then
  targets=("$native")
else
  targets=(aarch64-apple-darwin x86_64-apple-darwin)
fi

# --- Rust targets -----------------------------------------------------------
if command -v rustup >/dev/null; then
  rustup target add "${targets[@]}"
elif (( ! native_only )); then
  echo "rustup not found (Rust installed another way?). Can't add the second target;" >&2
  echo "install Rust via rustup, or re-run with --native-only." >&2
  exit 1
fi

# --- Test -------------------------------------------------------------------
if (( ! skip_tests )); then
  echo "==> Testing calculations"
  cargo test --release -p jyotish -p places
fi

# --- Build ------------------------------------------------------------------
source scripts/hide-paths.sh
hide_paths
for t in "${targets[@]}"; do
  echo "==> Building for $t"
  cargo build --release -p newastro --target "$t"
done

# --- Package NewAstro.app ---------------------------------------------------
echo "==> Packaging NewAstro.app"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# Under target/ (ignored by git), like the Windows build.
out="$root/target/macos"
app="$out/NewAstro.app"
zipfile="$out/NewAstro-macos-${version:-unknown}.zip"
mkdir -p "$out"

# Start clean so files from an earlier build don't linger in the bundle.
rm -rf "$app" "$zipfile"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

bins=()
for t in "${targets[@]}"; do bins+=("target/$t/release/newastro"); done
if (( ${#bins[@]} > 1 )); then
  lipo -create -output "$app/Contents/MacOS/newastro" "${bins[@]}"
else
  cp "${bins[0]}" "$app/Contents/MacOS/newastro"
fi

check_paths "$app/Contents/MacOS/newastro"

# The executable has the ephemeris files built in, but without files beside it
# it writes those to its data folder on first start; in the bundle
# (../Resources/ephe from the executable) they are used where they are.
cp -R ephe "$app/Contents/Resources/ephe"

# App icon from the 1024 px logo, built in a temp folder that's removed afterwards.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
iconset="$tmp/AppIcon.iconset"
mkdir -p "$iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s assets/icon/NewAstro_1024.png --out "$iconset/icon_${s}x${s}.png" >/dev/null
  sips -z $((s*2)) $((s*2)) assets/icon/NewAstro_1024.png --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>NewAstro</string>
  <key>CFBundleDisplayName</key><string>NewAstro</string>
  <key>CFBundleIdentifier</key><string>com.github.dan-as.newastro</string>
  <key>CFBundleExecutable</key><string>newastro</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
plutil -lint "$app/Contents/Info.plist"

# Ad-hoc signature (no Apple Developer certificate): Apple Silicon
# refuses to run unsigned code.
codesign --force --deep --sign - "$app"

# Zip with ditto so the executable bit and signature survive copying elsewhere.
ditto -c -k --keepParent "$app" "$zipfile"

echo
echo "Done: $app (version ${version:-unknown}, ${targets[*]})"
echo "      $zipfile"
echo "Open it with: open \"$app\""
echo "The signature is ad-hoc, so on another Mac the first launch needs"
echo "right-click → Open, or: xattr -dr com.apple.quarantine NewAstro.app"
