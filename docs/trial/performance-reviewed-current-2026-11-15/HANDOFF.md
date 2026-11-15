# Manager handoff — reviewed-current research, 2026-11-15

* **Base/current:** `55508c37…`; timed frozen release `31ba0903…`; format
  `a527f09a…`; oracle `1c5ff711…`; no new ordinary build, no source change.
* **Measured ratios (lrs/pdfTeX, n=7, fail-closed):** startup 1.168,
  csname 1.371, ifx 1.445, hello 1.154, long 1.350, gx 1.279,
  2611.14493 1.094, 02010 1.301.  All 32 warmups + 112 timed records valid;
  strict 55/10/27/1-page PDF gates, all 11 aux suffixes, text/font/CMap,
  status probe and real locked hashes pass (`ALL_PASS`).
* **Directional change:** csname/real/long/gx improved versus the earlier
  warm session; ifx is slightly worse (1.411→1.445) and startup is flat.
  No old ratio multiplied or median spliced.  Original-baseline n=3
  illustration: long 0.801, 14493 0.881 (illustrative only).
* **Remaining cost:** `get_next` is the top physical leaf on macro-heavy
  rows (17.0–29.2 %); counters show 93.5–99.998 % token-list input and
  87–95 % plain Char/Cs.  Token-list construction remains exact 2.35 M /
  114 MB on 14493 and 828 k / 35 MB on 02010.  Long has node access/clone
  and shipout; startup is fully explained (first host 17.35 ms kpse,
  format load 24.82 ms, scratch Vm only 0.278 ms).
* **Chosen next experiment:** one token-list `get_next` common fast path,
  with general fallback; expected 2–4 % real / 3–5 % controls; stop below 2 %
  real and 3 % controls or on any correctness failure.  See
  [NEXT-EXPERIMENT.md](NEXT-EXPERIMENT.md).  Do not bundle token-list
  construction or node-access work, and do not change compression level,
  package behaviour, schema or gates.
* **Evidence:** this docs bundle + `~/.cache/latex-rs-perf-reviewed-current-2026-11-15/`
  (158 MB, hashes in REPORT/manifest).  No full suite/108/reference/format
  build, no V11/editor/checkpoint claim, no self-GO.  Root 581/0/66 remains
  supplied history; corpus 106 + accepted 14505/08149/font-six unchanged.
