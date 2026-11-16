# Reproduction and read-only verification

This packet is docs-only. It was produced without building, testing,
benchmarking, hashing a helper, sweeping a filesystem, copying a fixture tree
or profiling. The source claims are read from the accepted source and accepted
docs; they are not rerun here.

## Fixed provenance

| Item | Value |
|---|---|
| Worktree head at design start | `deed58be695c31365e98f378e5cfd48b50bf975a` |
| Reviewed private source | `35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff` |
| Crates tree | `1d04032fdb2a093a0d6be03b6ad27a04de30d49e` |
| Supplied accounting | 699 passed / 0 failed / 66 ignored, schema 33 |
| Corpus status | 106 verified full passes; accepted 14505 reference bug (strict FAIL) / 08149 compare-budget NOVERDICT out of 108; font six only |
| Protected tree | crates/scripts/bench/Cargo/vendor/.cargo diff empty at completion |
| Environment date | Actual UTC 2026-11-16; no protected-source change |

The base, reviewed source and crates tree are the manager-supplied accepted
state. This packet does not re-count source files, corpus rows, fonts, schema
or test results.

## Read-only source inspection

The design cites these files and line ranges (paths relative to the repository
root):

- `crates/lrs-vm/src/session/mod.rs` — `Session` 275–286, `start` 475–563,
  `AttemptPhase`/`CompileAttempt` 566–612, lifecycle 614–729.
- `crates/lrs-vm/src/session/snapshot.rs` — `SessionSnapshot` 162–181,
  `try_run_until` 196–234, `try_continue_until` 248–281, `snapshot` 301–333,
  `instantiate` 350–433, `deep_clone_vm` 479.
- `crates/lrs-vm/src/session/edit.rs` — errors/lineage 30–250, guard 252–627,
  readset 630–707, `validate_readset` 718–904, local/resolver 1052–1168,
  prefix 1175–1248, capture 1253–1429, `admit` 1633–1695,
  `build_readset` 1740–1772, `derive` 1776–1824.
- `crates/lrs-vm/src/session/observation.rs` — policy 55–77, target/phase
  79–138, observations 155–225, resolver 231–340, local baseline 343–599,
  ledger 605–717.
- `crates/lrs-vm/src/session/io.rs` — target/entry/generation 204–257,
  `FileLayer` 330–357, bind/capture 411–423, `read_phase` 637–647,
  `note_source_open` 1199–1252, output/log 1356–1480, commit 1890–1937.
- `crates/lrs-vm/src/lib.rs` — `start_job` 1741–1815, job fallback 1848.
- `crates/lrs-kpse/src/lib.rs` — `fresh_memo_view` 223, `clear_caches` 298.

Docs read: `session-edit-admission-contract-2026-11-16/{REPORT,SEAM-TABLE,
ROOT-IMPLEMENTATION-PLAN}.md`, `private-session-snapshot-core-2026-11-16/
REPORT.md`, `progressive-pause-2026-11-16/{CONTRACT,REPORT,ROOT-ACCEPTANCE}.md`,
`later-page-checkpoint-2026-11-16/{REPORT,ROOT-ASSESSMENT}.md`,
`edited-suffix-latency-2026-11-16/ROOT-ASSESSMENT.md`,
`persistent-session-foundation-2026-11-15/REPORT.md`, and the latest
`docs/trial/manager-history/MANAGER-NOTES-THROUGH-2026-11-16T175651Z.md`.

## Manifest

The manifest is self-excluding: it lists the packet's report, seam map and this
reproduction file, not itself. Generate/verify from this directory:

```sh
cd docs/trial/checkpoint-selection-design-2026-11-16
sha256sum -c MANIFEST.sha256
```

To create the self-excluding manifest from the three files:

```sh
cd docs/trial/checkpoint-selection-design-2026-11-16
sha256sum REPORT.md SEAM-MAP.md REPRO.md > MANIFEST.sha256
```

The order is fixed (`REPORT.md`, `SEAM-MAP.md`, `REPRO.md`) so the manifest is
deterministic.

## Fresh git-archive verification

Run after the docs commit (replace the temporary path with any approved
directory; do not copy fixture trees):

```sh
tmp=$(mktemp -d /home/philip/.cache/latex-rs-tmp-archive-2026-11-14/opencode/checkpoint-selection.XXXXXX)
git archive --format=tar HEAD | tar -x -C "$tmp"
( cd "$tmp/docs/trial/checkpoint-selection-design-2026-11-16" \
  && sha256sum -c MANIFEST.sha256 )
rm -rf "$tmp"
```

Expected: all three lines report `OK`; the archive contains only committed
files. This packet's own verification output is recorded in the commit/handoff,
not claimed as a new source test.

## Protected-tree and worktree checks

```sh
git -C /home/philip/.t3/worktrees/latex-rs/t3-c759c106-7308d2465dd308fb \
  diff --stat deed58be695c31365e98f378e5cfd48b50bf975a -- \
  crates scripts bench Cargo.toml Cargo.lock vendor .cargo
git -C /home/philip/.t3/worktrees/latex-rs/t3-c759c106-7308d2465dd308fb \
  status --porcelain=v1
```

Expected: the protected diff is empty and the only worktree changes are this
packet's `REPORT.md`, `SEAM-MAP.md`, `REPRO.md` and `MANIFEST.sha256`. No
manager/PLAN file, source file, test, benchmark, helper, format, corpus or
fixture tree is touched.

## Scope statement

No build, test, benchmark, corpus, reference, format, snapshot-proof, helper
hash, FS sweep, fixture copy or timing run was performed. The numbers quoted in
`REPORT.md` are the accepted research numbers (admission/continuation/commit,
ledger counts, RSS observations), not new measurements. No source GO, editor
API, speed result or corpus claim follows.
