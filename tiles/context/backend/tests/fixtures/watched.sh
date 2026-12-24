#!/bin/sh
# Stands in for pandoc, through a symlink in a folder of its own. It is pandoc,
# working in `work` of that folder, which is also where its temporary files go.
work=$(dirname "$0")/work
mkdir -p "$work" && cd "$work" || exit 1
TMPDIR=$work exec pandoc "$@"
