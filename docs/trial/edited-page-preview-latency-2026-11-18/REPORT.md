# Edit-to-decoded-bitmap latency research — actual 2026-11-18

Status: **PASS for this bounded temporary `cfg(test)` measurement**. This is
not a source GO, a preview API/UI, a visibility/cancellation claim, or an
authorization for the next stage. Production source/config was restored
EXACTLY to the accepted tree (protected diff vs
`41cc4554d22dbd793dc1fecab4f939ceb37da9df` EMPTY, restore trap fired
11:26:47Z) before this docs-only commit.

Actual start `2026-11-18T10:56:31Z`. Development shakedown (dev-profile
compile checks + four dev runs) `11:13–11:23Z`. Release build
`11:24–11:26Z` (2m 37s); frozen helper pinned `11:26:41Z`; all four release
executions `11:26:41–11:26:47Z`; report-generation label `~11:35Z` was an approximate editorial label,
not an observed timestamp (the candidate commit is 11:31:16Z). Budget 70–90 min, cap
100, absolute STOP `12:40Z`.

## What was executed

One frozen actual RELEASE libtest helper, built on the sole canonical target
(`CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`), executed serially pinned to
CPU3 (`taskset -c 3`, one `--exact` test per invocation), from the current
tree pinned by patch hash:

- helper `commands/frozen/lrs_vm-preview-latency-release`, 10,911,560 bytes,
  sha256 `33c77c7a459a79eba8833e2798db132060807eebfb4441db449b67ae25a6d49d`,
  frozen BEFORE execution with a 544-name `--list` including the four
  research tests (`commands/frozen/test-list.txt`; 540 base + 4 new)
- built tree identity: LOCAL base `dca28c10d992cf02b4fb1dd7e8f215049250da93`
  (protected diff to accepted `41cc4554` EMPTY at the recorded precheck)
  PLUS temporary patch `commands/temporary-cfgtest.patch` sha256
  `0248daba1856083ea13e6b33dccc578aa39b85d30ced664b3a9fed7c68665ba4`
  (111,330 bytes; 4 files, all `#[cfg(test)]`; per-file hashes in
  `commands/worktree-patched-file-sha256.txt`). The accepted HEAD itself was
  never labeled as the built tree.
- full suite NOT run: four separate exact invocations each executed one test
  with 543 filtered out; the 540 base tests were not executed; accepted
  834/0/66/schema 33 NOT rerun.

## Primary row — continuous edit-to-decoded-bitmap wall

Fixture: the proved normal three-page `article` (same source as the accepted
edited-preview packet), REAL warm aux byte-stable under two declared
ordinary passes (373 bytes, sha `a01076693f4c1baade7bca37f872169f7d94d0d156e5ef118ce4eeb4655fff0a`,
equal to the accepted packet's warm aux), fixed clock `946684800s/0us`,
captured terminal, closed stdin, FieldSensitive observation + continuity
enabled throughout. Original marker plus NINE distinct pre-declared page-2
markers `EDITED1..EDITED9` (declared in `primary/PREDECLARED.txt` before
execution; page three stays the unread suffix).

One immutable EndPreamble `C` (fingerprint `fe3d1df92895c54f`, the same
value as the accepted packet's C), ordinary P0 publication (head 0→1), then
nine same-directory edits. Per edit: the wall starts immediately before
writing the new disk main and ends when the 150 dpi RGBA bitmap of the newly
shipped edited page 2 is decoded in the test process. Inside the wall, in
order: main write, explicit source request, unchanged full
`admit_main_suffix_edit` from `C`, `instantiate_edited`, continuation to
actual shipped page 2, EXISTING `snapshot_staged_replacement` (its
source/closure/line-bank validation AND its clone), ONE additional
exhaustive `deep_clone_vm`, the existing one-page finalizer with create-new
external PDF IO including `sync_all`, `pdftoppm -png -r 150 -f 1 -l 1
-singlefile` launch/render/output, and PNG load + parse + full sample decode
(the engine's own `parse_image`/`decode_png`) + RGBA conversion. Edits 1–2
are warmups; edits 3–9 are the measured n=7. All nine samples retained; no
discard, retry or threshold rescue. Live generation stayed 0; head advanced
1→10; request epoch 2→10, each edit admitted against the then-current head.

**Measured continuous wall (n=7, edits 3–9, release, CPU3, warm cache):**

| statistic | ms |
|---|---:|
| min | 125.146 |
| **median** | **131.439** |
| mean | 129.078 |
| max | 132.574 |

Nested phase medians (ms) and reconciliation: write 0.035, request 0.003,
admission 1.030, instantiate 2.952, continue-to-page2 8.360, staged capture
(validation+clone) 3.541, extra clone 2.882, export PDF (finalizer+IO+sync)
4.939, render (pdftoppm) 85.859, decode (PNG→RGBA) 22.078. Per-row phase
sums reconcile to the wall within 30–51 ns (`primary/rows.tsv`). The two post-instantiation copy-bearing operations are reported separately.
Their combined per-row median is 6.420753 ms, including staged-capture validation
as well as its internal clone and the extra export clone. This does not isolate
copy cost or a copy-elimination saving. Instantiation also clones the VM.

After each wall the SAME edited owner continued and committed with unchanged
guards/receipt/seal (seal binds each edit's own branch token, head k→k+1,
epoch k+1, generation 0). **Tail durations recorded separately, NOT summed
with the preview wall:** tail continue median 3.360 ms, tail commit median
4.620 ms.

Per edit (outside the wall): the prepass filesystem was copied to an
independent oracle BEFORE the wall; after timing ONLY the actually admitted
main bytes went into those old prepass inputs; the ordinary clean oracle run
passed exact full published output union/durable bytes/terminal/status
(`assert_same_pass`), PDF bytes equal, published name union equal with no
preview path entering publication, aux byte-equal to the warm aux through
every publication, decoded preview pixels byte-equal to the corresponding
clean page 2 at 150 dpi (`1241×1754`, exact RGBA equality), and `pdftotext`
confirmed the actual edited marker on the preview while page-three text is
absent. `C` and each staged snapshot stayed immutable (fingerprints and
`PreviewFacts` re-checked after every round; the per-edit staged fingerprint
is `54b94f2ead2e4018` for all nine, while each preview PDF sha differs per
marker — see `primary/primary-facts.txt`).

This is bitmap-ready diagnostic latency in the research process, NOT UI
display latency, and NOT a pdfTeX or threshold comparison. One declared
renderer/version/flags (`/usr/bin/pdftoppm` 25.03.0, `-png -r 150`) was used
throughout; 300 dpi was not re-run (already proved in the accepted packet).

## Untimed controls (already-proved path)

`control/determinism-facts.txt`: two fresh-clone exports from one validated
staged capture are byte-identical (57,152 bytes, sha
`08b23cc8fc57d4809c1c8969e4da4052325b297925f9a4e76002e98d3eec067b` — the
accepted packet's preview bytes), the same edited owner commits exactly
against its prepass oracle (PDF `1a1af553…` on both sides), seal binds the
owner's branch token, live generation 0.

`stale/control-facts.txt`: a newer same-byte explicit request (epoch 3)
makes the old owner's commit refuse
`CommitError::ContinuityNotReady { reason: "stale source request (latest
epoch 3, ticket 2)" }` before durable effects; run-directory inventory
(length/mtime/inode/nlink/sha) identical before/after refusal. No UI
stale-display, renderer-cancel or display-ticket claim; the static preview
file simply remains on disk.

## 02010 page-25 / late-edit feasibility probe — SUPPORTED, untimed

Declared before execution in `probe/PROBE-PREDECLARED.txt`: fixture
`/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate`
(warm aux sha `d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca`),
checkpoint `AfterShippedPages(25)`, the known unread late edit
(`\par Edited suffix after the captured warm-aux first page.\par` before the
final `\end{document}`), and the actual physical page carrying the edited
marker **27**, established BEFORE the probe by inspecting the retained
late-edit PDFs from the 2026-11-16 page-probe campaign
(`/var/tmp/lrs-page-probe-2026-11-16/primary-uninstrumented/artifacts/02010-warmaux-page25/{branch-sample,expected-inmemory}/main.pdf`
— marker present on page 27, absent on pages 1–26 of both).

Result (`probe/PROBE-RESULT.txt`): **status=SUPPORTED**. P0 published
normally (head 1, aux byte-stable); the late edit admitted from the
page-25 checkpoint (epoch 2), the same edited owner paused at ACTUAL page
27, and the EXISTING checked `snapshot_staged_replacement` PASSED there —
no source-EOF/read-ahead/profile refusal occurred. One exhaustive export
clone produced the one-page preview; its text carries the late-edit marker
(the actual edited page, not an unchanged earlier page); decoded pixels are
byte-equal to the clean oracle's page 27 at 150 dpi (1275×1650); the
continued owner committed exactly against the prepass+admitted-main oracle
(PDF `6692a046…` both sides); aux stayed `d34aa778…`. The honest expectation
in the plan — that staged-reuse admission might be stricter than a future
preview-only clone contract and refuse at the last page — did NOT
materialize for this fixture. This is one untimed correctness probe only;
a real-paper latency campaign is root's next decision, not taken here.

## Failed/development runs (retained, honest)

All harness defects; no engine source, guard, profile, renderer or
acceptance criterion was changed at any point:

- `11:14Z` dev determinism control refused its OUT root: the operator had
  pre-created the directory and the test refuses to reuse existing roots.
- `11:19Z` dev stale/primary invocations failed instantly on missing
  operator-set environment variables (fresh shells), not code.
- `11:20Z` dev primary panicked at the preview text gate: the harness's
  `pdftotext` call omitted the stdout `-` argument (it wrote a stray
  `preview-1.txt` next to the preview PDF inside the dev out root, retained in the failed development roots; the corrected invocation writes
  to stdout in a fresh root, and no repo file was touched). Fixed by
  adding `-`.
- `11:22Z` dev probe panicked writing `PROBE-PREDECLARED.txt` before
  creating the probe root. Fixed by creating the root first.
- Dev transcripts and cargo logs: `dev-runs/`, `commands/cargo-check.log`,
  `commands/cargo-dev-build.log`; raw dev out trees retained under
  `/var/tmp/lrs-preview-latency-2026-11-18-1056/dev-runs/`.

## Storage / process

Root preflight recorded: no active compilers, root 29th inactive-only
cleanup 1,636,180,492 B/878 files, 5,149,356,032 B free at 10:53, script
`/var/tmp/latex-rs-cache-maintenance-2026-11-18-twenty-ninth.json`, 1254
retained executable/format pins unchanged. Child gates rechecked before
every stage: first check 4,893,483,008 B ≥ 4 GiB + 500 MB; release build
gate 4,879,409,152 B ≥ 3 GiB + 500 MB floor 3,745,513,472 B; each run gate
passed ≥ 4.86e9 B; never below the 1.5 GiB hard stop; final free
4,863,483,904 B. Sole canonical
`/var/tmp/hyperref-canonical-role-2026-11-15/target`, serial `-j1`,
`CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`, `taskset -c 3` for every
execution, no competing writer. NO cleanup of anything was performed by the
child (no `.rlib`/`.rmeta`/incremental/cache/evidence deletion). The
ACTUAL restore trap fired after driver EXIT; `commands/restore-trap.log`
records empty status/diff and protected diff 0 bytes.

## Scope / limits

- One machine, one three-page fixture, one edit location, n=7 after two
  warmups, CPU3; absolute times drift with host load; no statistical
  confidence claim. The pdftoppm render (median 85.9 ms, 65% of the wall)
  and the in-process PNG decode (median 22.1 ms) dominate; the engine-side
  admission/instantiate/continue/capture/clone/export block grouped per-row median is 23.713229 ms. Including source write and
  request, the entire pre-render block median is 23.751091 ms.
- No public preview API, editor/UI, daemon, cancellation, display ticket,
  visible-page, copy-elimination, general speed or pdfTeX comparison claim.
  The wall is bitmap-ready in-process diagnostic latency; UI display would
  add transport/rasterization-independent costs not measured here.
- No permanent production/API/CLI/guard/schema/format change retained; the
  temporary patch is `commands/temporary-cfgtest.patch`, all `#[cfg(test)]`.
- No pool/stage promotion, generation advance, `Original` relabel, fake
  SourceOpen, request reseed, budget reset, fixture weakening, marker/page
  shift, guard waiver or renderer quality change. All 9 samples retained.
- Genuine format
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
  (11,326,570 B, sha `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`)
  read-only, never rebuilt. Retained prior helpers unchanged, not executed.
- Accepted engine/crates/native/schema accounting unchanged; no full suite,
  corpus, reference, format or benchmark campaign; no children, reviewers,
  models or Arena; no PR/main/trial/sibling push or history rewrite.
- The probe's SUPPORTED result covers one fixture, one checkpoint, one late
  edit and one page; it is not a general last-page or real-paper guarantee,
  and no real-paper timing campaign was started.

## Root reporting corrections

The independent review is preserved as INDEPENDENT-REVIEW.md. Historical raw rows
and primary/summary.txt are not rewritten: their `sum_minus_wall_ns` and
`phase_sum_minus_wall_ns_per_row_in_rows_tsv` labels mean **wall minus phase sum**,
positive 30–51 ns. Explicitly summing the ten columns reproduces that difference.
SOURCE-PINS.txt's `generated_utc=11:35:00Z` is also an editorial timestamp label,
not an observed generation time. The executable freeze/driver/restore ordering at
11:26:41–47 is independently supported and unaffected. Its “540 others filtered
out” line describes the 540 base names unexecuted overall; each separate exact
invocation actually reports 543 filtered names. Root performed the omitted
origin/local-origin feature-branch pushes before review; the owner had committed
locally only. These documentation corrections do not change any sample or require
a timing rerun. See ROOT-ASSESSMENT.md for scope and the next research decision.
