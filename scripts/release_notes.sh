#!/usr/bin/env bash
# Gate and release notes of a tagged build: fails unless TAG is "v" + VERSION and the changelog has
# a section for it, else prints that section.
# Usage: release_notes.sh TAG VERSION [CHANGELOG]
set -euo pipefail

tag=$1
version=$2
changelog=${3:-CHANGELOG.md}

if [ "$tag" != "v$version" ]; then
    echo "tag $tag does not match version $version in Cargo.toml" >&2
    exit 1
fi

# Lines between the "## [vX.Y.Z]" heading and the next one, without leading blank lines.
notes="$(awk -v head="## [$tag]" \
    '/^## \[/ { found = index($0, head) == 1; next } found' "$changelog" | sed '/./,$!d')"

if [ -z "$notes" ]; then
    echo "CHANGELOG $changelog has no section for $tag" >&2
    exit 1
fi
printf '%s\n' "$notes"
