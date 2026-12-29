#!/usr/bin/env bash
# Joins the images of the platforms, pushed by digest and checked (.github/workflows/image.yml), under tags. The tags
# come one per line on the standard input and may be in other registries, to which the images are copied.
# The file names the images, one platform per line: `linux/amd64 <image>@sha256:<digest>`. Each must hold the labels of this
# version and commit, so nothing else is published should the file be of another release.
#
# Usage: tooling/docker/publish-tags.sh <version> <commit> <file with the images>
set -euo pipefail

usage="usage: publish-tags.sh <version> <commit> <file with the images>"
VERSION="${1:?$usage}"
COMMIT="${2:?$usage}"
FILE="${3:?$usage}"

image_for() {
  local image
  image="$(awk -v platform="$1" '$1 == platform { print $2 }' "$FILE")"
  [[ "$image" =~ ^[^[:space:]]+@sha256:[0-9a-f]{64}$ ]] || { echo "$FILE names no image for $1: '$image'" >&2; return 1; }
  echo "$image"
}
AMD64="$(image_for linux/amd64)"
ARM64="$(image_for linux/arm64)"

mapfile -t tags < <(grep -v '^[[:space:]]*$')
[ "${#tags[@]}" -gt 0 ] || { echo "No tags were given" >&2; exit 64; }

# The platforms are read before a tag exists: a wrong or missing one must not be published.
expect() {
  local found
  # Attestations are entries for the platform unknown/unknown.
  found="$(docker buildx imagetools inspect --raw "$1" \
    | jq -r '[.manifests[]?.platform | "\(.os)/\(.architecture)" | select(. != "unknown/unknown")] | sort | join(" ")')"
  [ "$found" = "$2" ] || { echo "$1 holds '$found', not '$2'" >&2; exit 1; }
}
expect_release() {
  local found
  found="$(docker buildx imagetools inspect "$1" --format '{{json .Image}}' \
    | jq -r '[.. | objects | .Labels? // empty] | first
        | "\(."org.opencontainers.image.version") \(."org.opencontainers.image.revision")"')"
  [ "$found" = "$VERSION $COMMIT" ] || { echo "$1 is '$found', not '$VERSION $COMMIT'" >&2; exit 1; }
}
expect "$AMD64" linux/amd64
expect "$ARM64" linux/arm64
expect_release "$AMD64"
expect_release "$ARM64"

for tag in "${tags[@]}"; do
  docker buildx imagetools create --tag "$tag" "$AMD64" "$ARM64"
  expect "$tag" "linux/amd64 linux/arm64"
done
