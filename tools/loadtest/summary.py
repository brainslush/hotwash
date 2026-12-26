#!/usr/bin/env python3
"""Throwaway: the return-path load test's table (design 6.4) from a server RPT or a
docs/data/loadtest/<tag>.txt file (its [hotwashlt] lines).

usage: summary.py <file> [--md]

One row per window (path x rate). Columns:
  sent      records made on the clients (paths 2, 3) or shots fired there (path 1, Fired on the HC)
  seen      path 1: shots the server's FiredMan handlers saw
  recv      records the extension counted for the window (path 1: what the server pushed)
  fps       server frames per second, on window / the off window after it
  worst     the server's worst frame (diag_deltaTime max), ms, on / off
  sqf       the server's SQF time in the handlers, the ingest functions and path 1's push,
            ms per second and % of the server's time (the target is 0.5 %)
  main      the server main thread's CPU (/proc), % of one core, on / off
  delay     arrival minus the record's serverTime, s: p50 / p95 / max (batching included)
  ooo       records out of order on arrival: per source / globally (by time); late = over 10 s
  client    the client's time per push (str + remoteExecCall or callExtension), ms avg / max;
            path 3 also the extension's sender thread, us per batch
"""
import re
import sys
from collections import defaultdict

KV = re.compile(r"(\w+)=(\S*)")


def parse(path):
    wins, sent, recv, info = {}, defaultdict(list), [], []
    for line in open(path, encoding="utf-8", errors="replace"):
        i = line.find("[hotwashlt] ")
        if i < 0:
            continue
        body = line[i + 8:].strip()
        kind = body.split(" ", 1)[0]
        kv = dict(KV.findall(body))
        if kind == "win":
            wins[(int(kv["w"]), kv["phase"])] = kv
        elif kind == "sent":
            sent[int(kv["w"])].append(kv)
        elif kind == "recv":
            recv.append(kv)
        else:
            info.append(body)
    return wins, sent, {int(r["w"]): r for r in recv}, info


def f(x, d=0.0):
    try:
        return float(x)
    except (TypeError, ValueError):
        return d


def cpu(win, i):
    a, b = win.get("cpu0", "").split(","), win.get("cpu1", "").split(",")
    if len(a) < 2 or len(b) < 2:
        return float("nan")
    return (f(b[i]) - f(a[i])) / max(f(win["dur"]), 1e-9) * 100


def rows(wins, sent, recv):
    out = []
    for (w, ph), on in sorted(wins.items()):
        if ph != "on":
            continue
        off = wins.get((w, "off"))
        s = sent.get(w, [])
        r = recv.get(w, {})
        p1 = on["path"] == "p1"
        dur = f(on["dur"])
        nsent = sum(int(f(x["fired"] if p1 else x["gen"])) for x in s)
        nrecv = int(f(r.get("n"), 0))
        sqf = f(on["hT"]) + f(on["iT"]) + f(on["fT"])
        sendN = sum(f(x["sendN"]) for x in s)
        sendT = sum(f(x["sendT"]) for x in s)
        sendMax = max([f(x["sendMax"]) for x in s] or [0])
        rs = [x["rs"].split(",") for x in s if x.get("rs")]
        rs_us = sum(f(a[1]) for a in rs) / max(sum(f(a[0]) for a in rs), 1) if rs else None
        cfps = [f(x["frames"]) / max(f(x["dur"]), 1e-9) for x in s]
        out.append({
            "w": w, "path": on["path"], "rate": int(f(on["rate"])), "hcs": int(f(on["hcs"])),
            "achieved": nsent / max(dur, 1e-9) / max(len(s), 1),
            "sent": nsent, "seen": int(f(on["hN"])) if p1 else None, "recv": nrecv,
            "recv_pct": 100 * nrecv / nsent if nsent else float("nan"),
            "fps_on": f(on["frames"]) / dur, "fps_off": f(off["frames"]) / f(off["dur"]) if off else float("nan"),
            "worst_on": 1000 * f(on["maxdt"]), "worst_off": 1000 * f(off["maxdt"]) if off else float("nan"),
            "sqf_ms_s": 1000 * sqf / dur, "sqf_pct": 100 * sqf / dur,
            "h_us": 1e6 * f(on["hT"]) / max(f(on["hN"]), 1) if p1 else None,
            "i_us": 1e6 * (f(on["iT"]) + f(on["fT"])) / max(f(on["iN"]) + f(on["fN"]), 1),
            "main_on": cpu(on, 1), "main_off": cpu(off, 1) if off else float("nan"),
            "p50": f(r.get("p50"), float("nan")), "p95": f(r.get("p95"), float("nan")), "max": f(r.get("max"), float("nan")),
            "ooo_src": r.get("ooo_src", "?"), "ooo_glob": r.get("ooo_glob", "?"), "late": r.get("late10", "?"),
            "client_ms": 1000 * sendT / sendN if sendN else None, "client_max_ms": 1000 * sendMax,
            "rs_us": rs_us, "cfps": min(cfps) if cfps else float("nan"), "units": on.get("units"),
        })
    return out


def table(rs, md):
    head = ["path", "rate/HC", "HCs", "achieved/HC", "sent", "seen", "recv %", "fps on/off", "worst ms on/off",
            "SQF ms/s", "SQF %", "us/call", "main % on/off", "delay p50/p95/max s", "ooo src/glob, late",
            "client ms avg/max", "HC fps min"]
    lines = []
    for r in rs:
        cl = "-" if r["client_ms"] is None else f"{r['client_ms']:.2f}/{r['client_max_ms']:.1f}"
        if r["rs_us"] is not None:
            cl += f" (thread {r['rs_us']:.0f} us)"
        us = f"{r['i_us']:.0f}" if r["h_us"] is None else f"h {r['h_us']:.0f}, push {r['i_us']:.0f}"
        lines.append([r["path"], str(r["rate"]), str(r["hcs"]), f"{r['achieved']:.1f}", str(r["sent"]),
                      "-" if r["seen"] is None else str(r["seen"]), f"{r['recv_pct']:.2f}",
                      f"{r['fps_on']:.1f}/{r['fps_off']:.1f}", f"{r['worst_on']:.0f}/{r['worst_off']:.0f}",
                      f"{r['sqf_ms_s']:.2f}", f"{r['sqf_pct']:.3f}", us,
                      f"{r['main_on']:.1f}/{r['main_off']:.1f}",
                      f"{r['p50']:.2f}/{r['p95']:.2f}/{r['max']:.2f}", f"{r['ooo_src']}/{r['ooo_glob']}, {r['late']}",
                      cl, f"{r['cfps']:.0f}"])
    if md:
        print("| " + " | ".join(head) + " |")
        print("|" + "---|" * len(head))
        for l in lines:
            print("| " + " | ".join(l) + " |")
    else:
        w = [max(len(x[i]) for x in lines + [head]) for i in range(len(head))]
        for l in [head] + lines:
            print("  ".join(c.ljust(w[i]) for i, c in enumerate(l)))


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) != 1:
        sys.exit(__doc__)
    wins, sent, recv, info = parse(args[0])
    for i in info:
        if i.startswith(("hcs", "error", "ext", "shooters")):
            print("#", i)
    rs = rows(wins, sent, recv)
    table(rs, "--md" in sys.argv)
    bad = recv.get(0)
    if bad and f(bad.get("n")) > 0 or bad and f(bad.get("bad")) > 0:
        print("# records outside a window or unparsed:", bad)
    if len(rs) != sum(1 for k in wins if k[1] == "on") or not rs:
        print("# no complete windows")


if __name__ == "__main__":
    main()
