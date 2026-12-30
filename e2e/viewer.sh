#!/bin/sh
# Starts the viewer over the made-up fight and its map: viewer.sh <ip:port>
set -eu
cd "$(dirname "$0")/.."
data=target/e2e-data
rm -rf "$data"
mkdir -p "$data/maps"
cargo run -q --locked -p hotwash-synth -- fight "$data/runs"
cargo run -q --locked -p hotwash-synth -- meet "$data/runs"
cargo run -q --locked -p hotwash-synth -- map "$data/maps" round 600 4
cargo run -q --locked -p hotwash-synth -- map "$data/maps" meadow 400 50
# As a real run: nobody is seen at its very start. There is no map of its terrain.
cargo run -q --locked -p hotwash-synth -- --hours 0.05 --units 12 --run late --out "$data/runs" > "$data/late.txt"
cargo build -q --locked -p hotwash-view
exec target/debug/hotwash-view --runs "$data/runs" --maps "$data/maps" --page target/view --address "$1"
