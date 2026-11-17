#!/usr/bin/env python3
from pathlib import Path
import hashlib, json
root = Path(__file__).resolve().parent
repo = next(p for p in root.parents if (p / "Cargo.toml").is_file())
manifest = root / "MANIFEST.sha256"
entries = [line.split("  ", 1) for line in manifest.read_text().splitlines()]
assert len({p for _,p in entries}) == len(entries), "duplicate manifest path"
for digest, path in entries:
    assert hashlib.sha256((repo/path).read_bytes()).hexdigest() == digest, path
pin = json.loads((root/"helper-pin.json").read_text())
helper = Path(pin["helper"])
if helper.exists():
    assert helper.stat().st_size == pin["size"]
    assert hashlib.sha256(helper.read_bytes()).hexdigest() == pin["sha256"]
print(f"PASS: {len(entries)} manifest entries")
