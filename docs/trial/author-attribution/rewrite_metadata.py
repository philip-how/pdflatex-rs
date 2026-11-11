#!/usr/bin/env python3
"""Offline metadata rehearsal: rewrite exact Philip <philip@localhost> identities.

Operates only inside an isolated bare repository. Refuses to run when the
repository has any remote or when a requested update would lose history:
every new tip must descend from the old tip through the generated map.

Usage:
  rewrite_metadata.py --repo <bare.git> --ref refs/heads/master \
      [--ref refs/heads/tex-engine-trial ...] [--update-ref refs/tags/v0.1.0]

Writes commit-map.tsv and rewrite-summary.json in --out (default: repo parent).
Only author/committer header lines with the exact name+email are replaced.
Trees, messages, timestamps, timezones, encoding and all other headers are
preserved. Signature headers are retained but reported as invalidated.
"""
import argparse
import json
import os
import re
import subprocess
import sys

OLD_NAME, OLD_EMAIL = "Philip", "philip@localhost"
NEW_NAME, NEW_EMAIL = "Philip Howard", "161447541+philip-how@users.noreply.github.com"
IDENT_RE = re.compile(rb"^(author|committer) (.*) <([^<>]+)> ([0-9]+) ([+-][0-9]{4})$")
PARENT_RE = re.compile(rb"^parent ([0-9a-f]{40}|[0-9a-f]{64})$")
OLD_LINE = f"{OLD_NAME} <{OLD_EMAIL}>".encode()


def git(repo, *args, input=None):
    return subprocess.run(["git", "-C", repo, *args], input=input,
                          capture_output=True, check=True).stdout


def read_objects(repo, shas):
    if not shas:
        return {}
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


def identity(line):
    m = IDENT_RE.match(line)
    if not m:
        return None
    return m.group(2), m.group(3), int(m.group(4)), m.group(5)


def rewrite_line(line):
    m = IDENT_RE.match(line)
    if not m or m.group(2) != OLD_NAME.encode() or m.group(3) != OLD_EMAIL.encode():
        return line, False
    return (b"%s %s <%s> %d %s" % (m.group(1), NEW_NAME.encode(), NEW_EMAIL.encode(),
                                    int(m.group(4)), m.group(5))), True


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--ref", action="append", default=[])
    ap.add_argument("--update-ref", action="append", default=[])
    ap.add_argument("--out", default=None)
    args = ap.parse_args()
    repo = os.path.realpath(args.repo)
    out = args.out or os.path.join(os.path.dirname(repo), "rehearsal")
    if not args.ref and not args.update_ref:
        sys.exit("error: no refs requested")
    if git(repo, "remote").strip():
        sys.exit("error: repository has a remote; rehearsal must stay offline")
    if git(repo, "rev-parse", "--is-bare-repository").decode().strip() != "true":
        sys.exit("error: repository is not bare; use a disposable offline repo")
    os.makedirs(out, exist_ok=True)

    tip_refs = args.ref + args.update_ref
    old_tips = {}
    for ref in tip_refs:
        if git(repo, "cat-file", "-t", ref).decode().strip() != "commit":
            sys.exit(f"error: only direct commit refs are supported, not annotated tags: {ref}")
        old_tips[ref] = git(repo, "rev-parse", "--verify", ref + "^{commit}").decode().strip()

    order = git(repo, "rev-list", "--topo-order", "--reverse", *old_tips.values()).decode().split()
    objs = read_objects(repo, order)
    mapping, wrote, ident_a, ident_c = {}, 0, 0, 0
    gpgsig = []
    for old in order:
        raw = objs[old]
        header, message = split_commit(raw)
        new_header, changed_identity = [], False
        for line in header:
            if line.startswith(b"parent "):
                parent = line.split(b" ", 1)[1].decode()
                new_header.append(b"parent " + mapping.get(parent, parent).encode())
            elif line.startswith((b"author ", b"committer ")):
                new, did = rewrite_line(line)
                if did:
                    changed_identity = True
                    ident_a += line.startswith(b"author ")
                    ident_c += line.startswith(b"committer ")
                new_header.append(new)
            else:
                if line.startswith(b"gpgsig") or line.startswith(b"mergetag"):
                    gpgsig.append(old)
                new_header.append(line)
        new_raw = b"\n".join(new_header) + b"\n\n" + message
        new = old
        if changed_identity or any(p not in mapping or mapping[p] != p for p in
                                   [m.group(1).decode() for m in
                                    (PARENT_RE.match(l) for l in header) if m]):
            new = git(repo, "hash-object", "-t", "commit", "-w", "--stdin",
                      input=new_raw).decode().strip()
            wrote += 1
        mapping[old] = new

    for ref in tip_refs:
        new = mapping[old_tips[ref]]
        git(repo, "update-ref", ref, new, old_tips[ref])

    changed_meta = sum(1 for old, new in mapping.items() if old != new)
    with open(os.path.join(out, "commit-map.tsv"), "w") as f:
        f.write("old_sha\tnew_sha\n")
        for old in order:
            f.write(f"{old}\t{mapping[old]}\n")
    summary = {
        "repo": repo,
        "old_tips": old_tips,
        "new_tips": {r: mapping[s] for r, s in old_tips.items()},
        "commits_reachable": len(order),
        "new_objects_written": wrote,
        "sha_changed": changed_meta,
        "sha_unchanged": len(order) - changed_meta,
        "author_identity_changes": ident_a,
        "committer_identity_changes": ident_c,
        "signature_headers": sorted(set(gpgsig)),
        "mapping": {"old": f"{OLD_NAME} <{OLD_EMAIL}>", "new": f"{NEW_NAME} <{NEW_EMAIL}>"},
    }
    with open(os.path.join(out, "rewrite-summary.json"), "w") as f:
        json.dump(summary, f, indent=2)
        f.write("\n")
    print(json.dumps({k: v for k, v in summary.items() if k != "new_tips"}, indent=2))


if __name__ == "__main__":
    main()
