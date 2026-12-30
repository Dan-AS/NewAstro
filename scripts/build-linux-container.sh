#!/usr/bin/env bash
# Build the Linux packages for other people's computers on this machine: runs
# scripts/build-linux.sh in an Ubuntu 22.04 container, for its older glibc
# (2.35) and its rpmbuild, then installs the packages on Debian and Fedora to
# check their dependencies. Local version of .github/workflows/linux.yml.
#
#   scripts/build-linux-container.sh               test, build and check both packages
#   scripts/build-linux-container.sh --skip-tests  only build them
#
# Output: target/linux/newastro_<version>_amd64.deb and
# target/linux/newastro-<version>-1.x86_64.rpm.
#
# Needs: podman (Debian/Ubuntu: apt install podman), run as a normal user, and
# the internet the first time.
set -euo pipefail

skip_tests=false
case "${1:-}" in
    "") ;;
    --skip-tests) skip_tests=true ;;
    *) echo "Usage: $0 [--skip-tests]" >&2; exit 1 ;;
esac
command -v podman >/dev/null || { echo "Missing podman (see the comment at the top of $0)" >&2; exit 1; }

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

# Ubuntu 22.04 with the compiler, the package tools and this machine's version
# of Rust. Built once, and again when that version changes.
rust="$(rustc --version | cut -d' ' -f2)"
image="localhost/newastro-linux-build:rust-$rust"
if ! podman image exists "$image"; then
    echo "==> Preparing the build container (Rust $rust)"
    podman build -t "$image" --build-arg "RUST=$rust" - <<'CONTAINERFILE'
FROM docker.io/library/ubuntu:22.04
RUN apt-get update \
 && apt-get install -y --no-install-recommends build-essential ca-certificates curl pkg-config rpm \
 && rm -rf /var/lib/apt/lists/*
# Not /root: check_paths (scripts/hide-paths.sh) would take the program's own
# "/root/" texts for the home folder.
ENV HOME=/home/build RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN mkdir -p /home/build
ARG RUST
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain "$RUST"
CONTAINERFILE
    # The images for earlier versions of Rust, over 1 GB each.
    podman images --format '{{.Repository}}:{{.Tag}}' | grep '^localhost/newastro-linux-build:' |
        grep -vxF "$image" | xargs -r podman rmi || true
fi

# The repository is read-only in the container, which has its own target
# folder: programs built with the two systems' libraries don't mix.
work="$root/target/linux-container"
out="$root/target/linux"
mkdir -p "$work" "$out"
in_container() {
    podman run --rm --security-opt label=disable \
        -v "$root:/newastro-build:ro" -v "$work:/newastro-build/target" \
        -v newastro-cargo-registry:/opt/cargo/registry \
        -w /newastro-build "$image" "$@"
}

if ! $skip_tests; then
    echo "==> Testing calculations"
    in_container cargo test --release -p jyotish -p places
fi
echo "==> Building the packages"
in_container scripts/build-linux.sh

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
arch="$(uname -m)"
case "$arch" in x86_64) deb_arch=amd64 ;; *) deb_arch=arm64 ;; esac
deb="newastro_${version}_$deb_arch.deb"
rpm="newastro-$version-1.$arch.rpm"

if ! $skip_tests; then
    echo "==> Installing them on Debian 12 and Fedora"
    # Every library must be found, too.
    check='ldd /usr/bin/newastro; ! ldd /usr/bin/newastro | grep "not found"'
    podman run --rm --security-opt label=disable -v "$work/linux:/pkg:ro" docker.io/library/debian:12 sh -ec "
        apt-get update -q
        apt-get install -y -q --no-install-recommends /pkg/$deb
        $check" > "$work/debian.log" 2>&1 &
    debian=$!
    podman run --rm --security-opt label=disable -v "$work/linux:/pkg:ro" registry.fedoraproject.org/fedora:latest sh -ec "
        dnf install -y --setopt=install_weak_deps=False /pkg/$rpm
        $check" > "$work/fedora.log" 2>&1 &
    fedora=$!
    failed=0
    wait "$debian" || { tail -n 20 "$work/debian.log" >&2; echo "The .deb failed on Debian 12 ($work/debian.log)" >&2; failed=1; }
    wait "$fedora" || { tail -n 20 "$work/fedora.log" >&2; echo "The .rpm failed on Fedora ($work/fedora.log)" >&2; failed=1; }
    (( failed == 0 )) || exit 1
    echo "Both install."
fi

cp "$work/linux/$deb" "$work/linux/$rpm" "$out/"
echo "Deb: $out/$deb"
echo "Rpm: $out/$rpm"
