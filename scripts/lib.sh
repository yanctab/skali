# Shared by the scripts behind the just recipes. Sourced, not run.
#
# REPO_DIR   the repo being worked on: skali itself, or a variant repo
# SKALI_DIR  where skali is: the same folder, or the `skali/` submodule

set -euo pipefail

SKALI_DIR="${SKALI_DIR:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
REPO_DIR="${REPO_DIR:-$(pwd)}"
export SKALI_DIR REPO_DIR

die() {
    echo "error: $*" >&2
    exit 1
}

is_tile_id() {
    [[ "$1" =~ ^[a-z][a-z0-9]*$ ]]
}

# The folders that can hold tiles: the repo's own, then skali's generic
# ones (the same folder when the repo is skali itself).
tile_roots() {
    echo "$REPO_DIR/tiles"
    if [[ "$SKALI_DIR" != "$REPO_DIR" ]]; then
        echo "$SKALI_DIR/tiles"
    fi
}

# Prints the folder of tile <id>. A tile id may exist in only one place.
find_tile() {
    local id="$1" found=() root
    while IFS= read -r root; do
        [[ -d "$root/$id" ]] && found+=("$root/$id")
    done < <(tile_roots)
    case ${#found[@]} in
        0) die "tile '$id' not found in: $(tile_roots | tr '\n' ' ')" ;;
        1) echo "${found[0]}" ;;
        *) die "tile id '$id' exists in more than one place: ${found[*]}" ;;
    esac
}

# Prints the tile ids listed in variants/<variant>.toml, one per line.
variant_tiles() {
    local variant="$1" file="$REPO_DIR/variants/$1.toml" list id
    [[ -f "$file" ]] || die "no such variant: $file"
    list="$(grep -v '^[[:space:]]*#' "$file" | tr '\n' ' ' | sed -n 's/.*tiles[[:space:]]*=[[:space:]]*\[\([^]]*\)\].*/\1/p')"
    grep -v '^[[:space:]]*#' "$file" | tr '\n' ' ' | grep -q 'tiles[[:space:]]*=[[:space:]]*\[' ||
        die "$file has no 'tiles = [...]' list"
    for id in $(tr ',' ' ' <<< "$list" | tr -d '"'"'"); do
        is_tile_id "$id" || die "$file: '$id' is not a valid tile id (lowercase letters and digits, starting with a letter)"
        echo "$id"
    done
}

# The variants of this repo, one name per line.
variants() {
    local f
    for f in "$REPO_DIR"/variants/*.toml; do
        [[ -e "$f" ]] && basename "$f" .toml
    done
}
