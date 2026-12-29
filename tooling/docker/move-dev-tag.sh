#!/usr/bin/env bash
# Moves the tag `dev` to a published version (docs/releasing.md "Images"): the newest beta, or a release that is newer than it. It
# never goes back to an older commit, whoever comes last. Runs in a clone with the whole history.
#
# Usage: tooling/docker/move-dev-tag.sh <version> <commit> <image without a tag>
set -euo pipefail

usage="usage: move-dev-tag.sh <version> <commit> <image>"
VERSION="${1:?$usage}"
COMMIT="${2:?$usage}"
IMAGE="${3:?$usage}"
# shellcheck source=tooling/docker/image-revision.sh
source "$(dirname "$0")/image-revision.sh"

revision="$(image_revision "$IMAGE:dev")"
# Of one commit the release counts more than its beta.
if [ "$revision" = "$COMMIT" ] && [[ "$VERSION" != *-* ]]; then revision=""; fi
if [ -n "$revision" ] && git merge-base --is-ancestor "$COMMIT" "$revision"; then
  echo "$IMAGE:dev stays with $revision, which holds $COMMIT"
else
  docker buildx imagetools create --tag "$IMAGE:dev" "$IMAGE:$VERSION"
fi
