# Final acceptance matrix (declared before the final recorded run)

This matrix was fixed before the final evidence run on the completed source
candidate.  Earlier runs were implementation/discovery probes; their results
are not acceptance evidence.  All rows use the retained genuine schema-33
format `a527f09a...`, unchanged sources, a fixed `SOURCE_DATE_EPOCH`, and the
normal process/test-thread stack (no `RUST_MIN_STACK`, no 64 MiB setting).
The rows were re-run unchanged at exact source `3a3f4ab7` for the canonical
output-role repair; the exact-source evidence is in
`canonical-role-repair-2026-11-15/`.

## Rows

| # | case | exact check |
|---|---|---|
| 1 | Real hyperref first pass | Uninterrupted native pass 1 in the same absolute job/source directory; capture in a separate OS process at the marker with no PDF; fresh full-load and fresh prepared-format VM/Host restarts; complete log/PDF/aux/out byte-equal. PDF is parsed for the URI link and real named destinations; no outline on pass 1. Startup banner and prefix sentinel occur once. |
| 2 | Genuine second pass | Native pass 1 produces nonempty `.aux` and `.out`; both are used unchanged as the seed for clean native pass 2 and capture pass 2. Fresh full-load and prepared-format restarts equal clean native pass 2 complete log/PDF/aux/out. Pass-2 `.aux` and `.out` advance from the pass-1 baselines. PDF is parsed for the outline tree (`First section` → `First subsection`), resolving destinations and GoTo/URI links, and the resolved text. |
| 3 | Saved-data / unsupported-shape / IO negatives | Exact intended refusal before append/publication, with unchanged log and both output prefixes and no PDF: changed real source neighbor, source/file-history/format/environment identity, baseline bytes/order/stream/path, created-new/pre-existing transitions, output prefix/position/stream, missing-to-present receipt, phase/role contradictions, external raw utility result, PDF token/Cs ownership, named-destination name/range, Outline kind/action/title/runtime, outline links/count/root topology, last-link/openaction targets, image table, digest. |
| 4 | Append failure / retry / rollback | Inject failure at log, aux and secondary-output append acquisition in fresh processes: exit before publication, unchanged outputs/log, no PDF. The same fresh VM survives all three injected failures in sequence and then succeeds. Late unrecorded input lookup after an attempt `\openout` restores the log and both captured output prefixes, removes only the attempt output, preserves `keep.txt`, and creates no PDF. |
| 5 | Controls and framing | V11 frame rejected by V10; V10 frame rejected by V11; ordinary tracking-disabled capture refuses; older V10 still refuses the genuine second-pass shape with its unchanged reason; source is immutable; retained format hash/schema unchanged. |
| 6 | Suite | One final `cargo test -j1 -p lrs-vm -p lrs-kpse`, actual aggregate counts; focused V6/V7/V8/V9/V10 positive controls pass. No full 108/reference/format-build/performance campaign. |

## Explicit non-claims

No suffix edits, source patches, HMODE/open-paragraph extension, post-shipout
or general PDF/filesystem transaction, images/imports, microtype/font runtime,
public CLI/API, performance, corpus credit or broad package support.  The
inherited limitation remains that TeX already truncated the output paths before
capture/validation can refuse; no new atomicity claim is made.  Corpus
accounting remains 106 verified passes plus the accepted 14505 compatibility
and 08149 verification limitations; the font-six-only deferral is unchanged.
