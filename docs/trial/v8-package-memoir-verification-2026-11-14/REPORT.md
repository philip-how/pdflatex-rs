# V8r2 package and memoir verification pilot

Status: **verification-only evidence.**  It adds no production source,
profile, schema, API, guard, manager-notes or PLAN change.  It is not a
self-GO, not broad package/LaTeX/editor support, not a corpus acceptance
credit and not a performance measurement.

- First actual UTC: **2026-11-14T17:33:03Z, Saturday, allowed**.
- Final run UTC: **2026-11-14T17:49:29Z to 17:49:47Z**.
- Prepared checkout HEAD: `26d6cf24` (merged reviewed V8r2 `6cf9b50e`,
  approved source `803b913e`, tested code `4eb58758`), branch
  `t3/verify-v8-package-memoir`.
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read and not
  modified.
- Pricing pause independently checked once (no polling): scheduled task
  `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` is
  `enabled=true`, `boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`,
  `nextRunAt=2026-11-16T00:55:00.000Z`, `lastRunStatus=succeeded`.  That is
  the hard stop; weekday paid work remains forbidden `[01,04)` and
  `[06,10)` UTC plus five minutes early.
- Budget: 20--30 min, cap 40, setup 5--10 min.  No build, no cleanup, no
  retained-target write, no full suite/108/reference/timing/format campaign.
  Disk was 26 GiB free; all run scratch lived under `/var/tmp`.

## Exact identities

| item | bytes | SHA-256 |
|---|---:|---|
| retained helper `/var/tmp/v8-receipt-manager-target/debug/deps/lrs_vm-a7deaa6d1f4f3644` | 82,780,008 | `e7a8b047d0c008cba4b15cfa5bce2614580d305ebe04549d2458bc898c60e393` |
| retained format `.../etex-middle-delimiters-2026-11-13/pdflatex.lfmt` | 11,326,570 | `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| pinned memoir source `.../ctan-memoir-trims/trims-example.tex` | 586 | `c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df` |
| memoir archive `.../downloads/memoir.zip` (unchanged) | 3,408,306 | `499473806af6463fffdff0604b4a0a3850cac2e905f17e7d7505f7eb9f5a07fe` |
| `source-lock.json` (unchanged) | -- | `f480e4c8fcbae28ba494285ae09b457f73354e00353ab8d840eaeb83a0998912` |

The helper was not rebuilt; this reuses supplied exact-source build
provenance.  The binary and format hashes were rechecked before and after the
runs and did not change.  The helper is driven as an independent process with
the unchanged test role:
`--exact checkpoint::tests::loaded_checkpoint_process_helper --nocapture
--test-threads=1`, `LRS_LOADED_ROLE` (`run`, `capture-aux-loaded`,
`resume-aux-loaded-fresh`), `LRS_LOADED_SOURCE`, `LRS_LOADED_FORMAT`,
optional `LRS_LOADED_CAPSULE`, `SOURCE_DATE_EPOCH=1763000000`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `LANG=C`.

The two cases were predeclared in `PREDECLARED.md` and committed as
`93f9cef8` before any case outcome.  One generated-fixture correction was
then committed as `ee058dbd`; its honest first refusal is preserved under
`raw/precorrection-*` and is explained below.

## Case A: derived package fixture, genuine second pass

The generated fixture is derived from
`docs/trial/v7-package-readiness-2026-11-14/fixtures/row2-packages.tex`
(geometry, amsmath, graphicx), with a first-paragraph
`\section{Opening}\label{sec:first}` / `\ref{sec:first}`, saved
macro/register, once-marker and `\everyjob` replay probes.  It loads no
image and uses no hyperref, microtype or PDF object runtime.  This is a
generated package fixture, **not** a corpus document or broad package claim.

The first attempt put the marker inside the still-open first paragraph.  The
producer correctly refused (exit 20):
`mode 102 is not positive vertical; nest has 1 saved levels; current list
mode 102 is not vertical; current vertical contribution list is mid-append`.
That was an authoring error against the predeclared returned-main boundary;
only a blank line was added to the generated fixture, no guard or engine
change.  The refusal is retained and the corrected fixture hashes are the
predeclared inputs.

| fixture | bytes | SHA-256 |
|---|---:|---|
| `case-a-package.tex` | 808 | `e8151516d78f2b08e8187012d39066fc8a4025dd92982314be2ce2df876632be` |
| `case-a-package-unmarked.tex` | 778 | `6791527692a9cf1fe7b48685d5dc8d2abb004fd12248fc25de929a4bfd33c191` |
| `case-a-edit1.tex` (insert/change) | 875 | `46f39a041815554b63985e9b5b34745b983f16c0bcb0727fa1fa87d282b43605` |
| `case-a-edit2.tex` (net delete/alternate) | 799 | `4be9029dc94175e38ed8d60949d9919d80c7b73495f772aa3827c21cd38ea44a` |

Pass 1 genuinely created the label-bearing auxiliary; original pass 2 and
capture pass 2 were seeded by `copy2` from the same pass-1 aux with the same
preserved mtime.  Capture accepted the natural returned-main boundary and
exited the OS process once:

```
mode=1 input_levels=2 files=22 active_file=0 file_next=20
input_index=1 start=62 loc=63 limit=63 token_len=0 backed_up=false
input_line=20 input_first=64
buffer_sha256=a555da79d32bc32959662183f9fbc661bab552fa0f9207ecbe41e9e6818831c1
page_contents=2 page_head=true page_total=5737873 total_pages=0
clang=0 cond_depth=0 save_depth=0 group_level=1 interaction=3
```

The marker line is 20, the input stack is terminal+main, `total_pages=0`,
and the first paragraph's material is present in the page builder
(`page_contents=2`, `page_total=5,737,873` sp), not an empty box.  The
captured capsule is 8,780,022 B
`09d2a78e36813fcf3ef9fb41eebae1230b9acc48970e75c7bb7c746618883321`.
Capture recorded the 171 B pass-1 input baseline
`c6f2955d6673241480a18905ae4cb8cb11b9a6f323c105651bca934c9022295f`
and a new 8 B owned output prefix `\relax\n`,
`3345a075a22fb3bbc04567a1e5660ed0240d53f5881f458a2234dcd42a78d335`.
The captured log prefix is 7,438 B
`ac8e4fcc8bf94f7417b0233867ad3d98115abe24e0e6fb1ca43966fb1a4de7c5`.

| run | log bytes / SHA-256 | PDF bytes / SHA-256 | aux bytes / SHA-256 |
|---|---|---|---|
| native pass 1 | 8,169 / `03011102…` | 82,004 / `b2e8ab1d…` | 171 / `c6f2955d…` |
| original pass 2 | 8,050 / `4631a940…` | 72,353 / `d71fdfd8…` | 171 / `c6f2955d…` |
| edit 1 resumed | 8,071 / `bc275042…` | 73,161 / `e36a1525…` | 171 / `c6f2955d…` |
| edit 1 clean pass 2 | 8,071 / `bc275042…` | 73,161 / `e36a1525…` | 171 / `c6f2955d…` |
| edit 2 resumed | 8,054 / `177abbfe…` | 64,045 / `859b0052…` | 171 / `c6f2955d…` |
| edit 2 clean pass 2 | 8,054 / `177abbfe…` | 64,045 / `859b0052…` | 171 / `c6f2955d…` |
| optional edit-1 pass 3 | 8,071 / `bc275042…` | 73,161 / `e36a1525…` | 171 / `c6f2955d…` |

Both resumes ran in separate fresh OS processes (PIDs 1,616,494 and
1,616,822) and reused the SAME capsule path/bytes; capsule SHA-256 was
identical before and after each resume.  Before each attempt the caller,
outside the engine, restored the captured log/aux prefix byte-exactly
(hashes above) and removed only known attempt output (`article.pdf`, present
before edit 2).  No source copy or pass-1 aux was present in the capture
directory; the resume baseline was the 8 B owned prefix, never the pass-1
171 B aux.  This caller reset is not claimed as a filesystem transaction or
a performance measurement.  Edit-1's separate ordinary pass 3 converged to
the same aux/PDF as its clean pass 2.

For both edits, the complete resumed log/PDF/aux are byte-equal to a clean
edited pass 2 started from the same pass-1 aux.  The log contains
`PREFIX-MARKER-ONCE` exactly once, `REPLAYED-EVERYJOB` zero times, one
startup banner, `REF-BEFORE: FOUND` once, and
`AFTER-CHECKPOINT: PREFIX-MACRO/42/1` (or the `-ALT` edit-2 marker), so the
saved resolved reference/macro/register/page state was used without prefix
replay.  Original pass-2 log/PDF differ from both edits as expected.  The aux
is byte-identical across original and both edits because these suffix edits
change text only and add no suffix label; exact clean-edited aux equality is
still enforced.  That is an honest limitation of this pilot's aux-changing
power, not a hidden failure.

The marker-neutrality copy produced the same native pass-2 PDF and aux as the
marked copy, and the two logs are byte-equal too: log SHA-256
`437e8943e601a523b281aece1b08382f62b2d9e7903920ca88f6d0556d2d4a52`,
PDF 72,353 B `d71fdfd8d440a386ac0fa71b5eea7d505091432971ad54e87cf42846f79e7d11`,
aux 171 B `c6f2955d6673241480a18905ae4cb8cb11b9a6f323c105651bca934c9022295f`.
Full 64-hex values for every artifact are in `results.json`; the tables above
abbreviate only for readability.

## Case B: one pinned official memoir example

The immutable CTAN `ctan-memoir-trims` source (memoir 3.8.4b, babel,
blindtext; A6, trim marks, four `\blindtext`, three explicit `\newpage`s) was
copied only.  Ordinary native pass 1 and pass 2 worked before any checkpoint
conclusion:

- pass 1: log 17,470 B `203fb9ba…`, PDF 29,876 B / 4 pages `8bdc817a…`,
  aux 245 B `80901671ae61663890ba721f30c98d8fecbc804d5d1e175093f93e32fcd6dc28`.
- unmarked pass 2: log 17,465 B `5afb3849…`, PDF 29,876 B / 4 pages
  `8bdc817a…`, aux 245 B `80901671…`.
- marked pass 2: log 17,512 B `71582d2b…`, PDF 29,876 B / 4 pages
  `8bdc817a…`, aux 245 B `80901671…`.

The native aux is byte-equal to the pinned reference aux in
`source-lock.json`.  No reference PDF comparison or parity claim is made
here.  Marked and unmarked PDF/aux are byte-equal.  Their logs differ by 40
changed lines: the added diagnostic line, the overfull-paragraph line range
(`18--18` to `18--21`), and shifted line numbers; the exact diff is
`raw/case-b-native-log-diff.txt`.

The diagnostic marker was placed after the FIRST `\blindtext` and before its
first explicit `\newpage`; source text was not shortened, the package was not
deleted, and the boundary was not moved to an empty class box.  At that
marker the actual diagnostic reads:

```
DIAG-AFTER-BLIND1: shipouts=0 page=1 vmode=NO
```

So the brief's hypothetical "blindtext ships a page before returning" did
**not** happen in this run: zero pages had shipped and the first paragraph
was still open in horizontal mode.  The first shipout is page 1, later, at
the first explicit `\newpage` (`[1` follows the diagnostic line).  The
permitted marker therefore has **no eligible positive-vertical
returned-main pre-first-shipout boundary**, for the measured reason
mid-paragraph horizontal mode, not prior shipout.

One exact V8 capture attempt refused honestly with exit 20, no capsule, no
PDF, aux 0 B, log 8,192 B `18b1e289…`:

```
checkpoint-test: boundary rejected: unsupported checkpoint boundary:
mode: mode 102 is not positive vertical;
mode: nest has 1 saved levels;
mode: current list mode 102 is not vertical;
mode: current vertical contribution list is mid-append;
page: the unshipped first paragraph page box is missing;
page: page_total 589824 / content does not hold the first paragraph (topskip 589824)
```

This is a boundary refusal, not a candidate compiler failure: both ordinary
native runs exited 0 with valid 4-page PDFs and the reference aux.  Capturing
after the first shipout remains unsupported; no PDF transaction was
implemented.  No new corpus acceptance credit follows.

## Verification and scope

- `git diff 26d6cf24 -- crates scripts bench Cargo.toml Cargo.lock vendor
  .cargo docs/trial/MANAGER-NOTES.md docs/trial/PLAN.md` is empty.  Only this
  docs/evidence directory changed.
- Original memoir source and archive hashes are unchanged before and after
  (`c3cb309b…`, `49947380…`); `source-lock.json` is unchanged.
- Current merged engine `573 passed / 0 failed / 58 ignored`, schema 33,
  Python 71 pass/1 skip, and corpus **106 verified full passes + two accepted
  limitations** (14505, 08149), font-six deferral unchanged: supplied
  state, not rerun.  No full-suite/108/reference/format/timing campaign.
- The comparison is against native clean edited pass 2 under the same
  schedule; it is not a new pdfTeX parity certification.  No general
  LaTeX/package/editor/API/after-shipout/performance claim.
- Case A is within the existing private V8r2 article/one-main-aux/
  pre-first-shipout/closed-resource profile.  Case B did not widen it.
- No production source/profile/schema/API/guard fix was made to force either
  result.  The only source-like deltas are generated test fixtures and the
  evidence driver under this docs directory.

## Deliverables

`PREDECLARED.md`, `REPORT.md`, `results.json`, `driver.py`, `commands.sh`,
six fixtures, bounded `raw/` log/aux/stdout/stderr/prefix/boundary/diff
evidence, and a self-excluding `MANIFEST.sha256`.  Full PDFs are not
committed; their complete sizes/hashes and page counts are in
`results.json`.  `commands.sh` reruns the exact retained helper without a
build; `sha256sum -c MANIFEST.sha256` verifies the evidence directory.
The manifest is additionally verified against a fresh `git archive` of the
pushed feature as the final step outside the manifest itself.

## One concrete next useful slice

**Add one predeclared aux-changing suffix edit on the same package fixture**
(a second `\label`/`\ref` in the unread suffix), reuse a fresh V8 capsule,
and compare the resumed complete log/PDF/aux with a clean edited pass 2 from
the same pass-1 aux.  Reason from the measurement: both current text-only
edits produced the same 171 B aux, so this pilot proves exact aux equality
but not a nontrivial changed aux suffix.  Keep the same one-aux/
pre-first-shipout/closed-resource profile; no guard, source or PDF-transaction
change.  This is independent of hyperref, which would still require a PDF
document/object, a second stream and receipt ownership and is not proposed
here.  For Case B, a later predeclared diagnostic may test a paragraph-end
blank line before the first `\newpage` (verify PDF/aux equality first), but
that is a separate boundary-shape question and was not launched here.
