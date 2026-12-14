#!/usr/bin/env bash
# Keeps this repository on the newest GPUI Kit, and tells when GPUI itself handles Arabic.
#
#   ./upgrade.sh                   check the newest gpui-kit (changes nothing)
#   ./upgrade.sh check [VERSION]   check a given gpui-kit version (changes nothing)
#   ./upgrade.sh apply [VERSION]   move this repository to that version
#   ./upgrade.sh finish VERSION    go on after fixing the conflicts `apply` left (*.rej)
#
# check:
#   1. the crate versions that gpui-kit asks for (gpui, gpui_platform_apple, gpui-base);
#   2. the Arabic checks (checks/) against those crates as published, without the patches.
#      A check that passes there is FIXED UPSTREAM: its patch is no longer needed;
#   3. each file of patches/*.patch against the published code: already there word for word,
#      applies, or conflicts;
#   4. the Arabic checks with the patches applied: all must pass.
# apply: replaces the three crates by the published ones of VERSION, applies the patches,
#   updates the version pins, builds, runs the checks and writes the patches again.
#
# Work files and builds: target/upgrade/. macOS only (the checks shape text with CoreText).
# Exit code: 0 all well; 1 something to do (conflict, failing check, error); 3 all well and
# some fix is now upstream.
set -euo pipefail
cd "$(dirname "$0")"
ROOT=$PWD
WORK=$ROOT/target/upgrade
CRATES=(gpui gpui_platform_apple gpui-base)
export CARGO_TARGET_DIR=$WORK/build # shared, so crates.io dependencies compile once
# GPUI's debug info and incremental caches take gigabytes per build; the checks need neither.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0

die() { echo "upgrade.sh: $*" >&2; exit 1; }
[ "$(uname)" = Darwin ] || die "macOS only: the Arabic checks shape text with CoreText"

# ---- versions ---------------------------------------------------------------------------------

current_kit() { sed -n 's/^gpui-kit = { version = "=\([0-9.]*\)".*/\1/p' gpui-arabic/Cargo.toml | head -n 1; }
current_versions() { # gpui gpui_platform_apple gpui-base of the patched copies here
    for c in "${CRATES[@]}"; do sed -n 's/^version = "\(.*\)"$/\1/p' "$c/Cargo.toml" | head -n 1; done | xargs
}

latest_kit() {
    curl -sSf -H "User-Agent: gpui-arabic-upgrade" https://crates.io/api/v1/crates/gpui-kit |
        python3 -I -c 'import json, sys; print(json.load(sys.stdin)["crate"]["max_stable_version"])'
}

# The versions of gpui, gpui_platform_apple and gpui-base that gpui-kit $1 brings (as an app gets them).
resolve() {
    local dir=$WORK/resolve-$1
    rm -rf "$dir" && mkdir -p "$dir/src" && : > "$dir/src/lib.rs"
    printf '[package]\nname = "resolve"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\ngpui-kit = "=%s"\n\n[workspace]\n' \
        "$1" > "$dir/Cargo.toml"
    (cd "$dir" && cargo generate-lockfile -q) || die "gpui-kit $1 does not resolve"
    for c in "${CRATES[@]}"; do
        awk -v n="$c" '$0 == "name = \"" n "\"" { getline; gsub(/version = |"/, ""); print; exit }' "$dir/Cargo.lock"
    done | xargs
}

# The published crate $1 version $2 unpacked as $3/$1.
fetch() {
    local tmp
    mkdir -p "$3" && tmp=$(mktemp -d "$WORK/fetch.XXXXXX")
    curl -sSfL "https://static.crates.io/crates/$1/$1-$2.crate" | tar -xzf - -C "$tmp"
    rm -rf "${3:?}/$1" && mv "$tmp/$1-$2" "$3/$1" && rmdir "$tmp"
}

# ---- the Arabic checks ------------------------------------------------------------------------

# A workspace $1 with checks/ for gpui-kit $2 (gpui_platform_apple $3, gpui $4); with $5,
# [patch] to the crates in that directory.
checks_workspace() {
    local dir=$1 kit=$2 apple=$3 gpui=$4 patched=${5:-}
    rm -rf "$dir" && mkdir -p "$dir/example"
    rsync -a checks "$dir/" && rsync -a example/assets "$dir/example/"
    sed -i '' -e "s/^gpui-kit = { version = \"=[0-9.]*\"/gpui-kit = { version = \"=$kit\"/" \
        -e "s/^gpui_platform_apple = \"=[0-9.]*\"/gpui_platform_apple = \"=$apple\"/" \
        -e "s/^gpui_renderer_wgpu = \"=[0-9.]*\"/gpui_renderer_wgpu = \"=$gpui\"/" "$dir/checks/Cargo.toml"
    {
        printf '[workspace]\nresolver = "2"\nmembers = ["checks"]\n'
        if [ -n "$patched" ]; then
            printf '\n[patch.crates-io]\n'
            for c in "${CRATES[@]}"; do printf '%s = { path = "%s/%s" }\n' "$c" "$patched" "$c"; done
        fi
    } > "$dir/Cargo.toml"
}

# Builds and runs the checks of workspace $1: $1/checks.txt, $1/build.log. 1 if it does not build.
# Also the real clicks (`real`: a window on screen for a few seconds, driven by GPUI Kit's
# driver). With $2 (`cosmic`) also with cosmic-text, the text system of Linux and the browser.
run_checks() {
    : > "$1/checks.txt"
    (cd "$1" && cargo build -q -p arabic-checks) > "$1/build.log" 2>&1 || return 1
    (cd "$1" && cargo run -q -p arabic-checks) > "$1/checks.txt" 2>> "$1/build.log" || true
    (cd "$1" && cargo run -q -p arabic-checks -- real) >> "$1/checks.txt" 2>> "$1/build.log" || true
    if [ -n "${2:-}" ]; then
        (cd "$1" && cargo run -q -p arabic-checks -- cosmic) >> "$1/checks.txt" 2>> "$1/build.log" || true
    fi
}

# The checks' result lines of $1/checks.txt, as "id pass|fail text".
results() { sed -n 's/^CHECK //p' "$1/checks.txt"; }

# Why workspace $1 did not build, in one line.
build_failure() {
    if grep -qE "E0658|requires rustc|is not yet stable|unstable library feature" "$1/build.log"; then
        echo "  does not build: these crates need a newer Rust than $(rustc --version | cut -d' ' -f2)"
        echo "  (rustup update stable, or RUSTUP_TOOLCHAIN=<version> ./upgrade.sh ...); $1/build.log"
    else
        echo "  does not build: see $1/build.log"
    fi
}

# ---- the patches against published code ---------------------------------------------------------

# Splits patches/$1.patch into one patch per source file: $2/001.patch, ...
split_patch() {
    rm -rf "$2" && mkdir -p "$2"
    awk -v out="$2" '/^diff / { n++; f = sprintf("%s/%03d.patch", out, n) } n { print > f }' "patches/$1.patch"
}

# For each file of patches/$1.patch against the published crate in $2/$1: "upstream FILE"
# (the change is already there word for word), "applies FILE" or "conflict FILE".
classify() {
    local parts=$WORK/parts/$1 p file
    split_patch "$1" "$parts"
    for p in "$parts"/*.patch; do
        file=$(sed -n 's|^+++ b/[^/]*/\([^[:space:]]*\).*|\1|p' "$p" | head -n 1)
        if patch -p1 -R -f -s --dry-run -d "$2" < "$p" > /dev/null 2>&1; then
            echo "upstream $file"
        elif patch -p1 -f -s --dry-run -d "$2" < "$p" > /dev/null 2>&1; then
            echo "applies $file"
        else
            echo "conflict $file"
        fi
    done
}

# Applies patches/$1.patch to the crate in $2/$1; the failed hunks stay as *.rej files.
apply_patch() {
    patch -p1 -f -s -d "$2" < "patches/$1.patch" > /dev/null 2>&1 || true
    find "$2/$1" -name '*.orig' -delete
}

# ---- check ------------------------------------------------------------------------------------

check() {
    local kit=${1:-$(latest_kit)} gpui apple base dir status=0
    read -r gpui apple base <<< "$(resolve "$kit")"
    dir=$WORK/$kit
    echo "gpui-kit $kit: gpui $gpui, gpui_platform_apple $apple, gpui-base $base"
    echo "this repository: gpui-kit $(current_kit) ($(current_versions | sed 's/ /, /g'))"
    echo

    echo "Arabic in the published crates (no patches):"
    checks_workspace "$dir/published" "$kit" "$apple" "$gpui"
    local fixed=()
    if run_checks "$dir/published"; then
        while read -r id result what; do
            if [ "$result" = pass ]; then
                fixed+=("$id")
                printf '  FIXED UPSTREAM  %-20s %s\n' "$id" "$what"
            else
                printf '  still broken    %-20s %s\n' "$id" "${what%%:*}"
            fi
        done < <(results "$dir/published")
        [ -s "$dir/published/checks.txt" ] || echo "  the checks stopped early: see $dir/published/build.log"
    else
        build_failure "$dir/published"
        status=1
    fi
    echo

    echo "Patches on the published crates:"
    rm -rf "$dir/pristine" "$dir/patched" && mkdir -p "$dir/pristine" "$dir/patched"
    local conflicts=0 already=()
    for c in "${CRATES[@]}"; do
        local v
        case $c in gpui) v=$gpui ;; gpui_platform_apple) v=$apple ;; gpui-base) v=$base ;; esac
        fetch "$c" "$v" "$dir/pristine"
        local lines applies=0
        lines=$(classify "$c" "$dir/pristine")
        while read -r state file; do
            case $state in
                applies) applies=$((applies + 1)) ;;
                upstream) already+=("$c/$file") ;;
                conflict) conflicts=$((conflicts + 1)); echo "  CONFLICT  $c/$file" ;;
            esac
        done <<< "$lines"
        printf '  %-22s %s files: %s apply\n' "$c $v" "$(wc -l <<< "$lines" | xargs)" "$applies"
        rsync -a "$dir/pristine/$c" "$dir/patched/" && apply_patch "$c" "$dir/patched"
    done
    if [ ${#already[@]} -gt 0 ]; then
        echo "  already in the published code, word for word: ${already[*]}"
    fi
    echo

    if [ "$conflicts" -gt 0 ]; then
        echo "With the patches: not checked ($conflicts conflicting files; './upgrade.sh apply $kit' leaves them as *.rej)"
        status=1
    else
        echo "Arabic with the patches:"
        checks_workspace "$dir/with-patches" "$kit" "$apple" "$gpui" "$dir/patched"
        if run_checks "$dir/with-patches" cosmic; then
            local failing
            failing=$(results "$dir/with-patches" | awk '$2 != "pass"')
            if [ -n "$failing" ] || [ ! -s "$dir/with-patches/checks.txt" ]; then
                echo "$failing" | sed 's/^/  FAILS  /'
                status=1
            else
                echo "  all $(results "$dir/with-patches" | wc -l | xargs) checks pass"
            fi
        else
            build_failure "$dir/with-patches"
            status=1
        fi
    fi
    echo

    if [ ${#fixed[@]} -gt 0 ]; then
        echo "=> Fixed upstream: ${fixed[*]}. The patch parts for these (patches/README.md, 'Checks')"
        echo "   can go: remove them from the patched crates, then ./patches/regenerate.sh."
        [ "$status" -eq 0 ] && status=3
    else
        echo "=> Nothing of the Arabic fixes is upstream yet: the patches are still needed."
    fi
    return "$status"
}

# ---- apply / finish ---------------------------------------------------------------------------

apply() {
    local kit=${1:-$(latest_kit)} gpui apple base
    git diff --quiet && git diff --cached --quiet || die "commit or stash your changes first"
    read -r gpui apple base <<< "$(resolve "$kit")"
    echo "moving to gpui-kit $kit: gpui $gpui, gpui_platform_apple $apple, gpui-base $base"
    for c in "${CRATES[@]}"; do
        local v
        case $c in gpui) v=$gpui ;; gpui_platform_apple) v=$apple ;; gpui-base) v=$base ;; esac
        fetch "$c" "$v" "$ROOT"
        apply_patch "$c" "$ROOT"
    done
    local rejects
    rejects=$(find "${CRATES[@]}" -name '*.rej')
    if [ -n "$rejects" ]; then
        echo
        echo "These parts of the patches did not apply; make the same change by hand, delete the"
        echo ".rej file, then run ./upgrade.sh finish $kit:"
        echo "$rejects" | sed 's/^/  /'
        exit 1
    fi
    finish "$kit"
}

finish() {
    local kit=${1:?"finish VERSION"} old gpui apple base old_gpui old_apple old_base f
    [ -z "$(find "${CRATES[@]}" -name '*.rej')" ] || die "*.rej files left: fix them first"
    old=$(current_kit)
    read -r old_gpui old_apple old_base <<< "$(sed -n 's/.*(gpui \([0-9.]*\), gpui_platform_apple \([0-9.]*\), gpui-base \([0-9.]*\)).*/\1 \2 \3/p' README.md | head -n 1)"
    read -r gpui apple base <<< "$(current_versions)"
    for f in README.md patches/README.md gpui-arabic/Cargo.toml example/Cargo.toml checks/Cargo.toml; do
        sed -i '' -e "s/=$old\"/=$kit\"/g" -e "s/=$old\`/=$kit\`/g" -e "s/gpui-kit $old\([^0-9]\)/gpui-kit $kit\1/g" \
            -e "s/gpui $old_gpui, gpui_platform_apple $old_apple, gpui-base $old_base/gpui $gpui, gpui_platform_apple $apple, gpui-base $base/g" "$f"
    done
    sed -i '' -e "s/^gpui_platform_apple = \"=[0-9.]*\"/gpui_platform_apple = \"=$apple\"/" \
        -e "s/^gpui_renderer_wgpu = \"=[0-9.]*\"/gpui_renderer_wgpu = \"=$gpui\"/" checks/Cargo.toml
    echo "building..."
    cargo build -q --workspace || die "the workspace does not build with gpui-kit $kit: fix it, then run finish again"
    cargo test -q -p gpui-arabic > /dev/null || die "cargo test -p gpui-arabic fails"
    echo "Arabic checks with the patches:"
    if ! cargo run -q -p arabic-checks || ! cargo run -q -p arabic-checks -- cosmic ||
        ! cargo run -q -p arabic-checks -- real; then
        die "some checks fail with gpui-kit $kit: fix the patched crates, then run finish again"
    fi
    ./patches/regenerate.sh
    local tag next
    tag=$(git describe --tags --abbrev=0 2>/dev/null || echo v0.0.0)
    next=$(awk -F. '{ printf "%s.%d.0", $1, $2 + 1 }' <<< "$tag")
    sed -i '' "s/tag = \"$tag\"/tag = \"$next\"/g" README.md # the lines an app copies
    echo
    echo "Done: gpui-kit $kit. Try it (cargo run -p gpui-arabic-example), describe it in"
    echo "patches/README.md if the patches changed, then release:"
    echo "  git add -A && git commit -m 'gpui-kit $kit' && git tag $next && git push --follow-tags"
    echo "Apps: gpui-kit = \"=$kit\" and tag = \"$next\" on the four lines."
}

case ${1:-check} in
    check) check "${2:-}" ;;
    apply) apply "${2:-}" ;;
    finish) finish "${2:-}" ;;
    *) sed -n '2,7p' "$0"; exit 1 ;;
esac
