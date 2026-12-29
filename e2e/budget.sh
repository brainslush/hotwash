#!/bin/sh
# Starts the viewer over a made-up run of 3 hours with 150 men on a map of 31 km: budget.sh <ip:port>
set -eu
cd "$(dirname "$0")/.."
data=target/budget
if [ ! -e "$data/done" ]; then
  rm -rf "$data"
  mkdir -p "$data/maps"
  cargo build -q --release --locked -p hotwash-synth
  target/release/hotwash-synth --hours 3 --units 150 --run long --out "$data/runs"
  target/release/hotwash-synth map "$data/maps" stratis 4096 7.5
  touch "$data/done"
fi
cargo build -q --locked -p hotwash-view
exec target/debug/hotwash-view --runs "$data/runs" --maps "$data/maps" --page target/view --address "$1"
