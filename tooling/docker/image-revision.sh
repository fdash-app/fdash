# shellcheck shell=bash
# For the scripts beside it: `image_revision <image:tag>` prints the commit that an image in a registry is of, and nothing when
# there is no such tag. Any other answer of the registry is an error, never a "no".
image_revision() {
  local answer errors
  errors="$(mktemp)"
  if answer="$(docker buildx imagetools inspect "$1" --format '{{json .Image}}' 2> "$errors")"; then
    rm "$errors"
    jq -er '[.. | .Labels? // empty | ."org.opencontainers.image.revision" // empty] | first' <<< "$answer" && return
    echo "$1 does not say of which commit it is" >&2
    return 1
  fi
  if grep -q "not found" "$errors"; then
    rm "$errors"
    return
  fi
  echo "Nobody knows whether $1 exists: $(cat "$errors")" >&2
  rm "$errors"
  return 1
}
