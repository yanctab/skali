#!/bin/sh
# Stands in for pandoc, through a symlink in a folder of its own. The first
# time it is called it says which process it is and never ends; after that it
# is pandoc.
dir=$(dirname "$0")
if mkdir "$dir/stalled" 2> /dev/null; then
    echo $$ > "$dir/pid"
    exec sleep 60
fi
exec pandoc "$@"
