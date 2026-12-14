#!/bin/sh
# Rewrites patches/<crate>.patch: the differences between the crate published on crates.io
# (the version in its Cargo.toml) and the patched copy in this repository.
# Run it after changing a patched crate: ./patches/regenerate.sh
set -eu
cd "$(dirname "$0")/.."
root=$PWD
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/a" "$tmp/b"
for crate in gpui gpui_platform_apple gpui-base; do
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$crate/Cargo.toml" | head -n 1)
    curl -sSfL "https://static.crates.io/crates/$crate/$crate-$version.crate" | tar -xzf - -C "$tmp"
    mv "$tmp/$crate-$version" "$tmp/a/$crate"
    rsync -a --exclude=target "$crate/" "$tmp/b/$crate/"
    status=0
    (cd "$tmp" && diff -ruN --exclude=target --exclude=.cargo_vcs_info.json --exclude=Cargo.toml.orig --exclude=.cargo-ok \
        "a/$crate" "b/$crate") > "$tmp/$crate.patch" || status=$?
    [ "$status" -le 1 ] || { echo "diff failed for $crate" >&2; exit 1; }
    # Without the file dates, so a patch changes only when the code does.
    perl -pe 's/^((?:---|\+\+\+) \S+)\t.*$/$1/' "$tmp/$crate.patch" > "$root/patches/$crate.patch"
    echo "$crate $version: $(grep -c '^diff ' "$root/patches/$crate.patch") files differ"
done
