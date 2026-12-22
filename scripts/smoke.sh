#!/usr/bin/env bash
# The browser smoke test, in the skali repo only: builds the demo variant,
# gives it a migrated database of its own next to the one at
# SKALI_DATABASE_URL, serves the program and the built frontend on free
# ports and runs the Playwright test in frontend/smoke against them. The
# servers are stopped and the database dropped when the script ends.
source "$(dirname "$0")/lib.sh"

variant=demo
"$SKALI_DIR/scripts/build.sh" "$variant" --quiet > /dev/null
program="$REPO_DIR/target/variant/$variant/debug/skali"
admin_url="$(database_url)"

database="skali_smoke_$$_$RANDOM"
base="${admin_url%%\?*}"
query=""
[[ "$admin_url" == *\?* ]] && query="?${admin_url#*\?}"

psql_admin() { psql -X -q -v ON_ERROR_STOP=1 "$admin_url" "$@"; }

servers=()
clean_up() {
    if ((${#servers[@]})); then
        kill "${servers[@]}" 2> /dev/null || true
        wait "${servers[@]}" 2> /dev/null || true
    fi
    psql_admin -c "DROP DATABASE IF EXISTS \"$database\" WITH (FORCE)" > /dev/null 2>&1 || true
}
trap clean_up EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

psql_admin -c "CREATE DATABASE \"$database\"" > /dev/null ||
    die "smoke test: could not create the database $database"

free_port() {
    node -e 'const server = require("net").createServer();
        server.listen(0, "127.0.0.1", () => { console.log(server.address().port); server.close(); });'
}
api_port="$(free_port)"
web_port="$(free_port)"

export SKALI_DATABASE_URL="${base%/*}/$database$query"
export SKALI_ADDR="127.0.0.1:$api_port"
# The address the browser uses: the program refuses writes from any other
export SKALI_PUBLIC_URL="http://localhost:$web_port"
export SKALI_ENVIRONMENT=development
log="$REPO_DIR/.skali/smoke.log"

"$program" migrate > "$log" 2>&1 && "$program" seed >> "$log" 2>&1 || {
    cat "$log" >&2
    die "smoke test: could not prepare the database"
}

"$program" serve >> "$log" 2>&1 &
servers+=($!)
# The built frontend, with the same /api proxy as `just dev`
(cd "$SKALI_DIR/frontend/ui" && exec node_modules/.bin/vite preview --port "$web_port" --strictPort \
    --outDir "$REPO_DIR/target/variant/$variant/frontend") >> "$log" 2>&1 &
servers+=($!)

ready=false
for _ in $(seq 1 60); do
    kill -0 "${servers[@]}" 2> /dev/null || break
    if curl -fsS "$SKALI_PUBLIC_URL/api/healthz" > /dev/null 2>&1; then
        ready=true
        break
    fi
    sleep 0.5
done
$ready || {
    cat "$log" >&2
    die "smoke test: the program and the frontend did not come up"
}

# Downloads the browser only when it is missing; its system packages come
# with `just setup`
cd "$SKALI_DIR/frontend/smoke"
node_modules/.bin/playwright install --only-shell chromium
SKALI_SMOKE_URL="$SKALI_PUBLIC_URL" node_modules/.bin/playwright test || {
    cat "$log" >&2
    die "smoke test failed"
}
echo "ok   smoke test"
