# Complete typed in-memory capture and independent branch continuation — research

Date: 2026-11-15/16 UTC. Status: **temporary research instrumentation; docs-only
handoff**. No production or test source is retained from this work. The source
is byte-identical to the prepared base, and the complete patch is retained in
`instrumentation/`. This is not a self-GO, a public API, an edit-reuse result,
or a general latency claim.

## Bottom line

The actual typed `Vm`/`State`/session `Host`/`AttemptHost`/`FileLayer` was
deep-copied at two stable interpreter boundaries without serialization. On the
three predeclared documents:

- capture: **2.94–5.49 ms** median;
- independent instantiate (deep copy from the retained snapshot into a runnable
  branch): **2.44–4.18 ms** median;
- capture + instantiate: **5.37–9.68 ms** median (worst retained sample
  9.73 ms);
- marginal process RSS per extra retained snapshot: **10.0–15.9 MiB**
  (five-run medians);
- **30/30** measured baseline/branch A/branch B rows exact for the complete
  PDF, log, every named output and the captured terminal bytes, with the
  snapshot fingerprint unchanged after branch execution and a deliberate
  mutation;
- **6/6** additional branches committed byte-exactly; prior durable pass-1
  aux/out artifacts were unchanged while all attempts were uncommitted.

For one retained checkpoint, direct complete copying is viable on these cases
at the stated investigative thresholds. It is **not** a viable page-per-snapshot
memory policy by itself: eight retained snapshots measured 125.7–183.2 MiB of
process RSS, and a naive 27-page policy at the worst measured marginal
(15.9 MiB/page) would be about 430 MiB before allocator overhead. The first
structural-sharing investment, if page snapshots are pursued, should target the
copy-heavy `eqtb`/token tables, source `files`, font cache/faces and node arena;
`TokenList`, `FontFace` and `ParsedVf` are already immutable `Rc` handles.

## Provenance

| Item | Value |
|---|---|
| Actual start / measurement window | 2026-11-15T20:06Z / 20:23–20:55Z |
| Paid hard stop | 2026-11-16T00:55:00Z |
| Prepared base | `2d963c84` (reviewed trial merge/session foundation `fcf93315`, reviewed code `d77e7e11`) |
| Feature branch | `t3/measure-complete-state-capture` |
| Format | `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Build | release only, canonical serial target `/var/tmp/hyperref-canonical-role-2026-11-15/target`, `CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp` |
| CPU / environment | CPU 3 (`taskset -c 3`), `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, fixed session clock |
| Prior preserved helpers | `/var/tmp/lrs-session-r1-r5-2026-11-15/helpers/…`; ordinary release `…/lrs-vm-release` SHA-256 `ba99a5d5…`; final unit helper SHA-256 `58be5a95…`; not overwritten |

No manager/PLAN edit, PR, new worktree, main/trial/sibling push, format build,
corpus/reference campaign, child agent, GPT/Arena/Fable call or production
source change was made.

## Question and boundaries

Question: what do a **complete typed in-memory capture** and independently
mutable restore/branch continuations cost at (a) the end of the preamble and
(b) a safe boundary after the first shipout returns?

Boundaries are top-of-`main_control_loop` points, after the loop's
`reswitch`/`get_x_token` step and before dispatch. No dispatcher, page-builder
or shipout Rust frame is suspended. The snapshot therefore includes the
already-fetched `cur_tok`/`cur_cmd`/`cur_chr`/`cur_cs`; a branch resumes by
dispatching that pending token. This detail was found by a failed first
attempt: without setting the resume `reswitch` flag, the branch fetched a
second token and produced a smaller font subset (35,527 vs 35,705 bytes).
After preserving the pending token, outputs became exact.

Definitions:

- **end-preamble**: current input is the top-level main source file (`File(0)`),
  the main `<job>.aux` is at EOF, and no page has shipped. This matches the
  reviewed E1 marker's intent. The plain case seeds an empty main aux so the
  genuine begin-document aux read happens; hyperref and 02010 use nonempty
  pass-1/warm aux.
- **after-first-shipout**: the first loop-top after `total_pages >= 1`.
  `total_pages` was 1 at capture in all measured rows; old page/object state
  is in the snapshot.

The run is **unchanged-source continuation only**. No edit, dependency
invalidation, suffix reuse or page-reuse claim is made.

## Predeclared sequence

1. `plain-article`: local two-page article, empty seeded aux, no cross-reference
   advancement. Exercises a basic document and a real first-page boundary.
2. `hyperref-second-pass`: genuine V11 fixture pass 1 (`article-original.tex`,
   job `article`) committed with nonempty 827-byte aux and 517-byte out, then
   pass 2 (`article-edited.tex`, same job) reading the exact pass-1 aux/out.
   This exercises the two-output runtime and real PDF outlines/annotations.
3. `arxiv-2401.02010`: retained prepared source plus retained warm-aux seed,
   job `main`, 27 pages, real math/font state. Its final PDF SHA-256
   `f929b9a3f7d1a75a9ad36977a8d9bcb733802f012825cc66fa5d2ce0a1113139` and
   389,815-byte size equal the retained E1 candidate output.

No document was substituted after seeing a result.

## Method: actual typed owners, not a DTO

The temporary test-only module `deepsnap.rs` destructs the actual `Vm` and
`State` exhaustively (no `..`) and reconstructs every field. Adding a field is
a compile error until it receives an ownership decision. It does not serialize
a `FormatState`, does not reuse the old capsule path and does not default an
omitted store.

Ownership decisions and the full owner map are in
[`OWNER-MAP.md`](OWNER-MAP.md). Key points:

- `TokenList` is `Rc<[Token]>` and immutable; cloning the handle preserves the
  source alias relation without shared mutation.
- `CharInfoStore` is `Rc<RefCell<Vec<CharInfo>>>` and mutable. The capture
  deep-copies each distinct store and re-shares it for source `char_base`
  aliases, preserving auto-expanded-font identity.
- `FontFace`, `ParsedVf` and packet byte slices are immutable `Rc` payloads.
- `Arc<Kpse>` is shared: it is the captured config/`ls-R` baseline plus
  `Mutex` memo caches, with no TeX-visible mutable state or output. The capture
  does not clear the caches.
- The session `Host` clone **refuses** native `log_file`/`open_out`/`open_in`
  handles, `created_out_files`, or a `Forward` terminal policy. The supported
  session profile has none (all attempts in this campaign cloned successfully).
- The `FileLayer` is cloned in full: overlay entries, journal, logical mtime,
  log buffer, PDF bytes, source/input cursors and open output handles with
  positions and buffers.
- OS/process-global `PROGRAM_NAME`/`KPSE` `OnceLock`s are not consulted in
  session mode; checkpoint lookup guards are not installed. These are not
  captured and are not claimed isolated.

Each measured attempt ran to completion in the original VM; the boundary
capture was a non-destructive deep copy. A baseline branch was then made by
deep-copying the retained snapshot, and a second independent branch after a
deliberate mutation of a third deep copy. All attempts were left uncommitted so
the on-disk boundary inputs stayed identical. One additional trial committed a
cloned branch layer and compared the published bytes.

## Exactness evidence

`evidence/timing.tsv` has all 30 measured rows (3 cases × 2 boundaries × 5
reps after two warmups). Every row has `exact_a=true`, `exact_b=true` and
`fingerprint_stable=true`. The comparison is over every dirty attempt output
(log, PDF, aux/out/toc/etc.), not just a PDF hash. Branch terminal bytes were
also asserted equal and are included in the captured `AttemptHost`.

| case | boundary | artifacts | bundle digest (baseline = A = B) | final PDF summary |
|---|---|---|---:|---|
| plain | end-preamble | 3 | `5d720914052e44a5…` | 2 pages, no outlines/annots |
| plain | after-first-shipout | 3 | `5d720914052e44a5…` | 2 pages, no outlines/annots |
| hyperref | end-preamble | 4 | `54d347235a0e51b1…` | 1 page, 1 outline, 3 annots |
| hyperref | after-first-shipout | 4 | `b39f1846c80c48f9…` | 1 page, 1 outline, 4 annots |
| 02010 | end-preamble | 3 | `c59721b69c624b21…` | 27 pages |
| 02010 | after-first-shipout | 3 | `c59721b69c624b21…` | 27 pages |

The hyperref end-preamble vs after-first-shipout bundles differ because page 1
has already shipped and the PDF contains one more annotation. Each boundary's
baseline and both branches are identical. Raw entries and commit evidence are
in `evidence/timing.tsv`, `evidence/commit.tsv` and
`evidence/pdf-hashes.tsv`.

`evidence/commit.tsv`: 6/6 commit trials report `prior_unchanged=true` and
`published_exact=true`. The committed PDF/log sizes are in the file; the
published artifact bytes equal the uncommitted baseline. For hyperref the
committed PDF is 50,513 B at end-preamble and 49,975 B after first shipout;
both have one outline root and real annotations. 02010 publishes the exact
retained PDF hash above at both boundaries.

Boundary prefix examples from `evidence/timing.tsv` (one row each):

| case/boundary | captured log prefix | open handles at capture | pages / object slots | terminal prefix |
|---|---:|---|---:|---:|
| plain end | 1,794 B | aux `pos 0`, buffer 8 B | 0 / 0 | 472 B |
| plain after first | 1,868 B | aux `pos 0`, buffer 99 B | 1 / 8 | 544 B |
| hyperref end | 7,518 B | aux buffer 138 B; out buffer 0 B | 0 / 11 | 2,231 B |
| hyperref after first | 7,813 B | aux buffer 803 B; out buffer 517 B | 1 / 32 | 2,231 B |
| 02010 end | 14,695 B | aux buffer 8 B; 8,192 B log already flushed | 0 / 0 | 5,615 B |
| 02010 after first | 14,767 B | aux buffer 231 B; 8,192 B log flushed | 1 / 18 | 5,615 B |

This is the focused output-offset/prefix control: the branch writes into the
same partially filled buffers and produces byte-identical final artifacts.

## Cost measurements

Release-only, two warmups + five measured rows per case/boundary, raw values
retained. Capture is live VM → retained snapshot; instantiate is retained
snapshot → independent branch; continuation is boundary → finished attempt.

| case | boundary | capture ms | instantiate ms | capture+instantiate ms | range | continuation ms |
|---|---|---:|---:|---:|---:|---:|
| plain | end-preamble | 2.94 | 2.44 | 5.37 | 5.29–7.67 | 8.62 |
| plain | after-first-shipout | 3.63 | 2.90 | 6.57 | 6.38–6.66 | 3.40 |
| hyperref | end-preamble | 4.24 | 3.43 | 7.66 | 7.47–7.89 | 11.88 |
| hyperref | after-first-shipout | 5.10 | 3.97 | 9.09 | 8.97–9.24 | 3.28 |
| 02010 | end-preamble | 4.35 | 3.44 | 7.79 | 7.64–7.88 | 226.52 |
| 02010 | after-first-shipout | 5.49 | 4.18 | 9.68 | 9.61–9.73 | 209.66 |

The investigative threshold was capture + independent restore ≤ 10 ms. All
medians and all retained samples in this final campaign are below 10 ms; the
02010 after-first-shipout row is marginal (9.61–9.73 ms). An earlier
memory-probe capture-only sample for that row was 10.98 ms under host load, so
crossing is possible; this is evidence for considering sharing, not for
loosening exactness. Continuation is reported separately and is not part of
capture/restore.

### Memory definition and results

Memory is process `VmRSS` from `/proc/self/status`, read after the baseline
attempt was dropped and with one snapshot retained, then after retaining
1,2,3,4,5,8 deep copies. “Marginal/extra” is `(RSS_8 − RSS_1)/7`; it includes
allocator retention, not only live object bytes. Five fresh-process runs per
case/boundary (`evidence/memory.tsv`).

| case | boundary | RSS with 1 snapshot | RSS with 8 | marginal/extra | first extra clone ms | sustained clone ms |
|---|---|---:|---:|---:|---:|---:|
| plain | end-preamble | 55.8 MiB | 125.7 MiB | 10.0 MiB | 2.30 | 5.07 |
| plain | after-first-shipout | 58.0 MiB | 142.5 MiB | 12.1 MiB | 2.80 | 6.20 |
| hyperref | end-preamble | 62.5 MiB | 151.0 MiB | 12.6 MiB | 3.36 | 7.02 |
| hyperref | after-first-shipout | 65.0 MiB | 169.8 MiB | 15.0 MiB | 3.99 | 8.27 |
| 02010 | end-preamble | 69.1 MiB | 152.3 MiB | 11.9 MiB | 3.80 | 7.12 |
| 02010 | after-first-shipout | 72.0 MiB | 183.2 MiB | 15.9 MiB | 4.22 | 8.82 |

The per-snapshot marginal is below the ~20 MiB investigative threshold in all
rows. The first extra clone reuses allocator pages freed by dropping the
baseline, so its RSS delta is smaller than the sustained cost; the clone time
column is the direct first-copy cost. Eight retained snapshots already cost
126–183 MiB. A 27-page one-snapshot-per-page policy at the worst measured
15.9 MiB/page would be about 430 MiB, so the threshold pass does not justify a
page-per-snapshot product design.

### Owner copy costs

A diagnostic clone-and-drop sample of each owner group after the first shipout
(2 warmups + 5 measured; medians; `evidence/owner-costs.tsv`). This is copy
time, not byte attribution. “TOTAL” is the complete `deep_clone_vm`.

| owner group | hyperref ms | 02010 ms |
|---|---:|---:|
| TOTAL | 3.876 | 4.103 |
| `eqtb` (names, meanings, save stack, registers, token `Rc`s) | 2.071 | 2.025 |
| source `files` | 0.631 | 0.612 |
| `pdf_font_cache` (map/faces/descriptors) | 0.523 | 0.523 |
| `hyph` | 0.278 | 0.336 |
| `font_param_tables` | 0.187 | 0.194 |
| `nodes` | 0.028 | 0.198 |
| `fonts` with `CharInfoStore` alias map | 0.042 | 0.110 |
| `host_layer` | 0.026 | 0.032 |
| `pdf_doc` / `pdf_objects` / runtime stores | ≤0.004 | ≤0.008 |
| `pdf_images`, `pdf_imports`, raw ledgers | empty in these cases | empty in these cases |

These timings are substantially below the full capture time because the full
copy also touches the remaining fields and allocator state. They rank copy
work, not bytes; a byte-attributed COW design needs a separate heap-accounting
experiment.

## What is actually complete, and what is not

**Complete for this supported research profile** (fixed clock, batch/closed
stdin, captured terminal, session `FileLayer`, uncommitted attempts): every
field reachable from `Vm`, `State`, `Host`, `AttemptHost` and `FileLayer` has a
typed ownership decision, and the 30-row exactness campaign plus 6 commit
trials exercises the real object/page/font/runtime graph. Auto-expanded font
`char_base` identity is preserved by the alias-aware font clone. The snapshot
retains the pending fetched token and all input/output cursors.

**Refused or outside the proof**:

- `Host` native `log_file`, `open_out`, `open_in`, `created_out_files` and a
  `Forward` terminal policy are refused by `clone_session_host`; the supported
  session path has none, and the refusal is not converted to a silent drop.
- Live-clock `\pdfelapsedtime`: the clock fields and pdf timer state are
  captured, but a live host's later “now” observation is inherently not frozen.
  Exactness is claimed only for the fixed-clock profile used here.
- Process-global `TZ`/localtime, `PROGRAM_NAME` and the native kpse `OnceLock`
  are not captured; session mode uses the captured environment/resolver.
- Checkpoint thread-local lookup guards are not installed in session mode and
  are not captured; no checkpoint resume path was used.
- Runtime image bytes, nonempty `pdf_imports` `lopdf` documents, VF/font-code/
  expand stores and raw-observation ledgers are **cloned by the typed module**
  but were empty in these three predeclared documents. Their nonempty
  semantics are not exercised by this campaign.
- No crash/publish atomicity, fsync, arbitrary external observer, hardlink
  identity or public API claim.
- No full suite, 108/reference, format-build, corpus, edit-differential or
  timing campaign beyond these fixed rows.

A partial owner or a default-restored store was not labeled complete. The
remaining concrete coverage gap is a real predeclared run with nonempty
image/import/VF state (and a live-clock row if that profile is required).

## Ranked next step from the facts

1. **Keep direct complete copying as the research baseline for one checkpoint.**
   It passes the capture+restore threshold and the per-snapshot memory
   threshold on these cases, and independent branches are exact. Validate it
   next on a predeclared document with an actual image and/or imported PDF, and
   on an edited-prefix continuation (still without claiming reuse), retaining
   the same owner-map/exactness gates.
2. **Do not turn it into page-per-snapshot yet.** First add per-owner heap
   accounting and a structural-sharing prototype for the copy-heavy mutable
   owners: `eqtb` token/name/meaning tables, source `files`, font cache/faces,
   `hyph`, `font_param_tables` and the node arena. Immutable `Rc` sharing for
   `TokenList`/`FontFace`/`ParsedVf` is already present; `CharInfoStore` needs
   its alias-aware treatment retained. This is the smallest next structural
   experiment because the ownership map and exactness harness already exist.
3. **Fork remains a source-backed alternative, not the next spend.** Complete
   copying and independent-branch facts now exist; a fork/COW decision should
   be made only after the broader exactness sample and the sharing prototype.
   No daemon/editor API or publication mechanism should be built from this
   slice.

## Limits and non-claims

Three documents on one machine, warm cache, one release build, fixed clock,
uncommitted baselines, one terminal policy and one resolver baseline. Raw
timings vary with host load; the earlier 10.98 ms capture-only sample is
retained as evidence of that. The measurement is not a corpus distribution,
not a product-latency distribution, not a speed exit and not an edit-reuse or
dependency-invalidation result. The 10 ms/20 MiB numbers are investigative
thresholds, not permission to discard state. No self-GO.

## Reproduction and retention

- Complete temporary patch: `instrumentation/instrumentation.patch`
  (SHA-256 `f82d0b4c…`), including all temporary `Clone` derives, the test-only
  hook, `deepsnap.rs`, and `deepsnap_tests.rs`.
- Full modules are copied alongside the patch for review; the patch is the
  authoritative representation.
- `commands.sh` applies the patch to the clean base, builds the release libtest
  once in the canonical target, runs the fixed timing/memory/owner campaigns,
  and restores the source. `analyze.py` reproduces the summary tables from the
  raw TSVs.
- `evidence/` holds the raw timing rows (30 measured + warmups excluded),
  five-process memory records, owner-cost rows, commit evidence, PDF hashes and
  campaign metadata. `memory.raw.tsv` is the exact append stream; `memory.tsv`
  is the same 540 rows with repeated per-process headers removed. Raw values
  are not post-filtered or discarded; column definitions are in
  `evidence/README.md`.
- Source was restored after the campaign; the protected `crates scripts bench
  Cargo.toml Cargo.lock vendor .cargo` diff is empty and `git apply --check` of
  the retained patch passes. No retained target/binary/format/evidence was
  deleted.
