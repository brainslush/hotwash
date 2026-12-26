#!/usr/bin/env bash
# The capture probe (recorder milestone 1, design sections 6.2, 6.4, 6.5): which engine and ACE
# events reach the server for server AI, headless-client AI and a player.
# Usage: tools/probes/capture_probe.sh vanilla|basic|advanced [PLAYER=0|1] [PORT=3302] [PASS=capprobe]
#   vanilla: server -serverMod=@CBA (a player joins without mods), headless client -mod=@CBA.
#   basic, advanced: -mod=@CBA;@ace on server and headless client, with the mission's cba_settings.sqf
#   from tools/probes/capture_probe_presets/<mode>.sqf (basic: ACE wiki's "Basic" preset;
#   advanced: ACE's defaults). A player then needs CBA_A3 and ACE3 loaded.
#   PLAYER=1: after the automated cases the server waits (up to 30 min) for one player and guides
#   him with hints (markers, shooting, being shot, rejoin); not loopback, so reachable on the LAN.
# Server: $ARMA_SERVER_DIR (default ~/arma3server), -name=capprobe, headless client -name=capprobe_hc,
# config and profiles in /tmp/capture_probe, the mission packed as mpmissions/capture_probe.VR.pbo.
# Output: /tmp/capture_probe/<mode>[_player].{server,hc}.out (the RPTs) and .summary.txt (the
# summary of tools/probes/capture_summary.py); the [cp*] lines are also copied to
# docs/data/capture_probe/<mode>[_player].txt.
set -euo pipefail
MODE=${1:?usage: $0 vanilla|basic|advanced [PLAYER=0|1] [PORT=3302] [PASS=capprobe]}
shift
for a in "$@"; do
  case "$a" in PLAYER=*|PORT=*|PASS=*) export "${a?}" ;; *) echo "unknown argument $a" >&2; exit 2 ;; esac
done
PLAYER=${PLAYER:-0}
PORT=${PORT:-3302}
PASS=${PASS:-capprobe}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
SRV=${ARMA_SERVER_DIR:-$HOME/arma3server}
D=/tmp/capture_probe
TAG=$MODE$([ "$PLAYER" = 1 ] && echo _player || true)
OUT=$D/$TAG.server.out
HCOUT=$D/$TAG.hc.out
M=capture_probe.VR
case "$MODE" in
  vanilla) SMODS="-serverMod=@CBA"; HMODS="-mod=@CBA" ;;
  basic|advanced) SMODS="-mod=@CBA;@ace"; HMODS="-mod=@CBA;@ace"
    [ -d "$SRV/@ace/addons" ] || { echo "no $SRV/@ace (tools/dev/get_ace.sh)" >&2; exit 1; } ;;
  *) echo "unknown mode $MODE" >&2; exit 2 ;;
esac
[ -d "$SRV/@CBA/addons" ] || { echo "no $SRV/@CBA (tools/dev/get_cba.sh)" >&2; exit 1; }

stop_all() {
  pkill -f '^\./arma3server_x64 -client -connect=127\.0\.0\.1 .* -name=capprobe_hc ' || true
  pkill -f '^\./arma3server_x64 -name=capprobe ' || true
}
stop_all
mkdir -p "$D/profile" "$D/hc" "$SRV/mpmissions" "$REPO/docs/data/capture_probe"
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cp -r "$REPO/tools/probes/$M" "$T/$M"
printf 'cp_mode = "%s";\ncp_player = %s;\n' "$MODE" "$([ "$PLAYER" = 1 ] && echo true || echo false)" > "$T/$M/cp_config.sqf"
if [ "$MODE" = vanilla ]; then
  echo '// vanilla run: no ACE settings' > "$T/$M/cba_settings.sqf"
else
  cp "$REPO/tools/probes/capture_probe_presets/$MODE.sqf" "$T/$M/cba_settings.sqf"
fi
rm -f "$SRV/mpmissions/$M.pbo"
python3 -I "$REPO/tools/probes/pack_mission.py" "$T/$M" "$SRV/mpmissions/$M.pbo"
cat > "$D/server.cfg" <<EOF
hostname = "hotwash capture probe";
password = "$PASS";
passwordAdmin = "${PASS}admin";
maxPlayers = 3;
$([ "$PLAYER" = 1 ] || echo 'loopback = true;')
BattlEye = 0;
verifySignatures = 0;
persistent = 1;
disableVoN = 1;
headlessClients[] = {"127.0.0.1"};
localClient[] = {"127.0.0.1"};
class Missions { class CP { template = "$M"; difficulty = "Regular"; }; };
EOF
while [ "$(pgrep -c -f '^\./arma3server_x64 ' || true)" -ge 5 ]; do echo "waiting for a free server slot"; sleep 30; done
(cd "$SRV" && LD_LIBRARY_PATH="$PWD:$PWD/linux64" setsid nohup ./arma3server_x64 -name=capprobe \
  -config="$D/server.cfg" -profiles="$D/profile" -port="$PORT" -autoInit "$SMODS" \
  > "$OUT" 2>&1 < /dev/null &)
echo "server capprobe ($MODE) started on UDP $PORT, output $OUT"
wait_for() { # pattern file timeout
  local t=0
  until grep -qa "$1" "$2" 2>/dev/null; do
    sleep 2; t=$((t + 2))
    [ "$t" -ge "$3" ] && return 1
    pgrep -f '^\./arma3server_x64 -name=capprobe ' > /dev/null || { echo "the server exited" >&2; return 1; }
  done
}
if ! wait_for '\[cpx\] begin hcjoin' "$OUT" 300; then echo "no hcjoin case after 300 s, see $OUT" >&2; stop_all; exit 1; fi
(cd "$SRV" && LD_LIBRARY_PATH="$PWD:$PWD/linux64" setsid nohup ./arma3server_x64 -client -connect=127.0.0.1 \
  -port="$PORT" -password="$PASS" "$HMODS" -name=capprobe_hc -profiles="$D/hc" -nosound \
  > "$HCOUT" 2>&1 < /dev/null &)
echo "headless client started, output $HCOUT"
if [ "$PLAYER" = 1 ]; then
  echo "PLAYER pass: once the automated cases are done the server waits for you (\"[cpx] waiting for a player\" in $OUT)."
  echo "Join: Multiplayer > Direct Connect, password $PASS, mods: $([ "$MODE" = vanilla ] && echo none || echo 'CBA_A3 + ACE3')"
  for ip in $(ip -4 -o addr show 2>/dev/null | awk '$2 != "lo" { sub("/.*", "", $4); print $4 }'); do echo "  $ip:$PORT"; done
  TIMEOUT=3600
else
  TIMEOUT=900
fi
if wait_for '\[cpx\] request hc-stop' "$OUT" "$TIMEOUT"; then
  pkill -f '^\./arma3server_x64 -client -connect=127\.0\.0\.1 .* -name=capprobe_hc ' || true
  wait_for '\[cpx\] all done' "$OUT" 120 || echo "no all done line" >&2
else
  echo "timed out or the server exited before the hcleave case" >&2
fi
stop_all
# the repo copy has a player's Steam ID and profile name masked
grep -a '\[cp[a-z]\]' "$OUT" | sed -E 's/^[0-9: ]*//; s/uid=[0-9]{17} name=.* jip=/uid=<steamid> name=<name> jip=/' \
  > "$REPO/docs/data/capture_probe/$TAG.txt" || true
python3 -I "$REPO/tools/probes/capture_summary.py" "$OUT" | tee "$D/$TAG.summary.txt"
