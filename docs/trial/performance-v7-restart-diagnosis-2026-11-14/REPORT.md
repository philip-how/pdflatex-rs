# V7 fresh-process restart cost: bounded phase diagnosis

Diagnosis-only report for the reviewed and merged V7 loaded-LaTeX suffix-edit
profile.  No production source, profile, format, schema, script, benchmark,
Cargo or vendor change is committed.  No optimisation, speed claim, PR, merge,
subagent, review, new worktree, polling or main/trial/sibling push.  The
production tree is restored to `a5413ba`; only this directory is committed.

- First actual UTC: **2026-11-14T13:50:07Z** (Saturday; paid window allowed).
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read first.
  Manager notes recorded the 13:49:22Z verification of enabled/bound
  one-time pause `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, hard stop
  `2026-11-16T00:55:00Z`).  Work completed well before the stop.
- This is phase attribution for the private V7 article/one-aux/pre-first-
  shipout profile, not package, editor, general incremental-rendering or
  cold-cache evidence.  It does not revisit the prior prefix-cost campaign and
  does not splice instrumented numbers into those uninstrumented claims.

## Result in one paragraph

A fresh V7 resume spends about **83.4 ms** in the instrumented helper body:
**18.9 ms** constructing the fresh VM (**18.6 ms** is `Host::new`), **33.4 ms**
loading the retained format, **14.6 ms** reading and decoding the 8.1 MB
capsule, and **16.2 ms** validating, restoring and continuing it.  Of the
33.4 ms format load, **22.7 ms** is `bincode` decode + `FormatState::restore`
+ `scrub_loaded_state`; on resume that materialised `State` is replaced at
`resume_loaded_edit_and_finish` by the capsule `State` and never used again.
The exact checks themselves are cheap: whole-file format SHA-256 is 6.27 ms,
capsule integrity SHA-256 is 4.47 ms, and all source/log/aux/receipt/dependency
checks together are about 2.1 ms.  Tiny and 1M-prefix resumes have the same
restart profile within 0.7 ms.  The prioritised next slice is therefore a
**resume-specific loaded-format identity/handler path** that preserves exact
byte identity, header/footer, handlers and capsule-State validation while not
materialising the discarded format `State`.  This report does not implement
it and does not claim its saving until measured.

## Identities and build

| Item | Value |
|---|---|
| Trial source | `a5413bab8af63663055f503d472789ab8038837d`, clean production tree after restore |
| Tested source | `040b4a75d0c36519fc4e1eca477d699ec588f863` (merged `1800559`) |
| Diagnostic patch | [diagnostic-source.patch](diagnostic-source.patch), 37,958 B, sha256 `01bbcb5f8a45c9bdf85009681b4bbee1860c4910e412c5fea122418436477eb6` |
| Diagnostic release libtest | `/var/tmp/v7-restart-diag-target/release/deps/lrs_vm-2e9ad020dd81c7a8`, sha256 `6744d90561403d45b5e630c57377261a9287f9431fd4844072ed8e4d3835b745` |
| Uninstrumented baseline | `/var/tmp/v7-suffix-measure-target/release/deps/lrs_vm-2e9ad020dd81c7a8`, 6,608,648 B, sha256 `99f41e3e1c678056a1c945e50538952e5a2922fe62ed07bc303ff54254f4d395` |
| Genuine format (unchanged) | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, sha256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Toolchain | rustc/cargo 1.99.1; release, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`, `--locked --offline`; diagnostic build 1 m 10 s |
| Machine | i5-1135G7, 8 logical CPUs, Ubuntu 25.10, kernel 6.17.0-41, CPU 3 affinity, warm cache |

The diagnostic patch is `cfg(test)`-only: a thread-local span recorder
(`checkpoint/diag.rs`), stamps in the libtest helper, `Vm::new`,
`load_format`, V7 decode/capture/resume and `restore_loaded_state`, and a
stderr dump.  It does not enter the TeX log, change serialized bytes or run in
the uninstrumented binary.  The patch is reversible and was reversed before
the docs-only commit.

## Method

Two genuine `article` fixtures from the merged measurement directory were
reused: `tiny` (0 synthetic loop iterations) and `prefix-1m` (1,000,000).
Each was captured once into one fixed directory because the V7 capsule binds
its absolute output directory.  For every timed resume, the captured log/aux
prefix was restored and any PDF removed **outside** the timed process; the
source on disk was the actual edited source, and no original-source backup
existed.  Capture and clean edited full builds were separate processes.

Per fixture: one uninstrumented capture, one diagnostic capture (same
directory, capsule bytes asserted identical), one untimed diagnostic
acceptance resume, two warmups, then seven alternating diagnostic and seven
uninstrumented resumes.  Order alternates by repetition.  Every resume's
log/PDF/`article.aux` had to equal the clean edited full build byte for byte.
All 28 timed resumes and both acceptance resumes passed.  The auxiliary key
union is `{article.aux}` for both fixtures; no other `.aux` file exists in the
edited or resume directory.

Frozen environment: `SOURCE_DATE_EPOCH=1763000000`, `FORCE_SOURCE_DATE=1`,
`TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`; `LRS_MAX_PRINT_LINE` and
`LRS_LOG_OPENOUT` removed.  No cargo/rustc/pdfTeX/competing `lrs_vm` process
was observed before or after any sample (`other_engines` is empty in every
raw record).  No sample was discarded.

The same Python/Popen wrapper and `taskset -c 3` are used for both binaries.
It waits with blocking `wait4`; an earlier `Popen.wait(timeout=...)` polling
draft was discarded because its final sleep inflated wall samples by up to
~25 ms.  The committed data comes from the blocking wrapper.  Wall includes
process exec, libtest harness, engine work and teardown; phase data covers
only the helper body.  A no-role run of the same binary/wrapper measures the
exec + libtest + Popen residual at **3.19 ms** median.  Wall minus the
instrumented helper body is 8.6–8.9 ms, so about 5.5 ms remains for process
startup/teardown and drop outside the helper, not engine phases.

Diagnostic/build overhead is not hidden: diagnostic wall medians were
**91.999 ms** vs **92.755 ms** uninstrumented (`tiny`, ranges overlap) and
**92.085 ms** vs **92.304 ms** (`prefix-1m`).  No wall inflation is detectable
at this resolution, but instrumented phase values are still labelled as such
and are not substituted into the earlier uninstrumented `78.372/94.042` etc.
medians.

## Restart phases (median of 7 diagnostic resumes, ms)

Exclusive times; nested rows are contained in their parent and must not be
added again.  `helper body` is the sum of the five top-level rows.

| Phase | tiny | prefix-1m |
|---|---:|---:|
| **Fresh `Vm::new`** | **18.907** | **18.928** |
| `Host::new` (kpathsea/startup environment) | 18.568 | 18.596 |
| `State::new` | 0.044 | 0.045 |
| `init_primitives` | 0.225 | 0.223 |
| **Format load** | **33.412** | **33.261** |
| file read (11.3 MB) | 3.476 | 3.527 |
| `bincode` deserialize `FormatState` | 17.169 | 17.030 |
| exact identity: canonicalize + SHA-256 | 6.287 | 6.281 |
| — SHA-256 of format bytes | 6.272 | 6.268 |
| `FormatState::restore` | 3.754 | 3.660 |
| `scrub_loaded_state` | 1.823 | 1.807 |
| handler scratch `Vm::new` | 0.253 | 0.253 |
| header/footer/font validate/resolve/commit | 0.650 | 0.660 |
| **Capsule file read (8.1 MB)** | **2.422** | **2.420** |
| **Capsule decode** | **12.212** | **12.171** |
| — payload integrity SHA-256 | 4.472 | 4.459 |
| — `bincode` deserialize capsule | 7.739 | 7.710 |
| **Resume validate/restore/publish/continue** | **16.207** | **16.219** |
| source prefix (read/hash/raw offset/split) | 0.039 | 0.038 |
| non-main file history (read/hash/lines) | 0.422 | 0.420 |
| font/dependency files | 1.364 | 1.351 |
| capsule `State` DTO restore | 3.330 | 3.312 |
| restored/main association | 0.092 | 0.092 |
| handle acquisition + host + state + guard publish | 3.111 | 3.177 |
| continuation (suffix execution + shipout) | 5.973 | 5.935 |
| close/terminate | 1.724 | 1.723 |
| remaining header/fresh/env/log/aux/raw checks | 0.152 | 0.145 |
| **Instrumented helper body** | **83.361** | **83.202** |
| Wall median (diagnostic / uninstrumented) | 91.999 / 92.755 | 92.085 / 92.304 |
| Wall raw ranges (diagnostic) | 91.08–96.07 | 91.15–93.27 |

Tiny and 1M differ by 0.7 ms or less in every restart phase, i.e. fresh-process
restart is prefix-independent as expected.  The earlier uninstrumented resume
medians of 94.042/94.206/93.803 ms are consistent with these 92 ms runs under a
different fixed-directory wrapper; no number here is spliced into that table.

## Capture breakdown (tiny, one instrumented capture, ms)

| Phase | ms |
|---|---:|
| helper body | 95.602 |
| fresh `Vm::new` | 18.896 |
| format load | 33.250 |
| executed prefix up to marker (derived remainder) | 18.931 |
| V7 capture work after the marker | 10.715 |
| — runtime: log prefix, dependencies, history, host, aux | 5.974 |
| — `FormatState::capture` | 4.626 |
| — boundary/source/prefix checks | 0.090 |
| bincode encode + frame SHA-256 | 11.886 |
| capsule write (8,108,430 B) | 1.924 |
| wall (diagnostic / uninstrumented) | 100.648 / 99.967 |

The 1M captures were 524.369 ms (diagnostic) and 502.823 ms (uninstrumented);
the 4 % difference is not explained by the stamps (microseconds) and is likely
frequency/thermal state.  Capture is reported for context only; the primary
result is restart.  Capsule bytes were identical between the diagnostic and
uninstrumented captures: tiny 8,108,430 B sha256
`36849b17eef66cd6cb6f65fbcfcc9a3036c66c941abfefe5da1fe90782822e7a`,
1M 8,108,464 B sha256
`405a88625eb2b0470b8ccdf8e6960e7a0cfdf4acbd0755cedaade60337f2ff8d`.

## What is avoidable, and what is not

The measured path proves one concrete redundancy, not a theoretical one:

1. `Vm::load_format` (`crates/lrs-vm/src/dump.rs:229`) reads the 11.3 MB
   format, verifies magic/version, deserializes the full `FormatState`,
   hashes the exact bytes for tracking (`format.identity`), validates the
   font parameter pool, calls `FormatState::restore`, scrubs runtime-only
   fields, builds a scratch `Vm` solely to obtain its handler tables, and
   commits the restored `State`.
2. `resume_loaded_edit_and_finish` (`checkpoint/loaded_edit.rs:675`) calls
   `check_fresh_loaded_vm` (`loaded.rs:1478`) at line 697 while the
   format-loaded `State` is still current.  Then at line 767
   `restore_loaded_state` (`loaded.rs:1733`) replaces `vm.state` with the
   capsule's `State`; `apply_host` at line 793 overwrites the captured host
   mappings.  The only format-load products that remain live are the exact
   `LoadedFormatIdentity`, the handler tables in `vm.handlers`, the printable
   footer-derived host table (immediately overwritten by `apply_host`), and
   validation side effects.
3. Therefore the format `State` produced by deserialize + restore + scrub
   (17.169 + 3.754 + 1.823 = **22.746 ms**, 27.3 % of the helper body and
   24.7 % of the 92.0 ms wall) is materialised only to be discarded on
   resume.  This is a call-path and phase observation, not an 8 MB guess.

What is **not** redundant in the measurements:

- Reading and SHA-256-binding the exact 11.3 MB format (9.76 ms) and the
  8.1 MB capsule (2.42 + 4.47 ms) are distinct byte ranges; no repeated hash
  of the same bytes was found.  They should not be weakened.
- Capsule `bincode` decode (7.74 ms) produces the `State` actually used.
- V7 source-prefix, non-main history, dependency, log/aux, raw-receipt and
  association checks total about 2.1 ms; none is a dominant rebuild or a
  duplicate scan in this fixture.  The source here is only 735 B, so do not
  generalise the 0.039 ms source-prefix number to large documents.
- Continuation (suffix execution + shipout, 5.97 ms) and close (1.72 ms) are
  real work, not restart overhead.
- `Host::new` (18.57 ms) is the largest single fixed startup block, but it is
  shared by ordinary full compiles and is the process's kpathsea/startup
  environment, not a V7-specific duplicate.  No claim is made that it can be
  lazily removed without a separate source/font-resolution proof.

## Prioritised next engineering slice

**Name:** V7 resume-specific loaded-format identity/handler path.  Do not
implement it as a bypass or a flag that "skips format loading".

**Seams:**

- `crates/lrs-vm/src/dump.rs:229` `load_format`: factor the cheap validation
  prefix (read, magic/version, printable footer, canonical path/length/hash,
  handler construction) from the materialisation suffix
  (`bincode::deserialize_from` at :247, `format.restore()` at :286,
  `validate_font_param_tables` at :289, `scrub_loaded_state` at :292, commit).
  Add a crate-private resume entry point that performs the prefix, sets
  `loaded_format`/`loaded_format_loaded`, builds handlers through the same
  registration path, and does not produce a `State`.
- `crates/lrs-vm/src/checkpoint/loaded_edit.rs:697,767`: move the
  `state.format_ident`/interaction part of the freshness check to after the
  capsule `State` is restored, so it compares the capsule state with the
  hash-bound format identity before any publication.  Keep every other
  `check_fresh_loaded_vm`/`check_loaded_runtime` check.
- `crates/lrs-vm/src/checkpoint/loaded.rs:1733` `restore_loaded_state`: apply
  the persistent font-parameter-table validation to the restored capsule
  `State` (the state actually used), not to a discarded format `State`.
- Preserve `check_loaded_runtime`'s runtime-emptiness and format-identity
  checks; only the source of `format_ident`/interaction changes.

**Safety proof obligations before any implementation is acceptable:**

1. **Exact bytes first.** The format path must still canonicalise, stat and
   SHA-256 the complete file and compare path/length/digest with the capsule's
   `LoadedFormatIdentity` before restoring or publishing anything.  No partial
   or sampled hash.
2. **Header/footer preserved.** Magic, schema version and the printable
   footer validation remain; `host.xprn` is initialised from the footer and
   then overwritten by the captured `HostIdentity` exactly as now.
3. **Identity provenance.** If `format_ident`/interaction are taken from the
   capsule identity instead of a deserialized `FormatState`, document that
   this is safe only because the capsule's format digest is compared to the
   actual file and the capsule state's `format_ident` is checked against it;
   the accepted threat model is stale/mismatched files and accidental
   corruption, not a hostile forger who can recompute the unkeyed capsule
   hash.  If reviewers do not accept that argument, keep `deserialize_from`
   and treat only `restore`/`scrub` as the candidate; do not silently drop
   format DTO validation.
4. **Handlers unchanged.** The handler table must be produced by the same
   registry/`Vm::new` path as today; no handler is taken from the capsule.
   The scratch `Vm` may still be used (0.253 ms) to avoid a registration
   refactor in the first slice.
5. **Capsule State validation not weakened.** `check_loaded_state`, boundary
   report, aux stream/register association, main-prefix/history association,
   raw receipts, environment and negative-lookup checks stay in the same
   order before effects.  Add font-table validation on the restored `State`.
6. **No lost observable effects.** `load_format` currently collects format
   image-load warnings via `take_load_warnings`; prove the retained format has
   no image metadata requiring those warnings, or preserve equivalent warning
   collection without materialising unrelated state.  The capsule state's own
   image restore must still run.
7. **Refusal ordering/rollback.** All new checks run before `apply_host`,
   append-handle acquisition, `vm.state` assignment, log publication and the
   lookup guard; the existing rollback path remains unchanged.
8. **Measure it.** Expected ceiling is removal of the measured 22.746 ms from
   the helper body (naive ~92.0 → ~69.3 ms wall), but this is not a claim.
   Re-run this same paired protocol and require byte equality, phase
   attribution and no metadata/aux/receipt weakening before any speed claim.

If obligation 3 cannot be accepted, the honest fallback is smaller: keep the
full format decode/validation and optimise the 18.6 ms `Host::new` or the
3.1 ms install/publish path under a separate source proof.  The measurements
do not support claiming either as a safe V7-only win yet.

## Limits

- One machine, CPU 3, warm cache, `powersave`; no cold-cache, thermal,
  multi-document, multi-process, package, editor or after-shipout claim.
- Two synthetic loop-prefix fixtures in a genuine article; not real-package
  or general incremental-rendering performance.  The tiny prefix loses in the
  earlier one-edit comparison; nothing here changes that.
- The diagnostic binary carries `cfg(test)` stamps.  Its wall is compared to
  the uninstrumented binary under the same wrapper, but no instrumented phase
  value is inserted into the earlier uninstrumented table.
- `Host::new` total is measured; its internal kpathsea sub-phases are not.
  The PID/affinity/frequency snapshots are descriptive, not a controlled
  frequency experiment.
- No production source change is committed; the scratch patch is evidence
  only and was reversed.  No full suite, 108-corpus, reference or format
  rebuild was run.  No new speed, support or general-edit claim is made.

## Evidence

- `diagnostic-source.patch` (scratch patch; applies cleanly to `a5413ba`).
- `diagnose_v7_restart.py` (driver), `commands.sh` (apply/build/run/reverse).
- `raw-diagnostic.json` (2 fixtures, 7+7 timed resumes each, 2 warmups,
  2 capture runs, 14 no-role wrapper runs; every phase occurrence, wall,
  CPU/RSS, load/frequency snapshot, stdout/stderr text and output hashes).
- `MANIFEST.sha256` (self-excluding; verified from a fresh git archive).
- External raw cache (not committed):
  `/home/philip/.cache/latex-rs-v7-restart-2026-11-14/` retains every sample
  directory, stderr/stdout transcript and captured capsule.  The diagnostic
  target `/var/tmp/v7-restart-diag-target`, the baseline target
  `/var/tmp/v7-suffix-measure-target` and the retained format were not
  modified or cleaned.

Final diagnostic acceptance (untimed, after all samples): resumed log
`a3b897ee7d177215753e10acaaceca37fa177e28f46589bc654a781f9a2fbf07`, PDF
`56a7125027479b6383c1cba35168b20991908ebfbf41d9ff2cdcfd2cd31ddd87`, aux
`b21572c089ede0126acf44b95473bded95d32d8ffe6f0fb856240711a90e496f`, all
equal to the clean edited build; aux key union `{article.aux}`; the log
contains zero `LRS-DIAG` lines and stderr contains only the stamps.
