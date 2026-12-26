#!/usr/bin/env bash
# The latest CBA_A3 release (or CBA_VERSION=vX.Y.Z) from GitHub into $ARMA_SERVER_DIR/@CBA
# (swapped in whole), and the three CBA headers hemtt needs from the same tag into
# include/x/cba/addons/main/. Uses the release pages, not the API (60 calls an hour unsigned).
# --headers-only: only the headers (CI's PBO build, no server).
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"
headers_only=0
[ "${1:-}" = --headers-only ] && headers_only=1
if [ "$headers_only" = 0 ]; then
  srv="${ARMA_SERVER_DIR:?set ARMA_SERVER_DIR (mise.local.toml)}"
  [ -d "$srv" ] || { echo "no server folder $srv" >&2; exit 1; }
fi
gh_url=https://github.com/CBATeam/CBA_A3
tag="${CBA_VERSION:-}"
if [ -z "$tag" ]; then
  tag="$(curl -fsSI "$gh_url/releases/latest" | sed -n 's|^[Ll]ocation: .*/releases/tag/\([^[:space:]]*\).*|\1|p')"
fi
[ -n "$tag" ] || { echo "could not resolve the latest CBA_A3 release" >&2; exit 1; }
# The mod into $srv/@CBA (not with --headers-only).
get_mod() {
  asset="$(curl -fsSL "$gh_url/releases/expanded_assets/$tag" \
    | grep -o "/CBATeam/CBA_A3/releases/download/$tag/[^\"]*\.zip" | head -1)"
  [ -n "$asset" ] || { echo "no .zip asset in release $tag" >&2; exit 1; }

  if [ "$(cat "$srv/@CBA/.cba_version" 2>/dev/null)" = "$tag" ]; then
    echo "@CBA is $tag already"
  else
    tmp="$(mktemp -d "$srv/.cba_XXXXXX")"
    trap 'rm -rf "$tmp"' EXIT
    echo "downloading https://github.com$asset"
    curl -fsSL -o "$tmp/cba.zip" "https://github.com$asset"
    python3 -I -m zipfile -e "$tmp/cba.zip" "$tmp"
    mod="$(find "$tmp" -mindepth 1 -maxdepth 2 -type d -iname addons -printf '%h\n' | head -1)"
    [ -n "$mod" ] && [ "$mod" != "$tmp" ] || { echo "no mod folder with addons/ in the zip" >&2; exit 1; }
    echo "$tag" > "$mod/.cba_version"
    rm -rf "$srv/@CBA.old"
    [ -e "$srv/@CBA" ] && mv "$srv/@CBA" "$srv/@CBA.old"
    mv "$mod" "$srv/@CBA"
    rm -rf "$srv/@CBA.old"
    echo "@CBA $tag: $(find "$srv/@CBA/addons" -name '*.pbo' | wc -l) PBOs in $srv/@CBA"
  fi
}
[ "$headers_only" = 1 ] || get_mod

inc="$repo/include/x/cba/addons/main"
mkdir -p "$inc"
for f in script_macros.hpp script_macros_common.hpp script_version.hpp; do
  curl -fsSL -o "$inc/$f.tmp" "https://raw.githubusercontent.com/CBATeam/CBA_A3/$tag/addons/main/$f"
  mv "$inc/$f.tmp" "$inc/$f"
done
echo "CBA $tag headers in $inc"
