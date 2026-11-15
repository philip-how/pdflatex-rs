# Demanding self-review (pre-independent-review)

This is the implementation owner's adversarial pass, not a final review and
not a GO.  The independent Sol HIGH review is a separate root/manager action.
Every claim below is backed by the committed evidence or the source commit
`7ecb5bf6`; no mirrored scanner oracle was used in tests.

## Source risks checked

1. **Token identity and order.**  The private body is the reviewed
   `scan_toks` body with only the working-vector source changed.  Every
   `push`, `extend`, `END_MATCH`, hash-brace token, `\the` extension,
   parameter marker and protected/no-expand branch remains in the same order.
   The untimed diagnostic digests over every returned scan list, plus the
   returned token/scan/path counts, are identical to baseline on both real
   documents.  The new differential trace additionally covers empty, hash,
   protected, `\edef`, `\expanded`, `\unexpanded`, `\toks`, nested expandable
   primitives, missing-left-brace recovery and `\par`/EOF runaway.
2. **All six exits.**  Exits 1/3/4/5 return an empty list after restoring the
   saved outer buffer; exit 2 returns the same missing-brace recovery list
   including `END_MATCH`; exit 6 resets `scanner_status`, pushes the optional
   trailing hash token, restores the outer buffer and returns the working
   list.  The source audit table is in `SOURCE-CONTRACT.md`.  Unit tests cover
   early `done`, success and nested owned scans; the differential trace covers
   missing-brace and both runaway paths.
3. **Nested/reentrant scans.**  `scan_toks_owned` takes the spare with
   `mem::take` before the body installs its buffer, so no nested scanner can access the live outer allocation.
   Returned nested buffers may serve later sibling scans.  The outer buffer moves to the nested frame's
   `saved_scan_toks_head`; a nested owned result may occupy the spare while
   the outer frame still owns a distinct allocation.  The outer caller's
   recycle replaces it.  The focused nested unit test and the trace nested
   expansions pass.
4. **`\output` wrapping.**  The output target still scans through the public
   `scan_toks`, wraps non-empty results with the same leading/trailing braces
   and `Vec::with_capacity(len + 2)`, and builds the `TokenList` with
   `TokenList::new`.  The empty-output case also remains on `TokenList::new`.
   `\showthe\output` in the new fixture matches pdfTeX exactly, and the
   two-pass gx check is byte-equal after pass 2.
5. **`TokenList` identity and sharing.**  `from_slice` allocates one fresh
   `Rc<[Token]>` payload and copies once, exactly like `TokenList::new` for an
   owned vector; independently created equal lists remain non-`ptr_eq`, and
   one assigned table handle remains one handle.  No representation, API,
   serde table or format-wire code changed.
6. **Spare lifetime and semantics.**  `scan_toks_spare` is a `Vm` field, not a
   `State`/`FormatState` field; it is never read for tokens, is cleared on
   recycle and before use, and is capped at 32,768 slots (131,072 B).  The
   measured maximum definition body is 20,915 tokens (83.7 decimal kB; 81.7 KiB), so the cap
   covers the observed maximum; larger scans drop their buffer.  Peak RSS in
   the campaign is 0.9981-1.0017 x baseline, far inside 1.10.
7. **Checkpoint/format boundary.**  The only checkpoint and loaded-format
   scanner predicate is still `scan_toks_head.is_empty()`; the spare cannot
   change it.  `format_reload_equivalence` passed in the 585/0/66 suite and
   no format or capsule was rebuilt or rewritten.  A mid-scan capture was not
   separately run as a benchmark; the refusal predicate and writer set are
   unchanged.
8. **Error recovery and diagnostics.**  Error text, help lines, `align_state`,
   `back_error`/`error` order and `scanner_status` are untouched.  The new
   trace log is byte-identical to pdfTeX, including the missing-`{`,
   `\par` runaway and EOF-defining runaway text and the `AFTER-RUNAWAY`
   continuation.  The prior focused runaway/macro traces also pass.
9. **Early-exit allocation loss.**  On a `done` exit the partial work buffer is
   dropped, exactly as in the reviewed baseline; this can lose one scratch
   allocation on a rare error path but cannot change output.  It is not
   claimed as a saving.

## Measurement risks checked

* The counter gate uses **capacity-change events** and capacity-added bytes,
  not allocator-call counts or copied bytes.  `Vec` extend may reserve exactly,
  so the byte figure is not multiplied into a wall-time claim.
* Both counter binaries came from separate instrumented builds of the same
  module; sources and patches are retained.  The emitted digest and every
  scan/path/token count match.  Neither binary was timed.
* The primary has all eight predeclared rows; the replication has the six
  target/control rows.  Both use the frozen `31ba09` baseline, retained format,
  fresh processes/directories, pinned CPU 3, warm cache, two warmups, n=7 and
  alternating order.  The fail-closed runner rejects timeout, nonzero exit,
  any `!` line, missing/wrong-page PDF, competing engine/build and load1 > 2.
  There were zero campaign failures; all 56 warmups and 196 timed records are
  retained.
* Thresholds were not adjusted.  Primary real paired medians are 0.9711 /
  0.9837; replication 0.9647 / 0.9871.  Control row medians are all <= 1.0001.
  Individual control pairs above 1.015 (primary gx 1.0332, replica `\ifx`
  1.0152) and the replica 14493 pair 1.0313 are retained and reported; they
  are not discarded.  There is no universal no-regression claim.
* The wall gains are the measured result, not an allocation percentage.  The
  counter does not attribute the remaining 105k/29k absorbing-site growths to
  wall time, and no claim is made that the spare eliminates all scan-buffer
  traffic.

## Correctness and accounting

`verify_assignment_scan.py` is a real PASS: byte-equal candidate/baseline PDFs
for all five representative cases, retained real-case candidate hashes,
strict fresh pdfTeX gates for hello 1, long 55, gx 1, 14493 10 and 02010 27
pages, text/fonts/CMaps, all 11 auxiliary suffixes by key union, the status
probe and a genuine two-pass gx.  The final native suite is exactly
585 passed / 0 failed / 66 ignored; the four new unit tests account for the
581 -> 585 addition and the new trace fixture runs inside the existing single
`trace_logs` test.  The suite was not rerun for the docs-only commit.

One residual review question is whether the manager wants the spare bounded
even lower or dropped after a single unusually large scan; the source proof
justifies 128 KiB from the measured 20,915-token maximum.  Another is whether
the `\toks` output branch should also recover its scan buffer; this
implementation deliberately keeps that path exact and does not widen scope.
