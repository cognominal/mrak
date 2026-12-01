#!/usr/bin/env bash
# Build mutsu for the browser into site-mrak/public/pkg/ (git-ignored).
#
# Needs the wasm32 target and wasm-pack (with wasm-opt beside it):
#   rustup target add wasm32-unknown-unknown
#   .github/scripts/install-wasm-pack.sh
# Pass --dev to skip wasm-opt (a much faster build, a larger module).
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"

root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
cd "$root"

profile=--release
[[ ${1:-} == --dev ]] && profile=--dev

wasm-pack build "$profile" --target web --no-typescript \
  --out-dir site-mrak/public/pkg --out-name mutsu \
  --no-default-features --features wasm
# wasm-pack writes npm metadata and a .gitignore of its own; the site needs
# only the bindings and the module.
rm -f site-mrak/public/pkg/{package.json,.gitignore,README.md,LICENSE*}
