# Canonical output-role repair verification (V11)

Status: **verification/evidence for the final canonical-role repair; not final
approval and not a merge.**  This directory is new.  The earlier `raw/` and
`primary/` artifacts under the parent evidence directory are the historical
`d80265c7` run and were not modified.

- Actual UTC: `2026-11-15T03:04Z` start; GREEN and the single full-suite run
  finished about `03:22Z` Sunday, allowed.  Hard stop `2026-11-16T00:55Z`.
- Exact source: `3a3f4ab713f0077d2d62e42ba1bc6f1808826b9b`
  (`fix: bind output roles to canonical write register identities`), parent
  `d80265c773b4671ab9d6539d40de5791ad2a5f39`; earlier tested repair head
  `372702dd`.  Source was not edited by this verification; code tail is
  identical to this exact commit.
- Branch used: `t3/hyperref-two-pass-canonical-role-verification`, created at
  the exact source commit.  Only docs/evidence are committed on top.
- Retained format, unchanged: `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11326570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`,
  schema 33; no format rebuild.
- Final test binary: `/var/tmp/hyperref-canonical-role-2026-11-15/helpers/lrs_vm-final-3a3f4ab7`,
  90915840 B, SHA-256 `ce3fab95d99215fe1e657131ba44689d98f9a7d45eb0df01e9458aee508ce49a`.
  Normal stack (`RUST_MIN_STACK` unset), one own target,
  `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`.
- The retained prior helper
  `/var/tmp/hyperref-feature-target/debug/deps/lrs_vm-a7deaa6d1f4f3644`
  (SHA-256 `30b17d58…`, prior code) was preserved, not overwritten.

## Why this repair was needed

The independent pre-review and focused recheck were HOLD on a secondary output
id retarget.  The first lead repair (`372702dd`) stored the exact
`register_name`/`register_value`, but resume still looked up the
**capsule-supplied** name and did not require canonical role identity.  A caller
could set the secondary `register_name` to `or`, `register_value` to `4`, `id`
to `4` (and, on pass 2, `baseline.open_stream` to `4`), selecting an unrelated
primitive numeric meaning while the actual `\@outlinefile` stayed `3`.

The repaired `3a3f4ab7` change is exactly:

1. `checkpoint/loaded_two_output.rs` requires the role-specific exact name
   (`@mainaux` for main aux, `@outlinefile` for secondary) before the restored
   eqtb lookup; a mismatch produces the intended `restored write register`
   refusal;
2. `eqtb.rs::named_numeric_register_value` accepts only
   `CHAR_GIVEN` + `Payload::Char`, matching LaTeX `\newwrite`, and rejects
   incidental primitive `Int` and count-register `IntReg` numeric meanings;
3. `checkpoint/tests.rs` adds a pass-1 name+value+id retarget and a pass-2
   name+value+id plus `baseline.open_stream` retarget.

## Register meaning on the genuine fixture

The genuine first/second-pass captures store `@mainaux=1` and
`@outlinefile=3` (asserted by the positive test from the captured capsules) and
the native log records `\@outlinefile=\write3`.  A separate ordinary run with
the same retained format reports:

```text
MEANING-MAINAUX: \char"1
MEANING-OUTLINEFILE: \char"3
```

That is the `CHAR_GIVEN`/`Payload::Char` chardef meaning produced by LaTeX
`\newwrite`, not a count register or primitive integer.  The repaired typed
lookup therefore accepts normal `newwrite` on both passes; the positive
capture/resume test proves this end to end on both pass-1 and pass-2 capsules.

## Runtime RED (old production, new tests)

In the own checkout only `eqtb.rs` and `checkpoint/loaded_two_output.rs` were
temporarily restored from `d80265c7`; the new tests stayed at `3a3f4ab7`.
The build was in the same own target with the normal stack.  The saved old-code
helper is
`/var/tmp/hyperref-canonical-role-2026-11-15/helpers/lrs_vm-red-d80265c7-old-source`,
90911016 B, SHA-256 `cdff24e6361e522328597a9c48787008fbdd063c54ba18976170111a31fb1667`.
The new negative process test was run directly:

- the old resume **accepted** the pass-1 renamed-register case with exit `0`
  and `RESUME-TWO-OUTPUT-OK`;
- final PDF was 49368 B, SHA-256
  `638262cdd44c7726c1af81b6f8f11d39864fc1c654f564949f277b9d5e0e7c97`,
  byte-equal to native pass 1;
- aux was 462 B, SHA-256 `1f22ecfb…`, byte-equal to native;
- `.out` was **0 B** (`e3b0c442…`) versus native 251 B
  (`467ae7920fa5059513e2376e66bb6ef0ab6e53af948eed27287a360b97e6a2a5`);
- the log was 9365 B and still showed `\@outlinefile=\write3` plus the two
  `\BOOKMARK` lines that belonged in `.out`.

The new test therefore failed with `left: Some(0)` / `right: Some(40)`
(`RED_EXIT=101`), which is a behavioural RED, not a compile error.  Evidence:
`red/red-negative-console.txt`, `red/divergence/`, `red/old-helper.sha256`,
`red/red-source-status.txt`, `red/red-source-diff-stat.txt`.  Source was then
restored exactly to `3a3f4ab7`; the final helper rebuilt byte-identically.

## GREEN focused tests

All four focused tests passed, normal stack, one process each, same retained
format and fixture:

| test | result |
|---|---|
| `loaded_two_output_hyperref_first_and_second_pass_resume` | 1 passed in 20.34 s |
| `loaded_two_output_negatives_are_fail_closed` | 1 passed in 106.64 s |
| `loaded_two_output_append_failures_retry_and_late_lookup_rollback` | 1 passed in 21.38 s |
| `loaded_two_output_outline_attr_is_owned_end_to_end` | 1 passed in 6.12 s |

The actual negative process test produced **46** `TWO-OUTPUT-REFUSAL-OK`
lines: 4 first-pass cases and 42 labelled second-pass checks/legal neighbour
(`negatives/mutations.txt`).  Six are `restored write register`; the two new
cases are:

- pass 1: `outputs[1].register_name="or"`, `register_value=4`, `id=4` refuses
  with `restored write register`, leaving log/aux/out byte-identical and no
  PDF;
- pass 2: the same plus `input.open_stream=4` refuses with
  `restored write register`, leaving log/aux/out byte-identical and no PDF.

A direct helper re-run on the retained pass-2 mutated capsule reproduces the
exact refusal:

```text
RESUME-TWO-OUTPUT-REJECT: UnsupportedBoundary([Host("owned secondary output stream 4 must bind canonical restored write register @outlinefile, not \"or\"")])
```

Exit was `40`; pre/post output hashes are identical and no `article.pdf`
exists (`raw/pass2-rename-*.sha256`, `raw/pass2-rename-refusal.stderr`).
First-pass refusal is asserted by `assert_two_output_failure` with the captured
pass-1 log/aux/out and the no-PDF check.  The test does not write first-pass
case names into `mutations.txt`; the four first-pass cases and their order are
recorded in `raw/refusal-summary.txt`.

## Recorded positive path

All complete final bytes are retained separately in `primary/`; within each
pass the native, full-load fresh-OS and prepared-format fresh-OS variants are
byte-identical (8/8 artifact comparisons):

| pass | artifact | native / full-load / prepared |
|---|---|---|
| 1 | log | `f1f2e6c5cd1b…` 9117 B (all identical) |
| 1 | PDF | `638262cdd44c…` 49368 B (all identical) |
| 1 | aux | `1f22ecfb0441…` 462 B (all identical) |
| 1 | out | `467ae7920fa5…` 251 B (all identical) |
| 2 | log | `b597811b26ff…` 8970 B (all identical) |
| 2 | PDF | `21ce89fdb17f…` 49299 B (all identical) |
| 2 | aux | `d2c552f919a0…` 632 B (all identical) |
| 2 | out | `9868297c37a3…` 367 B (all identical) |

Captured prefixes contain no PDF.  Pass-1 captured log is `4c6e8459…`
7967 B, aux `c11b9095…` 138 B, out empty; pass-2 captured log is `f673af48…`
7920 B, aux `c11b9095…` 138 B, out empty.  Both capture helpers exited before
PDF creation.  Pass-1 pass-1 aux/out baselines are 462/251 B; pass-2 final
aux/out advance to 632/367 B.

Actual PDF parsing (`raw/pdf-parse.txt`, PyMuPDF 1.26.7, plus `pdftotext`)
confirms:

- pass 1: one page, no outline, four named destinations including
  `section.1` and `subsection.1.1`, and a real URI link; references are
  unresolved (`??`) as expected on a first pass;
- pass 2: one page, a **nonempty two-entry outline** (`First section` →
  nested `First subsection`, root `/Count 1`, first entry `/Count -1`), five
  named destinations, resolving reference text `Section 1.1`, and real
  GoTo/named and URI link annotations.  All three pass-2 outputs parse
  identically.

The genuine pass-1 and pass-2 capsules are retained as
`primary/pass1.cap` (10050094 B, SHA-256 `1448faf8…`) and `primary/pass2.cap`
(10056558 B, SHA-256 `9e5d1a42…`).  The two new mutated capsules are retained
as `negatives/pass1-renamed-register-retarget.cap` (SHA-256 `78eadead…`) and
`negatives/secondary-name-and-id-retarget.cap` (SHA-256 `9262d01d…`).

## Retry, rollback, TCX/xord and old families

- Log/aux/out append-acquisition failure each exits before publication with
  unchanged prefixes and no PDF; the same fresh VM survives all three in
  sequence and reproduces native pass 2 (`TWO-OUTPUT-APPEND-FAILURE-OK` ×3,
  `TWO-OUTPUT-SAME-VM-RETRY-OK`).
- Late unrecorded lookup restores the log and both output prefixes, removes
  only `attempt.txt`, preserves `keep.txt`, and creates no PDF
  (`TWO-OUTPUT-LATE-LOOKUP-ROLLBACK-OK`).
- Capture with a selected TCX refuses; resume with `natural.tcx` refuses; a
  crafted non-identity xord capsule and a `SOURCE_DATE_EPOCH` mismatch refuse
  with unchanged outputs/no PDF.  Real boundaries include
  `TWO-OUTPUT-TCX-REFUSAL-OK` and `TWO-OUTPUT-RESUME-TCX-REFUSAL-OK`.
- Older V6 article, V7 suffix-edit, V8 second-pass, V9 open-paragraph and V10
  PDF-shell positive controls all passed 5/5.  V10 still refuses the genuine
  second-pass shape; ordinary tracking-disabled capture refuses; V11/V10 frame
  separation is asserted.
- One final native `cargo test -j1 -p lrs-vm -p lrs-kpse` run:
  **579 passed / 0 failed / 66 ignored across 24 sections**
  (`raw/full-suite.log`, `raw/full-suite-results.txt`).  This is the actual
  aggregate; the four focused ignored tests are run separately above.

## Historical / provenance

The parent `raw/` and `primary/` directories, the two independent review
copies and the earlier `41`-mutation report were generated from the historical
`d80265c7` head (helper `30b17d58…`, logs `db91f5d1…`/`a4007375…`).  They are
preserved unchanged and are **not** evidence for `3a3f4ab7`.  This repair
subdirectory is the only frozen evidence for the canonical-role source; its
manifest is self-excluded and was verified from a fresh `git archive` (see
`MANIFEST.sha256` and the parent `PRE-REVIEW.md`).

## Limits

No new scope: unchanged private article+hyperref first/second pass, two owned
outputs, pre-first-shipout boundary only.  No source edit reuse, API, suffix
edit, post-shipout, PDF/filesystem transaction, microtype, images/imports,
performance or corpus claim.  Root reviewed state remains V10
577/0/62/schema 33; corpus 106 verified passes plus the two accepted
limitations; font-six-only deferral unchanged.  This verification does not
approve the feature; one final independent Sol HIGH review remains with the
manager.
