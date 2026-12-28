#!/usr/bin/env bash
# Verifies the example deployment end to end on a machine with Docker (README "Verifying the
# example"). It builds the image from this repository, starts a copy of deploy/ under a test domain
# (no hosts file needed: curl resolves the names to 127.0.0.1), and checks that:
#   1. an unauthenticated request to fdash is redirected to the Authelia portal, and the API answers
#      nothing without a session;
#   2. a wrong password is refused;
#   3. after logging in with Authelia, fdash's health and a root listing are reachable;
#   4. without a session only what is below /api/v1/public/ passes Authelia, and fdash itself refuses there whatever has no
#      right token, but for the files of plugin pages;
#   5. fdash publishes no port on the host and sits only on the internal network.
#
# The copy differs from deploy/ only where a test needs it: the domain, Caddy's local certificate
# authority instead of public certificates, one host port on 127.0.0.1, the data folders, and PUID
# and PGID set to the caller (so every file it creates can be removed without root).
# Everything it creates is named fdash-verify-<random> and removed at the end (--keep keeps it).
#
# Usage: deploy/verify.sh [--keep]
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
PREFIX="fdash-verify-$RANDOM$RANDOM"
DOMAIN="fdash-verify.test"
PORT="${FDASH_VERIFY_PORT:-18086}"
WORK="$REPO/.test-tmp/$PREFIX"
IMAGE="$PREFIX:latest"
KEEP="${1:-}"
FILES="https://files.$DOMAIN:$PORT"
AUTH="https://auth.$DOMAIN:$PORT"
CURL=(curl -sk --max-time 10 --resolve "files.$DOMAIN:$PORT:127.0.0.1" --resolve "auth.$DOMAIN:$PORT:127.0.0.1")
failures=0

compose() {
  docker compose --project-directory "$WORK" -f "$WORK/compose.yml" "$@"
}

cleanup() {
  if [ "$KEEP" = "--keep" ]; then
    echo "Kept: project $PREFIX in $WORK, image $IMAGE"
    return
  fi
  compose down --volumes --remove-orphans >/dev/null 2>&1 || true
  docker image rm "$IMAGE" >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS: $*"; }
fail() {
  echo "FAIL: $*" >&2
  failures=$((failures + 1))
}

echo "Building $IMAGE"
docker build -q -t "$IMAGE" "$REPO" >/dev/null

# ---- a copy of the example, adapted to the test ----
mkdir -p "$WORK"
cp -R "$REPO/deploy/." "$WORK/"
rm -rf "$WORK/authelia/secrets" "$WORK/fdash-config"
mkdir -p "$WORK/media/Documents" "$WORK/backup" "$WORK/fdash-config"
echo "verification file" > "$WORK/media/Documents/verify-me.txt"
cp "$REPO/apps/web/public/icons/icon-512.png" "$WORK/media/Documents/picture.png"
for file in "$WORK/compose.yml" "$WORK/Caddyfile" "$WORK/authelia/configuration.yml"; do
  sed -i \
    -e "s#https://auth.example.com#$AUTH#g" \
    -e "s#https://files.example.com#$FILES#g" \
    -e "s#example\.com#$DOMAIN#g" \
    "$file"
done
sed -i \
  -e "s#^name: fdash#name: $PREFIX#" \
  -e "s#image: damson/fdash:0.14#image: $IMAGE#" \
  -e "s#- \"80:80\"#- \"127.0.0.1:$PORT:443\"#" \
  -e "/- \"443:443\"/d" \
  -e "/- \"443:443\/udp\"/d" \
  -e "s#/srv/media:#./media:#" \
  -e "s#/srv/backup:#./backup:#" \
  -e "s#PUID: \"1000\"#PUID: \"$(id -u)\"#" \
  -e "s#PGID: \"1000\"#PGID: \"$(id -g)\"#" \
  "$WORK/compose.yml"
# The example must name the published image, and the test must run the one it built.
grep -q "image: $IMAGE\$" "$WORK/compose.yml" || {
  echo "verify: deploy/compose.yml does not name damson/fdash:0.14, so the built image would not be tested" >&2
  exit 1
}
# Certificates from Caddy's own local authority: the test domain is not public.
printf '{\n\tlocal_certs\n}\n\n' | cat - "$WORK/Caddyfile" > "$WORK/Caddyfile.new"
mv "$WORK/Caddyfile.new" "$WORK/Caddyfile"

"$WORK/generate-secrets.sh" >/dev/null
password="$(docker run --rm authelia/authelia:4.39 authelia crypto rand --length 24 --charset alphanumeric | sed -n 's/^Random Value: //p')"
hash="$(docker run --rm authelia/authelia:4.39 authelia crypto hash generate argon2 --password "$password" | sed -n 's/^Digest: //p')"
sed -i "s#REPLACE-WITH-ARGON2ID-HASH#$hash#" "$WORK/authelia/users_database.yml"

echo "Starting project $PREFIX on 127.0.0.1:$PORT"
compose up -d --quiet-pull >/dev/null 2>&1 || { compose logs; exit 1; }

ready=""
for _ in $(seq 1 60); do
  if "${CURL[@]}" -o /dev/null -w '%{http_code}' "$AUTH/api/health" | grep -q 200 \
    && [ "$(docker inspect -f '{{.State.Health.Status}}' "$(compose ps -q fdash)")" = healthy ]; then
    ready=yes
    break
  fi
  sleep 1
done
if [ -z "$ready" ]; then
  compose logs --tail 50 >&2
  fail "the stack did not become ready within 60 s"
  exit 1
fi

# ---- 1. unauthenticated ----
read -r code location < <("${CURL[@]}" -o /dev/null -H 'Accept: text/html' -w '%{http_code} %{redirect_url}\n' "$FILES/")
if [ "$code" = 302 ] && [[ "$location" == "$AUTH/"* ]]; then
  pass "an unauthenticated browser request is redirected to $AUTH/"
else
  fail "unauthenticated request: expected 302 to $AUTH/, got $code $location"
fi
code="$("${CURL[@]}" -o /dev/null -w '%{http_code}' "$FILES/api/v1/roots")"
if [ "$code" != 200 ]; then
  pass "the API answers $code without a session"
else
  fail "the API answered 200 without a session"
fi
# Authelia compares a rule with the path and the query, so no query may meet the one for plugin pages.
for route in "GET settings?/x/assets/" "GET image-viewer/file-url?path=%2Fmedia&/assets/" "POST image-viewer/disable?/assets/"; do
  code="$("${CURL[@]}" -X "${route%% *}" -H 'X-Fdash: 1' -o /dev/null -w '%{http_code}' "$FILES/api/v1/plugins/${route#* }")"
  if [[ "$code" == 30[23] || "$code" = 401 ]]; then
    pass "Authelia asks for a login for plugins/${route#* } ($code)"
  else
    fail "${route} without a session: got $code"
  fi
done

# ---- 2. wrong password ----
code="$("${CURL[@]}" -o /dev/null -w '%{http_code}' -H 'Content-Type: application/json' \
  -d '{"username":"alice","password":"wrong-password","keepMeLoggedIn":false}' "$AUTH/api/firstfactor")"
if [ "$code" = 401 ]; then pass "a wrong password is refused"; else fail "wrong password: got $code"; fi

# ---- 3. authenticated ----
jar="$WORK/cookies.txt"
code="$("${CURL[@]}" -o /dev/null -w '%{http_code}' -c "$jar" -H 'Content-Type: application/json' \
  -d "{\"username\":\"alice\",\"password\":\"$password\",\"keepMeLoggedIn\":false,\"targetURL\":\"$FILES/\"}" \
  "$AUTH/api/firstfactor")"
if [ "$code" = 200 ]; then pass "logged in with Authelia"; else fail "login: got $code"; fi
health="$("${CURL[@]}" -b "$jar" "$FILES/api/v1/health")"
if [[ "$health" == *'"status":"ok"'* ]]; then pass "fdash health through the proxy: $health"; else fail "health: $health"; fi
roots="$("${CURL[@]}" -b "$jar" "$FILES/api/v1/roots")"
if [[ "$roots" == *'"media"'* && "$roots" == *'"backup"'* ]]; then pass "roots listed"; else fail "roots: $roots"; fi
listing="$("${CURL[@]}" -b "$jar" "$FILES/api/v1/fs/list?path=%2Fmedia%2FDocuments")"
if [[ "$listing" == *'verify-me.txt'* ]]; then pass "the media root lists its files"; else fail "listing: $listing"; fi
page="$("${CURL[@]}" -b "$jar" -o /dev/null -w '%{http_code}' "$FILES/")"
if [ "$page" = 200 ]; then pass "the web app loads"; else fail "web app: got $page"; fi
link="$("${CURL[@]}" -b "$jar" "$FILES/" | grep 'rel="manifest"' || true)"
manifest="$("${CURL[@]}" -b "$jar" "$FILES/manifest.webmanifest")"
if [[ "$link" == *'crossorigin="use-credentials"'* && "$manifest" == *'"start_url"'* ]]; then
  pass "a browser that is logged in gets the manifest"
else
  fail "manifest: $link $manifest"
fi

# ---- 4. without a session: the requests of plugin pages, whose sandboxed frames send no cookies ----
API="$FILES/api/v1"
# What a request without a session is answered: "<code> <the media type>".
answer() { "${CURL[@]}" --path-as-is -o "$WORK/answer" -w '%{http_code} %{content_type}\n' "$@"; }
# A token of fdash, which only a request with the session gets.
token_of() { sed -n 's/.*"token":"\([^"]*\)".*/\1/p'; }
granted() { "${CURL[@]}" -b "$jar" "$API/plugins/image-viewer/$1?path=%2Fmedia%2FDocuments%2Fverify-me.txt" | token_of; }
content_token="$(granted file-url)"
text_token="$(granted text-url)"
picture='{"items":[{"path":{"rootId":"media","segments":["Documents","picture.png"]},"rendition":true}],"edge":128}'
rendition_token="$("${CURL[@]}" -b "$jar" -H 'X-Fdash: 1' -H "Origin: $FILES" -H 'Content-Type: application/json' \
  -d "$picture" "$API/fs/hints" | token_of)"

# passes <route> <its question> <its token> <what the answer has to contain>: the right token is enough, and without
# one, with a forged one, a changed one and one of another purpose fdash refuses the request itself.
passes() {
  local route="$1" question="$2" token="$3" expected="$4" other="$content_token" got wrong name
  if [ -z "$token" ]; then fail "$route: fdash gave no token"; return; fi
  got="$(answer "$API$route?token=$token$question")"
  if [[ "$got" == 200* ]] && grep -qaF -- "$expected" "$WORK/answer"; then
    pass "$route passes with its token"
  else
    fail "$route with its token: got $got"
  fi
  if [ "$token" = "$content_token" ]; then other="$text_token"; fi
  for name in missing forged changed other; do
    case "$name" in
      missing) wrong="${question#&}" ;;
      forged) wrong="token=forged$question" ;;
      changed) wrong="token=${token%?????}AAAAA$question" ;;
      other) wrong="token=$other$question" ;;
    esac
    got="$(answer "$API$route?$wrong")"
    # An error of fdash is JSON; one of Authelia is a redirect or 401.
    if [[ "$got" == 40[03]" application/json"* ]]; then
      pass "fdash refuses $route, token $name (${got%% *})"
    else
      fail "$route, token $name: got $got"
    fi
  done
}
passes /public/files/content "" "$content_token" "verification file"
passes /public/files/text/lines "&encoding=utf-8&line=1" "$text_token" '"type":"line"'
passes /public/files/text/matches "&encoding=utf-8&query=file&limit=5" "$text_token" '"type":"match"'
passes /public/files/rendition "" "$rendition_token" WEBP

# A built-in plugin's page file loads without a session (it holds no user data).
# The version comes from the manifest, so a plugin release does not break the check.
viewer_version="$(sed -n '/^ *"version":/{s/.*: *"\([^"]*\)".*/\1/p;q;}' "$REPO/plugins/image-viewer/manifest.json")"
assets="/public/plugins/image-viewer/$viewer_version/assets"
got="$(answer "$API$assets/dist/ui/index.html")"
if [[ "$got" == 200* ]]; then pass "a plugin page file loads without a session"; else fail "plugin page file: got $got"; fi

# Everything else needs a session, also with a token or at an old address.
file="path=%2Fmedia%2FDocuments%2Fverify-me.txt"
list="fs/list?path=%2Fmedia"
for route in \
  "/fs/content?$file" "/fs/content?$file&token=$content_token" \
  "/fs/lines?$file&plugin=image-viewer&encoding=utf-8&line=1" \
  "/fs/matches?$file&plugin=image-viewer&encoding=utf-8&query=file&limit=5" \
  "/$list" "/$list&next=/api/v1/public/files/content" "/fs/stat?$file" "/fs/hints" "/fs/cap?token=$content_token" \
  "/plugins/image-viewer/$viewer_version/assets/dist/ui/index.html" \
  "/plugins" "/plugins/image-viewer/file-url?$file" "/plugins/image-viewer/text-url?$file" \
  "/roots" "/jobs" "/health" "/events" "/public" "/publicity" "/publicity/$list" "/PUBLIC/$list"; do
  got="$(answer "$API$route")"
  if [[ "$got" == 302* || "$got" == 401* ]]; then
    pass "${route:0:60} needs a session (${got%% *})"
  else
    fail "$route without a session: got $got"
  fi
done

# However a path is written that is public to one of the two and something else to the other: Authelia asks for a session,
# or fdash has nothing there. Authelia decodes a path and follows its ".." before it compares; fdash does neither.
refused() {
  local target="$1" got
  got="$(answer --request-target "$target" "$FILES/")"
  if [[ "$got" == 302* || "$got" == 401* || "$got" == 40[04]" application/json"* ]] \
    && ! grep -qaE '"(entries|plugins|segments|jobs|items)"|Documents' "$WORK/answer"; then
    pass "nothing at ${target:0:90} (${got%% *})"
  else
    fail "$target without a session: got $got"
  fi
}
v1="/api/v1"
for up in ".." "%2e%2e" "%2E%2E" ".%2e" "%2E%2E%2F.." "..%2f.." "..%5c" "..;" "%252e%252e" "." ""; do
  for path in "/public/$up/$list" "/public/$up/$up/v1/$list" "$assets/$up/$up/$up/$up/$up/$list" "/public/$up/plugins"; do
    refused "$v1$path"
  done
done
for path in \
  "$v1/public/" "$v1/public/files" "$v1/public/$list" "$v1/public/files/list?path=%2Fmedia" "$v1/public/fs%2flist?path=%2Fmedia" \
  "$v1/public/plugins" "$v1/public/files/content/more?token=$content_token" "$v1/public/plugins/none/1.0.0/assets/a.js" \
  "$v1/public%2ffiles/$list" "$v1/%70ublic/$list" "$v1//public/$list" "//api/v1/public/$list" "/x/../api/v1/public/$list" \
  "/API/v1/public/$list" "/api/v/public/$list" "/api/v1x/public/$list" "/api/v2/public/$list" "/?next=/api/v1/public/" \
  "$v1/roots/../public/a" "$v1/roots/..%2fpublic/a" "$v1/roots%2f..%2fpublic%2fa" "$v1/roots#/../public/a" "$v1/roots%23/../public/a" \
  "$v1/roots%3f/../public/a" "$v1/jobs/..%2fpublic%2fa" "$v1/me/data/..%2f..%2fpublic%2fa" \
  "$v1/me/data/bookmarks/..%2f..%2f..%2fpublic%2fa" "$v1/plugins/image-viewer/screens/..%2f..%2f..%2fpublic%2fa" \
  "$v1/jobs/..%252fpublic%252fa" "$v1/jobs/%252e%252e%252fpublic%252fa" "$v1/jobs/..%5cpublic%5ca"; do
  refused "$path"
done

# ---- 5. no published port, internal network only ----
fdash_id="$(compose ps -q fdash)"
bindings="$(docker inspect -f '{{json .HostConfig.PortBindings}}' "$fdash_id")"
published="$(docker port "$fdash_id" || true)"
if [ -z "$published" ] && { [ "$bindings" = "{}" ] || [ "$bindings" = "null" ]; }; then
  pass "fdash publishes no port on the host"
else
  fail "fdash publishes ports: $published $bindings"
fi
networks="$(docker inspect -f '{{range $name, $_ := .NetworkSettings.Networks}}{{$name}} {{end}}' "$fdash_id")"
if [ "$networks" = "${PREFIX}_backend " ]; then
  pass "fdash is only on the internal network ${PREFIX}_backend"
else
  fail "fdash networks: $networks"
fi

if [ "$failures" -gt 0 ]; then
  echo "$failures check(s) failed" >&2
  compose logs --tail 30 >&2
  exit 1
fi
echo "All deployment checks passed"
