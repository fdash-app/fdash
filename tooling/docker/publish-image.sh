#!/usr/bin/env bash
# Publishes the images of both platforms that a run of CI built and checked, as they are, under the tag of their version
# (docs/releasing.md "Images"). Each is an OCI archive, `<folder>/<arch>.tar`. First both go to a registry by their digest,
# where nobody finds them, and the tag that joins them comes last: so a tag that is there is whole.
#
# A tag never changes. When this commit made it before, it stays as it is, and the script may run again after any failure. When
# another commit did, it is an error.
#
# Usage: tooling/docker/publish-image.sh <version> <commit> <folder> <image without a tag>...
set -euo pipefail

usage="usage: publish-image.sh <version> <commit> <folder> <image>..."
VERSION="${1:?$usage}"
COMMIT="${2:?$usage}"
FOLDER="${3:?$usage}"
shift 3
[ "$#" -gt 0 ] || { echo "$usage" >&2; exit 64; }
# shellcheck source=tooling/docker/image-revision.sh
source "$(dirname "$0")/image-revision.sh"

digests=() archives=()
for arch in amd64 arm64; do
  archive="oci-archive:$FOLDER/$arch.tar"
  found="$(skopeo inspect --override-arch "$arch" --config "$archive" | jq -r '.config.Labels as $labels
    | "\(.architecture) \($labels."org.opencontainers.image.version") \($labels."org.opencontainers.image.revision")"')"
  if [ "$found" != "$arch $VERSION $COMMIT" ]; then
    echo "$FOLDER/$arch.tar is '$found', not '$arch $VERSION $COMMIT'" >&2
    exit 1
  fi
  archives+=("$archive")
  digests+=("sha256:$(skopeo inspect --raw "$archive" | sha256sum | cut -d' ' -f1)")
done

# Every registry is asked before anything is sent to one.
missing=()
for image in "$@"; do
  revision="$(image_revision "$image:$VERSION")"
  if [ -z "$revision" ]; then
    missing+=("$image")
  elif [ "$revision" = "$COMMIT" ]; then
    echo "$image:$VERSION is there already"
  else
    echo "$image:$VERSION exists already and is of $revision: a published version never changes" >&2
    exit 1
  fi
done

for image in "${missing[@]}"; do
  for index in "${!archives[@]}"; do
    # With the attestations, and byte for byte: another digest would be another image than the checked one.
    skopeo copy --all --preserve-digests --retry-times 3 "${archives[$index]}" "docker://$image@${digests[$index]}"
  done
done
for image in "${missing[@]}"; do
  docker buildx imagetools create --tag "$image:$VERSION" "${digests[@]/#/$image@}"
done
