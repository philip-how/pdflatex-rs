# Evidence and execution record

All numbers below are actual executions recorded in `logs/`; the accepted
770/0/66/schema-33 suite was not rerun. No corpus/reference/format/performance
campaign was run.

## Frozen helper

```
path   /var/tmp/lrs-bounded-selection-2026-11-17/helpers/lrs_vm-bounded-selection-final-63a2a4b5
size   107067864
sha256 bd5e45b8b5873aaa133e07342bcf6d1d3bdcc9e01e98e62100e277e0a8b83909
source 63a2a4b5419c3dffdc22c3b4c07d3b1518a21f4c (code b10c2f2d)
format a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea (11326570 B)
profile debug test binary, unoptimized + debuginfo
```

The helper was executed directly for the final focused set, so reviewers do not
need to compile to reproduce those test results on this host:

```sh
/var/tmp/lrs-bounded-selection-2026-11-17/helpers/lrs_vm-bounded-selection-final-63a2a4b5 \
  'session::retention' --test-threads=1
/var/tmp/lrs-bounded-selection-2026-11-17/helpers/lrs_vm-bounded-selection-final-63a2a4b5 \
  'session::continuity_tests::retention' --test-threads=1
```

## Build/environment

```
cwd     /home/philip/.t3/worktrees/latex-rs/t3-000b4c9e-387786b4eb5ea748
target  /var/tmp/hyperref-canonical-role-2026-11-15/target
env     CARGO_INCREMENTAL=0 -j1 TMPDIR=/var/tmp
format  /home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
free    4,618,559,488 B at first build; 4,429,873,152 B after final focused runs
floor   hard stop before 1.5 GiB; never approached
```

No duplicate target, old proof, helper, format, source or history was deleted.
No cleanup was performed. The accepted format was read only.

## Final focused results

| Log | Executed | Result |
|---|---:|---|
| `logs/frozen-final-unit.txt` | 17 new unit tests | 17 passed / 0 failed |
| `logs/frozen-final-integration.txt` | 6 new integration tests | 6 passed / 0 failed |
| `logs/frozen-final-snapshot.txt` | 7 existing snapshot controls | 7 passed |
| `logs/frozen-final-progressive.txt` | 6 existing progressive controls | 6 passed |
| `logs/frozen-final-field.txt` | 30 existing field-sensitive controls | 30 passed |
| `logs/frozen-final-control-continuity_one_checkpoint_p0_p1_p2_smoke.txt` | 1 | passed |
| `logs/frozen-final-control-continuity_field_sensitive_normal_aux_c_p0_e1_e2.txt` | 1 | passed |
| `logs/frozen-final-control-continuity_disabled_default_constructs_nothing_and_commits_ordinarily.txt` | 1 | passed |
| `logs/frozen-final-control-continuity_real_article_02010_control.txt` | 1 | passed |

Total 70 test executions, 68 unique names, 0 failed. `TEST-NAMES.txt` contains
the 23 new tests with the actual `: test` suffix; `FOCUSED-NAMES.txt` lists the
68 unique focused names without the suffix.

The primary evidence run:

```sh
LRS_CONTINUITY_P2_EVIDENCE=/var/tmp/lrs-bounded-selection-2026-11-17/evidence-primary \
  /var/tmp/lrs-bounded-selection-2026-11-17/helpers/lrs_vm-bounded-selection-final-63a2a4b5 retention_capacity4_later_to_earlier_edits_select_actual_prefix_nearest \
  --test-threads=1
```

The resource-fallback evidence run:

```sh
LRS_CONTINUITY_P2_EVIDENCE=/var/tmp/lrs-bounded-selection-2026-11-17/evidence-resource \
  /var/tmp/lrs-bounded-selection-2026-11-17/helpers/lrs_vm-bounded-selection-final-63a2a4b5 retention_full_validation_failure_falls_back_to_older_resource_capture \
  --test-threads=1
```

## Primary selection facts

`evidence/` contains 89 files (27-page candidate and oracle artifacts, terminal,
durable/inventory TSVs, summaries, and selection records); `evidence-resource/`
contains 14. Actual selection rows:

| Edit | selected / expected | raw prefix | next line | head |
|---|---|---|---:|---:|---:|
| e1-end | 3 / 3 | 791 | 52 | 2 |
| e2-middle | 2 / 2 | 641 | 42 | 3 |
| e3-earlier | 1 / 1 | 341 | 22 | 4 |
| e4-earlybody | 0 / 0 | 62 | 3 | 5 |
| e5-repeat-end | 0 / 0 | 62 | 3 | 6 |

Candidate and oracle `summary.txt` pages=27 / exit_failure=false and matching
artifact/terminal digests for every pass. The tests also assert aux byte
stability, PDF/log/aux inode stability, unchanged output file names, and
immutable captures.

## Manifest and fresh archive

`MANIFEST.sha256` is self-excluding: it lists `REPORT.md`, `EVIDENCE.md`,
`helper-pin.json`, `TEST-NAMES.txt`, `FOCUSED-NAMES.txt`, all `evidence/**`,
`evidence-resource/**` and `logs/**` files, but not itself. The script checks
for duplicate manifest paths before hashing.

```sh
cd docs/trial/bounded-checkpoint-selection-implementation-2026-11-17
./verify.sh
```

After the docs commit, a fresh archive check is:

```sh
tmp=$(mktemp -d /home/philip/.cache/latex-rs-tmp-archive-2026-11-14/opencode/bounded-impl.XXXXXX)
git archive --format=tar HEAD | tar -x -C "$tmp"
( cd "$tmp/docs/trial/bounded-checkpoint-selection-implementation-2026-11-17" \
  && sha256sum -c MANIFEST.sha256 )
rm -rf "$tmp"
```

Expected: every listed file `OK`, no duplicate path. The packet does not claim
a source test from this archive check.

Root correction: original metadata tree9542 describes productionb10, while
final source/test63 tree is3fcbac63. See REPORT root dispositions for historical
log labels and count/lease scope. Final root archive execution is separately
recorded in the final packet; commands in this original document are recipes.
