#!/usr/bin/env bash
# Hexagonal core rule (CONTEXT.md "Architecture"): adapters call use cases, never the building blocks below them.
# Fails when one of the functions is called outside romhop-core's sources, or no longer exists in core.
set -euo pipefail
cd "$(dirname "$0")/.."

core=crates/romhop-core/src
status=0
for name in download_rom download_game discard_partial run_upload_batch upload_game download_cover; do
    if ! grep -rqE "fn ${name}\b" "$core"; then
        echo "check_core_rule: '${name}' is gone from ${core}; update the list in $0" >&2
        status=1
    fi
    if grep -rnE "\b${name}\(" crates/*/src \
        | grep -v "^${core}/"; then
        echo "check_core_rule: '${name}' is a core building block; call the use case in romhop-core instead" >&2
        status=1
    fi
done
exit "$status"
