#!/usr/bin/env bash
# The built addons and extension into the mod folder $ARMA_SERVER_DIR/$HOTWASH_MOD (default @hotwash):
# addons/*.pbo (every PBO hemtt built: hotwash_main.pbo, hotwash_ace.pbo, which the game skips
# without ACE medical), hotwash_x64.so (and hotwash_x64.dll when `build-ext-windows` ran, and only when
# it is not older than libhotwash.so: an old Windows build is not deployed), mod.cpp. A build older
# than the HEAD commit is warned about. Each
# file is copied to a temporary name next to its target and moved over it, so a running server
# never sees half a file.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"
srv="${ARMA_SERVER_DIR:?set ARMA_SERVER_DIR (mise.local.toml)}"
mod="$srv/${HOTWASH_MOD:-@hotwash}"
pbo="$repo/.hemttout/build/addons/hotwash_main.pbo"
so="$repo/target/release/libhotwash.so"
dll="$repo/target/x86_64-pc-windows-msvc/release/hotwash.dll"
for f in "$pbo" "$so"; do
  [ -f "$f" ] || { echo "missing $f: run 'mise run build-mod' and 'mise run build-ext'" >&2; exit 1; }
done
mkdir -p "$mod/addons"
swap() {
  local tmp="$2.new.$$"
  cp "$1" "$tmp"
  mv -f "$tmp" "$2"
}
for p in "$repo"/.hemttout/build/addons/*.pbo; do
  swap "$p" "$mod/addons/$(basename "$p")"
done
swap "$so" "$mod/hotwash_x64.so"
head_t=$(git -C "$repo" log -1 --format=%ct 2> /dev/null || echo 0)
for f in "$so" "$pbo"; do
  [ "$(stat -c %Y "$f")" -ge "$head_t" ] || echo "warning: $f is older than the HEAD commit (rebuild?)" >&2
done
if [ -f "$dll" ]; then
  if [ "$dll" -ot "$so" ]; then
    echo "warning: $dll is older than $so: not deployed (run 'mise run build-ext-windows')" >&2
  else
    swap "$dll" "$mod/hotwash_x64.dll"
  fi
fi
swap "$repo/mod.cpp" "$mod/mod.cpp"
ls -l "$mod" "$mod/addons"
