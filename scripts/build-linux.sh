#!/usr/bin/env bash
# Build the Linux packages, a .deb and an .rpm, for this machine's
# architecture: the program (the ephemeris files are embedded in it), its
# applications menu entry and its icon.
#
#   scripts/build-linux.sh         build target/linux/newastro_<version>_amd64.deb
#                                  and target/linux/newastro-<version>-1.x86_64.rpm
#   scripts/build-linux.sh --deb   only the .deb
#   scripts/build-linux.sh --rpm   only the .rpm
#
# Needs: a C compiler, binutils, dpkg-deb (Debian/Ubuntu have it) and rpmbuild
# (Debian/Ubuntu: apt install rpm; Fedora: dnf install rpm-build).
#
# The packages need a glibc at least as new as this machine's symbols: for
# ones that install on older systems, use the "Linux packages" workflow
# (.github/workflows/linux.yml), which runs this script on Ubuntu 22.04.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

deb=true rpm=true
case "${1:-}" in
    "") ;;
    --deb) rpm=false ;;
    --rpm) deb=false ;;
    *) echo "Usage: $0 [--deb | --rpm]" >&2; exit 1 ;;
esac
needs=(objdump strip)
if $deb; then needs+=(dpkg-deb); fi
if $rpm; then needs+=(rpmbuild); fi
for need in "${needs[@]}"; do
    command -v "$need" >/dev/null || { echo "Missing $need (see the comment at the top of $0)" >&2; exit 1; }
done

rpm_arch="$(uname -m)"
case "$rpm_arch" in
    x86_64) deb_arch=amd64 ;;
    aarch64) deb_arch=arm64 ;;
    *) echo "Unsupported architecture: $rpm_arch" >&2; exit 1 ;;
esac

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
summary="Vedic astrology charts and calculations"
url="https://github.com/Dan-AS/NewAstro"
maintainer="Dan-AS <Dan-AS@users.noreply.github.com>"

source scripts/hide-paths.sh
hide_paths
cargo build --release -p newastro --bin newastro

# The installed files, the same in both packages.
out="$root/target/linux"
stage="$out/root"
rm -rf "$stage"
mkdir -p "$out"
install -Dm755 target/release/newastro "$stage/usr/bin/newastro"
strip "$stage/usr/bin/newastro"
check_paths "$stage/usr/bin/newastro"
install -Dm644 packaging/linux/newastro.desktop "$stage/usr/share/applications/newastro.desktop"
install -Dm644 assets/icon/NewAstro_256.png "$stage/usr/share/icons/hicolor/256x256/apps/newastro.png"
doc="$stage/usr/share/doc/newastro"
install -Dm644 LICENSE "$doc/copyright"
install -Dm644 -t "$doc" assets/fonts/LICENSE-*.txt
# mkdir -p and install follow the umask.
find "$stage" -type d -exec chmod 755 {} +

glibc="$(objdump -T "$stage/usr/bin/newastro" | grep -oE 'GLIBC_[0-9.]+' | sed 's/GLIBC_//' | sort -Vu | tail -1)"
echo "Needs glibc $glibc or later"

# The windowing and OpenGL libraries are loaded while running (dlopen), so no
# tool finds them: both packages list them by hand.
if $deb; then
    pkg="$out/newastro_${version}_$deb_arch.deb"
    rm -rf "$out/deb"
    cp -a "$stage" "$out/deb"
    mkdir "$out/deb/DEBIAN"
    chmod 755 "$out/deb/DEBIAN"
    cat > "$out/deb/DEBIAN/control" <<CONTROL
Package: newastro
Version: $version
Architecture: $deb_arch
Maintainer: $maintainer
Installed-Size: $(du -sk "$stage" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libegl1, libgl1, libwayland-client0, libwayland-egl1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Recommends: xdg-desktop-portal, xdg-utils, libdbus-1-3
Section: science
Priority: optional
Homepage: $url
Description: $summary
 Computes sidereal charts with the Swiss Ephemeris: divisional charts, dasas,
 yogas, transits, strengths and printed reports.
CONTROL
    dpkg-deb --root-owner-group -Zxz --build "$out/deb" "$pkg"
    rm -rf "$out/deb"
fi

if $rpm; then
    cat > "$out/newastro.spec" <<SPEC
Name: newastro
Version: $version
Release: 1
Summary: $summary
License: AGPL-3.0-or-later
URL: $url
Requires: libEGL.so.1()(64bit)
Requires: libGL.so.1()(64bit)
Requires: libwayland-client.so.0()(64bit)
Requires: libwayland-egl.so.1()(64bit)
Requires: libX11.so.6()(64bit)
Requires: libX11-xcb.so.1()(64bit)
Requires: libxcb.so.1()(64bit)
Requires: libXcursor.so.1()(64bit)
Requires: libXi.so.6()(64bit)
Requires: libxkbcommon.so.0()(64bit)
Requires: libxkbcommon-x11.so.0()(64bit)
Recommends: xdg-desktop-portal
Recommends: xdg-utils
Recommends: libdbus-1.so.3()(64bit)

%description
Computes sidereal charts with the Swiss Ephemeris: divisional charts, dasas,
yogas, transits, strengths and printed reports.

%install
mkdir -p %{buildroot}
cp -a "$stage/usr" %{buildroot}/

%files
%defattr(-,root,root,-)
/usr/bin/newastro
/usr/share/applications/newastro.desktop
/usr/share/icons/hicolor/256x256/apps/newastro.png
%dir /usr/share/doc/newastro
%doc /usr/share/doc/newastro/*
SPEC
    # Already built and stripped: no debug package, build-id links or
    # post-processing. xz, as every rpm reads it.
    rpmbuild -bb --quiet --target "$rpm_arch" \
        --define "_topdir $out/rpmbuild" \
        --define "_rpmdir $out" \
        --define "_rpmfilename %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm" \
        --define "debug_package %{nil}" \
        --define "_build_id_links none" \
        --define "__os_install_post %{nil}" \
        --define "_binary_payload w6.xzdio" \
        "$out/newastro.spec"
    rm -rf "$out/rpmbuild" "$out/newastro.spec"
fi
rm -rf "$stage"

if $deb; then echo "Deb: $pkg"; fi
if $rpm; then echo "Rpm: $out/newastro-$version-1.$rpm_arch.rpm"; fi
