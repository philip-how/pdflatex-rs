# Incremental-foundation measurement — 2026-11-15/16

Read-only research with a temporary, reversible diagnostic observer.  No
engine/test/script/bench/Cargo/vendor change is retained, no PR or new
worktree was created, and no V12/V13, Arena, model, child-agent, format build
or corpus/reference campaign was run.  Scope is the first measurement slice of
the user-approved incremental-first roadmap: decide the first persistent-
session/snapshot architecture, not a new product profile.

## Result in one paragraph

The fixed cost of a fresh process is **41.2–47.7 ms** (`Vm::new`/arguments
16.8–19.3 ms + format load 24.4–28.5 ms).  On the four real papers the
**document preamble** (after format load, after the main aux read and
begin-document setup, before the first body token) is **93–526 ms and 25–44 %
of document work**; body execution is 35–68 %, page shipout 5–19 %, and final
PDF work only 1.4–5 %.  Preamble-only reuse therefore leaves **211–1577 ms**
of document work on the four real papers and cannot by itself meet ambitious
near-real-time mid-document editing.  Page snapshots look necessary for that
milestone, but the current `State`/`FormatState` path is only a lower bound and
is incomplete: capture+encode+decode+restore costs **23.0–42.9 ms** and the
serialized DTO is **7.7–13.8 MiB**, while PDF runtime, Host streams, fonts and
other owners are outside it.  The 20–40 ms daemon forecast is not a measured
result.  The concrete next slice is a persistent session with transactional
host I/O, gated on exact sequential run outputs and a real per-run latency
measurement, before any page-snapshot implementation.

## Provenance and method

- Tool-prepared checkout base `3d658f8f75a377bc382a530caae59e8b0778cf52`;
  current reviewed engine tree `fac9153f…` / source `8efa96c0…`, supplied
  `587/0/66` tests, format schema 33.  No engine code differs from
  `fac9153f` over `crates scripts bench Cargo.toml Cargo.lock vendor .cargo`
  before or after (verified clean).
- Frozen ordinary baseline:
  `~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate`,
  SHA-256 `04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a`.
  Genuine format:
  `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11,326,570 B, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
  The canonical build target was used only to build the diagnostic binary; its
  existing binary was never used as a baseline.
- Diagnostic binary built once, release, `CARGO_INCREMENTAL=0`, jobs 1,
  `TMPDIR=/var/tmp`, canonical target reused serially:
  `~/.cache/latex-rs-incremental-foundation-2026-11-15/bin/lrs-vm-diag-3d658f8f`,
  SHA-256 `bb00aee5424c18ccacd8de7e369d12328245347422eaa942b65ee2a4f216a167`.
  Complete temporary patch and module are under `instrumentation/`; source
  was restored and the protected diff is empty.
- Six fixed cases, three measured fresh processes per engine, plus diag-off
  controls for hello and 2401.02010.  CPU 3, warm cache, one warmup per engine
  per case, `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
  LANG=C TMPDIR=/var/tmp`.  Every warmup/measured directory and outlier is
  retained in the cache; no measured sample was discarded.
- Fixed schedules:

| case | source | job | pages | warm inputs |
|---|---|---|---:|---|
| hello | fixture `hello.tex` | hello | 1 | fixed-point aux |
| gx | fixture `gx-article.tex` + assets | gx-article | 1 | fixed-point aux/out |
| 2611.14493 | prepared `main.tex` (acmart) | main | 10 | retained pass-3 aux |
| 2401.02010 | prepared `main.tex` (math) | main | 27 | retained pass-3 aux |
| 2611.14140 | prepared `Main.tex` (microtype/math.CO) | Main | 52 | retained pass-4 aux |
| 2611.14514 | prepared `main.tex` (long NeurIPS) | main | 55 | retained pass-3 aux + **retained candidate-generated `main.listing`, `main.ptc`** |

The 14514 correction is documented in `PREDECLARATION.md`: prepared sources
plus pass-3 aux alone do not reproduce the retained candidate because the
tcolorbox listings library consumes generated `main.listing`/`main.ptc` from
the retained multi-pass run.  Copying those two retained input artifacts makes
the one-pass output reproduce the retained candidate exactly; the same inputs
are used for both engines.  No prepared source or reference file was changed.

### End-of-preamble event

`preamble_end` is the first token fetched from the main source file after the
main `<job>.aux` read reaches EOF during `\begin{document}`.  It is recorded
at the top of the main loop before dispatch, and its main-file line is
recorded.  It is after the aux read and the remaining `\document` /
begin-document hook tokens, and before the first body token is executed; it is
not first-page time.  Marker lines are 1–4 lines after the source
`\begin{document}` in all six cases (hello 2→3, gx 5→7, 14493 43→46,
02010 128→130, 14140 39→43, 14514 84→87).  The event requires a seeded aux
read; all fixed cases have one.  A class hook that reads main-file tokens or
starts a paragraph before returning would move the marker later; none does in
this sample.  Definitions and uncertainty are in `FIELD-DEFINITIONS.md`.

## E1: startup/format, preamble, page and finish

### Fixed cost and format-load split (medians, ms)

| case | `Vm::new`/args | format total | read | bincode decode | restore | scrub | scratch `Vm::new` |
|---|---:|---:|---:|---:|---:|---:|---:|
| hello | 17.09 | 24.55 | 3.49 | 15.63 | 3.51 | 1.51 | 0.24 |
| gx | 16.91 | 24.40 | 3.48 | 15.61 | 3.49 | 1.52 | 0.24 |
| 2611.14493 | 16.75 | 24.67 | 3.52 | 15.61 | 3.57 | 1.51 | 0.27 |
| 2401.02010 | 16.83 | 24.62 | 3.45 | 15.84 | 3.56 | 1.52 | 0.24 |
| 2611.14140 | 19.30 | 28.51 | 3.87 | 17.58 | 4.62 | 1.81 | 0.28 |
| 2611.14514 | 19.23 | 27.98 | 3.88 | 17.57 | 4.32 | 1.80 | 0.25 |

The format is loaded inside `Vm::run` because the CLI uses `&fmt file`; the
figures above are the actual fixed cost paid before document execution.

### Phase shares (medians; percentages of document work after format load)

“Doc work” = `final_pdf_end - format_load_end`.  Preamble excludes the fixed
format load.  “Finish+PDF” includes document finalization and final PDF work.

| case | pages | fixed | doc preamble | body | shipout | finish+PDF | doc work | wall |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| hello | 1 | 41.48 | 14.17 (71.6 %) | 0.52 (2.6 %) | 3.82 (19.3 %) | 1.34 (6.6 %) | 19.78 | 67.82 |
| gx | 1 | 41.21 | 131.17 (93.2 %) | 3.57 (2.5 %) | 4.05 (2.9 %) | 2.07 (1.5 %) | 140.84 | 191.43 |
| 2611.14493 | 10 | 41.44 | 372.70 (44.0 %) | 295.72 (35.0 %) | 162.16 (19.2 %) | 14.35 (1.7 %) | 845.20 | 898.23 |
| 2401.02010 | 27 | 41.45 | 93.02 (30.7 %) | 161.52 (53.2 %) | 33.13 (10.9 %) | 15.42 (5.0 %) | 303.76 | 353.61 |
| 2611.14140 | 52 | 47.72 | 294.10 (39.3 %) | 363.74 (48.6 %) | 68.96 (9.2 %) | 22.27 (3.0 %) | 749.08 | 810.24 |
| 2611.14514 | 55 | 47.08 | 526.28 (25.0 %) | 1432.47 (68.1 %) | 110.08 (5.2 %) | 30.19 (1.4 %) | 2103.73 | 2174.03 |

Observations:

- The four real papers do **not** support the 30–70 % preamble guess uniformly:
  measured document preamble share is 25.0–44.0 %.  It is largest on the
  10-page acmart custom-font paper (44.0 %) and smallest on the long 55-page
  paper (25.0 %).
- Body execution dominates three of four real papers (35.0–68.1 %).  On
  14514, body execution alone is 1.43 s.
- Page shipout is not a constant: 14493 spends 162 ms in shipout (19.2 % of
  doc work) because first-use font/resource work lands inside page shipout;
  individual shipouts reach 87.9 ms.  The other real papers spend 5.2–10.9 %
  in shipout.
- Final PDF work is small: 1.4–5.0 % of doc work.  Font object
  embedding/subsetting is the largest component (11.3–19.2 ms; 0.9–4.4 % of
  doc work), `ObjectStore::finish` (serialization/object streams/compression)
  is 0.7–5.1 ms (0.06–0.36 %), and the filesystem write is 0.04–0.35 ms.
  Optimizing compression is not the near-real-time lever.
- The preamble split substantiates the marker: on the real papers
  85.5/7.5 (02010), 231.1/63.0 (14140), 334.7/37.7 (14493) and 468.9/57.3 ms
  (14514) are spent before/after the main aux EOF.  Ending the preamble at
  aux EOF would undercount the remaining document/hook work, by 63 ms on
  14140.  The marker is after that work and before the first body token.

### Per-page distribution and time-to-page

Body interval 1 is preamble-end→first shipout-begin; interval i>1 is previous
shipout-end→next shipout-begin.  Time-to-page is from format loaded.  p90/max
are over page-wise medians (3 runs); the per-run raw records are retained.

| case | pages | body med | body p90 | body max | shipout med | shipout max | shipout sum | first page | last page |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| hello | 1 | 0.52 | 0.52 | 0.52 | 3.82 | 3.82 | 3.82 | 14.69 | 18.48 |
| gx | 1 | 3.57 | 3.57 | 3.57 | 4.05 | 4.05 | 4.05 | 134.70 | 138.77 |
| 2611.14493 | 10 | 22.51 | 49.86 | 61.77 | 1.85 | 87.87 | 162.16 | 422.56 | 830.84 |
| 2401.02010 | 27 | 5.60 | 7.30 | 17.63 | 0.98 | 7.51 | 33.13 | 100.47 | 288.48 |
| 2611.14140 | 52 | 6.66 | 10.09 | 14.79 | 1.13 | 7.51 | 68.96 | 296.46 | 726.80 |
| 2611.14514 | 55 | 13.29 | 89.90 | 131.28 | 1.58 | 9.86 | 110.08 | 560.00 | 2073.46 |

The heavy tail is real and retained: 14514 pages 37–43 take 100–131 ms of
body execution each (p90 89.9 ms), and 14493 page 10 takes 87.9 ms in shipout.
A near-real-time target must plan for these pages, not only the median.  On
the other hand, 02010 and 14140 have tight per-page body distributions
(p90 7.3/10.1 ms), so page-level reuse is much more plausible there.
First-page time from format end is 14.7 (hello), 134.7 (gx), 100.5 (02010),
296.5 (14140), 422.6 (14493) and 560.0 ms (14514); it exceeds the document
preamble by 0.5–49.9 ms because it includes first-page execution, so it is
not used as the preamble measurement.

### Output neutrality and observer overhead

All 42 measured E1 samples (frozen, diagnostic and diag-off) produced exactly
one PDF hash, one aux-suffix set and one log hash per case, with zero `!` log
lines.  The diagnostic build therefore did not change source/log behaviour for
any fixed case:

| case | PDF bytes | PDF SHA-256 |
|---|---:|---|
| hello | 12,834 | `cd288fdefde599330001d9030db2e4c2c283d48e8d60a8eff45adb86a362ceea` |
| gx | 29,779 | `4fba29d98c1b3f988992d9c12f7b8cd2e67adc47c062a8a35150dce87b0e997a` |
| 2611.14493 | 585,407 | `8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f` |
| 2401.02010 | 389,815 | `f929b9a3f7d1a75a9ad36977a8d9bcb733802f012825cc66fa5d2ce0a1113139` |
| 2611.14140 | 616,773 | `4ec48f2e413c7d5f2bd19593d7f1ef635d9c0635c62aa0ed2b17a4bbcafe19de` |
| 2611.14514 | 1,403,555 | `a8e0f5caf818dc9639aa99b7c4a1631050f38850b63b387588817b5148823f52` |

These also equal the retained candidate PDF hashes (and the fixed fixture
hashes for hello/gx).  All aux suffixes present after the run and all logs
were byte-exact across engines; `evidence/artifacts/outputs.tsv` has every
size/hash.

Observer cost is isolated by the same binary with `LRS_DIAG` unset:
diag-on minus diag-off is **+0.06 ms (0.09 %)** on hello and **+2.86 ms
(0.81 %)** on the 27-page 02010 control.  The per-shipout `/proc/self/status`
reads and out-of-band records cause it.  Phase shares are not adjusted for
this; the effect is below the architectural contrasts, and no distorted phase
is promoted.

## E2: State/FormatState capture probe (separate invocations)

Three probes per case/boundary; each is a **destructive no-PDF diagnostic
exit** (status 0, no PDF, partial aux/log) and is excluded from E1.  The
probe consumes `Vm.state`, captures `FormatState`, encodes, decodes and
restores; it does not continue and is not a whole-VM snapshot.

| case | boundary | capture | encode | decode | restore | path sum | size MiB | RSS before→after (MiB) | HWM (MiB) | nodes used/slots | PDF pages/fonts |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| hello | end preamble | 5.35 | 5.00 | 8.59 | 4.09 | 23.04 | 7.72 | 36.4→50.6 | 50.6 | 5/10 | 0/0 |
| hello | first shipout | 5.58 | 4.95 | 8.64 | 4.48 | 23.73 | 7.72 | 36.8→53.3 | 53.3 | 45/87 | 1/1 |
| gx | end preamble | 7.29 | 7.22 | 13.24 | 5.28 | 33.08 | 9.95 | 37.0→62.4 | 62.4 | 28/30 | 0/0 |
| gx | first shipout | 7.12 | 7.19 | 13.69 | 5.55 | 33.63 | 9.97 | 37.7→64.7 | 64.7 | 576/863 | 1/2 |
| 2611.14493 | end preamble | 8.73 | 9.06 | 17.15 | 5.45 | 40.20 | 13.27 | 39.7→78.6 | 78.6 | 11/19 | 0/0 |
| 2611.14493 | first shipout | 9.15 | 9.64 | 17.84 | 6.22 | 42.92 | 13.75 | 45.0→86.8 | 86.8 | 13,705/20,206 | 1/10 |
| 2611.14140 | end preamble | 8.20 | 8.48 | 15.55 | 5.17 | 37.47 | 12.29 | 37.4→73.2 | 73.2 | 524/525 | 0/0 |
| 2611.14140 | first shipout | 8.38 | 8.74 | 15.60 | 5.33 | 38.13 | 12.38 | 41.1→77.3 | 77.3 | 4,416/6,621 | 1/11 |

- Capture alone is 5.3–9.2 ms; the full encode/decode/restore path is
  23.0–42.9 ms.  The prior “≤5 ms capture, 5–10 MB” hypothesis is not met by
  this DTO path; capture is at the boundary on tiny hello and above it on real
  papers.
- Serialized size is 7.7–13.8 MiB, comparable to the 11.3 MiB format.  RSS
  immediately before the probe is 36.4–45.0 MiB; after decode+restore it is
  50.6–86.8 MiB, a 14–42 MiB marginal footprint.  A naive page-per-snapshot
  policy would need 30 × 8–14 MiB just for serialized bytes, before sharing;
  this is not a viable memory plan as-is.
- At first shipout the DTO grows only 0.006–0.50 MiB over end-preamble
  (the largest: 14493 +0.50 MiB).  Runtime PDF object bodies at that boundary
  are only 0.3–18.4 KiB, and PDF pages/fonts are 1/1–11.  The expensive PDF
  page/font state is therefore *outside* the measured DTO, not captured and
  made small.
- Snapshot bytes were deterministic per case/boundary (one SHA-256 per
  boundary across 3 runs); sizes and digests are in
  `evidence/raw/e2-samples.json`.  No full capsule is persisted, only
  size/digest and raw probe records.

### Complete-runtime ownership gap

The probe is a `State`→`FormatState` DTO round-trip, not `Vm`:

- `State` has no `Clone`, and `FormatState` is a serde-serializable private
  DTO without `Clone` either.  Capture consumes `State`; restore returns a new
  `State`.  The measured path is therefore serialization+restore, not a clone.
- `FormatState` explicitly drops `pdf_image_data` (runtime image bytes) and
  `pdf_imports` (`lopdf` documents) (`snapshot.rs:266–267`).  It captures only
  the persistent `PdfObjectTable`, not `ObjectStore` runtime bodies,
  used/scheduled flags, destination names, object-stream buffers or write log
  (`pdf/object.rs:341–359`).
- `PdfDocument` (pages, fonts, font index, output name/config), `FontCache`
  (`Rc<FontFace>`), Host terminal/log/output buffers and open files, kpse
  `OnceLock`, handlers, the runtime PDF stores (`pdf_font_attrs`,
  `font_codes`, `font_expand`, `pdf_vf`, `pdf_color`, `pdf_regex`,
  `pdf_graphics`, `pdf_marks`, `pdf_meta`, pending objects), the
  raw-input/loaded-input observation ledgers, and checkpoint thread-locals are
  all outside the measured object (`lib.rs:636`, `pdf/mod.rs:268–281`,
  `pdf/font.rs:526–546`, `host.rs:90–123/696`, `checkpoint.rs:1536/2049`).
- Therefore no complete whole-VM snapshot number is produced.  A mechanical
  `Clone` would cover fields, not prove semantic independence: Rc sharing,
  OS handles/offsets, thread-local guards, resolver/time/random observations
  and output ownership still need explicit treatment.  Fork-vs-copy remains
  unresolved: no fork/COW experiment was built, and no mechanism here is
  comparable to fork.  No unsafe/libc/dependency prototype was attempted.

## Decision: preamble-only or page snapshots?

**Preamble-only reuse does not plausibly give the first useful milestone for
ambitious mid-document editing.**  It removes 25–44 % of real-paper document
work (93–526 ms), but leaves 211–1577 ms of body+shipout+finish, and showing
page k still replays all earlier body pages.  It is useful for small or
one-page documents, first-page edits and multi-pass builds, and it is a
prerequisite for a session; it is not sufficient for the product target.

**Page snapshots look necessary for that milestone, but not in the current DTO
form.**  The measured DTO path is already 23–43 ms and 8–14 MiB serialized,
with a 14–42 MiB decode/restore footprint, and it omits the actual PDF/Host
runtime.  A page snapshot product needs structural sharing / copy-on-write and
a complete owner model; otherwise its restore cost and memory will erase the
benefit of skipping the preamble.

## One concrete next engineering slice and its gate

**Slice: persistent session baseline + transactional Host.**  One long-lived
process loads the format once; each compile starts from a fresh in-memory
state; all output streams (log, aux/out/toc/…, PDF attempt) are
attempt-local in-memory buffers with explicit commit/discard; input reads and
negative lookups are journaled from the start.  This is the prerequisite for
both ordinary multi-pass reuse and any later whole-VM/page snapshot, and it
avoids paying the measured 41–48 ms fixed cost on every run.

Acceptance gate for this slice:

1. Same six fixed cases and schedules; three sequential compiles in one
   session.  Every run's PDF and all aux-suffix bytes must equal the frozen
   ordinary same-schedule single-process outputs; no new `!` log line; log
   equality reported.  No output from run i may appear in run j.
2. A deliberately failed run (missing input or TeX error) followed by a clean
   run must produce the clean run's exact outputs; failed attempt's partial
   PDF/aux/log are discarded, not committed.
3. Measure actual per-run wall in the session against the frozen fresh-process
   medians.  Report the distribution; do not subtract old startup numbers or
   claim 20–40 ms.  The mechanism-level target is that the 41–48 ms fixed cost
   is paid once per session, not once per compile.
4. Only after that passes, measure a **complete** whole-`Vm` capture/restore
   at end-preamble and one representative page boundary, with an explicit
   omitted-owner inventory and exact unchanged-source continuation.  If the
   complete restore is not clearly cheaper than the DTO path (decision
   threshold: capture+restore ≤10 ms and marginal memory ≤~20 MiB with
   sharing), page snapshots are not ready for product work; invest in
   persistent maps/chunked COW first.  Any mismatch in unchanged
   continuation is a missing observation class, not a reason to normalize
   state.

## Limits and non-claims

- Six cases, three exploratory runs each, one machine/CPU, warm cache.  This
  is not a corpus-wide distribution, a benchmark exit, or a universal speed
  claim.  Raw medians/ranges and every outlier are retained.
- The 14514 schedule uses retained generated warm inputs and is explicitly a
  one-pass schedule correction, not pristine no-aux acceptance.
- The end-of-preamble marker depends on the standard main-aux read and the
  main-file return; its line locations and uncertainty are documented.  It is
  not first-page time.
- E2 is a lower bound on a DTO path, not a whole-VM snapshot, not a clone,
  not a fork comparison, and not a completeness proof.  The destructive probe
  writes no PDF and does not resume.
- Observer overhead is measurable: diag-on minus diag-off is +0.06 ms
  (0.09 %) on hello and +2.86 ms (0.81 %) on the 27-page 02010 control; the
  per-shipout RSS reads and file records cause it.  Phase shares are not
  adjusted for this, and the effect is below the architectural contrasts.
- No source/capsule approval, corpus promotion, performance exit, PR or
  format change.  Current scope remains 106 verified full passes + accepted
  14505 FAIL / 08149 NO VERDICT, font-six-only deferral unchanged.  V12 stays
  parked/unmerged/unreviewed; no V13 was created.

## Retention and reproduction

- `instrumentation/instrumentation.patch` (SHA-256
  `8ac5b0efbe6459c8109391390a5ad4cd51594d1d941330acb8a7d8ac812313ea`) and
  `instrumentation/diag.rs` (`f3ba6180…`) contain the complete observer.
  `commands.sh` rebuilds it in the canonical target, runs the fixed campaign
  and restores all engine source.  The patch applies cleanly to the clean
  base and the protected tree/manager/PLAN diffs are empty.
- Raw fixed-sample records: `evidence/raw/e1-samples.json` (42 samples),
  `e2-samples.json` (24 probes), `seeds.json`, `campaign-meta.json`,
  `summary.json`, `per-page.csv`, 42 `diag.tsv` files, `validation.txt`, and
  `artifacts/outputs.tsv` (PDF/aux/log hashes and sizes).
- Net new cache space 62 MiB (runs/seeds/probes) and 1.2 MiB retained docs;
  free space was 2.17 GiB before the build/campaign and 2.08 GiB after.  No
  retained target/source/history/format/reference artifact was deleted.
