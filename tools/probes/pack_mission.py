#!/usr/bin/env python3
"""Pack a mission folder into an uncompressed PBO (2026-11-05), standard library only.

usage: pack_mission.py <mission folder> <out.pbo>

The folder's files (recursively, sorted, paths with backslashes) after a header entry (method "Vers", no
properties), a terminating empty entry, the data, then a zero byte and the SHA-1 of everything before it,
as Arma's own tools write it. Check the result with `hemtt utils pbo inspect <out.pbo>`.
capture_probe.sh uses it so the server
and the headless client get a packed mission, not a folder (a stale client cache otherwise).
"""
import hashlib
import os
import struct
import sys


def entry(name, method, size, stamp):
    return name.encode() + b"\0" + struct.pack("<5I", method, 0, 0, stamp, size)


def pack(folder, out):
    files = []
    for root, _, names in os.walk(folder):
        for n in names:
            p = os.path.join(root, n)
            files.append((os.path.relpath(p, folder).replace(os.sep, "\\"), p))
    files.sort(key=lambda f: f[0].lower())
    head = entry("", 0x56657273, 0, 0) + b"\0"  # "Vers" header, empty property list
    data = b""
    for rel, p in files:
        b = open(p, "rb").read()
        head += entry(rel, 0, len(b), int(os.path.getmtime(p)))
        data += b
    body = head + entry("", 0, 0, 0) + data
    with open(out, "wb") as f:
        f.write(body + b"\0" + hashlib.sha1(body).digest())
    return len(files)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    print(f"{pack(sys.argv[1], sys.argv[2])} files -> {sys.argv[2]}")
