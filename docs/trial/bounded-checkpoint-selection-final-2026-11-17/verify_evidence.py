#!/usr/bin/env python3
from pathlib import Path
import hashlib,json
root=Path(__file__).resolve().parent
entries=[l.split("  ",1) for l in (root/"MANIFEST.sha256").read_text().splitlines()]
assert len({p for _,p in entries})==len(entries), "duplicate manifest path"
assert "MANIFEST.sha256" not in {p for _,p in entries}
for h,p in entries:
 assert hashlib.sha256((root/p).read_bytes()).hexdigest()==h,p
pin=json.loads((root/"helper-pin.json").read_text())
f=Path(pin["helper"])
if f.exists():
 assert f.stat().st_size==pin["size"]
 assert hashlib.sha256(f.read_bytes()).hexdigest()==pin["sha256"]
print(f"PASS {len(entries)} manifest entries")
