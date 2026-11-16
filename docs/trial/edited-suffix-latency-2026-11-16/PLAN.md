# Local measurement plan — reviewed private edited-suffix path

Predeclared 2026-11-16 (actual UTC at start ~13:10Z). Docs/evidence only; no
production optimization, no public API, no guard changes.

## Question

What does one complete edited-suffix reuse cost in the reviewed private
one-checkpoint path, and which single next slice is justified by measured cost?

## Rows (existing exactness fixtures only)

1. plain two-page disk source, EndPreamble
2. plain two-page disk source, AfterFirstShipout
3. genuine hyperref + PNG/JPEG/imported PDF pass 2 (case A), EndPreamble
4. case A, AfterFirstShipout
5. 02010 warm-aux (case B), EndPreamble
6. case B, AfterFirstShipout

Source edits come from the existing helpers/fixtures (plain marker edit, case A
marker edit, case B `\end{document}` insertion). A second distinct edit from
the same snapshot is exercised per row and compared to its own clean oracle.

## Phases (timed separately)

- fixture template preparation/pass 1 (reported, not part of edit latency)
- session construction (`Session::new`: env + resolver + format bytes)
- attempt preparation (`start`: per-attempt format restore/VM/host)
- run to boundary (one-time)
- capture/snapshot (one-time): deep clone, local baseline, edit baseline
- per sample: output reset to immutable template (method cost, reported)
- `admit_main_suffix_edit` (taps: readset build, resolver/observations/local)
- `instantiate_edited` (taps: deep clone vs derive)
- continuation to complete artifacts
- commit/publication (taps: guard revalidation vs flush/preflight/publish)
- clean edited baseline: tracked (observation enabled) and ordinary untracked,
  fresh Session per sample; full run + commit.

End-to-end repeated edit = admission + branch + continuation + publication.
One-time setup/capture and output reset are reported separately and also shown
as a derived amortized total, never silently subtracted.

## Method guards

- One persistent tracked Session + one immutable snapshot per measured
  sequence (row), same cwd; never moved between Sessions/roots.
- n=7 measured after 2 warmups; alternating branch/clean order; one process
  pinned to CPU 3; `taskset -c 3`; warm cache from warmups.
- Every clean/branch sample starts from a fresh or reset copy of one immutable
  template: identical aux/out (and image/import) bytes, lengths and mtimes.
  Before each admission/clean run the module verifies the inventory and the
  exact edit bytes.
- Same fixed clock (`946684800.0`), captured terminal, closed stdin, TZ=UTC,
  LC_ALL=C, SOURCE_DATE_EPOCH/FORCE_SOURCE_DATE, same format pin, same edit
  bytes and fixed main.tex mtime for branch and clean samples.
- Every branch sample compares the complete in-memory artifact map (PDF, log,
  every named output) and terminal bytes against the clean edited in-memory
  map. Durable oracle-copy outputs are not used as the expectation.
- Artifacts captured before continuation are proven byte prefixes of final
  artifacts. `LRS-PREFIX-ONCE`/first-page markers are counted exactly once
  where present. No startup/`\everyjob` marker exists in the fixtures; full
  terminal equality is the replay guard and that limit is reported.
- Publication: durable inventory before commit unchanged; after commit every
  expected path/size/hash matches the in-memory map and no unexpected output
  is published.
- Reset restores template bytes/mtimes in place (inode-stable) after each
  commit; an active attempt baseline is never mutated.

## Attribution

A temporary diagnostic patch adds `Instant` taps (test-only binary; no-op when
built without `--cfg lrs_measure_taps`) around:
admit readset build, validate readset (resolver config/DB rehash, observation
replay, local-root traversal/hash), guard revalidation (main source, late
lookups, late resources, full readset), branch deep clone/derive, capture
subphases, and commit guard vs flush/preflight/publish.

Instrumentation neutrality: two rows are rerun from the same binaries with
taps disabled/enabled and a separately built uninstrumented libtest; complete
artifact and terminal hashes must agree.

Bounded local-root fanout control: plain template + 0/100/1000 small regular
files before capture; admission/commit medians only; no distribution
fingerprint and no limit tuning.

Memory: RSS (`/proc/self/status`) around one and two retained snapshots for the
largest case; allocator caveat stated. No per-snapshot byte claim.

## Budget / stop

90–120 min target, 150 min cap; stop well before 2026-11-17T00:55Z paid
buffer; canonical target only, serial, CARGO_INCREMENTAL=0 -j1 TMPDIR=/var/tmp;
stop if free space < 1.5 GiB. No full suite/corpus/reference/format campaign.
Temporary patch reverted; complete patch and helper/source hashes retained.
