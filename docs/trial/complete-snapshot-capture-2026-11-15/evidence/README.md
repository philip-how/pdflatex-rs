# Evidence records

All values are raw release-build records from the gated tests retained in
`../instrumentation/`. No measured row was discarded; warmups are not written
to the TSVs.

- `timing.tsv` — 30 measured rows (3 documents × 2 boundaries × 5 reps) plus a
  single header. `capture_ms` is live VM → retained snapshot, `instantiate_ms`
  is snapshot → independent branch, `continuation_ms` is boundary → finished
  attempt. `exact_a`/`exact_b` compare every dirty output and the captured
  terminal; `fingerprint_stable` covers the retained snapshot before/after
  branch A and a mutated copy. `boundary_stats`, page/object counts, terminal
  prefix length and aux/out sizes are the captured boundary state.
- `commit.tsv` — 6/6 committed-clone trials. `prior_unchanged` compares the
  on-disk boundary artifacts before/after all uncommitted attempts;
  `published_exact` compares published bytes with the uncommitted baseline.
- `memory.tsv` — cleaned five-process memory table (one header, 540 data rows).
  `memory.raw.tsv` is the exact append stream with one header per process. RSS
  is `/proc/self/status` `VmRSS` in KiB; “retained-total” is process RSS after
  retaining N deep copies, with the baseline attempt dropped. “extra-snapshot”
  is the deep-copy time and RSS after adding one. Marginal per extra is derived
  in the report as `(RSS_8 − RSS_1)/7`; it includes allocator retention and is
  not a heap-object byte count.
- `owner-costs.tsv` — clone-and-drop timings for typed owner groups after the
  first shipout; 2 warmups + 5 measured per group, single process. It ranks
  copy work, not bytes.
- `pdf-hashes.tsv` — committed branch PDF/log/aux/out sizes and hashes. The
  02010 hash matches the retained E1 candidate; hyperref outlines/annotations
  are summarized from `lopdf`.
- `campaign-meta.txt` — actual UTC and run scope of the retained timing
  campaign.

Reproduce with `../commands.sh`; recompute the summary with
`python3 ../analyze.py .`.
