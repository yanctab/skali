#!/bin/sh
# Stands in for pandoc, through a symlink in a folder of its own. It takes a
# while, and fails if it is called while it runs already.
dir=$(dirname "$0")
mkdir "$dir/running" 2> /dev/null || exit 1
sleep 0.5
pandoc "$@"
status=$?
rmdir "$dir/running"
exit $status
