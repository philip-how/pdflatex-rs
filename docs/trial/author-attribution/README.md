# Author attribution: offline rehearsal (not published)

Status: **preparation only**. No live ref, remote, branch, tag or worktree was
changed, and nothing was pushed. The proposal is to rewrite commit-object
metadata in a future, separately approved publication step.

## Decision needed

Review the frozen inventory and offline rehearsal, then approve or reject:

1. rewrite `refs/heads/master` and `refs/heads/tex-engine-trial` (and the
   corresponding `refs/remotes/origin/*` after the push);
2. optionally re-point lightweight tag `refs/tags/v0.1.0`;
3. leave the other 155 local heads, 587 T3 checkpoint refs, other remote refs
   and all other tags untouched.

Force-updating the two main branches rewrites their shared history only. It
does **not** rewrite the many obsolete `t3/*` feature branches; those keep the
old commits (and old attribution) unless separately rebased or force-updated.

## What is being fixed

Exactly 346 commits reachable from `master` and `tex-engine-trial` have both
author and committer:

```
Philip <philip@localhost>
```

The requested mapping is exact and applies independently to author and
committer lines:

```
Philip <philip@localhost>
  -> Philip Howard <161447541+philip-how@users.noreply.github.com>
```

No other identity is mapped. In this snapshot there are 354 matching commits
across all refs: the shared 346 plus 8 commits only on seven old experiment
branches (listed below). The repository's configured future identity is already
the target noreply address.

GitHub associates commits by the email stored in the commit object. A
`.mailmap` entry can improve local display but does not change GitHub's
attribution. Adding `philip@localhost` as a verified GitHub account email is
not a practical shortcut: `localhost` is not a deliverable mailbox, so it
cannot be verified (we did not attempt any account/API change). Changing the
stored email therefore requires rewriting the commits.

Rewriting changes the commit ID of every mapped commit and every descendant,
because parents are part of the hash. In this rehearsal 913 commits change SHA
(346 identity edits plus 567 descendants whose identity text does not change).
A coordinated force update is required; existing clones/forks and any open pull
requests must be re-fetched or reset. There is no tree/content change.

## Frozen snapshot

Created read-only with `snapshot.sh`; refs were stable during the snapshot.

| Item | Value |
|---|---|
| snapshot UTC | `2026-11-11T23:10:38Z` |
| snapshot dir | `/home/philip/.cache/latex-rs-author-attribution/snapshot-20261111T231038Z` |
| immutable bundle | `repo-all.bundle` (362 MiB, outside git) |
| bundle sha256 | `eececcb2cfede9de8137fb4f9381bd233ff6333f71a449528ef649f38e1b15a9` |
| refs manifest sha256 | `feeaa602abc73b810bfd87bd11524dad211fedc7476bad254fa1214c61b326ee` |
| frozen refs | 837 data refs in bundle: 157 heads, 92 remotes, 587 `refs/t3` checkpoints, 1 tag; plus 2 symbolic remote `HEAD` refs recorded (839 live entries) |
| default branch | `master` (`origin/HEAD -> origin/master`) |
| frozen `master` | `73345a05680e4d737fde4e3abdbe963b4cbc49fc` |
| frozen `tex-engine-trial` | `486a4df433af229d5abbb64ba65dda3d25b0cf35` |
| frozen `v0.1.0` | `94dee92ed42084d6463ff9908a21468ccabff60b` |

`git bundle verify` reports a complete history. The bundle omits the two
symbolic remote `HEAD` refs (`origin/HEAD`, `local-origin/HEAD`); they carry no
objects and are recorded in the live refs manifest, so they are not rewrite
scope. Live heads can advance while font work continues; the values above are a
rehearsal baseline, not the latest publishable heads.

## Inventory and ref scope

| Refs | Count | Matching commits | Recommendation |
|---|---:|---|---|
| `refs/heads/master` | 351 commits | 346 | rewrite |
| `refs/heads/tex-engine-trial` | 913 commits | 346 | rewrite |
| 150 other local heads (`120 t3/*`, 30 legacy) | each contains shared history | 346 shared, 0 unique | leave; old attribution remains |
| 7 old experiment heads | 255-321 commits | 1-2 unique each (8 total) | optional, separate decision |
| 587 `refs/t3/orchestration-v2/checkpoints/*` | internal T3 refs | 0 unique | leave |
| `refs/tags/v0.1.0` | 21 commits | 21 | optional tag update |
| `refs/remotes/origin/*` | 84 | mirrors | force-update only master/trial after push |
| `refs/remotes/local-origin/*` | 8 | stale local bare remote | leave |

All 1,517 commits in the frozen repo were inspected. 354 carry the exact
identity pair, and 1,516 commits are at or below such a commit. A
hypothetical all-ref rewrite would therefore change 1,516 SHAs for only 354
metadata edits; that is unnecessarily disruptive. This proposal changes 913
commits for the two branches that matter.

The seven optional heads (each also has an `origin` mirror) are:

| Head | Tip | Unique matching |
|---|---|---:|
| `math-symbol-type1-faces` | `afcfab58` | 1 |
| `micro-shape-only` | `169680f4` | 1 |
| `microtest` | `5c16e614` | 1 |
| `microtype-expansion-render` | `348584ec` | 1 |
| `microtype-fixed` | `e5dc1ecf` | 1 |
| `shape-tm` | `e1670ff8` | 1 |
| `title-blocks` | `d3f7c87d` | 2 |

Rewriting those later would force-update seven obsolete branches and is not
part of the recommended publication. `refs/t3` checkpoints contain no unique
matching commits and should not be rewritten.

Two active worktrees are relevant: the main worktree checks out `master`, and
one T3 worktree checks out `tex-engine-trial` (119 worktree entries total).
Publication must stop agents and freeze both branches first.

## Offline rehearsal result

The rehearsal ran in a disposable bare repo created **only** from the frozen
bundle:

`/home/philip/.cache/latex-rs-author-attribution/rehearsal-20261111T231038Z/offline.git`

It has no remote. Only `master`, `tex-engine-trial` and `v0.1.0` were updated;
834 other refs were byte-for-byte unchanged.

| Metric | Value |
|---|---:|
| rewritten commits reachable | 913 |
| commits whose SHA changes | 913 |
| author identity edits | 346 |
| committer identity edits | 346 |
| descendants with unchanged identity | 567 |
| merge commits preserved | 72 |

Frozen old -> rehearsal new tips:

| Ref | Old | New (rehearsal only) |
|---|---|---|
| `refs/heads/master` | `73345a05680e4d737fde4e3abdbe963b4cbc49fc` | `fbdf1bc310a02734f47e23cb18239f39ea508413` |
| `refs/heads/tex-engine-trial` | `486a4df433af229d5abbb64ba65dda3d25b0cf35` | `f0446bf0dc4a748cc13a5cf147dc9ad0006ffa67` |
| `refs/tags/v0.1.0` (optional) | `94dee92ed42084d6463ff9908a21468ccabff60b` | `7ef78692edbf1ea75d53e4ed8f923c126bdfd2ed` |

Verification covered every one of the 913 pairs:

- tree ID identical: 0 mismatches;
- raw commit-message bytes identical: 0 mismatches;
- author/committer epoch and timezone identical: 0 mismatches;
- only exact target identity replaced; 567 other-identity commits
  untouched: 0 unexpected changes;
- non-identity/non-parent headers identical: 0 mismatches (no `encoding` or
  signature headers existed);
- parent list equals mapped old parents: 0 mismatches (72 merges preserved);
- old/new commit counts 351/351 and 913/913, merge counts 72/72, root
  counts 1/1;
- new `master` is an ancestor of new `tex-engine-trial`;
- the commit map covers exactly the old and new reachable sets;
- `git fsck` clean.

No signed commits and no annotated/signed tags were detected (the tag is a
lightweight commit ref). Nothing was silently stripped or re-signed. If a
future snapshot contains signatures, rewriting would invalidate them; the
tool preserves signature headers verbatim and reports them rather than
claiming the signatures remain valid.

## Artifacts and versioned tools

Outside the repository (contains bundles/objects, intentionally not committed):

- frozen snapshot: `/home/philip/.cache/latex-rs-author-attribution/snapshot-20261111T231038Z`
- rehearsal: `/home/philip/.cache/latex-rs-author-attribution/rehearsal-20261111T231038Z`
- repeatable driver test: `/home/philip/.cache/latex-rs-author-attribution/driver-final-231636`
- old/new map: `rehearsal/commit-map.tsv` (913 pairs, sha256
  `ed474799f4fe0b26f65f2d4d49dfab956caaf333a8ff7e02e857d1e349881947`)
- verification: `rehearsal/verification.json`
- machine-readable summary: `rehearsal-results.json`

Versioned here:

- `snapshot.sh` - read-only bundle + refs manifest + sha256;
- `inventory.py` - identity/scope counts and per-ref TSV;
- `rewrite_metadata.py` - offline bare-repo rewrite, exact identity match;
- `verify_preview.py` - independent invariant verification;
- `rehearse.sh` - end-to-end snapshot-to-verification driver.

Reproduce:

```sh
bash docs/trial/author-attribution/snapshot.sh /home/philip/Developer/latex-rs <fresh-snapshot>
bash docs/trial/author-attribution/rehearse.sh <fresh-snapshot> <fresh-rehearsal>
```

The driver re-created the same new tip SHAs on a second run, confirming the
rewrite is deterministic for a frozen snapshot.

## Publication proposal (not executed)

Do this only after explicit approval and immediately after a fresh snapshot and
successful fresh rehearsal. Do not push the rehearsal SHAs if either branch has
advanced.

1. Stop delegates/worktree writers; freeze `master` and `tex-engine-trial` and
   record their current old tips. Check GitHub branch protection allows force
   pushes.
2. Create a fresh snapshot and rehearsal with the commands above. Confirm
   `verification.json` has `"ok": true`.
3. From a publication clone with an `origin` remote, fetch first, then
   force-push with lease:

```sh
git push --force-with-lease=refs/heads/master:<old_master> \
  origin <new_master>:refs/heads/master
git push --force-with-lease=refs/heads/tex-engine-trial:<old_trial> \
  origin <new_trial>:refs/heads/tex-engine-trial
# optional, only with explicit tag approval:
git push --force origin <new_tag>:refs/tags/v0.1.0
```

4. Update the local `master`/`tex-engine-trial` refs and the two relevant
   worktrees (`git reset --hard` after verifying they are clean), then fetch.
   Rebase active feature branches onto the new base if they should adopt the new
   commit IDs; leave obsolete branches alone. Do not mass-force-push the 150
   unaffected heads or the 587 checkpoint refs. Do not merge an old-history
   branch back into the rewritten branches without rebasing it first, or the
   old commit IDs (and old attribution) will be reintroduced.
5. Verify with `git ls-remote origin`, a fresh clone and `git fsck`; confirm the
   tree IDs equal the old ones and no old identity remains in the published
   branch histories.

Rollback is the same operation in reverse using the old tips, which remain in
the immutable bundle:

```sh
git push --force-with-lease=refs/heads/master:<new_master> \
  origin <old_master>:refs/heads/master
git push --force-with-lease=refs/heads/tex-engine-trial:<new_trial> \
  origin <old_trial>:refs/heads/tex-engine-trial
```

No branch or tag is deleted. Keep the bundle until the manager has verified the
remote. If publication is delayed or either branch moves, discard the rehearsal
SHAs and regenerate from the new snapshot; this report is not a publishable
latest-head record.
