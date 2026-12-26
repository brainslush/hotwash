#!/usr/bin/env bash
# The latest ACE3 release (or ACE_VERSION=vX.Y.Z) from GitHub into $ARMA_SERVER_DIR/@ace, swapped
# in whole: downloaded and unpacked into a temporary folder next to it, then moved over.
set -euo pipefail
srv="${ARMA_SERVER_DIR:?set ARMA_SERVER_DIR (mise.local.toml)}"
[ -d "$srv" ] || { echo "no server folder $srv" >&2; exit 1; }
tag="${ACE_VERSION:-$(gh release view -R acemod/ACE3 --json tagName -q .tagName)}"
[ -n "$tag" ] || { echo "could not resolve the latest ACE3 release" >&2; exit 1; }
if [ "$(cat "$srv/@ace/.ace_version" 2>/dev/null)" = "$tag" ]; then
  echo "@ace is $tag already"
  exit 0
fi
tmp="$(mktemp -d "$srv/.ace_XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
echo "downloading ACE3 $tag"
gh release download "$tag" -R acemod/ACE3 --pattern '*.zip' --dir "$tmp"
python3 -I -m zipfile -e "$tmp"/*.zip "$tmp"
mod="$(find "$tmp" -mindepth 1 -maxdepth 2 -type d -iname addons -printf '%h\n' | head -1)"
[ -n "$mod" ] && [ "$mod" != "$tmp" ] || { echo "no mod folder with addons/ in the zip" >&2; exit 1; }
echo "$tag" > "$mod/.ace_version"
rm -rf "$srv/@ace.old"
[ -e "$srv/@ace" ] && mv "$srv/@ace" "$srv/@ace.old"
mv "$mod" "$srv/@ace"
rm -rf "$srv/@ace.old"
echo "@ace $tag: $(find "$srv/@ace/addons" -name '*.pbo' | wc -l) PBOs in $srv/@ace"
