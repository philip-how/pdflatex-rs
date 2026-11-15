# Predeclaration: scan_toks single working-buffer experiment (2026-11-15)

Written before the timed campaign.  Base `749e8c5d` (reviewed macro-argument
change `2a9aa33e` included).  Feature branch `t3/scanner-token-buffer`.

## Question

`scan_toks` (`crates/lrs-vm/src/scan.rs` §473) currently keeps a local
`Vec<Token>` and a second `scan_toks_head` Vec that receives the same tokens
for the `runaway` diagnostic.  A nested scan `mem::take`s the head, so the
outer list is safe.  Can one owning buffer (the head itself, moved out at exit
and restored for nested scans) remove the duplicated token push/growth traffic
without changing diagnostics, token order, brace/hash behaviour, scanner
status, recovery or checkpoint visibility?

The experiment is kept only if it both (a) passes the source-contract audit
and (b) improves actual documents in a paired wall-time campaign.  If neither
holds, revert production and keep the honest counter ceiling.

## Candidate

One source change in `scan.rs::scan_toks` only:

* use `self.scan_toks_head` as the single working list;
* at entry `mem::take` the outer buffer (nested-scan ownership);
* at normal and missing-`{` exits move the finished buffer out with
  `mem::replace`, restoring the outer buffer; `done` exits restore the outer
  buffer and return an empty list exactly as before;
* `\the` output is extended once, and the final hash-brace token pushed once.

No representation/schema/checkpoint-wire/format — `scan_toks_head` is still a
`Vec<Token>` with the same checkpoint non-empty meaning.  No `TokenList`,
input/IO, global cache, unsafe, dependency or other optimisation change.

## Counter ceiling (untimed, separate counter binaries)

Baseline `749e8c5d` + temporary counters, run once per real document:
shadow head accumulation is ~945k allocation events and ~54.4 MB requested
growth bytes on 2611.14493.  This is the site ceiling; it is not a wall-time
share.  Candidate counters must show the same scans/paths with one buffer and
no shadow traffic.  Both instrumentation diffs/modules are retained in
`evidence/`.

## Timed matrix

Baseline: frozen `lrs-vm-candidate-361ce818` (SHA-256
`361ce818ee5ed85a0e49405ce912946ecc46ce5b11fc30d52cf07d0c2b45f0a2`).
Candidate: new ordinary release from the exact final source.  Format is the
retained `pdflatex.lfmt` (`a527f09a…`), no rebuild.

* startup + format load; `\csname`×10⁶; `\ifx`×10⁶; hello 1 p; long 55 p;
  gx package/image 1 p; arXiv 2611.14493 10 p warm-aux; 2401.02010 27 p
  warm-aux.
* CPU 3, warm cache, fresh process/directory, explicit cache pre-read,
  `-interaction=batchmode -no-shell-escape`, frozen env, 2 discarded warmups,
  n=7 per engine, alternating order by repetition.
* Wall spawn→wait4; CPU/user/sys and peak RSS via child rusage; before/after
  load, frequency, governor and competing-process snapshots.
* Interference: discard only for a visible competing engine/build, load1 > 2,
  timeout, nonzero exit, a `!` log line, or missing/wrong-page PDF.  All
  attempts retained, including equal samples.  Primary and replication report
  every paired ratio.
* Primary n=7 all rows; one replication of the real 14493+02010 rows (and
  long/gx/csname controls) with the same n.
* Decision: keep only if the real rows show a consistent paired improvement
  (point estimate outside the paired noise band of this run) and controls are
  not degraded beyond noise.  No wall gain → revert, not calibrate.

## Correctness

Outside timed samples: focused scan/edef/protected/unexpanded/detokenize/
outer/EOF/parameter/runaway trace diagnostics; new meaningful differential
trace for nested scans + runaway error recovery; strict fresh-oracle logs;
byte-equal representative PDFs (hello, long, gx, 14493, 02010); retained
format reload; strict public gate all 55 long/10/27 pages, text/fonts/CMap,
full aux suffix union, status probe; one full native suite
`cargo test -j1 -p lrs-vm -p lrs-kpse` at the stable final source.  No full
108/reference campaign, no format rebuild, no checkpoint benchmark.

## Storage

Reuse `/var/tmp/hyperref-canonical-role-2026-11-15/target` serially; the
inactive `perf-current-warm-2026-11-15-target` was released after confirming no
writer.  Freeze binaries under the scanner-buffer cache.  Keep raw timed
directories compact (samples + hashes + representative artifacts).  Stop and
report before free space < 1 GiB or net new > ~300 MiB.
