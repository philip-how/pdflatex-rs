# Publication-continuity P2 proof and negative matrix

Actual UTC: P2 start 2026-11-16T22:03Z; evidence through 22:31Z. Same branch
`t3/publication-continuity-p0`, same checkout. P2 source commit
**`5c230b59bc0757d6bffb1e77436485efb1171a1a`**; docs commit is this file's
commit (record child SHA from push/log). Unmerged, default-off, unreviewed; no
source GO/support claim.

History: base `84d9c0de`; acceptance merge `ddba332e` includes approved root
trial `cef91ea3`/`e2a07e2f` and line-digest `37581f62`/`427fcdd2`; P0 source
`6ec71a0c`; P1 source `372f504f`; P1 docs `b49e34b4`; P2 source `5c230b59`.
No manager/PLAN edits or trial/main push.

## Decisive P0→E1→E2 proof

`continuity_p2_independent_oracle_p0_p1_p2` (real test in
`crates/lrs-vm/src/session/continuity_tests.rs`) uses one immutable `C`:

- Fixture: two-page article with `\nofiles`, a stable external prefix input
  `continuity-seed.tex`, `PREFIX-SIDE` written through `main.side` opened in the
  captured prefix while the file is absent at capture, and a suffix edition
  write that changes owned side bytes. `main.side` exercises stale
  absent→created preflight rebinding independently of the local baseline.
- Sequence in ONE production directory with no reset, deletion, output
  timestamp rewrite or hidden prefix rerun: P0 original → E1 → E2; heads
  `0→1→2→3`; explicit request epochs `1→2→3`; source-request tickets remain
  stale/current as required. Disk edits use `request_source_revision` without
  `Session::start`. A separate memory-source test also performs P0→P1→P2 with
  explicit requests without `Session::start`.
- Before EACH publication an oracle directory is copied from that pass's actual
  prepass production filesystem with bytes+mtime preserved. The oracle is a
  clean ordinary full compile/commit in a separate context (no continuity and
  no reused C). The production directory is never restored.
- Comparisons are exact: in-memory artifact set/bytes, durable published
  bytes, terminal bytes, exit status and page count. Packaged summary hashes
  are identical for `p0/oracle0`, `e1/oracle1`, `e2/oracle2`.
- `main.side` inode is unchanged across P0/P1/P2 (write-through, no rename);
  side bytes are `PREFIX-SIDE` + `EDITION-{0,1,2}-SEED-INPUT`.
- PDF bytes differ between P0/E1/E2. External `pdftotext` on the retained
  artifacts shows `Second page text.` → `Second page edited text.` →
  `Second page alternate text.` for candidate and matching oracle.
- `CONTINUITY-PREFIX-ONCE` occurs exactly once in every candidate terminal;
  `CONTINUITY-EVERYJOB-REPLAY` occurs zero times (no hidden prefix or
  `start_job`/everyjob replay). Captured `C.fingerprint()` and `capture_id`
  are unchanged after both admissions/publications.
- A deterministic source repair was required and is committed: directory-entry
  deltas now propagate metadata changes only for a child directory that
  actually contains an own write, and apply deepest-first. This was exposed by
  the replaced-parent negative; no postscan adoption/waiver was added.

Evidence: `evidence/focused-stdout.txt`, `evidence/test-list.txt`, and
`evidence/proof/` (oracle/candidate summaries, prepass and durable inventories,
side bytes, PDF text). Oracle outputs for PDFs remain in
`/var/tmp/lrs-publication-continuity-p2-2026-11-16/final/p2-proof/*/artifacts/`
and are not committed as binaries.

## Negative matrix actually covered

- Actual ordinary `commit()` injection Partial/post-write failure and unexpected
  directory entry: typed `ContinuityUnknown`, sticky owner `Unknown`, no
  rollback claim; durable partial files remain.
- Stale head after admission (two tickets at head 1, first commit advances):
  second commit refuses before writes; PDF/log unchanged.
- Stale explicit request: same-byte memory request after admission revokes the
  ticket; no writes. Request path/job/origin scope changes and memory digest
  mismatch refuse admission.
- Main-source protection: output named `main.tex` and hardlink alias to main
  refuse; main bytes unchanged.
- Pre-admission and post-admission same-size/same-inode PDF tamper refuse;
  post-admission refusal leaves the external tamper untouched and head
  unchanged.
- Changed external prefix bytes, `\pdffilemoddate`-captured generic Stat mtime
  only, normal-aux old-C invalidation, and captured absence→present where our
  own `main.side` satisfies the absence: all typed `ReadsetChanged`/continuity
  refusals, no durable writes.
- Normal aux: old C refuses after P0's legitimate aux rewrite; a fresh ordinary
  pass and new continuity `C2` capture succeed under current inputs. No old
  pass reset/timestamp rescue.
- Continuity output hardlink and replaced output parent refuse before writes;
  caps enforced with checked arithmetic in exact-delta apply.
- Real retained article control `arxiv-2401.02010`: P0 original continuity
  publication matches an independent clean oracle exactly; an edited
  real-article pass is expected to refuse old C after generation changes; a
  fresh ordinary pass and fresh continuity checkpoint capture succeed. No
  repeated-real-document success is claimed.
- Ordinary disabled path has no owner/receipt/world work; existing ordinary,
  symlink, hardlink and edited-admission neighbours pass.

## Tests actually run (final source `5c230b59`)

Build target only
`/var/tmp/hyperref-canonical-role-2026-11-15/target`, `CARGO_INCREMENTAL=0
-j1 TMPDIR=/var/tmp`; headroom checked before builds. No cleanup, duplicate
target, format/corpus/perf campaign.

- `session::continuity_tests`: **31/31 passed** (39.38 s), raw focused stdout
  packaged.
- Neighbours: `edit_admission_tests` **37/37**, `session::tests` **40/40**,
  `snapshot_tests` **7/7**, `progressive_pause_tests` **6/6**,
  `page_threshold_tests` **6/6**, `observation_tests` **17/17**.
- 144 focused passes total in this P2 stage (31 continuity + 113 neighbours).
  Supplied full native **705/0/66 was not rerun**; no full suite or self-GO.

Frozen real focused helper built from source `5c230b59`:

```
/var/tmp/lrs-publication-continuity-p2-2026-11-16/helpers/lrs_vm-libtest-continuity-p2
size 104989232 B
sha256 28871b14386339bcdd11e93a4cc1a30d04de727d5e5c1497857bc24231ac4477
--list: 442 tests; 31 continuity names present (not a 0-test binary)
```

## Remaining constraints

- The exact positive proof uses honest `\nofiles` because normal LaTeX aux
  captured Stat mtime is authoritative and P0's aux rewrite correctly
  invalidates old C. Normal-aux old-C refusal and fresh `C2` are separately
  proven; no aux/stat/path/receipt waiver exists.
- Real-article control proves exact unchanged P0 continuation plus expected
  edited old-C refusal/fresh recovery, not a repeated real-document positive.
- Still needed before support: one coherent independent DS pre-review, final
  full native/genuine proofs and root Sol HIGH; possible broader real-article
  oracle matrix and any review-requested focused rechecks. No intermediate
  GO/merge/PR.

Storage: last actual free 2726612992 B (~2.54 GiB) after helper/evidence; above
the 1.5 GiB stop. All source/history/proofs/frozen helpers/formats preserved.
