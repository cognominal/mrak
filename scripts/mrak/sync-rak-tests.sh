#!/bin/bash
# Copy rak's tests into t/rak/, pinned to one rak commit.
#
#   scripts/mrak/sync-rak-tests.sh [RAK_REPO] [REF]
#
# RAK_REPO defaults to ~/git/cognominal---rak, REF to the `rak` branch. Files are
# read from the commit with `git show`, never from a working tree, so uncommitted
# rak work is not copied. The copy keeps rak's own paths under t/rak/ (t/rak/t/<group>/rak/…,
# t/rak/t/packages/…): tests run with t/rak/ as their working directory, where rak's
# cwd-relative `use lib 't/packages/…'` and `$*PROGRAM.parent(4)` still resolve.
# t/rak/RAK_COMMIT records the commit. t/rak/ is read-only otherwise: change rak, then
# sync again (ADR mrak-0001). rak's GLOSSARY.md is merged into mrak's from the same
# commit (merge-rak-glossary.py).
#
# rak's shell runtime (the Rak*.rakumod files of its setting) is copied, verbatim
# and from the same commit, into src/runtime/rak/setting/, where mrak prepends it
# to the rak units that use it (ADR mrak-0004). It is read-only too.

set -euo pipefail

repo="${1:-$HOME/git/cognominal---rak}"
ref="${2:-rak}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
dest="$root/t/rak"

commit="$(git -C "$repo" rev-parse --verify "$ref^{commit}")"

# The tests: every file under a t/<group>/rak/ folder.
mapfile -t files < <(git -C "$repo" ls-tree -r --name-only "$commit" t | grep -E '^t/[^/]+/rak/')
# The fixture packages they name, e.g. use lib 't/packages/RakHTTPFixture/lib'.
mapfile -t pkgs < <(for f in "${files[@]}"; do git -C "$repo" show "$commit:$f"; done \
    | grep -oE "t/packages/[A-Za-z0-9_-]+" | sort -u)
for p in "${pkgs[@]}"; do
    mapfile -t -O "${#files[@]}" files < <(git -C "$repo" ls-tree -r --name-only "$commit" "$p")
done

rm -rf "$dest/t"
for f in "${files[@]}"; do
    mkdir -p "$dest/$(dirname "$f")"
    git -C "$repo" show "$commit:$f" > "$dest/$f"
done
printf '%s\n' "$commit" > "$dest/RAK_COMMIT"

# The shell runtime, in the order of rak's core_sources.
setting="$root/src/runtime/rak/setting"
mkdir -p "$setting"
rm -f "$setting"/*.rakumod
mapfile -t runtime < <(git -C "$repo" show "$commit:tools/templates/6.c/core_sources" \
    | grep -E '^src/core\.c/Rakudo/Internals/Rak[A-Za-z]*\.rakumod$')
for f in "${runtime[@]}"; do
    git -C "$repo" show "$commit:$f" > "$setting/$(basename "$f")"
done
printf '%s\n' "${runtime[@]##*/}" > "$setting/ORDER"
git -C "$repo" show "$commit:GLOSSARY.md" | "$root/scripts/mrak/merge-rak-glossary.py" "$commit"

echo "copied ${#files[@]} files from rak $(git -C "$repo" log -1 --format='%h %s' "$commit")"
