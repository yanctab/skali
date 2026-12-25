#!/usr/bin/env bash
# Makes this machine and the user's browsers trust the local cluster's
# certificate authority (ADR 0026). Only the certificate is added, never the key.
source "$(dirname "$0")/lib.sh"

certificate="$SKALI_AUTHORITY_DIR/ca.crt"
[[ -f "$certificate" ]] || die "there is no local certificate authority yet: run 'just cluster-up' first"
command -v certutil > /dev/null 2>&1 || die "certutil is not installed: run 'just setup'"
