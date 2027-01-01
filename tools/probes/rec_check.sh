#!/usr/bin/env bash
# The recorder's check on a dedicated server (recorder milestone 1): the mission tools/probes/rec_check.VR
# with CBA and the addon, then the run checked with DuckDB.
# Usage: tools/probes/rec_check.sh [N=60] [MODE=rec] [MIN=10] [TIMEOUT=1800] [PLAYER=0|1] [PRESET=basic|advanced]
#        [OFF=2] [HC=4] [HCMOD=0|1] [BENCH=0|1] (load only) [MCMD=restart|missions] [NOEND=0|1] (mchange only)
#   rec     N AI fighting, MIN minutes recorded (auto start through the mission's cba_settings.sqf,
#           hotwash_enabled = true, hotwash_minPlayers = 0), then hotwash_fnc_stop. Checks: merged core.*.parquet
#           in the run folder, core.s rows, every core.s unit in core.unit, and the scripted lean
#           (switchMove "AadjPknlMstpSrasWrflDleft") as pose 2, lean 1 within 250 ms of its mark.
#           The core records' cases (task 9, the mission's ap_cases): a man's join (one join, one
#           leave row), a leader's death (one leader row), vehicles without a crew when first seen
#           (side unknown, and west with a west driver), a captive (a side row civ), a marker
#           made, moved and deleted with the text a,"b"<LF>ä (create, update, delete, the text
#           unchanged), a polyline, the marker made before the start (the start scan), how
#           transparent and filled markers are (one hidden 3 frames after it is made or after the
#           start never shows), core.server
#           rows 10 s +- 1 s apart, core.env rows, and three headless-client sessions (this script
#           starts and stops the client when the mission asks): the first recorded as such (no
#           core.player rows), the second and third with the client standing in for a player in
#           a man (a take and a leave each). No player rows of a person without PLAYER=1.
#           The SQF plugin demo (tools/probes/plugin_example/demo.sqf, copied into the mission,
#           task 10): demo.ping one row a second, its u and g in core.unit and core.group, src
#           and arrived null, one "[hotwash] unknown table demo.nope" line, its register after the
#           first push and three malformed registers refused, two rows with an object refused
#           with one line, demo in run.json's plugins.
#   PLAYER=1 after the cases the mission waits up to 30 min for you: join, leave, rejoin (no mods
#           needed: the server loads them as -serverMod). Checks: two take rows and one leave row
#           with the same uid. The server is then reachable on the LAN (no loopback).
#   mchange (review finding 1) N AI, the mission played twice in one server process: MIN (default
#           2) minutes recorded, MCMD (restart, the default: "#restart"; missions: "#missions", an
#           observation run, not a pass/fail check: the server then waits in the mission list,
#           no second play, the script times out; its RPT shows whether Ended/MPEnded ran)
#           through serverCommand (server.cfg's serverCommandPassword) without hotwash_fnc_stop, then
#           the second play records MIN minutes and stops. NOEND=1 removes the recorder's Ended
#           and MPEnded handlers before the command (a mission left without them). Checks: two run
#           folders, both merged (no parts, no run.lock), the first ended "abandoned" (the
#           extension's start) or "mission end" (Ended/MPEnded ran; with NOEND=1 only
#           "abandoned"), which one printed; the second ended "stop", its t from its own mission
#           time.
#   ace     (task 11) server and headless client with -mod=@CBA;@ace (the addon as -serverMod on the
#           server), the mission's cba_settings.sqf with ACE's medical preset
#           tools/probes/capture_probe_presets/$PRESET.sqf (PRESET basic, the default, or advanced);
#           N and MIN unused. The mission's ap_phaseAce cases, each with a mark of shooter s and
#           victim v: acekill (a headless-client man shoots a server man dead), aceuncon (a server
#           man wounds a headless-client man, who goes unconscious and is woken), acekillhc (that
#           man killed through ACE, the server man as instigator). Checks: the ace.settings rows
#           and the row ace_mode = PRESET; acekill: ace.wound rows of the victim, every one with
#           the shooter and an ammo, ace.death instigator the shooter, core.kill killer and by the
#           shooter; aceuncon: ace.wound rows of the victim with shooter and ammo null (a remote
#           victim: the shooter is only in the owner's local event), ace.uncon on then off;
#           acekillhc: ace.death instigator and core.kill killer and by the shooter; acereopen (a
#           server man's wounds bandaged and reopened by script as ACE does): wound rows before
#           its mark, none after; no wound rows more than 250 ms after a man's death; treatall, treathc
#           (every kind of treatment once, on a man of the server and of the headless client): the
#           ace.treat rows with medic, part and item, ace.body, ace.vitals; treatrow (four bandages),
#           treattwins (two medics of one name), treatai (ACE's AI medic), treatold (treated before the
#           recording), treatspawn, treatspawnhc (the playable slot's soldier dies and comes back:
#           a new number, a track, shots, wounds and treatments of his own); ace in
#           run.json's plugins; the "[hotwash_ace] hash maps compare by content: true" line.
#   client  (client capture) N must be 0. Two headless clients at once: A with @CBA and the mod, B
#           with @CBA alone. The server, A and B each own four shooters and four targets and count
#           their own men's FiredMan and Hit in the mission's code. MIN (1) minutes of fire, a second
#           run in the same mission with 20 s of it, then A is killed and its men fire on the
#           server. Checks: core.shot and core.hit hold exactly the counts of the server's and A's
#           men, A's rows with src A and seldom cut in time, B's at most its count and without src;
#           who is complete by core.owner and core.client; the second run alone; the off row after
#           A's death and its men's shots recorded by the server. PROTO=0: A says another protocol
#           number, so it is refused and the server records its men. BLOCK=1: A's hello
#           arrives but its rows never do, as with a mission whose CfgRemoteExec leaves
#           hotwash_fnc_clientData out (a headless client's own calls are not held back by one):
#           A gives up after three tries. ACE=1: ACE (PRESET) on all three
#           machines instead of the fire: a man of each wounded through ACE, the server's and A's
#           swapped and wounded again, two killed. Checks: who wrote each ace.wound row, its
#           shooter and ammo (A's as the server's own, B's null), no row at a change of owner. Then
#           treatments by medics of A and B, A killed right after one: each once in ace.treat, A's with
#           item, part and src, a broken off one of A, none for a second tourniquet.
#   load    (task 13, check 2 of design 7.3) N AI fight, every HC-th group made on the headless
#           client (HC=4, a quarter; HC=1 all; HC=0 none; HCMOD=1: with the mod, so it records
#           its own men), 60 s warm-up, then minute windows: OFF (2) off,
#           MIN (26) on, OFF off; the mission starts and stops the run itself (cba_settings.sqf
#           hotwash_enabled off). Prints the "loadwin" lines, the server's and the headless client's
#           RSS at the end of each window, the writer's part lines; BENCH=1 adds the mission's
#           benches of the tick's pieces before the stop. Checks: recorder SQF (rec_ms) at most
#           0.5 % of the on windows' time, also from core.server.rec_ms; on windows' mean frames
#           at least the off windows' lowest (with each window's frames and the mission's own
#           FiredMan count printed: the fight's trend makes the check alone inconclusive); every part span written in
#           under 200 ms (the slowest file, and all of a span's files together); the server's
#           RSS growth over the on windows under 50 MB; core.s, core.shot and core.hit per minute.
#   acecost (task 11) the ace mods and PRESET, N AI fight for MIN minutes (no cases, no headless
#           client). Prints the per-minute "acecost" lines (the plugin's wound poll: polls, ms,
#           longest) beside the core's recwin lines. Checks: ace.wound rows, the poll's time at most
#           0.38 % of the recorded minutes.
# Before it: mise run build-ext && mise run build-mod && mise run deploy (the mod $HOTWASH_MOD,
# default @hotwash, in $ARMA_SERVER_DIR, default ~/arma3server); DuckDB from tools/dev/fetch_duckdb.sh
# (fetched here when missing).
# Server: -name=hotwashcheck, port 3402, BattlEye off, config, profile, output and runs (HOTWASH_RUNS) under
# /tmp/hotwashcheck; the runs folder is emptied first. The server runs in a systemd user scope with
# MemoryMax=$MEM_MAX (default 6G) and no swap, the headless client (-name=hotwashcheck_hc, at most
# one at a time) in its own with $MEM_MAX_HC (default 3G); their peak memory is printed. The
# mission is packed as mpmissions/rec_check.VR.pbo (a client gets a PBO, not a stale folder).
# Exit 0 when every check passes.
set -euo pipefail
pos=()
for a in "$@"; do
  case "$a" in PLAYER=* | PRESET=* | OFF=* | HC=* | BENCH=* | HCMOD=* | MCMD=* | NOEND=* | PROTO=* | ACE=* | BLOCK=*) export "${a?}" ;; *=*) echo "unknown argument $a" >&2; exit 2 ;; *) pos+=("$a") ;; esac
done
set -- "${pos[@]}"
PLAYER=${PLAYER:-0}
PRESET=${PRESET:-basic}
OFF=${OFF:-2}
HC=${HC:-4}
HCMOD=${HCMOD:-0}
BENCH=${BENCH:-0}
MCMD=${MCMD:-restart}
NOEND=${NOEND:-0}
PROTO=${PROTO:-}
BLOCK=${BLOCK:-0}
# client: A does not record (refused, or its rows blocked).
FALLBACK=$PROTO; [ "$BLOCK" = 1 ] && FALLBACK=1
case "$MCMD" in restart | missions) ;; *) echo "MCMD $MCMD: restart or missions" >&2; exit 2 ;; esac
N=${1:-60}
MODE=${2:-rec}
MIN=${3:-$(case "$MODE" in load) echo 26 ;; mchange) echo 2 ;; client) echo 1 ;; *) echo 10 ;; esac)}
TIMEOUT=${4:-$([ "$PLAYER" = 1 ] && echo 4800 || ([ "$MODE" = load ] && echo $(((MIN + 2 * OFF) * 60 + 900)) || echo 1800))}
MEM_MAX=${MEM_MAX:-6G}
MEM_MAX_HC=${MEM_MAX_HC:-3G}
D=/tmp/hotwashcheck
OUT=$D/rec_check_${MODE}_$N.out
[ "$MODE" = mchange ] && OUT=$D/rec_check_mchange_${N}_${MCMD}_noend$NOEND.out
case "$MODE" in ace | acecost) OUT=$D/rec_check_${MODE}_${N}_$PRESET.out ;; load) OUT=$D/rec_check_load_${N}_hc${HC}_mod$HCMOD.out ;; esac
RUNS=$D/runs
REPO=$(cd "$(dirname "$0")/../.." && pwd)
SRV=${ARMA_SERVER_DIR:-$HOME/arma3server}
MOD=${HOTWASH_MOD:-@hotwash}
DUCKDB=$REPO/.local/duckdb/duckdb
case "$MODE" in rec | ace | acecost | load | mchange | client) ;; *) echo "mode $MODE: rec, ace, acecost, load, mchange or client" >&2; exit 2 ;; esac
case "$MODE" in ace | acecost) ACE=1 ;; client) ACE=${ACE:-0} ;; *) ACE=0 ;; esac
case "$PRESET" in basic | advanced) ;; *) echo "preset $PRESET: basic or advanced" >&2; exit 2 ;; esac
need=("$SRV/@CBA" "$SRV/$MOD/addons/hotwash_main.pbo" "$SRV/$MOD/hotwash_x64.so")
[ "$ACE" = 1 ] && need+=("$SRV/@ace/addons" "$SRV/$MOD/addons/hotwash_ace.pbo")
for f in "${need[@]}"; do
  [ -e "$f" ] || { echo "missing $f (see the usage; @ace: tools/dev/get_ace.sh)" >&2; exit 1; }
done
# The mods: with ACE both machines load CBA and ACE, the server the addon besides.
if [ "$ACE" = 1 ]; then SMODS=("-mod=@CBA;@ace" "-serverMod=$MOD"); HMODS=("-mod=@CBA;@ace"); else SMODS=("-serverMod=@CBA;$MOD"); HMODS=(); fi
[ "$MODE" = load ] && [ "$HCMOD" = 1 ] && HMODS=("-mod=@CBA;$MOD")
[ -x "$DUCKDB" ] || "$REPO/tools/dev/fetch_duckdb.sh"
HCPAT='^\./arma3server_x64 -client -connect=127\.0\.0\.1 .* -name=hotwashcheck_hc[AB]? '
HCPAT_A=${HCPAT/\[AB\]\?/A}
if pgrep -f '^\./arma3server_x64 -name=hotwashcheck ' > /dev/null || pgrep -f "$HCPAT" > /dev/null; then
  echo "an hotwashcheck server or headless client runs already" >&2
  exit 1
fi

# The load check wants a quiet machine: at least 8000 MB available and a 1-min load under 1,
# waited for up to 10 min.
if [ "$MODE" = load ]; then
  w=0
  while :; do
    avail=$(awk '/^MemAvailable:/ { print int($2 / 1024) }' /proc/meminfo)
    load1=$(cut -d' ' -f1 /proc/loadavg)
    awk -v l="$load1" 'BEGIN { exit !(l < 1) }' && [ "$avail" -ge 8000 ] && break
    [ "$w" -ge 600 ] && { echo "machine not quiet after 10 min: load $load1, $avail MB available" >&2; exit 1; }
    sleep 10; w=$((w + 10))
  done
  echo "before the start: load $load1, $avail MB available"
fi

T=$(mktemp -d)
trap 'rm -rf "$T"; pkill -f "$HCPAT" || true' EXIT
m="$T/rec_check.VR"
cp -r "$REPO/tools/probes/rec_check.VR" "$m"
# The load check measures the core alone: no demo plugin; the mission starts the run itself.
if [ "$MODE" = load ]; then
  sed -i 's/^force hotwash_enabled = true;/force hotwash_enabled = false;/' "$m/cba_settings.sqf"
else
  cp "$REPO/tools/probes/plugin_example/demo.sqf" "$m/demo.sqf"
fi
CMDPW="cmd$RANDOM$RANDOM"
printf 'ap_n = %s;\nap_mode = "%s";\nap_recMin = %s;\nap_player = %s;\nap_preset = "%s";\nap_off = %s;\nap_hcShare = %s;\nap_bench = %s;\nap_cmdPw = "%s";\nap_mcmd = "#%s";\nap_noEnd = %s;\n' \
  "$N" "$MODE" "$MIN" "$([ "$PLAYER" = 1 ] && echo true || echo false)" "$([ "$ACE" = 1 ] && echo "$PRESET")" \
  "$OFF" "$HC" "$([ "$BENCH" = 1 ] && echo true || echo false)" "$CMDPW" \
  "$MCMD" "$([ "$NOEND" = 1 ] && echo true || echo false)" > "$m/config.sqf"
# Read on every machine; only a client's hello uses it.
[ -n "$PROTO" ] && echo "hotwash_protocolTest = $PROTO;" >> "$m/config.sqf"
[ "$BLOCK" = 1 ] && echo 'ap_block = true;' >> "$m/config.sqf"
[ "$ACE" = 1 ] && cat "$REPO/tools/probes/capture_probe_presets/$PRESET.sqf" >> "$m/cba_settings.sqf"
rm -rf "$SRV/mpmissions/rec_check.VR" "$SRV/mpmissions/rec_check.VR.pbo"
python3 -I "$REPO/tools/probes/pack_mission.py" "$m" "$SRV/mpmissions/rec_check.VR.pbo"
rm -rf "$RUNS"
mkdir -p "$D/profile" "$D/hc" "$D/hcA" "$D/hcB" "$RUNS"
PASS="ac$RANDOM$RANDOM"
cat > "$D/server.cfg" <<EOF
hostname = "hotwash rec_check local";
password = "$PASS";
serverCommandPassword = "$CMDPW";
maxPlayers = 4;
$([ "$PLAYER" = 1 ] || echo 'loopback = true;')
headlessClients[] = {"127.0.0.1"};
localClient[] = {"127.0.0.1"};
BattlEye = 0;
verifySignatures = 0;
persistent = 1;
disableVoN = 1;
class Missions { class RC { template = "rec_check.VR"; difficulty = "Regular"; }; };
EOF
# The server runs in its own user scope, memory capped ($MEM_MAX, no swap), so a runaway
# server is killed by the kernel instead of starving the host; the scope's peak is printed at the end.
unit="hotwashcheck-$$"
(cd "$SRV" && nohup systemd-run --user --scope --quiet --unit="$unit" -p MemoryMax="$MEM_MAX" -p MemorySwapMax=0 \
  env HOTWASH_RUNS="$RUNS" LD_LIBRARY_PATH="$PWD:$PWD/linux64" ./arma3server_x64 -name=hotwashcheck \
  -config="$D/server.cfg" -profiles="$D/profile" -port=3402 -autoInit "${SMODS[@]}" \
  > "$OUT" 2>&1 < /dev/null &)
sleep 2
cg="/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value "$unit.scope" 2> /dev/null)"
[ -r "$cg/memory.peak" ] || { echo "no scope $unit.scope (systemd-run --user failed?)" >&2; cat "$OUT" >&2; exit 1; }
echo "server in $unit.scope, MemoryMax=$(systemctl --user show -p MemoryMax --value "$unit.scope")"
echo "started ($MODE, $N men, $MIN min), output in $OUT, runs in $RUNS"
if [ "$PLAYER" = 1 ]; then
  echo "PLAYER=1: once the cases are done the mission waits for you (an '[ap] ... player waiting' line)."
  echo "Join (no mods): Multiplayer > Direct Connect, password $PASS, then leave and rejoin:"
  for ip in $(ip -4 -o addr show 2> /dev/null | awk '$2 != "lo" { sub("/.*", "", $4); print $4 }'); do echo "  $ip:3402"; done
fi
# The headless client: started on the mission's n-th "hc want start" line, stopped on its n-th
# "hc want stop", each in its own memory-capped scope; one at a time.
hc_n=0
hc_on=0
hc_peak=0
hc_cg=""
hc_stop() {
  [ "$hc_on" = 1 ] || return 0
  local p
  p=$(cat "$hc_cg/memory.peak" 2> /dev/null || echo 0)
  [ "$p" -gt "$hc_peak" ] && hc_peak=$p
  pkill -f "$HCPAT" || true
  hc_on=0
  echo "  headless client $hc_n stopped (peak $((p / 1048576)) MB)"
}
hc_start() {
  hc_n=$((hc_n + 1))
  if [ "$MODE" = client ]; then
    local ace=""; [ "$ACE" = 1 ] && ace=";@ace"
    hc_launch A "-mod=@CBA$ace;$MOD"
    hc_launch B "-mod=@CBA$ace"
  else
    hc_launch "" ${HMODS[@]+"${HMODS[@]}"}
  fi
  hc_on=1
}
hc_launch() { # hc_launch <A|B|""> [mods]
  local n="$1" u="hotwashcheck-hc$1-$$-$hc_n"
  shift
  (cd "$SRV" && nohup systemd-run --user --scope --quiet --unit="$u" -p MemoryMax="$MEM_MAX_HC" -p MemorySwapMax=0 \
    env LD_LIBRARY_PATH="$PWD:$PWD/linux64" ./arma3server_x64 -client -connect=127.0.0.1 -port=3402 \
    -password="$PASS" -name="hotwashcheck_hc$n" -profiles="$D/hc$n" -nosound "$@" \
    > "$D/hc${n}_$hc_n.out" 2>&1 < /dev/null &)
  sleep 2
  hc_cg="/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value "$u.scope" 2> /dev/null)"
  echo "  headless client $n$hc_n started in $u.scope (MemoryMax $MEM_MAX_HC), output $D/hc${n}_$hc_n.out"
}
t=0
said=0
killed=0
# load: the server's and the headless client's RSS (MB) at the end of each window.
wins=0
rss() { local p; p=$(pgrep -f "$1" | head -n 1); [ -n "$p" ] && awk '/^VmRSS:/ { print int($2 / 1024) }' "/proc/$p/status" 2> /dev/null || echo 0; }
rss_log=()
until grep -q '\[ap\] [0-9.]* all done' "$OUT" 2> /dev/null || [ "$t" -ge "$TIMEOUT" ] || [ ! -r "$cg/memory.peak" ]; do
  sleep 2; t=$((t + 2))
  starts=$(grep -ac '\[ap\] [0-9.]* hc want start' "$OUT" || true)
  stops=$(grep -ac '\[ap\] [0-9.]* hc want stop' "$OUT" || true)
  if [ "$hc_on" = 1 ] && [ "$stops" -ge "$hc_n" ]; then hc_stop; fi
  if [ "$hc_on" = 0 ] && [ "$starts" -gt "$hc_n" ]; then hc_start; fi
  if [ "$killed" = 0 ] && grep -q '\[ap\] [0-9.]* hc want killA' "$OUT"; then
    killed=1
    pkill -KILL -f "$HCPAT_A" || true
    echo "  headless client A killed"
  fi
  if [ "$said" = 0 ] && grep -q '\[ap\] [0-9.]* player waiting' "$OUT"; then
    said=1
    echo "  $(grep -a '\[ap\] [0-9.]* player waiting' "$OUT" | head -n 1 | tr -d '\r')"
  fi
  [ $((t % 60)) = 0 ] && [ -r "$cg/memory.current" ] && echo "  ${t} s: server memory $(($(cat "$cg/memory.current") / 1048576)) MB"
  if [ "$MODE" = load ]; then
    n=$(grep -ac '\[ap\] [0-9.]* loadwin' "$OUT" || true)
    if [ "$n" -gt "$wins" ]; then
      wins=$n
      w=$(grep -a '\[ap\] [0-9.]* loadwin' "$OUT" | tail -n 1 | awk '{ for (i = 1; i < NF; i++) if ($i == "loadwin") { print $(i + 1) "_" $(i + 2); exit } }')
      rss_log+=("$w $(rss '^\./arma3server_x64 -name=hotwashcheck ') $(rss "$HCPAT")")
      echo "  window $w: server RSS ${rss_log[-1]#* }"
    fi
  fi
done
hc_stop
peak=$(cat "$cg/memory.peak" 2> /dev/null || echo 0)
pkill -f '^\./arma3server_x64 -name=hotwashcheck ' || true
echo "server memory peak $((peak / 1048576)) MB (scope $unit.scope, MemoryMax $MEM_MAX)"
echo "headless client sessions $hc_n, memory peak $((hc_peak / 1048576)) MB (MemoryMax $MEM_MAX_HC)"
grep -q '\[ap\] [0-9.]* all done' "$OUT" || { echo "timed out after ${t} s"; exit 1; }
echo "done after ${t} s"
grep -a '\[hotwash\]\|\[ap\]' "$OUT" | grep -av '\[ap\] [0-9.]* recwin' || true
grep -a '\[ap\] [0-9.]* recwin' "$OUT" || true
fail=0
check() { # check <name> <ok 0|1> <detail>
  if [ "$2" = 1 ]; then echo "PASS $1: $3"; else echo "FAIL $1: $3"; fail=1; fi
}
errors=$(grep -ac 'Error in expression' "$OUT" || true)
grep -a -A3 'Error in expression' "$OUT" | head -n 8 || true
check "no script errors" "$([ "$errors" = 0 ] && echo 1 || echo 0)" "$errors 'Error in expression' lines in the RPT"

if [ "$MODE" = mchange ]; then
  q2() { (cd "$1" && "$DUCKDB" -no-agent -noheader -list -c "$2") || echo error; }
  grep -a '\[ap\] [0-9.]* mchange\|\[hotwash\] .*\(abandoned\|stopped\|recording\|extension\)' "$OUT" | tr -d '\r' || true
  mapfile -t rd < <(find "$RUNS" -mindepth 1 -maxdepth 1 -type d | sort)
  check "two run folders" "$([ "${#rd[@]}" = 2 ] && echo 1 || echo 0)" "${#rd[@]} in $RUNS: ${rd[*]##*/}"
  for r in "${rd[@]}"; do
    echo "$r:"; ls -l "$r"
    p=$(find "$r" -mindepth 2 -name 'part-*.parquet' | wc -l)
    lk=$([ -e "$r/run.lock" ] && echo 1 || echo 0)
    check "merged ${r##*/}" "$([ "$p" = 0 ] && [ "$lk" = 0 ] && [ -f "$r/core.end.parquet" ] && echo 1 || echo 0)" "$p parts left, run.lock left $lk"
    echo "  rows: core.s $(q2 "$r" "select count(*) from 'core.s.parquet'"), t $(q2 "$r" "select min(t) || '..' || max(t) from 'core.s.parquet'"), t0 $(grep -o '"t0": [0-9]*' "$r/run.json"), end $(q2 "$r" "select string_agg(reason, ',') from 'core.end.parquet'")"
  done
  e1=$(q2 "${rd[0]:-/nonexistent}" "select string_agg(reason, ',') from 'core.end.parquet'")
  e2=$(q2 "${rd[1]:-/nonexistent}" "select string_agg(reason, ',') from 'core.end.parquet'")
  if [ "$NOEND" = 1 ]; then
    check "first run ended abandoned (no end handlers)" "$([ "$e1" = abandoned ] && echo 1 || echo 0)" "$e1"
  else
    check "first run ended abandoned or mission end" "$(case "$e1" in abandoned | "mission end") echo 1 ;; *) echo 0 ;; esac)" "$e1"
  fi
  check "second run ended stop" "$([ "$e2" = stop ] && echo 1 || echo 0)" "$e2"
  ended=$(grep -ac '\[hotwash\] stopped .* (mission end)' "$OUT" || true)
  aband=$(grep -ac '\[hotwash\] .*: abandoned (a new start)' "$OUT" || true)
  echo "finding: on #$MCMD (NOEND=$NOEND) Ended/MPEnded ran the stop $ended times; the extension ended $aband runs abandoned"
  # The second run's mission time starts again near 0 (t is the mission's time).
  s2=$(q2 "${rd[1]:-/nonexistent}" "select min(t) from 'core.s.parquet'")
  check "second run's t from its own mission start" "$([ "$s2" -lt 120000 ] 2> /dev/null && echo 1 || echo 0)" "first core.s t $s2 ms"
  exit $fail
fi

if [ "$MODE" = client ]; then
  q2() { (cd "$1" && "$DUCKDB" -no-agent -noheader -list -c "$2") || echo error; }
  mapfile -t rd < <(sed -n 's/.*\[ap\] [0-9.]* rec stopped \(.*\)$/\1/p' "$OUT" | tr -d '\r')
  want=$((2 - ACE))
  check "$want runs" "$([ "${#rd[@]}" = "$want" ] && [ -d "${rd[0]}" ] && echo 1 || echo 0)" "${rd[*]##*/}"
  [ "${#rd[@]}" = "$want" ] || exit 1
  A=$(sed -n 's/.*\[ap\] [0-9.]* clients A \([0-9]*\) B .*/\1/p' "$OUT" | tail -n 1)
  for f in "$D"/hcA_*.out "$D"/hcB_*.out; do
    e=$(grep -ac 'Error in expression' "$f" || true)
    check "no script errors in ${f##*/}" "$([ "$e" = 0 ] && echo 1 || echo 0)" "$e lines"
  done
  if [ "$ACE" = 1 ]; then
    r=${rd[0]}
    read -r sh S1 A1 B1 < <(sed -n 's/.*\[ap\] [0-9.]* acewin ids s \([0-9]*\) S \([0-9]*\) A \([0-9]*\) B \([0-9]*\).*/\1 \2 \3 \4/p' "$OUT")
    own=$(sed -n 's/.*\[ap\] [0-9.]* acewin owners A \([0-9]*\) S \([0-9]*\).*/\1 \2/p' "$OUT" | tr -d '\r')
    check "the two men changed machines" "$([ "$own" = "2 $A" ] && echo 1 || echo 0)" "$own"
    (cd "$r" && "$DUCKDB" -no-agent -c "select * from 'ace.wound.parquet' order by t" -c "select t, text from 'core.mark.parquet' order by t") || true
    # A man's wounds between two marks: "rows sources src shooters(all the shooter) ammo".
    w() { # w <man> <from> <to>
      q2 "$r" "select count(*) || ' ' || count(distinct coalesce(src, 0)) || ' ' || coalesce(max(coalesce(src, 0)), -1) || ' '
        || count(*) filter (shooter = $sh and ammo is not null) || ' ' || count(*) filter (shooter is null and ammo is null)
        from 'ace.wound.parquet' where unit = $1 and t >= (select t from 'core.mark.parquet' where text = '$2') - 200
        and t < (select t from 'core.mark.parquet' where text = '$3')"
    }
    wcheck() { # wcheck <name> <man> <from> <to> <src> <with|without shooter>
      read -r n srcs src with none < <(w "$2" "$3" "$4")
      if [ "$6" = with ]; then got=$with; else got=$none; fi
      check "$1" "$([ "$n" -gt 0 ] && [ "$srcs" = 1 ] && [ "$src" = "$5" ] && [ "$got" = "$n" ] && echo 1 || echo 0)" "$n rows, $srcs writers, src $src, $with with shooter and ammo, $none without"
    }
    wcheck "the server's man: rows of the server with shooter" "$S1" cw1 ch1 0 with
    wcheck "A's man: rows of A with shooter" "$A1" cw1 ch1 "$A" with
    wcheck "B's man: rows of the server without shooter" "$B1" cw1 ch1 0 without
    for m in "$S1" "$A1"; do
      read -r n _ < <(w "$m" ch1 cw2)
      check "man $m: no row at his change of owner" "$([ "$n" = 0 ] && echo 1 || echo 0)" "$n rows"
    done
    wcheck "the server's man, now A's: rows of A with shooter" "$S1" cw2 ckd "$A" with
    wcheck "A's man, now the server's: rows of the server with shooter" "$A1" cw2 ckd 0 with
    wcheck "killed on A: his last wounds of A with shooter" "$S1" ckd cwend "$A" with
    for m in "$S1" "$B1"; do
      d=$(q2 "$r" "select count(*) from 'ace.death.parquet' where unit = $m and src is null")
      late=$(q2 "$r" "select count(*) from 'ace.wound.parquet' w where unit = $m and t > (select max(t) + 1000 from 'ace.death.parquet' where unit = $m)")
      check "man $m: one death by the server, no wound after it" "$([ "$d" = 1 ] && [ "$late" = 0 ] && echo 1 || echo 0)" "$d ace.death rows, $late wounds later than 1 s after"
    done
    # Treatments by medics of A (with the mod) and of B: what/medic/part/item/writer/done in order.
    clt() { q2 "$r" "select json_extract(fields, '\$.$1')::uinteger from 'core.mark.parquet' where text = 'clt'"; }
    mA=$(clt mA); mB=$(clt mB); pS=$(clt pS); pB=$(clt pB)
    (cd "$r" && "$DUCKDB" -no-agent -c "select * from 'ace.treat.parquet' order by t") || true
    given() { # given <patient> <comparison with the last mark>
      q2 "$r" "select coalesce(string_agg(what || '/' || case medic when $mA then 'A' when $mB then 'B' else '-' end || '/' || coalesce(part, '-') || '/' || coalesce(item, '-')
        || '/' || case src when $A then 'A' else coalesce(src::varchar, 'server') end || '/' || done, ' ' order by t), 'none')
        from 'ace.treat.parquet' where unit = $1 and t $2 (select t from 'core.mark.parquet' where text = 'cltlast')"
    }
    got=$(given "$pS" "<")
    exp="bandage/A/leftleg/ACE_fieldDressing/A/true bandage/B/rightleg/-/server/true tourniquet/A/leftarm/ACE_tourniquet/A/true bandage/A/leftleg/ACE_fieldDressing/A/false"
    check "the server's patient: each treatment once, A's exact, no second tourniquet, one broken off" "$([ "$got" = "$exp" ] && echo 1 || echo 0)" "$got"
    got=$(given "$pB" "<")
    check "B's patient: each treatment once" "$([ "$got" = "bandage/A/leftleg/ACE_fieldDressing/A/true bandage/B/rightleg/-/server/true" ] && echo 1 || echo 0)" "$got"
    got=$(given "$pS" ">=")
    check "A killed right after a treatment: once" "$([ "$(wc -w <<< "$got")" = 1 ] && [[ "$got" == bandage/A/* ]] && echo 1 || echo 0)" "$got"
    exit $fail
  fi
  has() { [ -f "$1/core.client.parquet" ] && echo "'core.client.parquet'" || echo "(select 0::bigint as t, 0 as machine, '' as op where false)"; }
  # Rows of a table whose man (column u) is in a list, between a round's marks.
  rows() { # rows <run> <table> <round> <ids> [and ...]
    q2 "$1" "select count(*) from '$2.parquet' where u in ($4) ${5:-}
      and t between (select min(t) from 'core.mark.parquet' where text = 'cfire' and fields::varchar like '%\"$3\"%')
                and (select max(t) from 'core.mark.parquet' where text = 'cend' and fields::varchar like '%\"$3\"%')"
  }
  # A list's men whose owner at the round's start is neither the server nor a client that is on.
  incomplete() { # incomplete <run> <round> <ids>
    q2 "$1" "with m as (select min(t) as t from 'core.mark.parquet' where text = 'cfire' and fields::varchar like '%\"$2\"%'),
      o as (select u, arg_max(machine, o.t) as machine from 'core.owner.parquet' o, m where o.t <= m.t and u in ($3) group by u),
      c as (select machine, arg_max(op, c.t) as op from $(has "$1") c, m where c.t <= m.t group by machine)
      select count(*) from o left join c using (machine) where machine <> 2 and coalesce(op, 'off') <> 'on'"
  }
  while read -r round who machine fired hit shooters targets; do
    r=${rd[0]}; [ "$round" = one ] || r=${rd[1]}
    s=$(rows "$r" core.shot "$round" "$shooters")
    h=$(rows "$r" core.hit "$round" "$targets")
    want="src is null"; [ "$who" = A ] && [ "$machine" = "$A" ] && [ -z "$FALLBACK" ] && want="src = $A and arrived >= t"
    s2=$(rows "$r" core.shot "$round" "$shooters" "and $want")
    h2=$(rows "$r" core.hit "$round" "$targets" "and $want")
    i=$(rows "$r" core.shot "$round" "$shooters" "and impact_x is not null")
    inc=$(incomplete "$r" "$round" "$shooters,$targets")
    if [ "$who" = B ] || { [ "$who" = A ] && [ -n "$FALLBACK" ] && [ "$machine" != 2 ]; }; then
      check "$round $who: at most what it fired" "$([ "$fired" -gt 50 ] && [ "$s" -le "$fired" ] && [ "$h" -le "$hit" ] && echo 1 || echo 0)" "$s of $fired shots, $h of $hit hits"
      check "$round $who: not complete" "$([ "$inc" = 8 ] && echo 1 || echo 0)" "$inc of 8 men not complete"
    else
      check "$round $who: every shot and hit" "$([ "$fired" -gt 50 ] && [ "$hit" -gt 10 ] && [ "$s" = "$fired" ] && [ "$h" = "$hit" ] && echo 1 || echo 0)" "$s of $fired shots, $h of $hit hits"
      check "$round $who: complete" "$([ "$inc" = 0 ] && echo 1 || echo 0)" "$inc of 8 men not complete"
    fi
    check "$round $who: rows by $([ "$want" = "src is null" ] && echo the server || echo A)" "$([ "$s2" = "$s" ] && [ "$h2" = "$h" ] && echo 1 || echo 0)" "$s2 of $s shots, $h2 of $h hits"
    pct=$((s > 0 ? 100 * i / s : 0))
    echo "  $round $who: $pct % of the shots with an impact"
    [ "$round$who" = oneS ] && ps=$pct
    [ "$round$who" = oneA ] && [ -z "$FALLBACK" ] && check "impacts of A as often as the server's" "$([ $((pct - ps)) -le 5 ] && [ $((ps - pct)) -le 5 ] && echo 1 || echo 0)" "$pct % and $ps %"
  done < <(sed -n 's/.*\[ap\] [0-9.]* ccount \([a-z]*\) \([SAB]\) machine \([0-9]*\) fired \([-0-9]*\) hit \([-0-9]*\) shooters \([0-9,]*\) targets \([0-9,]*\).*/\1 \2 \3 \4 \5 \6 \7/p' "$OUT")
  rounds=$(grep -ac '\[ap\] [0-9.]* ccount' "$OUT" || true)
  check "every count there" "$([ "$rounds" = "$([ -n "$FALLBACK" ] && echo 7 || echo 11)" ] && echo 1 || echo 0)" "$rounds"
  if [ "$BLOCK" = 1 ]; then
    for r in "${rd[@]}"; do
      n=$(q2 "$r" "select count(*) filter (op = 'on') || ' ' || count(*) filter (op = 'off') from $(has "$r")")
      check "${r##*/}: A gave up after three tries" "$([ "$n" = "3 3" ] && echo 1 || echo 0)" "on and off rows: $n"
    done
  elif [ -n "$PROTO" ]; then
    check "no client on" "$([ ! -e "${rd[0]}/core.client.parquet" ] && [ ! -e "${rd[1]}/core.client.parquet" ] && echo 1 || echo 0)" "core.client absent in both runs"
    ref=$(grep -ac "\[hotwash\] client $A refused" "$OUT" || true)
    check "refused once per run" "$([ "$ref" = 2 ] && echo 1 || echo 0)" "$ref lines"
  else
    grep -a '\[ap\] [0-9.]* cstatus' "$OUT" | tr -d '\r' | python3 -I -c '
import json, sys
a, ok = sys.argv[1], True
for line in sys.stdin:
    run, text = line.split(" cstatus ", 1)[1].split(" ", 1)
    c = json.loads(text)["clients"].get(a, {})
    good = c.get("rows", 0) > 0 and c["dropped"] == 0 and c["clamped"] <= 0.01 * c["rows"] and c["clamp_max_ms"] < 200
    ok = ok and good
    print("  run", run, "client A", c)
sys.exit(not ok)' "$A" && st=1 || st=0
    check "A's rows: none dropped, at most 1 % cut, by less than 200 ms" "$st" "see above"
    # The start, the scripted off, the late answer taken back, the new one.
    ops=$(q2 "${rd[1]}" "select string_agg(op, ' ' order by t) from 'core.client.parquet'")
    lateoff=$(q2 "${rd[1]}" "select (select min(t) from 'core.client.parquet' where op = 'off' and uid = 'late') - (select min(t) from 'core.client.parquet' where op = 'on' and uid = 'late')")
    check "second run: a late answer is taken back" "$([ "$ops" = "on off on off on off" ] && [ "$lateoff" = 1 ] && echo 1 || echo 0)" "$ops; the late one off $lateoff ms after its on"
    handed=$(sed -n 's/.*\[ap\] [0-9.]* handed \([0-9,]*\).*/\1/p' "$OUT" | tail -n 1)
    ho=$(q2 "${rd[1]}" "select count(distinct u) from 'core.owner.parquet' where machine = $A and u in (${handed:-0})")
    check "men handed to A and killed at once: their owner known" "$([ "$ho" = 4 ] && echo 1 || echo 0)" "$ho of 4"
    ch=$(q2 "${rd[1]}" "select count(*) || ' ' || count(src) from 'core.shot.parquet' where ammo like 'DemoCharge%'")
    check "placed charges of the server and A" "$([ "$ch" = "2 1" ] && echo 1 || echo 0)" "rows, of a client: $ch"
    off=$(q2 "${rd[1]}" "select coalesce(max(c.t) - min(m.t), -1) from $(has "${rd[1]}") c, 'core.mark.parquet' m where c.op = 'off' and m.text = 'ckill'")
    check "off row within 12 s of A's death" "$([ "$off" -ge -2000 ] && [ "$off" -ne -1 ] && [ "$off" -le 12000 ] && echo 1 || echo 0)" "$off ms after the kill was asked for"
    lag=$(q2 "${rd[0]}" "select max(arrived - t) || ' ms, median ' || median(arrived - t) from 'core.shot.parquet' where src is not null")
    echo "  arrived - t of A's shots: longest $lag ms"
  fi
  t2=$(q2 "${rd[1]}" "select count(*) from 'core.shot.parquet' where t < (select min(t) from 'core.s.parquet')")
  check "second run holds only its own shots" "$([ "$t2" = 0 ] && echo 1 || echo 0)" "$t2 before its start"
  exit $fail
fi

run=$(sed -n 's/.*\[ap\] [0-9.]* rec stopped \(.*\)$/\1/p' "$OUT" | tail -n 1 | tr -d '\r')
[ -n "$run" ] && [ -d "$run" ] || { echo "FAIL no run folder in the 'rec stopped' line ($run)"; exit 1; }
echo "run folder $run:"
ls -l "$run"
parts=$(find "$run" -mindepth 2 -name 'part-*.parquet' | wc -l)
merged=$(find "$run" -maxdepth 1 -name 'core.*.parquet' | wc -l)
check "merged core files" "$([ "$merged" -gt 0 ] && [ "$parts" = 0 ] && echo 1 || echo 0)" "$merged core.*.parquet, $parts parts left"

# A failed query prints its error and gives "error" (its check fails, the others still run).
q() { (cd "$run" && "$DUCKDB" -no-agent -noheader -list -c "$1") || echo error; }
show() { (cd "$run" && "$DUCKDB" -no-agent -c "$1") || true; }
echo "rows per table:"
for f in "$run"/*.parquet; do
  printf '  %-24s %s\n' "$(basename "$f")" "$(q "select count(*) from '$(basename "$f")'")"
done

if [ "$MODE" = load ]; then
  grep -a '\[ap\] [0-9.]* \(load\|bench\|hc\)' "$OUT" | tr -d '\r' || true
  grep -a '\[ap\] [0-9.]* loadwin' "$OUT" | tr -d '\r' || true
  echo "RSS at the end of each window (window server_MB hc_MB):"
  printf '  %s\n' "${rss_log[@]}"
  # The on windows' recorder ms against their time; frames on against off.
  read -r rms on_n < <(grep -a '\[ap\] [0-9.]* loadwin on ' "$OUT" | tr -d '\r' |
    awk '{ for (i = 1; i < NF; i++) if ($i == "rec_ms") r += $(i + 1); n++ } END { print r + 0, n + 0 }')
  pct=$(awk -v r="$rms" -v n="$on_n" 'BEGIN { printf "%.3f", (n > 0 ? r / (n * 60000) * 100 : 999) }')
  check "recorder SQF at most 0.5 %" "$(awk -v x="$pct" 'BEGIN { print (x <= 0.5) ? 1 : 0 }')" "$rms ms in $on_n on minutes = $pct %"
  srv=$(q "select round(sum(rec_ms) / ((max(t) - min(t) + 10000) / 100.0), 3) from 'core.server.parquet'")
  echo "  core.server.rec_ms: $srv % of the rows' span"
  read -r fmin fmax fon < <(grep -a '\[ap\] [0-9.]* loadwin' "$OUT" | tr -d '\r' |
    awk '{ m = ""; f = 0; for (i = 1; i < NF; i++) { if ($i == "loadwin") m = $(i + 1); if ($i == "frames") f = $(i + 1) }
           if (m == "off") { if (lo == "" || f < lo) lo = f; if (f > hi) hi = f } else { s += f; n++ } }
         END { printf "%d %d %.1f\n", lo, hi, (n ? s / n : 0) }')
  # The fight has its own trend (heaviest after the warm-up, lighter late), so this check alone
  # does not show that no frames were lost: the table below puts each window's frames beside
  # the mission's own shot count (fired, on or off) to compare windows of the same intensity.
  echo "frames and fired (the mission's FiredMan count, on or off) per window:"
  grep -a '\[ap\] [0-9.]* loadwin' "$OUT" | tr -d '\r' |
    awk '{ for (i = 1; i < NF; i++) { if ($i == "loadwin") w = $(i + 1) "_" $(i + 2); if ($i == "frames") f = $(i + 1); if ($i == "fired") s = $(i + 1) }
           printf "  %-6s frames %5d fired %5d\n", w, f, s }'
  check "frames on at least the off windows' lowest (not a no-loss proof)" "$(awk -v a="$fon" -v lo="$fmin" 'BEGIN { print (a >= lo) ? 1 : 0 }')" \
    "on mean $fon frames/min, off $fmin..$fmax"
  read -r pslow pall pn < <(grep -a '\[hotwash\] .*: part [0-9]* written' "$OUT" | tr -d '\r' |
    awk '{ for (i = 1; i < NF; i++) { if ($i == "rows," && $(i + 2) == "ms,") { a = $(i + 1); if (a > all) all = a }
           if ($i == "slowest") { v = $(i + 2); if (v > sl) sl = v } } n++ } END { print sl + 0, all + 0, n + 0 }')
  check "part writes under 200 ms" "$(awk -v a="$pall" -v n="$pn" 'BEGIN { print (n > 0 && a < 200) ? 1 : 0 }')" \
    "$pn part spans, slowest file $pslow ms, slowest span (all files) $pall ms"
  r0=""; r1=""
  for e in "${rss_log[@]}"; do
    set -- $e
    [ "$1" = "off_$OFF" ] && r0=$2
    [ "$1" = "on_$MIN" ] && r1=$2
  done
  check "server RSS growth over the on windows under 50 MB" "$([ -n "$r0" ] && [ -n "$r1" ] && [ $((r1 - r0)) -lt 50 ] && echo 1 || echo 0)" \
    "${r0:-?} MB before the start, ${r1:-?} MB at the end of the on windows"
  # What each machine counted of its own men's shots and hits against the run's rows, between the
  # marks. They do not fall into one frame, so a few at the edges may differ.
  grep -a '\[ap\] [0-9.]* hcwin' "$OUT" | tr -d '\r' || true
  while read -r m fired hit; do
    want="src is null"; [ "$m" != 2 ] && [ "$HCMOD" = 1 ] && want="src = $m"
    span="t between (select min(t) from 'core.mark.parquet' where text = 'own_on') and (select min(t) from 'core.mark.parquet' where text = 'own_off')"
    s=$(q "select count(*) from 'core.shot.parquet' where $want and $span")
    h=$(q "select count(*) from 'core.hit.parquet' where $want and $span")
    echo "  machine $m: $s rows of $fired shots, $h rows of $hit hits"
    # Without the mod the server records the others' men too, as far as it sees them.
    [ "$HCMOD" = 1 ] || continue
    check "machine $m: its shots and hits, 0.5 % and 5 rows apart at most" "$(awk -v s="$s" -v f="$fired" -v h="$h" -v i="$hit" \
      'function d(a, b) { return (a > b ? a - b : b - a) <= 5 + b * 0.005 } BEGIN { print (d(s, f) && d(h, i)) ? 1 : 0 }')" "$s of $fired, $h of $hit"
  done < <(sed -n 's/.*\[ap\] [0-9.]* own \([0-9]*\) fired \([0-9]*\) hit \([0-9]*\).*/\1 \2 \3/p' "$OUT")
  if [ "$HCMOD" = 1 ]; then
    show "select op, t from 'core.client.parquet' order by t"
    show "select count(*) as rows, median(arrived - t) as median_ms, quantile_cont(arrived - t, 0.99) as p99_ms, max(arrived - t) as max_ms from 'core.shot.parquet' where src is not null"
  fi
  echo "per minute of the run (core.s samples, shots, hits, kills):"
  show "with m as (select distinct (t // 60000) as minute from 'core.s.parquet')
        select minute,
          (select count(*) from 'core.s.parquet' s where s.t // 60000 = m.minute) as s,
          (select count(*) from 'core.shot.parquet' s where s.t // 60000 = m.minute) as shots,
          (select count(*) from 'core.hit.parquet' s where s.t // 60000 = m.minute) as hits,
          (select count(*) from 'core.kill.parquet' s where s.t // 60000 = m.minute) as kills
        from m order by minute"
  echo "run.json:"
  cat "$run/run.json"
  echo
  exit $fail
fi

if [ "$MODE" = acecost ]; then
  grep -a '\[hotwash_ace\]' "$OUT" | tr -d '\r' || true
  grep -a '\[ap\] [0-9.]* acecost' "$OUT" | tr -d '\r' || true
  wn=$(q "select count(*) from 'ace.wound.parquet'")
  dn=$(q "select count(*) from 'ace.death.parquet'")
  check "ace.wound rows" "$([ "$wn" -gt 0 ] 2> /dev/null && echo 1 || echo 0)" "$wn wound rows, $dn deaths"
  read -r pms mins men < <(grep -a '\[ap\] [0-9.]* acecost' "$OUT" | tr -d '\r' |
    awk '{ for (i = 1; i < NF; i++) { if ($i == "poll_ms") p += $(i + 1); if ($i == "men") m = $(i + 1) } n++ } END { print p + 0, n + 0, m + 0 }')
  pct=$(awk -v p="$pms" -v n="$mins" 'BEGIN { printf "%.3f", (n > 0 ? p / (n * 60000) * 100 : 999) }')
  # 0.28 % before treatments were recorded, and at most 0.1 % for them.
  check "ace poll at most 0.38 %" "$(awk -v x="$pct" 'BEGIN { print (x <= 0.38) ? 1 : 0 }')" "$pms ms in $mins min = $pct % (men at the end $men)"
  cms=$(grep -a '\[ap\] [0-9.]* acecost' "$OUT" | tr -d '\r' | awk '{ for (i = 1; i < NF; i++) if ($i == "care_ms") c += $(i + 1) } END { print c + 0 }')
  cpct=$(awk -v p="$cms" -v n="$mins" 'BEGIN { printf "%.3f", (n > 0 ? p / (n * 60000) * 100 : 999) }')
  echo "treatment, state and vitals: $cms ms of it = $cpct %"
  exit $fail
fi

if [ "$MODE" = ace ]; then
  # A mark's field: am <mark text> <field>.
  am() { q "select json_extract(fields, '\$.$2')::uinteger from 'core.mark.parquet' where text = '$1' order by t limit 1"; }
  grep -a '\[hotwash_ace\]' "$OUT" | tr -d '\r' || true
  echo "ace.settings (the plugin's own rows):"
  show "select name, value from 'ace.settings.parquet' where name not like 'ace_medical%' order by name"
  sn=$(q "select count(*) from 'ace.settings.parquet' where name like 'ace_medical%'")
  check "ace.settings rows" "$([ "$sn" -ge 50 ] && echo 1 || echo 0)" "$sn ace_medical* settings"
  mode=$(q "select value from 'ace.settings.parquet' where name = 'ace_mode'")
  check "ace_mode $PRESET" "$([ "$mode" = "\"$PRESET\"" ] && echo 1 || echo 0)" "ace_mode $mode"
  for c in acekill aceuncon acekillhc; do
    echo "$c: shooter $(am $c s), victim $(am $c v)"
  done
  ks=$(am acekill s); kv=$(am acekill v); us=$(am aceuncon s); uv=$(am aceuncon v); hs=$(am acekillhc s); hv=$(am acekillhc v)
  echo "ace.wound, ace.uncon, ace.death, core.kill of the victims:"
  show "select t, unit, part, type, severity, shooter, ammo from 'ace.wound.parquet' where unit in (${kv:-0}, ${uv:-0}) order by t"
  show "select t, unit, \"on\" from 'ace.uncon.parquet' where unit in (${kv:-0}, ${uv:-0}) order by t"
  show "select t, unit, instigator, cause from 'ace.death.parquet' where unit in (${kv:-0}, ${uv:-0}) order by t"
  show "select t, u, killer, \"by\" from 'core.kill.parquet' where u in (${kv:-0}, ${uv:-0}) order by t"
  # acekill: a server victim, the shooter remote: ACE's local woundReceived on the server names him.
  wn=$(q "select count(*) from 'ace.wound.parquet' where unit = ${kv:-0}")
  wok=$(q "select count(*) from 'ace.wound.parquet' where unit = ${kv:-0} and shooter = ${ks:-0} and ammo is not null")
  check "acekill: wounds with the shooter" "$([ "$wn" -ge 1 ] && [ "$wok" = "$wn" ] && echo 1 || echo 0)" "$wok of $wn wound rows of victim ${kv:-?} with shooter ${ks:-?} and an ammo"
  di=$(q "select coalesce(string_agg(coalesce(instigator::varchar, 'null'), ','), 'none') from 'ace.death.parquet' where unit = ${kv:-0}")
  kk=$(q "select coalesce(string_agg(killer || '/' || \"by\", ','), 'none') from 'core.kill.parquet' where u = ${kv:-0}")
  check "acekill: ace.death instigator the shooter" "$([ "$di" = "${ks:-x}" ] && echo 1 || echo 0)" "instigator $di, shooter ${ks:-?}"
  check "acekill: core.kill killer/by the shooter" "$([ "$kk" = "${ks:-x}/${ks:-x}" ] && echo 1 || echo 0)" "killer/by $kk"
  rv=$(am acereopen v); rt=$(q "select t from 'core.mark.parquet' where text = 'acereopen'")
  rb=$(q "select count(*) from 'ace.wound.parquet' where unit = ${rv:-0} and t < ${rt:-0}")
  ra=$(q "select count(*) from 'ace.wound.parquet' where unit = ${rv:-0} and t >= ${rt:-0}")
  check "acereopen: a reopened wound is no new wound" "$([ "$rb" -ge 1 ] && [ "$ra" = 0 ] && echo 1 || echo 0)" "man ${rv:-?}: $rb wound rows before the reopening, $ra after"
  hm=$(grep -ac '\[hotwash_ace\] hash maps compare by content: true' "$OUT" || true)
  check "hash maps compare by content" "$([ "$hm" = 1 ] && echo 1 || echo 0)" "$hm lines (fnc_wound's unchanged test)"
  late=$(q "select count(*) from 'ace.wound.parquet' w join 'ace.death.parquet' d on w.unit = d.unit where w.t > d.t + 250")
  check "no wounds of a corpse" "$([ "$late" = 0 ] && echo 1 || echo 0)" "$late wound rows more than 250 ms after the man's death"
  # aceuncon: a remote victim: the wounds from the shared variable, no shooter or ammo.
  rn=$(q "select count(*) from 'ace.wound.parquet' where unit = ${uv:-0}")
  rnull=$(q "select count(*) from 'ace.wound.parquet' where unit = ${uv:-0} and shooter is null and ammo is null")
  check "aceuncon: remote wounds, shooter and ammo null" "$([ "$rn" -ge 1 ] && [ "$rnull" = "$rn" ] && echo 1 || echo 0)" "$rnull of $rn wound rows of victim ${uv:-?} without shooter and ammo"
  uo=$(q "select coalesce(string_agg(\"on\"::varchar, ',' order by t), 'none') from 'ace.uncon.parquet' where unit = ${uv:-0}")
  check "aceuncon: uncon on, then off" "$(case "$uo" in true,false*) echo 1 ;; *) echo 0 ;; esac)" "$uo"
  # acekillhc: a remote victim killed through ACE.
  hi=$(q "select coalesce(string_agg(coalesce(instigator::varchar, 'null'), ','), 'none') from 'ace.death.parquet' where unit = ${hv:-0}")
  hk=$(q "select coalesce(string_agg(killer || '/' || \"by\", ','), 'none') from 'core.kill.parquet' where u = ${hv:-0}")
  check "acekillhc: ace.death instigator the shooter" "$([ "$hi" = "${hs:-x}" ] && echo 1 || echo 0)" "instigator $hi, shooter ${hs:-?}"
  check "acekillhc: core.kill killer/by the shooter" "$([ "$hk" = "${hs:-x}/${hs:-x}" ] && echo 1 || echo 0)" "killer/by $hk"
  bad=$(q "select (select count(*) from 'ace.wound.parquet' where unit not in (select u from 'core.unit.parquet'))
           + (select count(*) from 'ace.death.parquet' where unit not in (select u from 'core.unit.parquet'))")
  check "ace ids in core.unit" "$([ "$bad" = 0 ] && echo 1 || echo 0)" "$bad wound or death rows of a man not in core.unit"
  grep -a '\] [0-9.]* case \(lognew\|treat\)' "$OUT" | tr -d '\r' || true
  ln=$(grep -ac 'case lognew .* PASS' "$OUT" || true)
  check "lognew: the new entries of ACE's log" "$([ "$ln" = 4 ] && echo 1 || echo 0)" "$ln of 4"
  # What a man's treatments are, in order: what/medic/part/item, medic M for the case's medic.
  care() { q "select coalesce(string_agg(what || '/' || case when medic is null then '-' when medic = ${2:-0} then 'M' else 'other' end || '/' || coalesce(part, '-') || '/' || coalesce(item, '-'), ' ' order by t), 'none') from 'ace.treat.parquet' where unit = ${1:-0} and done and src is null"; }
  # The medic of a stitch and of a tourniquet taken off is not in ACE's log.
  all="bandage/M/leftleg/- tourniquet/M/leftleg/ACE_tourniquet tourniquet_off/-/leftleg/- splint/M/leftleg/ACE_splint medicine/M/-/ACE_morphine iv/M/-/ACE_salineIV_250 stitch/-/leftleg/- cpr/M/-/- tourniquet/M/leftleg/ACE_tourniquet full_heal/M/-/-"
  for c in treatall treathc; do
    p=$(am $c p); m=$(am $c m)
    got=$(care "$p" "$m")
    check "$c: every kind once" "$([ "$got" = "$all" ] && echo 1 || echo 0)" "$got"
    show "select t, bleeding, arrest, tourniquets, fractures, splints, open from 'ace.body.parquet' where unit = ${p:-0} order by t"
    bd=$(q "select max(bleeding) > 0 and bool_or(arrest) and max(tourniquets) = 16 and max(fractures) = 16 and max(splints) = 16 and max(open) = 16 from 'ace.body.parquet' where unit = ${p:-0}")
    be=$(q "select bleeding = 0 and not arrest and tourniquets + fractures + splints + open = 0 from 'ace.body.parquet' where unit = ${p:-0} order by t desc limit 1")
    check "$c: the state comes and goes" "$([ "$bd $be" = "true true" ] && echo 1 || echo 0)" "seen $bd, well at the end $be"
    show "select t, blood, pulse, low, high, pain, spo2 from 'ace.vitals.parquet' where unit = ${p:-0} order by t"
    vt=$(q "select count(*) >= 2 and min(d) >= 19500 from (select t - lag(t) over (order by t) as d from 'ace.vitals.parquet' where unit = ${p:-0})")
    ve=$(q "select blood = 6 from 'ace.vitals.parquet' where unit = ${p:-0} order by t desc limit 1")
    vm=$(q "select count(*) from 'ace.vitals.parquet' where unit = ${m:-0}")
    check "$c: vitals every 20 s, a last row when well, none of a healthy man" "$([ "$vt $ve $vm" = "true true 0" ] && echo 1 || echo 0)" "apart $vt, last $ve, the medic's $vm"
  done
  got=$(care "$(am treatrow p)" "$(am treatrow m)")
  check "treatrow: four bandages are four rows" "$([ "$(grep -o 'bandage/M' <<< "$got" | wc -l)" = 4 ] && [ "$(wc -w <<< "$got")" = 4 ] && echo 1 || echo 0)" "$got"
  got=$(care "$(am treattwins p)" 0)
  check "treattwins: no guess between two of a name" "$([ "$got" = "bandage/-/leftleg/-" ] && echo 1 || echo 0)" "$got"
  got=$(care "$(am treatai p)" "$(am treatai m)")
  check "treatai: ACE's AI medic is recorded" "$(case "$got" in *bandage/M/*) echo 1 ;; *) echo 0 ;; esac)" "$got"
  got=$(care "$(am treatold p)" 0)
  check "treatold: nothing from before the recording" "$([ "$got" = none ] && echo 1 || echo 0)" "$got"
  # A man who comes back is a new man: with a track, shots, wounds and treatments of his own.
  # ACE does not reset an AI that comes back on the headless client: he still has the old one's
  # tourniquet there, so that is his state, and he is given no second one. What was done to the old
  # one is no treatment of his.
  for c in treatspawn treatspawnhc; do
    want="bandage/M/leftleg/- tourniquet/M/leftleg/ACE_tourniquet"; before=0
    [ "$c" = treatspawnhc ] && { want="bandage/M/leftleg/-"; before=1; }
    p=$(am $c p); n=$(am $c n); m=$(am $c m); at=$(q "select t from 'core.mark.parquet' where text = '$c'")
    rs=$(q "select count(*) from 'core.respawn.parquet' where unit = ${n:-0} and old_unit = ${p:-0} and unit <> old_unit")
    tr=$(q "select count(*) from 'core.s.parquet' where u = ${n:-0} and t < ${at:-0}")
    check "$c: a new number and a track" "$([ "$rs" = 1 ] && [ "$tr" -ge 1 ] && echo 1 || echo 0)" "man ${p:-?} came back as ${n:-?}: $rs respawn rows, $tr samples before his case"
    got=$(care "$n" "$m")
    check "$c: his treatments, none from before" "$([ "$got" = "$want" ] && echo 1 || echo 0)" "$got"
    wn=$(q "select count(*) from 'ace.wound.parquet' where unit = ${n:-0}")
    bf=$(q "select count(*) filter (t < ${at:-0}) || '/' || max(tourniquets) || '/' || max(open) from 'ace.body.parquet' where unit = ${n:-0}")
    check "$c: one wound, his state as ACE has it" "$([ "$wn $bf" = "1 $before/16/16" ] && echo 1 || echo 0)" "$wn wounds, state rows before/tourniquets/open $bf"
  done
  sh=$(q "select count(*) from 'core.shot.parquet' where u = $(am treatspawn n)")
  check "treatspawn: a shot of his is one row" "$([ "$sh" = 1 ] && echo 1 || echo 0)" "$sh rows of one shot"
  aplug=$(grep -c '"name": "ace"' "$run/run.json" || true)
  check "run.json lists ace" "$([ "$aplug" = 1 ] && echo 1 || echo 0)" "$aplug entries"
  echo "run.json:"
  cat "$run/run.json"
  echo
  exit $fail
fi

s=$(q "select count(*) from 'core.s.parquet'")
check "core.s rows" "$([ "$s" -gt 0 ] && echo 1 || echo 0)" "$s"
orphans=$(q "select count(*) from 'core.s.parquet' where u not in (select u from 'core.unit.parquet')")
check "core.s units in core.unit" "$([ "$orphans" = 0 ] && echo 1 || echo 0)" "$orphans samples of men not in core.unit"

echo "the lean mark and his samples round it:"
show "with m as (select t, json_extract(fields, '\$.u')::uinteger as u from 'core.mark.parquet' where text = 'lean')
      select s.t - m.t as dt_ms, s.u, s.p, s.l, s.o, round(s.x, 2) as x, round(s.y, 2) as y
      from 'core.s.parquet' s join m on s.u = m.u where s.t between m.t - 15000 and m.t + 5000 order by s.t"
lean=$(q "with m as (select t, json_extract(fields, '\$.u')::uinteger as u from 'core.mark.parquet' where text = 'lean')
          select count(*) from 'core.s.parquet' s join m on s.u = m.u
          where s.p = 2 and s.l = 1 and s.t >= m.t and s.t - m.t <= 250")
check "lean within 250 ms" "$([ "$lean" -gt 0 ] && echo 1 || echo 0)" "$lean samples with pose 2, lean 1 in [mark, mark + 250 ms]"

# The core records' cases (task 9). A mark's field: mk <mark text> <field>.
mk() { q "select json_extract(fields, '\$.$2')::uinteger from 'core.mark.parquet' where text = '$1' order by t limit 1"; }
mt() { q "select t from 'core.mark.parquet' where text = '$1' order by t limit 1"; }
echo "core.member of the moved man and of the group whose leader died:"
ju=$(mk join u); jf=$(mk join from); jt=$(mk join to); lg=$(mk leaderdeath g); lt=$(mt leaderdeath)
show "select m.t - (select t from 'core.mark.parquet' where text = 'join') as dt_ms, m.* from 'core.member.parquet' m
      where unit = ${ju:-0} or (\"group\" = ${lg:-0} and op = 'leader') order by t"
jn=$(q "select count(*) from 'core.member.parquet' where unit = ${ju:-0} and op = 'join' and \"group\" = ${jt:-0}")
jl=$(q "select count(*) from 'core.member.parquet' where unit = ${ju:-0} and op = 'leave' and \"group\" = ${jf:-0}")
ja=$(q "select count(*) from 'core.member.parquet' where unit = ${ju:-0} and op in ('join', 'leave')")
# A man's first group is in his core.unit row: no join row of his at the time of that row.
jdup=$(q "select count(*) from 'core.member.parquet' m join 'core.unit.parquet' u on m.unit = u.u and m.t = u.t where m.op = 'join'")
check "no join row at a man's unit row" "$([ "$jdup" = 0 ] && echo 1 || echo 0)" "$jdup join rows at the time of the man's core.unit row"
check "join: one join, one leave" "$([ "$jn" = 1 ] && [ "$jl" = 1 ] && [ "$ja" = 2 ] && echo 1 || echo 0)" \
  "man ${ju:-?} from group ${jf:-?} to ${jt:-?}: $jn join, $jl leave, $ja join/leave rows in all"
ln=$(q "select count(*) from 'core.member.parquet' where op = 'leader' and \"group\" = ${lg:-0} and t >= ${lt:-0}")
check "leader death: one leader row" "$([ "$ln" = 1 ] && echo 1 || echo 0)" "$ln leader rows of group ${lg:-?} after the death"
cu=$(mk captive u)
cs=$(q "select count(*) from 'core.side.parquet' where unit = ${cu:-0} and side = 'civ'")
check "captive: a side row civ" "$([ "$cs" = 1 ] && echo 1 || echo 0)" "$cs rows for man ${cu:-?}"
for k in w e i c d; do
  vn=$(mk vehicles $k)
  vs=$(q "select side from 'core.vehicle.parquet' where veh = ${vn:-0}")
  [ $k = d ] && { what="with a west driver"; side=west; } || { what="without a crew ($k)"; side=unknown; }
  check "vehicle $what: $side" "$([ "$vs" = $side ] && echo 1 || echo 0)" "vehicle ${vn:-?} is ${vs:-not there}"
done

echo "core.marker:"
show "select t, name, op, owner, channel, type, color, replace(text, chr(10), '<LF>') as text, shape,
      size_x, size_y, dir, x, y, alpha, brush, poly from 'core.marker.parquet' order by t"
want="'a,\"b\"' || chr(10) || 'ä'"
ops=$(q "select string_agg(op, ',' order by t) from 'core.marker.parquet' where name = 'ap_m1'")
same=$(q "select count(*) from 'core.marker.parquet' where name = 'ap_m1' and text = $want")
moved=$(q "select count(*) from 'core.marker.parquet' where name = 'ap_m1' and op = 'update' and x = 1300 and y = 1300")
check "marker: create, update, delete" "$([ "$ops" = create,update,delete ] && [ "$moved" = 1 ] && echo 1 || echo 0)" "ops $ops, $moved update at the new position"
check "marker: text unchanged" "$([ "$same" = 3 ] && echo 1 || echo 0)" "$same of 3 rows with the text a,\"b\"<LF>ä"
pre=$(q "select count(*) from 'core.marker.parquet' where name = 'ap_pre' and op = 'create' and text = 'before the start' and owner is null and channel = 'script'")
check "marker: the start scan" "$([ "$pre" = 1 ] && echo 1 || echo 0)" "$pre create rows of ap_pre (made before the start)"
poly=$(q "select count(*) from 'core.marker.parquet' where name = 'ap_m2' and shape = 'POLYLINE' and len(poly) = 6")
check "marker: polyline" "$([ "$poly" -ge 1 ] && echo 1 || echo 0)" "$poly rows of ap_m2 with 6 polyline values"
looks() { q "select string_agg(op || ' ' || alpha::int || ' ' || brush, ', ' order by t) from 'core.marker.parquet' where name = '$1'"; }
looks_as() { local is; is=$(looks "$1"); check "marker: $2" "$([ "$is" = "$3" ] && echo 1 || echo 0)" "$1: ${is:-no rows}"; }
seen=$(q "select count(*) || ' rows, ' || count(*) filter (where alpha > 0) || ' seen' from 'core.marker.parquet' where name like 'ap_h1%'")
check "marker: 30 hidden 3 frames after they are made, never seen" "$([ "$seen" = "30 rows, 0 seen" ] && echo 1 || echo 0)" "$seen"
looks_as ap_h2 "hidden 3 frames after the start, never seen" "create 0 Solid"
looks_as ap_h3 "hidden, shown and filled otherwise" "create 1 Solid, update 0 Solid, update 1 Solid, update 1 Border"
looks_as ap_h4 "deleted in the next frame" "create 1 Solid, delete 1 Solid"
shape=$(q "select string_agg(shape, ', ' order by t) from 'core.marker.parquet' where name = 'ap_h4'")
check "marker: deleted in the next frame, with the shape it got" "$([ "$shape" = "ELLIPSE, ELLIPSE" ] && echo 1 || echo 0)" "ap_h4: ${shape:-no rows}"
looks_as ap_h6 "hidden 3 frames after the start and deleted 3 later, never seen" "create 0 Solid, delete 0 Solid"
looks_as ap_h5 "made in the frame of the stop" "create 1 Solid"
same_t=$(q "select count(distinct t) from 'core.marker.parquet' where name in ('ap_pre', 'ap_h2')")
check "marker: the start's rows have the start's time" "$([ "$same_t" = 1 ] && echo 1 || echo 0)" "$same_t times of ap_pre and ap_h2"

echo "core.server (dt from the row before):"
show "select t, t - lag(t) over (order by t) as dt_ms, fps, fps_min, units, groups, rec_ms from 'core.server.parquet' order by t"
sn=$(q "select count(*) from 'core.server.parquet'")
sbad=$(q "select count(*) from (select t - lag(t) over (order by t) as d from 'core.server.parquet') where abs(d - 10000) > 1000")
check "core.server every 10 s +- 1 s" "$([ "$sn" -ge $((MIN * 6 - 1)) ] && [ "$sbad" = 0 ] && echo 1 || echo 0)" "$sn rows, $sbad gaps off by more than 1 s"
en=$(q "select count(*) from 'core.env.parquet'")
show "select t, t - lag(t) over (order by t) as dt_ms, overcast, rain, fog, wind_x, wind_y, sun_or_moon, daytime from 'core.env.parquet' order by t"
check "core.env every 60 s" "$([ "$en" -ge "$MIN" ] && echo 1 || echo 0)" "$en rows"

echo "core.player (headless-client sessions: the first as recorded, 2 and 3 standing in for a player):"
show "select p.t, p.uid, p.name, p.unit, p.op from 'core.player.parquet' p order by t"
grep -a '\[ap\] [0-9.]* hc session\|\[ap\] [0-9.]* \(dis\)\?connected' "$OUT" | tr -d '\r' || true
h1=$(q "select count(*) from 'core.player.parquet' where uid like 'HC%' and t < (select min(t) from 'core.mark.parquet' where text = 'hcstand')")
check "headless client 1: not a player" "$([ "$h1" = 0 ] && echo 1 || echo 0)" "$h1 player rows before the first stand-in"
hok=$(q "with s as (select json_extract(fields, '\$.u')::uinteger as u, t from 'core.mark.parquet' where text = 'hcstand')
         select count(*) from s where (select count(*) from 'core.player.parquet' p where p.uid like 'HC%' and p.unit = s.u and p.op = 'take' and p.t >= s.t) = 1
                                and (select count(*) from 'core.player.parquet' p where p.uid like 'HC%' and p.unit = s.u and p.op = 'leave' and p.t >= s.t) = 1")
hall=$(q "select count(*) from 'core.player.parquet' where uid like 'HC%'")
check "headless client 2, 3 standing in: a take and a leave each" "$([ "$hok" = 2 ] && [ "$hall" = 4 ] && echo 1 || echo 0)" "$hok of 2 stand-ins with one take and one leave, $hall rows in all"
huid=$(q "select count(distinct uid) from 'core.player.parquet' where uid like 'HC%'")
echo "  the headless client's uid over sessions 2 and 3: $huid distinct"
pp=$(q "select count(*) from 'core.player.parquet' where uid not like 'HC%'")
if [ "$PLAYER" = 1 ]; then
  pt=$(q "select count(*) from 'core.player.parquet' where uid not like 'HC%' and op = 'take'")
  pl=$(q "select count(*) from 'core.player.parquet' where uid not like 'HC%' and op = 'leave'")
  pu=$(q "select count(distinct uid) from 'core.player.parquet' where uid not like 'HC%'")
  po=$(q "select string_agg(op, ',' order by t) from 'core.player.parquet' where uid not like 'HC%'")
  check "player: join, leave, rejoin" "$([ "$pt" = 2 ] && [ "$pl" = 1 ] && [ "$pu" = 1 ] && [ "$po" = take,leave,take ] && echo 1 || echo 0)" \
    "$pt take, $pl leave, $pu uid, in order $po"
else
  check "no person: no player rows" "$([ "$pp" = 0 ] && echo 1 || echo 0)" "$pp rows of uids not HC* (PLAYER=1 joins a person)"
fi
# A table without rows has no file.
rn=0; [ -f "$run/core.respawn.parquet" ] && rn=$(q "select count(*) from 'core.respawn.parquet'")
echo "core.respawn rows (AI respawn only in a playable slot: ace's treatspawn): $rn"

# The SQF plugin demo (tools/probes/plugin_example/demo.sqf, task 10).
echo "demo.ping (the SQF plugin demo):"
if [ -f "$run/demo.ping.parquet" ]; then
  show "select count(*) as rows, count(u) as with_u, max(t) - min(t) as span_ms,
        median(d) as median_gap_ms, max(d) as max_gap_ms
        from (select *, t - lag(t) over (order by t) as d from 'demo.ping.parquet')"
  dn=$(q "select count(*) from 'demo.ping.parquet'")
  # one a second: rows - 1 within 5 % of the span in s (CBA's 1 s handler drifts by a frame)
  dok=$(q "select abs((count(*) - 1) - (max(t) - min(t)) / 1000.0) <= greatest(2, 0.05 * (max(t) - min(t)) / 1000.0)
           and median(d) between 950 and 1100
           from (select t, t - lag(t) over (order by t) as d from 'demo.ping.parquet')")
  check "demo.ping one row a second" "$([ "$dn" -ge $((MIN * 60 - 30)) ] && [ "$dok" = true ] && echo 1 || echo 0)" "$dn rows"
  du=$(q "select count(u) from 'demo.ping.parquet'")
  dbad=$(q "select count(*) from 'demo.ping.parquet' where (u is not null and u not in (select u from 'core.unit.parquet'))
            or (g is not null and g not in (select g from 'core.group.parquet'))")
  check "demo.ping ids in core.unit and core.group" "$([ "$du" -gt 0 ] && [ "$dbad" = 0 ] && echo 1 || echo 0)" "$du rows with a man, $dbad with an id the core does not have"
  dnull=$(q "select count(*) from 'demo.ping.parquet' where src is not null or arrived is not null")
  check "demo.ping src and arrived null" "$([ "$dnull" = 0 ] && echo 1 || echo 0)" "$dnull rows with either set"
else
  check "demo.ping merged" 0 "no demo.ping.parquet"
fi
nope=$(grep -ac '\[hotwash\] unknown table demo.nope' "$OUT" || true)
check "unknown table logged once" "$([ "$nope" = 1 ] && echo 1 || echo 0)" "$nope '[hotwash] unknown table demo.nope' lines"
late=$(grep -ac '\[demo\] late register false' "$OUT" || true)
check "register refused after the first push" "$([ "$late" = 1 ] && echo 1 || echo 0)" "$late '[demo] late register false' lines"
badr=$(grep -ac '\[demo\] bad registers \[false,false,false\]' "$OUT" || true)
check "malformed registers refused" "$([ "$badr" = 1 ] && echo 1 || echo 0)" "$badr '[demo] bad registers [false,false,false]' lines"
objr=$(grep -ac '\[demo\] object rows \[false,false\]' "$OUT" || true)
objl=$(grep -ac '\[hotwash\] demo.ping: a row with a value' "$OUT" || true)
check "rows with an object refused, logged once" "$([ "$objr" = 1 ] && [ "$objl" = 1 ] && echo 1 || echo 0)" "$objr '[demo] object rows [false,false]', $objl '[hotwash] demo.ping: a row with a value' lines"
dplug=$(grep -c '"name": "demo"' "$run/run.json" || true)
check "run.json lists demo" "$([ "$dplug" = 1 ] && echo 1 || echo 0)" "$dplug entries"

# Who owned whom (core.owner), and no client with the mod in this mode.
if [ -f "$run/core.owner.parquet" ]; then
  noown=$(q "select count(*) from 'core.unit.parquet' n where not exists
             (select 1 from 'core.owner.parquet' o where o.u = n.u and o.t <= n.t + 250)")
  check "every man's owner from the start" "$([ "$noown" = 0 ] && echo 1 || echo 0)" "$noown men without a core.owner row within 250 ms of their first"
  srvm=$(q "select count(*) from 'core.owner.parquet' where machine = 2")
  twice=$(q "select count(*) from (select u, machine, lag(machine) over (partition by u order by t) as had from 'core.owner.parquet') where machine = had")
  check "core.owner rows only on a change" "$([ "$srvm" -gt 0 ] && [ "$twice" = 0 ] && echo 1 || echo 0)" "$srvm rows of the server, $twice repeat the machine before"
else
  check "core.owner merged" 0 "no core.owner.parquet"
fi
check "no client recorded" "$([ ! -e "$run/core.client.parquet" ] && echo 1 || echo 0)" "core.client.parquet $([ -e "$run/core.client.parquet" ] && echo there || echo absent)"
srcs=0
for f in "$run"/core.*.parquet; do srcs=$((srcs + $(q "select count(*) from '$(basename "$f")' where src is not null or arrived is not null"))); done
check "every core row the server's own" "$([ "$srcs" = 0 ] && echo 1 || echo 0)" "$srcs rows with src or arrived"

echo "shots and their impacts:"
show "select count(*) as shots, count(impact_x) as with_impact,
      round(median(sqrt((impact_x - x)^2 + (impact_y - y)^2)), 1) as median_range_m from 'core.shot.parquet'"
echo "run.json:"
cat "$run/run.json"
echo
exit $fail
