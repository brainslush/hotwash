#!/usr/bin/env bash
# Throwaway: the return-path load test (design 6.4, recorder milestone 1).
# Usage: tools/loadtest/run.sh N [ON=300] [OFF=120] [SETTLE=15] [PATHS="p1 p2 p2s p2a p3"]
#          [RATES="5 50 500"] [PORT=3502] [PASS=hotwashlt] [WAIT=3600] [TAG=hc<N>]
# A dedicated server (-name=hotwashlt) and N headless clients (-name=hotwashlt_hc<i>) on the dev server,
# both with -mod=@CBA;@hotwash_lt. Build the extension first:
#   cargo build --release --manifest-path tools/loadtest/ext/Cargo.toml
# Before the start it waits (every 60 s, up to WAIT s) until no other server of this project runs
# (capprobe, hotwashcheck, hotwashlt) and the 1-minute load average is below 1, and records the load.
# The whole run (server and clients) runs in one systemd user scope capped at MEM (default 6G,
# no swap): run.sh re-executes itself through systemd-run; the scope's memory.current/peak and
# each Arma process's RSS/peak RSS (VmRSS/VmHWM) go to mem.txt once a minute and at the end.
# Before the start it also needs MemAvailable >= 8000 MB.
# Output in /tmp/hotwashlt/<TAG>: server.out, hc<i>.out, load.txt, summary.txt; the [hotwashlt] lines
# are copied to docs/data/loadtest/<TAG>.txt.
set -euo pipefail
if [ -z "${HOTWASHLT_SCOPED:-}" ]; then
  exec systemd-run --user --scope --quiet --unit="hotwashlt-${TAG:-run}-$$" -p MemoryMax="${MEM:-6G}" -p MemorySwapMax=0 \
    env HOTWASHLT_SCOPED=1 "$0" "$@"
fi
N=${1:?usage: $0 N [ON=..] [OFF=..] [SETTLE=..] [PATHS=..] [RATES=..] [PORT=..] [PASS=..] [WAIT=..] [TAG=..]}
shift
for a in "$@"; do
  case "$a" in ON=*|OFF=*|SETTLE=*|PATHS=*|RATES=*|PORT=*|PASS=*|WAIT=*|TAG=*|MEM=*) export "${a?}" ;;
    *) echo "unknown argument $a" >&2; exit 2 ;; esac
done
[ "$N" -ge 1 ] && [ "$N" -le 8 ] || { echo "N must be 1..8 (the mission has 8 slots)" >&2; exit 2; }
ON=${ON:-300}; OFF=${OFF:-120}; SETTLE=${SETTLE:-15}
PATHS=${PATHS:-p1 p2 p2s p2a p3}; RATES=${RATES:-5 50 500}
PORT=${PORT:-3502}; PASS=${PASS:-hotwashlt}; WAIT=${WAIT:-3600}; TAG=${TAG:-hc$N}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
SRV=${ARMA_SERVER_DIR:-$HOME/arma3server}
D=/tmp/hotwashlt/$TAG
M=loadtest.VR
SO=$REPO/tools/loadtest/ext/target/release/libhotwash_lt.so
[ -f "$SO" ] || { echo "no $SO (build it first)" >&2; exit 1; }
[ -d "$SRV/@CBA/addons" ] || { echo "no $SRV/@CBA" >&2; exit 1; }

stop_all() {
  pkill -f '^\./arma3server_x64 -client -connect=127\.0\.0\.1 .* -name=hotwashlt_hc' || true
  pkill -f '^\./arma3server_x64 -name=hotwashlt ' || true
}
stop_all
sleep 2
rm -rf "$D"; mkdir -p "$D" "$SRV/mpmissions" "$SRV/@hotwash_lt" "$REPO/docs/data/loadtest"

# the quiet check: no other server of the project, load below 1, 8000 MB available
t=0
while :; do
  others=$(pgrep -af '^\./arma3server_x64 -name=(capprobe|hotwashcheck|hotwashlt) ' || true)
  load=$(cut -d' ' -f1 /proc/loadavg)
  avail=$(awk '/^MemAvailable:/ { print int($2 / 1024) }' /proc/meminfo)
  if [ -z "$others" ] && [ "$avail" -ge 8000 ] && awk -v l="$load" 'BEGIN { exit !(l < 1) }'; then break; fi
  [ "$t" -ge "$WAIT" ] && { echo "not quiet after $WAIT s (load $load, available $avail MB; servers: ${others:-none})" >&2; exit 3; }
  echo "$(date +%T) waiting: load $load, available $avail MB, servers: $(echo "$others" | sed -E 's/.*-name=([a-z_]+).*/\1/' | tr '\n' ' ')"
  sleep 60; t=$((t + 60))
done
CG=/sys/fs/cgroup$(sed -n 's/^0:://p' /proc/self/cgroup)
echo "scope $CG memory.max $(cat "$CG/memory.max") memory.swap.max $(cat "$CG/memory.swap.max")" | tee "$D/mem.txt"
memlog() { # the scope's memory and each Arma process's RSS and peak RSS, MB
  local line="$(date +%T) scope cur=$(( $(cat "$CG/memory.current") >> 20 )) peak=$(( $(cat "$CG/memory.peak" 2>/dev/null || echo 0) >> 20 ))"
  local p
  for p in $(cat "$CG/cgroup.procs"); do
    local c; c=$(tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null) || continue
    case "$c" in ./arma3server_x64*) ;; *) continue ;; esac
    local n; n=$(echo "$c" | sed -E 's/.*-name=([a-z0-9_]+).*/\1/')
    line="$line $n=$(awk '/^VmRSS:/ { r = int($2 / 1024) } /^VmHWM:/ { h = int($2 / 1024) } END { print r "/" h }' /proc/$p/status 2>/dev/null)"
  done
  echo "$line" >> "$D/mem.txt"
}
echo "start $(date -Is) load $(cat /proc/loadavg) available $avail MB N=$N ON=$ON OFF=$OFF PATHS=$PATHS RATES=$RATES" | tee "$D/load.txt"

cp "$SO" "$SRV/@hotwash_lt/.hotwash_lt_x64.so.new" && mv -f "$SRV/@hotwash_lt/.hotwash_lt_x64.so.new" "$SRV/@hotwash_lt/hotwash_lt_x64.so"
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cp -r "$REPO/tools/loadtest/mission/$M" "$T/$M"
sq() { printf '[%s]' "$(for x in $1; do printf '"%s",' "$x"; done | sed 's/,$//')"; }
nm() { printf '[%s]' "$(echo $1 | tr ' ' ',')"; }
printf 'lt_hcs = %s; lt_onS = %s; lt_offS = %s; lt_settle = %s;\nlt_paths = %s; lt_rates = %s;\n' \
  "$N" "$ON" "$OFF" "$SETTLE" "$(sq "$PATHS")" "$(nm "$RATES")" > "$T/$M/lt_config.sqf"
rm -f "$SRV/mpmissions/$M.pbo"
python3 -I "$REPO/tools/probes/pack_mission.py" "$T/$M" "$SRV/mpmissions/$M.pbo"
cat > "$D/server.cfg" <<EOF
hostname = "hotwash load test";
password = "$PASS";
passwordAdmin = "${PASS}admin";
maxPlayers = 10;
loopback = true;
BattlEye = 0;
verifySignatures = 0;
persistent = 1;
disableVoN = 1;
headlessClients[] = {"127.0.0.1"};
localClient[] = {"127.0.0.1"};
class Missions { class LT { template = "$M"; difficulty = "Regular"; }; };
EOF
OUT=$D/server.out
(cd "$SRV" && LD_LIBRARY_PATH="$PWD:$PWD/linux64" setsid nohup ./arma3server_x64 -name=hotwashlt \
  -config="$D/server.cfg" -profiles="$D/profile" -port="$PORT" -autoInit "-mod=@CBA;@hotwash_lt" \
  > "$OUT" 2>&1 < /dev/null &)
echo "server hotwashlt started on UDP $PORT, output $OUT"
wait_for() { # pattern file timeout
  local t=0
  until grep -qa "$1" "$2" 2>/dev/null; do
    sleep 5; t=$((t + 5))
    [ "$t" -ge "$3" ] && return 1
    pgrep -f '^\./arma3server_x64 -name=hotwashlt ' > /dev/null || { echo "the server exited" >&2; return 1; }
  done
}
if ! wait_for '\[hotwashlt\] waiting for hcs' "$OUT" 300; then echo "the mission did not start, see $OUT" >&2; stop_all; exit 1; fi
for i in $(seq 1 "$N"); do
  mkdir -p "$D/hc$i"
  (cd "$SRV" && LD_LIBRARY_PATH="$PWD:$PWD/linux64" setsid nohup ./arma3server_x64 -client -connect=127.0.0.1 \
    -port="$PORT" -password="$PASS" "-mod=@CBA;@hotwash_lt" -name=hotwashlt_hc$i -profiles="$D/hc$i" -nosound \
    > "$D/hc$i.out" 2>&1 < /dev/null &)
  sleep 5
done
echo "$N headless clients started"
NW=$(( $(echo $PATHS | wc -w) * $(echo $RATES | wc -w) ))
TIMEOUT=$(( NW * (SETTLE + ON + OFF + 60) + 900 ))
# the load during the run (our own headless clients included), once a minute
( while pgrep -f '^\./arma3server_x64 -name=hotwashlt ' > /dev/null; do echo "$(date +%T) $(cat /proc/loadavg)" >> "$D/load.txt"; memlog; sleep 60; done ) &
if ! wait_for '\[hotwashlt\] all done' "$OUT" "$TIMEOUT"; then echo "timed out or the server exited, see $OUT" >&2; fi
memlog
echo "oom events: $(grep -E '^oom_kill ' "$CG/memory.events" 2>/dev/null)" >> "$D/mem.txt"
stop_all
grep -a '\[hotwashlt\]' "$OUT" | sed -E 's/^ ?[0-9]{1,2}:[0-9]{2}:[0-9]{2} //' > "$REPO/docs/data/loadtest/$TAG.txt" || true
cp "$D/load.txt" "$REPO/docs/data/loadtest/$TAG.load.txt"
cp "$D/mem.txt" "$REPO/docs/data/loadtest/$TAG.mem.txt"
tail -2 "$D/mem.txt"
python3 -I "$REPO/tools/loadtest/summary.py" "$REPO/docs/data/loadtest/$TAG.txt" | tee "$D/summary.txt"
