# Self-review checklist: direct byte assembly in `do_cs_name`

Result kept.  Base `444fe5d3`; source/test `c25ecb10`; actual experiment
window 2026-11-15T06:31–07:05Z (timing 06:51–06:53Z); hard stop
2026-11-16T00:55Z.  No child agents, reviews, other models, PR, main/trial
push, Fable attempt or shell-created worktree.

## Scope and source

- [x] One production function changed: `expand.rs::do_cs_name`; production
      diff is one 21-line hunk.  New trace + oracle + `PASSING` only otherwise.
- [x] `Token::byte()` is pure (`kind`/`as_char` read only token bits);
      `get_x_token` fixes `cur_tok` before returning; the loop stores only
      tokens whose `cur_cs == NONE`.  Capturing the byte at the push point is
      value-identical, including `unwrap_or(0)`.
- [x] Empty/single/multi paths, `is_in_csname` save/restore, missing-
      `\endcsname` print/help/`back_error`, undefined→relax `eq_define`,
      `cur_cs`/`cur_tok`/`back_input` keep order and arguments.
- [x] `id_lookup` receives the same byte contents in the same order; no
      token identity, catcode, origin or temporary address is observed.
- [x] No new VM field, inline buffer, hasher/cache/fixed capacity, unsafe,
      dependency, `TokenList`, registry, `get_next`, `scan_keyword`, IO,
      schema/format/checkpoint or public API change.  Private method only.
- [x] Counter instrumentation was added only to separate diagnostic builds,
      retained as module + patches, and fully restored before ordinary builds;
      release rebuild after the counter run is byte-identical.
- [x] `MANAGER-NOTES.md` and `PLAN.md` untouched.

## Measurement honesty

- [x] Keep criteria written in `PREDECLARATION.md` before timing and not
      changed afterwards.
- [x] Frozen baseline/format/oracle hashes verified; format not rebuilt; no
      old pdfTeX medians spliced in.
- [x] CPU 3, fresh process/directory, warm cache, frozen env, 2 warmups,
      n=7 primary and n=7 replication, alternating engine order, 0 discards.
      All raw samples (including equal and outlier samples) retained in
      `evidence/raw/`.
- [x] Targeted result: `\csname` paired 0.882 primary / 0.883 replication,
      ratio-of-medians 0.878 / 0.882.  Real rows secondary: 14493 0.989 /
      0.989, 02010 0.977 / 0.990; controls 0.982–0.997 paired medians.
- [x] Counter distinguishes capacity-added bytes from allocator-request
      bytes, counts only the two local vectors, and reports whole-run and
      whole-routine allocator numbers only as context.  No claim that the
      removed byte count is a wall-time share.
- [x] Semantic counters identical: calls, iterations, collected tokens,
      length buckets, `byte_none`, lookups existing/new, defined/undefined,
      missing paths, macro calls while scanning.  Site allocator events fall
      by 2,000,026 / 191,793 / 69,931 on the three inputs.
- [x] No new `Rc`/8-byte or other representation claim; no mode was
      removed or added.

## Correctness

- [x] New oracle fixture covers empty, single, space, high byte, long
      new/again, macro expansion, nested csname in `\edef`, protected macro,
      `\noexpand` operand, active char expansion, undefined active char and
      missing-`\endcsname` recovery; `vm-diff` clean; added to `PASSING`.
- [x] Existing focused csname/conditional/edef/protected/active traces
      re-diffed clean.
- [x] Full native suite at final source: 581 passed / 0 failed / 66 ignored,
      24 binaries; `trace_logs` and 81.12 s `format_reload_equivalence` pass.
- [x] Fresh strict verification: candidate PDFs byte-equal baseline and
      retained real candidates; gate pages hello 1/1, long 55/55, gx 1/1,
      14493 10/10, 02010 27/27; text/fonts/ToUnicode/CMap equal; 11-suffix
      auxiliary union equal (present suffixes `.aux .bbl .out` as applicable,
      absent suffixes absent on both sides); status probe 11 markers equal.
- [x] No full 108/reference campaign, format rebuild or checkpoint benchmark
      was claimed.
- [x] Corpus state unchanged: 106 passes + accepted 14505 / 08149 /
      font-6-only limitations not touched.

## Evidence and reproduction

- [x] Source/test commit is separate from docs/evidence commit.
- [x] Counter module and both patches are retained; `git apply --check` of
      each patch against a clean `444fe5d3` source tree passes; the module is
      copied explicitly (never inside a patch).
- [x] `commands.sh` transcribes the executed build, counter, timing,
      trace, verification, suite and manifest commands.  The counter-patch
      build path was executed in this session from `444fe5d3`; the ordinary
      first/after-counter builds and the byte-identical rebuild were executed
      exactly as written.  The script was not rerun end-to-end as one block to
      avoid a second timed campaign; that limitation is stated rather than
      hidden.
- [x] `evidence/raw/`, `evidence/logs/`, `evidence/counters/`,
      `evidence/verification/`, representative PDFs and `hashes.txt` are
      committed; manifest is self-excluding and checked from a fresh
      `git archive` after the docs commit.
- [x] Branch pushed to the same remotes as the reviewed scanner branch;
      no self-GO, no Sol review started here (manager gate only).
- [x] Storage: reused the inactive canonical target serially, jobs 1,
      incremental 0, `TMPDIR=/var/tmp`; no pre-existing target/helper/format/
      evidence deleted; timed run directories were compacted to raw arrays,
      hashes and representative artifacts.  Free space stayed above
      ~0.97 GiB at the tightest observed point (after the replication run,
      before timed-dir compaction) and ~1.01 GiB after the full suite; net new
      committed evidence is ~2.0 MiB in-repo plus caches.

## Known limits

- Single machine, one session, one pinned `powersave` CPU, warm cache;
  no cold-cache/thermal/absolute-performance claim.
- The real-document ~1–2 % movement is consistent but not mechanism-proven;
  the measured allocation site is a small fraction of whole-run allocations.
- Startup and hello contain single-engine outliers (1.0255, 1.0568); medians
  and all samples are retained, and no universal no-regression claim is made.
- Whole-routine allocation deltas overlap for nested csname scans and are not
  used as an additive site measurement.
- The status probe's normalized log exposes the 11 `STATUS-` markers on one
  joined line; the verifier compares the full line and marker set.
