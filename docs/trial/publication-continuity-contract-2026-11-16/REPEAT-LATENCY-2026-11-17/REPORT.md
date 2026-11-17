# Repeated edited publication latency: research measurement

Actual UTC 2026-11-17 11:14Z start; retained measurement execution finished
11:33Z; packet assembled 11:40Z. Tuesday paid window allowed (outside
weekday 01-04/06-10 UTC). Budget 90 min, cap 120, stage STOP 13:15Z.

Status: COMPLETE. Measurement only. No production source, API, policy or
guard change was made or retained. Protected source diff is empty after the
temporary test driver was removed.

## Accepted input identities (not re-run here)

- Reviewed source c8a03d16 + one comment-only 381fbb53; merged feature
  f1c288fffefa2d010911cd1f64691f746585494f; crates tree
  4dd5a417528d96c410dfa7ac3f30318686feaace.
- Accepted full suite 770 passed / 0 failed / 66 ignored / 25 sections /
  schema33, final Sol HIGH GO on exact source+docs 123b10a5, 98-entry
  acceptance manifest and P243 verified. No owner or review task was open.
- This research did not repeat the full suite, corpus, reference, format or
  scalar implementation work and makes no new agreement about them.

## Question

Using the accepted production APIs exactly as they stand, what is the latency
of successive unread-suffix edits published into one persistent, opt-in
FieldSensitive + continuity tracked `Session`, with one immutable captured
context `C` per row and no production-directory reset between publications?

## Method

Three rows, each one persistent Session and one immutable `C`:

1. `normal-firstpage`: normal two-page article, capture after first shipout,
   real `main.aux` (no `\nofiles`), edit the visible second-page text.
2. `real02010-firstpage`: retained arXiv 2401.02010 warm-aux candidate,
   capture after first shipout, known-unread end insertion/replacement.
3. `real02010-page25`: same real fixture, capture at the positive shipped-page
   target 25 (the accepted later-page/current API), then the same known-unread
   end edit family.

Per row: one original publication (P0), then **nine successive edits in the
same directory**: edits 1-2 warmups, edits 3-9 the seven reported samples.
Each edit:

- writes a distinct visible suffix revision to the production `main.tex`;
- takes an independent ordinary clean oracle in a **separate** directory,
  copied from the actual production prepass with file bytes and mtimes
  preserved, and runs an untracked ordinary `Session` full compile + commit
  there (outside the measured interval; never touches production);
- performs a fresh explicit `request_source_revision`, then current-head
  `admit_main_suffix_edit`, `instantiate_edited`, `try_continue`, and the real
  continuity `commit` in the production directory.

No production directory was reset, cleaned, deleted or output-mtime-rewritten
between publications. No edit was skipped, retried or threshold-rescued.
All nine edits per row are retained in `measurements.tsv`; only edits 3-9 are
summarized.

Each pass was checked for exact equality against its ordinary oracle on:
in-memory PDF/log/all artifacts, terminal bytes, status/pages, and the actual
published bytes. It was also checked that:

- `C` fingerprint, capture id, capture head/epoch and world digest never change;
- publication heads advance 1 -> 10 and request epochs advance 1 -> 10;
- published files stay the same write-through inodes (dev:ino) across all ten
  publications, and the production directory identity is unchanged;
- the real aux bytes are identical across P0 and all nine edits, while every
  edit produces a distinct PDF;
- commit receipts are actual `WriteThrough` receipts for log/output/PDF.

Definitions reported below:

- **primary full edit latency** = `admit + instantiate + continue + commit`
  (the plan's definition). The explicit source request and source write are
  measured separately; `primary_incl_request` and `source_to_commit` are in
  the raw files for an explicitly wider boundary.
- **ordinary clean total** = fresh ordinary `Session` construction + format
  restore/start + full compile + commit, in the same process against the copied
  prepass directory. This is not a fresh CLI measurement; its boundary is
  stated here explicitly.
- one-time Session construction, start/format restore, run-to-boundary,
  `C` capture, original continuation and original publication are reported
  separately and never included in edit latency.
- instrumentation is a temporary `cfg(test)` driver with `Instant` calls
  around API calls only. Taps-on and taps-off runs of the same P0+E1 path
  produced byte-identical artifacts, terminal and published bytes. The full
  driver patch is retained; production source was restored afterwards.

Environment: one host (`philip-lenovo`, i5-1135G7, 8 logical CPUs), pinned to
CPU 3, fixed profile clock 946684800 s, serial one-job execution, no competing
cargo/rustc/pdfTeX process at the retained run start. Genuine format
11326570 B SHA256 a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea,
unchanged. Frozen helper 10067880 B SHA256
667426ba3366c048788ad15a2d9615499393047a5a3276da3c84fe149adef493.

## One-time per-row costs (ms)

| row | Session new | start/format | run to boundary | capture C | original continue | original commit | P0 oracle |
|---|---:|---:|---:|---:|---:|---:|---:|
| normal-firstpage | 27.028 | 17.272 | 18.889 | 4.498 | 2.235 | 3.060 | 75.544 |
| real02010-firstpage | 25.652 | 17.268 | 130.542 | 5.537 | 225.785 | 6.572 | 384.407 |
| real02010-page25 | 22.750 | 17.413 | 293.656 | 6.871 | 30.098 | 6.253 | 379.423 |

These are outside the edit samples. `capture C` is the snapshot deep-clone cost,
reported separately and never counted as edit time.

## Measured edit latencies, n=7 per row (median ms; min/max in summary.csv)

| phase | normal-firstpage | real02010-firstpage | real02010-page25 |
|---|---:|---:|---:|
| source write (separate) | 0.038 | 0.074 | 0.077 |
| explicit request (separate) | 0.0029 | 0.0034 | 0.0029 |
| admission + readset validation | 1.726 | 10.069 | 11.866 |
| instantiate (copy/derive) | 3.020 | 4.837 | 6.605 |
| continue (typeset remainder) | 2.230 | 215.301 | 31.724 |
| commit/publication (outer) | 3.909 | 15.783 | 16.144 |
| **primary total** | **10.892** | **246.124** | **66.283** |
| primary incl. request | 10.895 | 246.128 | 66.286 |
| ordinary clean total | 65.764 | 382.543 | 383.473 |
| ordinary clean / primary (ratio of medians) | 6.04x | 1.55x | 5.78x |
| internal publication timing | 1.693 | 11.970 | 12.403 |
| commit guard remainder | 2.216 | 3.813 | 3.741 |

Fixed repeated-publication overhead (`admit + instantiate + commit`):
8.655 ms normal (79.5% of primary), 30.690 ms real-firstpage (12.5%),
34.615 ms page25 (52.2%). Continuation typesetting is the remaining 20.5%,
87.5% and 47.9% respectively.

## Refusal proof (separate from the three primary sequences)

A separate normal two-page fixture with an external `\input{repeat-seed}` was
published to head 1, then the external source bytes were changed at the same
length while a distinct main edit was prepared. The fresh explicit request
advanced only the request epoch (1 -> 2); admission refused with
`ExternalSourceChanged` (same-length semantic bytes, not a size or mtime
shortcut). Published aux/log/PDF bytes and metadata were unchanged, head
stayed 1, `C` fingerprint stayed identical, and the continuity owner stayed
`Current` (not `Unknown`). No input was reset, no guard was waived, and the
primary sequences had already completed in separate directories.

## Instrumentation neutrality

Same production P0+E1 path, fresh copies, taps on vs taps off: artifact digests,
terminal digests and published bytes were identical; the taps-on hashes also
match the matrix P0/E1 hashes exactly. Record in `neutrality.jsonl`.

## Ranked next bottleneck / experiment (one actionable ranking)

1. **The outer commit call is the largest fixed repeated-publication cost**: 16.14 ms page25, 15.78 ms real-firstpage,
   3.91 ms normal. Of that, the internal layer.commit timer is 12.40 / 11.97 /
   1.69 ms; the remaining ~3.7 / 3.8 / 2.2 ms is wrapper work. The inner
   timer includes EditGuard::revalidate (fresh dependency replay) BEFORE
   preflight, verified-world checks, actual writes and receipt processing.
   It does not isolate own-write or receipt cost. This
   is larger than admission validation (11.87 / 10.07 / 1.73 ms) and
   instantiation copy (6.61 / 4.84 / 3.02 ms) on the two real rows.
   Next experiment: test-only sub-phase instrumentation separating fresh edit-guard
   dependency replay, preflight/current-world checks, planning, writes,
   post-write verification and directory/receipt application on the same
   page25 row. Only after attribution decide whether an output-fact retention
   experiment, readset work or another seam is justified. No selector/pool/COW/fork/daemon/preview/editor
   API or retention implementation is proposed or implemented here.
2. Admission readset validation is the second fixed cost on the real rows
   (11.87 / 10.07 ms); a follow-up could split observation replay, local world
   scan and resolver/env checks before considering any bounded memoization.
3. Instantiation copy is third (6.61 / 4.84 / 3.02 ms), separated from the
   edit total rather than being mistaken for it.
4. Continuation typesetting dominates the first-page real row (215 ms) because
   most of the 27-page document remains; page25 continuation is 31.7 ms. This
   is real typesetting work, not repeated-publication overhead, and is not a
   reason by itself to change admission or publication.

These are three fixed fixtures on one host with n=7 measured samples each and
a warm cache. They do not justify a general performance, speed, editor, corpus,
public API or schema claim, and they are not a current pdfTeX ratio. Matched
pdfTeX was left unmeasured because no existing pinned comparison harness/gate
was used for this run; no old timing was substituted.

The previously accepted real02010 proof covered P0 plus exactly ONE edited
old-C publication against a clean oracle. This run adds eight further
successive real02010 edits per row (E2..E9, both the after-first-shipout and
page-25 captures): each is a new exactness proof, not an assumption that the
old `C` must keep succeeding. All of them did succeed here, with stable aux
bytes; that is a result for these fixtures, not a general real-paper rule.

## Run history and retention

The retained execution is the single run of the frozen helper above. Two
earlier development executions used pre-final control predicates/JSON quoting
(not different timing code) and were not retained; no sample from the retained
execution was dropped, retried or replaced, and edits 1-2 remain visible as
warmups rather than being hidden. All raw samples, pass evidence, artifact
hashes, refusal and neutrality records are listed in the evidence manifest.

## Limits and non-claims

Private opt-in FieldSensitive + continuity research path only. No production
source change, no source GO, no benchmark-timing production change, no full
suite/corpus/reference/format rerun, no pdfTeX ratio, no repeated-real-paper
stability claim beyond the three actually proven sequences, no race/crash/
editor/public-API/schema claim. Proof templates are not product policy or a
future API. Corpus 106 + accepted 14505 bug / 08149 NO VERDICT / font-six-only
deferral and schema33 are unchanged. Root owns final interpretation.

## Evidence map

- `raw.jsonl`: every record (P0, 9 edits/row, refusal, neutrality, summary).
- `measurements.tsv`: every edit's phases in ms and class (warmup/measured).
- `summary.csv`: medians/min/max for the seven measured samples per row.
- `timings/`, `setup/`, `passes.tsv`: per-row/per-pass timing, setup and index.
- `refusal/`: refusal record plus before/after durable and output facts.
- `neutrality.jsonl`, `verification.txt`: neutrality and 546 independent checks.
- `driver.patch`: complete temporary test-driver patch (1108 added lines).
- `run.log`: full stdout/stderr of the retained helper execution.
- `checks/`: helper test list/status.
- Full per-pass artifacts, prepass/durable inventories and receipts remain at
  `/var/tmp/lrs-repeat-latency-2026-11-17/evidence/`; their hashes are in
  `EVIDENCE-MANIFEST.sha256`.

## Root assessment corrections

Root independently ran evidence-check.py:546 checks,0 failures, and recomputed
all raw median phase totals. Ratio direction corrected above: ordinary/primary,
not primary/ordinary; ratios are ratios of medians, not median paired ratios.
The wrapper remainder is not a pure guard time; inner layer.commit includes
fresh EditGuard::revalidate. Own-write dominance was not established by these
timers. Next attribution must include dependency replay; no cache/retention
implementation or skipped check is authorized from this result.

Reproducer changed to a unique new OUT directory and refuses collision; it
never deletes the existing measured OUT (which contains frozen proof/helper).
Original58d7 report/script remain in git history. RUST_MIN_STACK=16777216 was
used for this test-driver harness as COMMANDS shows; this is not a new product
stack requirement or claim that the accepted normal-stack proofs changed.
