#!/bin/bash
# An empty folder with compose.yaml and .env becomes a working server with one `up` (SPEC 11.4).
# Builds the image unless IMAGE names one. Everything it makes is removed again.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
stack=$(mktemp -d)
port=${PORT:-18080}
tag=ghcr.io/2f8e/offline-server:containertest
compose() { (cd "$stack" && timeout 60 docker compose -p offline-containertest "$@"); }
clean() {
  compose down -v >/dev/null 2>&1 || true
  docker rmi "$tag" >/dev/null 2>&1 || true
  rm -rf "$stack"
}
trap clean EXIT
fail() { echo "FAILED: $1"; compose logs --no-color 2>&1 | tail -30; exit 1; }

if [ -n "${IMAGE:-}" ]; then docker tag "$IMAGE" "$tag"; else docker build -q -t "$tag" "$root" >/dev/null; fi
cp "$root/compose.yaml" "$stack/"
printf 'APP_URL=http://localhost:%s\nAPP_KEY=\nOFFLINE_VERSION=containertest\nOFFLINE_PORT=%s\n' "$port" "$port" > "$stack/.env"

if said=$(compose run --rm offline 2>&1); then fail "it started without a key"; fi
grep -q "APP_KEY is missing" <<<"$said" || fail "a missing key is not named: $said"

key=$(compose run --rm offline key 2>/dev/null)
[[ $key == base64:* && ${#key} -eq 51 ]] || fail "key did not print a key"
[ "$key" != "$(compose run --rm offline key 2>/dev/null)" ] || fail "key printed the same key twice"
sed -i "s#^APP_KEY=.*#APP_KEY=$key#" "$stack/.env"

compose up -d --wait --wait-timeout 50 >/dev/null 2>&1 || fail "it did not become healthy"
[ "$(curl -s -m 5 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$port/up")" = 200 ] || fail "/up does not answer 200"
[ "$(compose exec -T offline id -u)" = 1000 ] || fail "it runs as root"
compose exec -T offline test -s /data/offline.sqlite || fail "there is no database in /data"
if compose exec -T offline touch /app/x 2>/dev/null; then fail "it can write outside /data"; fi

if said=$(compose run --rm offline 2>&1); then fail "a second server started on the same data"; fi
grep -q "another server is using /data" <<<"$said" || fail "a second server gives another reason: $said"

compose stop >/dev/null 2>&1
code=$(docker inspect -f '{{.State.ExitCode}}' offline-containertest-offline-1)
[ "$code" = 0 ] || fail "it stopped with exit code $code"
compose up -d --wait --wait-timeout 50 >/dev/null 2>&1 || fail "it did not start again"

logs=$(compose logs --no-color 2>&1)
if grep -qF "$key" <<<"$logs"; then fail "the key is in the log"; fi
if grep -qiE 'panicked|\berror\b' <<<"$logs"; then fail "there are errors in the log"; fi
echo "container: ok"
