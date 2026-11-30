#!/bin/bash
# `make mrak-test`: mrak's own tests (t/mrak/), then the copied rak tests that mrak
# passes (the files listed in mrak-test-whitelist.txt, run from t/rak/).
#
# A rak test joins the whitelist when prove passes it cleanly; never remove one
# because of a regression, fix the regression.

set -uo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
run="$root/scripts/mrak/run-test"
status=0

mapfile -t own < <(find "$root/t/mrak" -type f \( -name '*.t' -o -name '*.rak' -o -name '*.raku' \) 2>/dev/null | sort)
if [ "${#own[@]}" -gt 0 ]; then
    (cd "$root" && prove -e "$run" "${own[@]}") || status=1
else
    echo "t/mrak/: no tests yet"
fi

mapfile -t rak < <(grep -vE '^\s*(#|$)' "$root/mrak-test-whitelist.txt")
if [ "${#rak[@]}" -gt 0 ]; then
    (cd "$root/t/rak" && prove -e "$run" "${rak[@]}") || status=1
else
    echo "mrak-test-whitelist.txt: no rak tests pass yet"
fi

exit $status
