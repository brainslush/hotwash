#!/usr/bin/env bash
# The DuckDB CLI the checks query runs with: the pinned release into <repo>/.local/duckdb/duckdb
# (git-ignored), its hash checked. Linux x86-64. Skips the download when that version is there.
set -euo pipefail
version="2.0.0"
sha256="c6507206baf7793c6013dbd82368469a45f20dc0e17a6f92f204602f652ed2bc"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
dest="$repo/.local/duckdb"
if [ -x "$dest/duckdb" ] && "$dest/duckdb" --version | grep -q "v$version"; then
  "$dest/duckdb" --version
  exit 0
fi
mkdir -p "$dest"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL -o "$tmp/duckdb.tar.gz" "https://github.com/duckdb/duckdb/releases/download/v$version/duckdb-cli-linux-amd64.tar.gz"
echo "$sha256  $tmp/duckdb.tar.gz" | sha256sum -c --quiet
tar xzf "$tmp/duckdb.tar.gz" -C "$tmp" duckdb
mv "$tmp/duckdb" "$dest/duckdb"
"$dest/duckdb" --version
