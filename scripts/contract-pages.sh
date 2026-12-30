#!/usr/bin/env bash
# contract-pages.sh <variant>: the page contract test (ADR 0014).
#
# The pages each tile exports must match the page routes its backend declares,
# as the built variant program describes them. Needs what `just build` leaves:
# the program, the page registry and the frontend packages.
#
# The same check fails when the server and the kit do not know the same
# languages (ADR 0032).
source "$(dirname "$0")/lib.sh"

variant="${1:?usage: contract-pages.sh <variant>}"

"$REPO_DIR/target/variant/$variant/debug/skali" describe --json |
    (cd "$SKALI_DIR/frontend/ui" && node check-pages.mjs "$REPO_DIR/.skali/pages/$variant.ts")
echo "ok   variant $variant: pages match the declared routes, and server and kit know the same languages"
