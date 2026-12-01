#!/usr/bin/env bash
# Publish site-mrak to https://cognominal.github.io/mrak/ by replacing the
# `gh-pages` branch of origin with a single commit holding `dist/`.
#
# Actions are off on the fork, so this runs by hand after `bun run wasm` (the
# wasm in public/pkg/ must be current: the script does not rebuild it).
set -euo pipefail

site=$(cd "$(dirname "$0")/.." && pwd)
root=$(git -C "$site" rev-parse --show-toplevel)
[[ -f $site/public/pkg/mutsu_bg.wasm ]] || { echo "no public/pkg/: run 'bun run wasm' first" >&2; exit 1; }

cd "$site"
bun run build

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp -r dist/. "$stage/"
touch "$stage/.nojekyll"   # serve files as they are, no Jekyll pass

src=$(git -C "$root" rev-parse --short HEAD)
git -C "$stage" init -q -b gh-pages
git -C "$stage" add -A
git -C "$stage" commit -q -m "site-mrak built from mrak $src"
git -C "$stage" push -q -f "$(git -C "$root" remote get-url origin)" gh-pages
echo "published: https://cognominal.github.io/mrak/"
