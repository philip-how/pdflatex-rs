#!/usr/bin/env python3
"""Verify an offline metadata rehearsal against the frozen originals.

Checks every old/new pair in commit-map.tsv:
  * identical tree id
  * byte-identical commit message
  * identical author/committer timestamp and timezone
  * only the exact requested identity changed; all other identities untouched
  * identical non-parent/non-identity headers (encoding, gpgsig, mergetag, ...)
  * parent list equals the mapped old parent list (merge topology preserved)
  * mapped tip refs match rewrite-summary.json

Writes verification.json and exits non-zero on any failed invariant.
"""
import argparse
import json
import os
import re
import subprocess
import sys

OLD = b"Philip <philip@localhost>"
NEW = b"Philip Howard <161447541+philip-how@users.noreply.github.com>"
IDENT_RE = re.compile(rb"^(author|committer) (.*) <([^<>]+)> ([0-9]+) ([+-][0-9]{4})$")
PARENT_RE = re.compile(rb"^parent ([0-9a-f]{40}|[0-9a-f]{64})$")


def git(repo, *args):
    return subprocess.run(["git", "-C", repo, *args], capture_output=True, check=True).stdout


def read_objects(repo, shas):
    proc = subprocess.run(["git", "-C", repo, "cat-file", "--batch"],
                          input=("\n".join(shas) + "\n").encode(),
                          capture_output=True, check=True)
    out, pos, objs = proc.stdout, 0, {}
    while pos < len(out):
        nl = out.index(b"\n", pos)
        meta = out[pos:nl].split()
        pos = nl + 1
        if len(meta) < 3:
            continue
        sha, typ, size = meta[0].decode(), meta[1].decode(), int(meta[2])
        body = out[pos:pos + size]
        pos += size + 1
        if typ != "commit":
            raise SystemExit(f"not a commit: {sha} ({typ})")
        objs[sha] = body
    return objs


def split_commit(raw):
    sep = raw.index(b"\n\n")
    return raw[:sep].split(b"\n"), raw[sep + 2:]


def ident(line):
    m = IDENT_RE.match(line)
    if not m:
        return None
    return {"kind": m.group(1).decode(), "name": m.group(2), "email": m.group(3),
            "epoch": int(m.group(4)), "tz": m.group(5)}


def identity_bytes(name, email, epoch, tz):
    return b"%s <%s> %d %s" % (name, email, epoch, tz)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--map", required=True)
    ap.add_argument("--summary", default=None)
    ap.add_argument("--out", default=None)
    args = ap.parse_args()
    repo = os.path.realpath(args.repo)
    out = args.out or os.path.dirname(os.path.realpath(args.map))
    os.makedirs(out, exist_ok=True)

    pairs = []
    with open(args.map) as f:
        next(f)
        for line in f:
            old, new = line.rstrip("\n").split("\t")
            pairs.append((old, new))
    mapping = dict(pairs)
    if len(mapping) != len(pairs):
        raise SystemExit("duplicate old sha in commit map")
    if len(set(mapping.values())) != len(mapping):
        raise SystemExit("two old commits map to the same new sha")

    objs = read_objects(repo, [s for pair in pairs for s in pair])
    errors = []
    counts = {"pairs": len(pairs), "tree_mismatch": 0, "message_mismatch": 0,
              "timestamp_tz_mismatch": 0, "unexpected_identity_change": 0,
              "identity_not_rewritten": 0, "header_mismatch": 0,
              "parent_mismatch": 0, "tip_mismatch": 0, "map_mismatch": 0,
              "author_changes": 0, "committer_changes": 0,
              "both_changes": 0, "sha_changed": 0, "sha_unchanged": 0,
              "other_identity_commits": 0, "old_merge_commits": 0,
              "new_merge_commits": 0, "old_root_commits": 0,
              "new_root_commits": 0}
    signed_old, signed_new, encodings = [], [], set()

    def fail(kind, detail):
        counts[kind] += 1
        if len(errors) < 20:
            errors.append({"check": kind, "detail": detail})

    for old, new in pairs:
        oh, om = split_commit(objs[old])
        nh, nm = split_commit(objs[new])
        if not oh or not nh or not oh[0].startswith(b"tree ") or oh[0] != nh[0]:
            fail("tree_mismatch", f"{old} -> {new}")
        if om != nm:
            fail("message_mismatch", f"{old} -> {new}")
        for line in oh:
            if line.startswith(b"encoding "):
                encodings.add(line.decode(errors="replace"))
        oparents = [m.group(1).decode() for m in
                    (PARENT_RE.match(l) for l in oh) if m]
        nparents = [m.group(1).decode() for m in
                    (PARENT_RE.match(l) for l in nh) if m]
        if len(oparents) > 1:
            counts["old_merge_commits"] += 1
        if len(nparents) > 1:
            counts["new_merge_commits"] += 1
        if not oparents:
            counts["old_root_commits"] += 1
        if not nparents:
            counts["new_root_commits"] += 1
        expected = [mapping.get(p, p) for p in oparents]
        if nparents != expected:
            fail("parent_mismatch", f"{old}: {oparents} -> {nparents}")
        oother = [l for l in oh if not l.startswith((b"parent ", b"author ", b"committer "))]
        nother = [l for l in nh if not l.startswith((b"parent ", b"author ", b"committer "))]
        if oother != nother:
            fail("header_mismatch", f"{old} -> {new}")
        if any(l.startswith((b"gpgsig", b"mergetag")) for l in oh):
            signed_old.append(old)
        if any(l.startswith((b"gpgsig", b"mergetag")) for l in nh):
            signed_new.append(new)

        oa = oauth = None
        na = nauth = None
        oc = nc = None
        for line in oh:
            if line.startswith(b"author "):
                oa = ident(line)
            elif line.startswith(b"committer "):
                oc = ident(line)
        for line in nh:
            if line.startswith(b"author "):
                na = ident(line)
            elif line.startswith(b"committer "):
                nc = ident(line)
        if oa is None or na is None or oc is None or nc is None:
            fail("header_mismatch", f"missing identity line {old} -> {new}")
            continue
        oauth = identity_bytes(oa["name"], oa["email"], oa["epoch"], oa["tz"])
        ocb = identity_bytes(oc["name"], oc["email"], oc["epoch"], oc["tz"])
        nauth_b = identity_bytes(na["name"], na["email"], na["epoch"], na["tz"])
        ncb = identity_bytes(nc["name"], nc["email"], nc["epoch"], nc["tz"])
        old_a_match = oa["name"] + b" <" + oa["email"] + b">" == OLD
        old_c_match = oc["name"] + b" <" + oc["email"] + b">" == OLD

        if old_a_match:
            counts["author_changes"] += 1
            if (na["name"] + b" <" + na["email"] + b">" != NEW or
                    (na["epoch"], na["tz"]) != (oa["epoch"], oa["tz"])):
                fail("identity_not_rewritten", f"author {old} -> {new}")
        elif nauth_b != oauth:
            fail("unexpected_identity_change", f"author {old} -> {new}")
        if old_c_match:
            counts["committer_changes"] += 1
            if (nc["name"] + b" <" + nc["email"] + b">" != NEW or
                    (nc["epoch"], nc["tz"]) != (oc["epoch"], oc["tz"])):
                fail("identity_not_rewritten", f"committer {old} -> {new}")
        elif ncb != ocb:
            fail("unexpected_identity_change", f"committer {old} -> {new}")
        if old_a_match and old_c_match:
            counts["both_changes"] += 1
        if not old_a_match and not old_c_match:
            counts["other_identity_commits"] += 1
        if (oa["epoch"], oa["tz"]) != (na["epoch"], na["tz"]) or \
                (oc["epoch"], oc["tz"]) != (nc["epoch"], nc["tz"]):
            fail("timestamp_tz_mismatch", f"{old} -> {new}")
        counts["sha_changed" if old != new else "sha_unchanged"] += 1

    summary = None
    if args.summary:
        with open(args.summary) as f:
            summary = json.load(f)
        for ref, new_tip in summary["new_tips"].items():
            actual = git(repo, "rev-parse", "--verify", ref).decode().strip()
            if actual != new_tip:
                fail("tip_mismatch", f"{ref}: {actual} != {new_tip}")
        old_reachable = set(git(repo, "rev-list", *summary["old_tips"].values()).decode().split())
        new_reachable = set(git(repo, "rev-list", *summary["new_tips"].values()).decode().split())
        if old_reachable != set(mapping):
            fail("map_mismatch", "old reachable set != commit-map old shas")
        if new_reachable != set(mapping.values()):
            fail("map_mismatch", "new reachable set != commit-map new shas")

    result = {
        "repo": repo,
        "mapping": {"old": OLD.decode(), "new": NEW.decode()},
        "counts": counts,
        "encodings": sorted(encodings),
        "signed_commits_old": signed_old,
        "signed_commits_new": signed_new,
        "signature_warning": (
            "signature headers are preserved verbatim but are invalid once the "
            "commit id changes; no signature was re-created or stripped"
            if signed_old else "none detected"),
        "errors": errors,
        "ok": not errors,
    }
    with open(os.path.join(out, "verification.json"), "w") as f:
        json.dump(result, f, indent=2)
        f.write("\n")
    print(json.dumps({"ok": result["ok"], "counts": counts,
                      "errors": errors[:5]}, indent=2))
    sys.exit(0 if result["ok"] else 1)


if __name__ == "__main__":
    main()
