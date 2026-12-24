#!/bin/sh
# Stands in for pdftotext, through a symlink in a folder of its own: one that
# needs more than 96 MiB of memory, and ends by a signal when it may not have
# it, as poppler does.
if [ "$(ulimit -v)" != unlimited ] && [ "$(ulimit -v)" -le 98304 ]; then
    kill -ABRT $$
fi
exec pdftotext "$@"
