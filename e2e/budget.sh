#!/bin/sh
# Starts the viewer over a made-up run of 3 hours with 150 men and 30 vehicles on a map of 31 km:
# budget.sh <ip:port>. Few die, so that there is something to draw until the end.
set -eu
cd "$(dirname "$0")/.."
data=target/budget
if [ ! -e "$data/done-3" ]; then
  rm -rf "$data"
  mkdir -p "$data/maps"
  cargo build -q --release --locked -p hotwash-synth
  target/release/hotwash-synth --hours 3 --units 150 --vehicles 30 --hits-per-kill 3000 --run long --out "$data/runs"
  target/release/hotwash-synth map "$data/maps" stratis 4096 7.5
  touch "$data/done-3"
fi
cargo build -q --locked -p hotwash-view
exec target/debug/hotwash-view --runs "$data/runs" --maps "$data/maps" --page target/view --address "$1"
