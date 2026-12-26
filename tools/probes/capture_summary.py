#!/usr/bin/env python3
"""Summarise a capture probe run (tools/probes/capture_probe.sh) from the server's RPT.

usage: capture_summary.py <server RPT or the [cp*] lines of docs/data/capture_probe/<run>.txt>

Prints, for every case's expectation:
    [cp] <event> <src> <fired on the server yes|no> owner=<fired on the subject's machine yes|no> case=<case>
<src> is where the subject lives (server, hc, hcmade = a group the headless client made, player;
for markers serverlocal and hclocal are local markers). The owner column comes from the lines the
headless client and the player relay to the server. Then the same for every ace_medical_* variable
(aceVar:<name>) seen changing on the subject's machine or on the server in the ACE cases, the kill
lines (who the server's EntityKilled names against ACE's variables), the ACE settings and the
probe's info lines.
"""
import re
import sys

OWNER = {"server": "server", "serverlocal": "server", "hc": "hc", "hclocal": "hc", "hcmade": "hc", "player": "player"}
EV = re.compile(r"\[cpe\] (\S+) (\S+) (\S+) case=(\S+) t=(\S+) n=\d+ ?(.*)")


def main(path):
    expects, events, lines = [], {}, []
    for raw in open(path, encoding="utf-8", errors="replace"):
        i = raw.find("[cp")
        if i < 0:
            continue
        line = raw[i:].rstrip()
        lines.append(line)
        if line.startswith("[cpx] expect ") and "%" not in line:
            expects.append(tuple(line.split()[2:5]))
        m = EV.match(line)
        if m:
            event, src, on, case, _, details = m.groups()
            events.setdefault((case, event, src, on), []).append(details)

    def fired(case, event, src, on):
        return "yes" if (case, event, src, on) in events else "no"

    print(f"# {path}")
    for case, event, src in expects:
        own = OWNER.get(src, src)
        owner = "same" if own == "server" else fired(case, event, src, own)
        print(f"[cp] {event} {src} {fired(case, event, src, 'server')} owner={owner} case={case}")
    # unexpected events on the server (no expectation in that case)
    exp = set(expects)
    extra = sorted({(c, e, s) for (c, e, s, on) in events if on == "server" and (c, e, s) not in exp and not e.startswith("aceVar:")})
    if extra:
        print("# also fired on the server (not expected in that case)")
        for c, e, s in extra:
            print(f"[cp+] {e} {s} yes case={c}")
    ace_cases = sorted({c for (c, e, s, on) in events if e.startswith("aceVar:")})
    for case in ace_cases:
        names = sorted({(e, s) for (c, e, s, on) in events if c == case and e.startswith("aceVar:")})
        print(f"# ACE variables changing in case {case}")
        for e, s in names:
            own = OWNER.get(s, s)
            owner = "same" if own == "server" else fired(case, e, s, own)
            print(f"[cp] {e} {s} {fired(case, e, s, 'server')} owner={owner} case={case}")
    print("# kills and hits as the server sees them")
    for (case, event, src, on), ds in sorted(events.items()):
        if on == "server" and event in ("EntityKilled", "ace_killed", "MPKilled", "Killed", "MPHit", "ace_medical_woundReceived", "ace_unconscious"):
            for d in ds:
                print(f"[cpk] {case} {event} {src}: {d}")
    for line in lines:
        if line.startswith(("[cps]", "[cpi]")) or line.startswith("[cpx] error"):
            print(line)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
