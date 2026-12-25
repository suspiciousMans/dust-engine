#!/usr/bin/env python3
"""Packs asset folders into one assets.pak (read by engine::platform::android).

usage: make-pak.py OUT.pak ROOT DIR [DIR...]
Each DIR (relative to ROOT) is packed recursively, keeping its ROOT-relative
path, so the game's repo-relative asset paths work unchanged on the device.
"""
import os, struct, sys

out, root, dirs = sys.argv[1], sys.argv[2], sys.argv[3:]
n = 0
with open(out, "wb") as f:
    for d in dirs:
        for base, _, names in os.walk(os.path.join(root, d)):
            for name in sorted(names):
                full = os.path.join(base, name)
                rel = os.path.relpath(full, root).replace(os.sep, "/")
                data = open(full, "rb").read()
                p = rel.encode()
                f.write(struct.pack("<H", len(p)) + p + struct.pack("<I", len(data)) + data)
                n += 1
print(f"packed {n} files into {out} ({os.path.getsize(out) / 1e6:.1f} MB)")
