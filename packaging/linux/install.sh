#!/bin/sh
# Install NewAstro's desktop entry and icon for the current user, so GNOME and
# other Wayland desktops show the logo in the dock and task switcher (they find
# the icon through the window's app id, "newastro").
#
#   packaging/linux/install.sh [path/to/newastro]
#
# Default binary: target/release/newastro in this repository. Remove with
#   rm ~/.local/share/applications/newastro.desktop \
#      ~/.local/share/icons/hicolor/256x256/apps/newastro.png
set -e
repo=$(cd "$(dirname "$0")/../.." && pwd)
bin=$(realpath "${1:-$repo/target/release/newastro}")
data=${XDG_DATA_HOME:-$HOME/.local/share}
mkdir -p "$data/applications" "$data/icons/hicolor/256x256/apps"
cp "$repo/assets/icon/NewAstro_256.png" "$data/icons/hicolor/256x256/apps/newastro.png"
while IFS= read -r line; do
    case $line in Exec=*) line="Exec=\"$bin\" %F" ;; esac
    printf '%s\n' "$line"
done < "$repo/packaging/linux/newastro.desktop" > "$data/applications/newastro.desktop"
update-desktop-database "$data/applications" 2>/dev/null || true
gtk-update-icon-cache -q "$data/icons/hicolor" 2>/dev/null || true
echo "Installed NewAstro for $bin"
