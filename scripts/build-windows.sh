#!/usr/bin/env bash
# Cross-compile the Windows build (x86_64) on this machine and package it as a
# zip: NewAstro/newastro.exe, with the app icon (and, like every desktop
# build, the ephemeris files) embedded.
#
#   scripts/build-windows.sh          build target/windows/NewAstro-windows-<version>.zip
#   scripts/build-windows.sh --run    also start it under Wine
#
# Needs: rustup target x86_64-pc-windows-gnu, MinGW-w64 (x86_64-w64-mingw32-gcc,
# x86_64-w64-mingw32-windres; Debian/Ubuntu: apt install mingw-w64), ImageMagick
# (convert or magick) for the icon, and zip.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

target=x86_64-pc-windows-gnu
for need in x86_64-w64-mingw32-gcc x86_64-w64-mingw32-windres zip; do
    command -v "$need" >/dev/null || { echo "Missing $need (see the comment at the top of $0)" >&2; exit 1; }
done
rustup target list --installed | grep -qx "$target" || { echo "Missing: rustup target add $target" >&2; exit 1; }
if command -v magick >/dev/null; then im=magick; elif command -v convert >/dev/null; then im=convert
else echo "Missing ImageMagick (convert or magick)" >&2; exit 1; fi

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
out="$root/target/windows"
mkdir -p "$out"

# The executable's icon (Explorer, the taskbar, shortcuts): an .ico from the logo,
# compiled into a resource object that the linker adds to the executable.
"$im" assets/icon/NewAstro_1024.png -define icon:auto-resize=256,128,64,48,32,16 "$out/newastro.ico"
cat > "$out/newastro.rc" <<RC
1 ICON "newastro.ico"
1 VERSIONINFO
FILEVERSION ${version//./,},0
PRODUCTVERSION ${version//./,},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "NewAstro"
      VALUE "ProductName", "NewAstro"
      VALUE "FileVersion", "$version"
      VALUE "ProductVersion", "$version"
      VALUE "OriginalFilename", "newastro.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
RC
(cd "$out" && x86_64-w64-mingw32-windres newastro.rc -O coff -o newastro-res.o)

export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
# Static C runtime pieces, so the exe needs no MinGW DLLs beside it.
# No symbols: MinGW names some after the build folder.
source scripts/hide-paths.sh
hide_paths "-Clink-arg=$out/newastro-res.o" -Clink-arg=-static-libgcc -Clink-arg=-static -Cstrip=symbols
cargo build --release -p newastro --bin newastro --target "$target"

exe="$root/target/$target/release/newastro.exe"
check_paths "$exe"
stage="$out/NewAstro"
rm -rf "$stage"
mkdir -p "$stage"
cp "$exe" "$stage/newastro.exe"
zipfile="$out/NewAstro-windows-$version.zip"
rm -f "$zipfile"
(cd "$out" && zip -qr "$zipfile" NewAstro)

# DLLs the executable imports, to catch a MinGW runtime DLL that Windows lacks.
if command -v x86_64-w64-mingw32-objdump >/dev/null; then
    echo "Imports: $(x86_64-w64-mingw32-objdump -p "$stage/newastro.exe" | sed -n 's/.*DLL Name: //p' | sort -u | tr '\n' ' ')"
fi
echo "Zip: $zipfile"

if [[ "${1:-}" == "--run" ]]; then
    wine "$stage/newastro.exe"
fi
