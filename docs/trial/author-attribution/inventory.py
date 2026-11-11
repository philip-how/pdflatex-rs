#!/usr/bin/env python3
"""Read-only inventory of the attribution mapping scope in a frozen repository.

Usage: inventory.py --repo <repo-or-bare-repo> --out <dir>
Writes inventory-summary.json and refs-scope.tsv. Never writes to the repo.
"""
import argparse
import collections
import json
import os
import re
import subprocess

OLD = b"Philip <philip@localhost>"
OLD_NAME, OLD_EMAIL = "Philip", "philip@localhost"
TARGET = b"Philip Howard <161447541+philip-how@users.noreply.github.com>"
PARENT_RE = re.compile(rb"^parent ([0-9a-f]{40}|[0-9a-f]{64})$")
IDENT_RE = re.compile(rb"^(author|committer) (.*) <([^<>]+)> ([0-9]+) ([+-][0-9]{4})$")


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
        if typ == "commit":
            objs[sha] = body
    return objs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    repo = os.path.realpath(args.repo)
    os.makedirs(args.out, exist_ok=True)

    refs = []
    for line in git(repo, "for-each-ref", "--format=%(refname) %(objectname) %(objecttype)").decode().splitlines():
        name, sha, typ = line.split()
        refs.append((name, sha, typ))

    all_shas = git(repo, "rev-list", "--all").decode().split()
    objs = read_objects(repo, all_shas)
    identities = collections.Counter()
    matching, headers, signed, encoded = set(), collections.Counter(), [], []
    parents = {}
    for sha, raw in objs.items():
        header, _ = raw.split(b"\n\n", 1)
        vals = {}
        for line in header.split(b"\n"):
            key = line.split(b" ", 1)[0]
            headers[key.decode(errors="replace")] += 1
            if key == b"author":
                vals["author"] = line[7:].rsplit(b" ", 2)[0]
            elif key == b"committer":
                vals["committer"] = line[10:].rsplit(b" ", 2)[0]
            elif key == b"parent":
                parents.setdefault(sha, []).append(line.split(b" ", 1)[1].decode())
            if key in (b"gpgsig", b"mergetag"):
                signed.append(sha)
            if key == b"encoding":
                encoded.append(sha)
        a, c = vals.get("author", b""), vals.get("committer", b"")
        identities[(a.decode(errors="replace"), c.decode(errors="replace"))] += 1
        if a == OLD and c == OLD:
            matching.add(sha)

    def reach(ref):
        return set(git(repo, "rev-list", ref).decode().split())

    master = reach("refs/heads/master")
    trial = reach("refs/heads/tex-engine-trial")
    shared = master | trial
    per_ref = {}
    for name, sha, typ in refs:
        s = reach(name)
        per_ref[name] = {"tip": sha, "type": typ, "commits": len(s),
                         "matching": len(s & matching),
                         "matching_outside_master_trial": len(s & (matching - shared))}
    children = collections.defaultdict(list)
    for sha, ps in parents.items():
        for p in ps:
            children[p].append(sha)
    affected, stack = set(matching), list(matching)
    while stack:
        for child in children.get(stack.pop(), []):
            if child not in affected:
                affected.add(child)
                stack.append(child)

    by_ns = collections.Counter(n.split("/")[1] for n, _, _ in refs)
    ns_stats = {}
    for ns in by_ns:
        names = [n for n, _, _ in refs if n.startswith(f"refs/{ns}/")]
        with_match = [n for n in names if per_ref[n]["matching"]]
        with_extra = [n for n in names if per_ref[n]["matching_outside_master_trial"]]
        ns_stats[ns] = {"refs": len(names), "with_matching_commits": len(with_match),
                        "with_matching_outside_master_trial": len(with_extra)}

    tags = [{"name": n, "tip": per_ref[n]["tip"], "type": t,
             "commits": per_ref[n]["commits"], "matching": per_ref[n]["matching"]}
            for n, s, t in refs if n.startswith("refs/tags/")]
    key = {}
    for ref in ("refs/heads/master", "refs/heads/tex-engine-trial",
                "refs/remotes/origin/master", "refs/remotes/origin/tex-engine-trial",
                "refs/remotes/local-origin/master"):
        if ref in per_ref:
            key[ref] = per_ref[ref]

    summary = {
        "repo": repo,
        "identity_pairs": [{"author_and_committer": a, "commits": n}
                           for (a, _), n in identities.most_common()],
        "total_commits_all_refs": len(all_shas),
        "matching_commits_all_refs": len(matching),
        "matching_commits_master": len(matching & master),
        "matching_commits_tex_engine_trial": len(matching & trial),
        "matching_commits_outside_master_trial": len(matching - shared),
        "commits_descendant_of_matching_all_refs": len(affected),
        "refs_total": len(refs),
        "namespaces": ns_stats,
        "key_refs": key,
        "tags": tags,
        "signed_commits": sorted(set(signed)),
        "commits_with_encoding_header": sorted(set(encoded)),
        "headers": dict(headers),
        "matching_outside_refs": sorted(n for n in per_ref
                                        if per_ref[n]["matching_outside_master_trial"]),
    }
    with open(os.path.join(args.out, "inventory-summary.json"), "w") as f:
        json.dump(summary, f, indent=2)
        f.write("\n")
    with open(os.path.join(args.out, "refs-scope.tsv"), "w") as f:
        f.write("ref\ttip\ttype\tcommits\tmatching\tmatching_outside_master_trial\n")
        for name, _, _ in refs:
            r = per_ref[name]
            f.write(f"{name}\t{r['tip']}\t{r['type']}\t{r['commits']}\t"
                    f"{r['matching']}\t{r['matching_outside_master_trial']}\n")
    print(json.dumps({k: summary[k] for k in (
        "total_commits_all_refs", "matching_commits_all_refs",
        "matching_commits_master", "matching_commits_tex_engine_trial",
        "matching_commits_outside_master_trial",
        "commits_descendant_of_matching_all_refs", "refs_total", "namespaces",
        "key_refs", "tags", "signed_commits")}, indent=2))


if __name__ == "__main__":
    main()
