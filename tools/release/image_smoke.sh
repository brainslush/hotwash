#!/usr/bin/env bash
# Starts an image of the viewer over a made-up run and map and checks what docs/viewer.md promises of
# it: image_smoke.sh <image> <version>. Run by `mise run image:smoke`. Exit 0 when every check passes.
set -euo pipefail

image=${1:?usage: image_smoke.sh <image> <version>}
version=${2:?usage: image_smoke.sh <image> <version>}
cd "$(dirname "$0")/../.."
name="hotwash-smoke-$$"
failed=0

cleanup() {
  docker rm -f "$name" > /dev/null 2>&1 || true
  docker volume rm -f "$name" > /dev/null 2>&1 || true
}
trap cleanup EXIT

# check <what> <command...>: the command decides.
check() {
  local what=$1
  shift
  if "$@"; then echo "PASS $what"; else
    echo "FAIL $what"
    failed=1
  fi
}

# start <docker arguments...>: the viewer on a free port of this machine.
start() {
  docker rm -f "$name" > /dev/null 2>&1 || true
  docker run -d --name "$name" --read-only -p 127.0.0.1::8080 "$@" "$image" > /dev/null
}

label() { docker inspect --format "{{index .Config.Labels \"org.opencontainers.image.$1\"}}" "$image"; }
state() { docker inspect --format "{{.State.$1}}" "$name"; }

is_healthy() {
  local now=starting
  for _ in $(seq 60); do
    now=$(state Health.Status)
    [ "$now" = starting ] || break
    sleep 1
  done
  [ "$now" = healthy ] || { echo "  it is $now"; return 1; }
  base="http://$(docker port "$name" 8080/tcp | head -n 1)"
}

fetch() { curl -fsS --max-time 10 "$base$1"; }

page_is_whole() {
  local files
  files=$(fetch / | grep -oE "[\"']/[A-Za-z0-9_./-]+\.(js|wasm|css)" | tr -d "\"'" | sort -u)
  grep -q '\.wasm$' <<< "$files" && grep -q '\.js$' <<< "$files" || { echo "  the page names: $files"; return 1; }
  while read -r file; do fetch "$file" > /dev/null || { echo "  $file"; return 1; }; done <<< "$files"
}

# says <path> <text>: the reply has it, whatever its spaces.
says() {
  local reply
  reply=$(fetch "$1" | tr -d '[:space:]')
  [[ $reply == *"$2"* ]] || { echo "  $1: $reply"; return 1; }
}

# Read whole first: with pipefail, a grep that ends early would look like none found.
log_has() {
  local all
  all=$(docker logs "$name" 2>&1)
  grep -q -- "$1" <<< "$all"
}
log_has_no_colours() { ! log_has $'\e\['; }

stops_in_time() {
  local began=$SECONDS
  docker stop -t 10 "$name" > /dev/null
  [ $((SECONDS - began)) -lt 10 ] && [ "$(state ExitCode)" = 0 ] || { echo "  $((SECONDS - began)) s, exit code $(state ExitCode)"; return 1; }
}

refuses_an_empty_folder() {
  local code
  code=$(docker wait "$name")
  [ "$code" = 1 ] && log_has /data/runs || { echo "  exit code $code"; docker logs "$name"; return 1; }
}

data=target/image-smoke
rm -rf "$data"
mkdir -p "$data/full/maps" "$data/empty"
cargo run -q --locked -p hotwash-synth -- fight "$data/full/runs"
cargo run -q --locked -p hotwash-synth -- map "$data/full/maps" round 600 4
version_of_map=$(ls "$data/full/maps/round")
# Read by the image's own user.
chmod -R a+rX "$data"

check "the version is $version" [ "$(label version)" = "$version" ]
check "it names its source" [ "$(label source)" = https://github.com/brainslush/hotwash ]
check "its user is 65532" [ "$(docker inspect --format '{{.Config.User}}' "$image")" = 65532:65532 ]

start -v "$PWD/$data/full:/data:ro"
check "healthy over a folder that is read-only" is_healthy
if [ $failed = 0 ]; then
  check "the page and its files" page_is_whole
  check "the run" says /api/runs '"run":"fight"'
  check "the map" says /api/maps/round "$version_of_map"
  check "no colour codes in the log" log_has_no_colours
  check "it stops in time" stops_in_time
fi

start -v "$name:/data"
check "healthy over a new volume" is_healthy
if [ $failed = 0 ]; then check "no runs in it" says /api/runs '"runs":[]'; fi

start -v "$PWD/$data/empty:/data:ro"
check "a folder without runs is named" refuses_an_empty_folder

exit $failed
