# Sol HIGH gate brief: direct byte assembly in `do_cs_name`

Status: implementation and measurement complete; no review has been run by the
implementation agent.  Manager may hand this bundle to ONE independent Sol
HIGH review if it keeps the change.

## Exact revision

- Base: `444fe5d3` (merged reviewed scanner `7f71450f` / source `72b3d12b`).
- Source/test commit: `c25ecb10` (`perf: assemble csname bytes directly in
  do_cs_name`), production diff one 21-line hunk in
  `crates/lrs-vm/src/expand.rs::do_cs_name`; plus new trace
  `03-expansion-csname-bytes.{tex,log}` and its `PASSING` line.
- Candidate ordinary release SHA-256
  `31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96`;
  frozen baseline `52ba33e1…`; retained format `a527f09a…`.
- Evidence: this directory, self-excluding `MANIFEST.sha256`, raw arrays,
  counter module/patches, strict verification JSON and representative PDFs.

## What to audit

1. `expand.rs` before/after: byte capture point, `Token::byte` purity,
   `get_x_token` `cur_tok` guarantee, empty/single/multi paths, `is_in_csname`
   save/restore, missing-`\endcsname` diagnostic/`back_error` ordering,
   undefined→relax definition, final `cur_cs`/`cur_tok`/`back_input`.
2. No representation/schema/format/checkpoint/API change; no new VM field,
   input/IO/registry/`TokenList` change; checkpoint non-empty `is_in_csname`
   window unchanged.
3. Counter claims: site allocator events/requested bytes only; capacity-added
   vs allocator-request kept separate; whole-run/whole-routine numbers not
   used as site shares; all semantic counters identical.
4. Timing: frozen baseline and format, same-session paired n=7 primary plus
   n=7 replication, alternating order, 0 discards, keep criteria predeclared
   and met (`\csname` 0.882/0.883; real rows 0.977–0.990; controls neutral).
5. Correctness: new oracle fixture and focused traces, full native suite
   581/0/66, strict gate 55/10/27 pages, text/fonts/CMap, auxiliary union,
   status probe, format reload.
6. Evidence/reproduction: patches apply cleanly to a clean `444fe5d3` tree,
   module copied explicitly, candidate rebuilt byte-identically after the
   counters, manifest verified from a fresh `git archive`.

Suggested budget: 15–30 min, no redundant full suite, corpus campaign,
reference rebuild or independent timing campaign required; focused source
audit + a few fresh `vm-diff`/counter probes + evidence arithmetic.
