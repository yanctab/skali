#!/usr/bin/env bash
# Builds a variant, brings up the local database, migrates it and serves:
# the program, and next to it the frontend dev server with hot reload.
#
#   dev.sh [variant]     (default: the repo's only variant, else demo)
#
# Without a variant the panel config is panel-skali.json, or the chosen
# variant's own where there is no panel-skali.json.
#
# The frontend is served on the port of SKALI_PUBLIC_URL and the program
# listens on SKALI_ADDR: with those and SKALI_DATABASE_URL a second copy runs
# next to the first.
source "$(dirname "$0")/lib.sh"

variant="${1:-}"
panel_flags=()
if [[ -z "$variant" ]]; then
    if [[ -f "$INVOCATION_DIR/panel-skali.json" || -f "$REPO_DIR/panel-skali.json" ]]; then
        panel_flags=(--default-panel)
    fi
    all="$(variants)"
    [[ -n "$all" ]] || die "no variants: there is no .json file in $REPO_DIR/variants"
    if [[ "$(wc -l <<< "$all")" -eq 1 ]]; then
        variant="$all"
    elif grep -qx demo <<< "$all"; then
        variant=demo
    else
        die "usage: just dev <variant>   (variants: $(tr '\n' ' ' <<< "$all"))"
    fi
fi

# The server refuses writes from any other origin than SKALI_PUBLIC_URL, so it
# is also where the frontend is served, and that is on this machine only
export SKALI_PUBLIC_URL="${SKALI_PUBLIC_URL:-$SKALI_DEV_URL}"
export SKALI_ADDR="${SKALI_ADDR:-127.0.0.1:8080}"
[[ "$SKALI_PUBLIC_URL" =~ ^http://localhost:([1-9][0-9]{3,4})/?$ ]] && ((BASH_REMATCH[1] <= 65535)) ||
    die "just dev cannot serve SKALI_PUBLIC_URL=$SKALI_PUBLIC_URL: use http://localhost:<port>, with a port from 1000 to 65535"
port="${BASH_REMATCH[1]}"

# port_taken <port> <address...>: something listens there on one of them
port_taken() {
    node -e 'const [port, ...hosts] = process.argv.slice(1);
        const next = () => {
            const host = hosts.shift();
            if (host === undefined) process.exit(1);
            const server = require("net").createServer();
            // any other error, such as a machine without IPv6, is not a taken port
            server.once("error", (error) => (error.code === "EADDRINUSE" ? process.exit(0) : next()));
            server.listen(Number(port), host, () => server.close(next));
        };
        next();' "$@"
}

# Refuses when a port is taken; neither is ever changed to another one
require_free_ports() {
    local taken="" api_host="${SKALI_ADDR%:*}" api_port="${SKALI_ADDR##*:}"
    api_host="${api_host#[}"
    # localhost may be either of the two
    if port_taken "$port" 127.0.0.1 ::1; then
        taken="port $port, for the frontend, is taken"
    elif [[ "$api_port" == "$port" ]] || port_taken "$api_port" "${api_host%]}"; then
        taken="port $api_port, for the program, is taken"
    fi
    [[ -z "$taken" ]] ||
        die "$taken. Stop what uses it, or give this copy its own SKALI_PUBLIC_URL=http://localhost:<port>, SKALI_ADDR=127.0.0.1:<port> and SKALI_DATABASE_URL (see the README)"
}
require node
require_free_ports

"$SKALI_DIR/scripts/build.sh" "$variant" "${panel_flags[@]}" --panel-note
"$SKALI_DIR/scripts/db.sh" up
export SKALI_DATABASE_URL="${SKALI_DATABASE_URL:-$SKALI_DB_LOCAL_URL}"
export SKALI_ENVIRONMENT="${SKALI_ENVIRONMENT:-development}"
skali="$REPO_DIR/target/variant/$variant/debug/skali"
"$skali" migrate
frontend_install
# again: the build takes long enough for a port to be taken meanwhile
require_free_ports

"$skali" serve &
backend=$!
(cd "$SKALI_DIR/frontend/ui" && SKALI_PAGES="$REPO_DIR/.skali/pages/$variant.ts" exec node_modules/.bin/vite --port "$port" --strictPort) &
frontend=$!

# Neither is left running: when one stops, or on Ctrl-C, both are stopped
trap 'kill "$backend" "$frontend" 2> /dev/null || true; wait' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
wait -n
