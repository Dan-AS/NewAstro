# Keeps this computer's folder names, and with them the user name, out of the
# programs that the build scripts package. Sourced by them, with $root set:
#
#   source scripts/hide-paths.sh
#   hide_paths [extra rustc flags...]   before `cargo build`
#   check_paths <file>...               on the finished programs
#
# Written for the bash 3.2 of macOS too.

# rustc puts source paths in panic messages: shorten them. Also leaves out the
# repository's own ephe folder as a place to look for the ephemeris files
# (NEWASTRO_PACKAGED, in crates/jyotish/src/ephemeris.rs).
hide_paths() {
    local sep=$'\x1f' flags="" flag
    # The last prefix that matches wins, so the most specific comes last.
    for flag in ${RUSTFLAGS:-} "$@" \
        "--remap-path-prefix=$HOME=/home" \
        "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo" \
        "--remap-path-prefix=$root=/newastro"; do
        flags="${flags:+$flags$sep}$flag"
    done
    # This form, unlike RUSTFLAGS, allows spaces in the paths.
    export CARGO_ENCODED_RUSTFLAGS="$flags"
    export NEWASTRO_PACKAGED=1
}

# Fails if a program still names the home folder or the repository's, as a path
# or as part of a symbol (where MinGW turns the punctuation into "_").
check_paths() {
    local file path found=0
    for file in "$@"; do
        [[ -f "$file" ]] || { echo "Missing: $file" >&2; return 1; }
        for path in "$HOME/" "$root/" "$(printf '%s' "$root/" | tr -c 'A-Za-z0-9' '_')"; do
            if LC_ALL=C grep -aqF -- "$path" "$file"; then
                echo "$file contains the private path $path" >&2
                found=1
            fi
        done
    done
    (( found == 0 )) || return 1
    echo "No private paths in: $*"
}
