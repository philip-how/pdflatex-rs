# Type 1 CR-private-dictionary subset fix (2026-11-13)

Status: **the genuine valid-Type1 mathpazo subset panic from the stage-3
arXiv pilot is fixed.** The stage-3 2611.14032 paper now completes all three
locked passes with a valid 39-page candidate PDF, exact every-pass
auxiliary bytes and a passing strict PDF gate. Its remaining target-only
differences are canonical content-stream token grouping on 34/39 pages; the
first is a page-1 TJ-array boundary, recorded below rather than expanded into
a layout change.

## Actual UTC and provenance

- Base/prepared trial head: `68f4c49ff936ca5450af0a787ae56a6dba0d7b12`.
  Engine source under test remains `e7960bc2df6d12c6b174240a4cfc564243922e9d`
  plus this fix. Branch: `t3/fix-type1-mathpazo-subset-crash`.
- Fix code/tests commit:
  `13851b57cb25a8a2bfa6e93125d57f884bd4f2b7`.
- Canonical source: writet1.c in
  `/home/philip/.cache/latex-rs-font6-ref/texlive-20260301-source/texk/web2c/pdftexdir/writet1.c`
  (SHA-256 `cb571e8a79c84988c0e6974c0fb8b92e035bf8c4cefe6c6c58cdb16f7999feb0`).
  Pinned WEB `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`
  SHA-256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.
- Installed input fonts (legal TinyTeX mathpazo package):
  `fplmri.pfb` `924a3435b8d3e4254d202d369a046a182a3ca18252ac017c0f6ba9f40de967d9`,
  `fplmr.pfb` `b770bc99e6927d36856d01af4eda9fcf62ee5c2cf5394a4cd2c89a147e373e1a`,
  `fplmbb.pfb` `3aeb35be0e337ebfa43fcdb94102c721c7740641f207f1dcd9f6a8e6fca16e18`.

## Root cause

The PazoMath Type 1 programs (all five `fplm*.pfb`) write their decrypted
eexec private dictionary with **CR line endings**. The failing CharStrings
header is also source-valid and prefixed:

```
2 index /CharStrings 46 dict dup begin
```

pdfTeX reads both through `t1_getline`, and `append_char_to_buf`
(`ptexmac.h:86-90`) rewrites CR to LF before the line break. The engine
split the private stream only at LF, so the whole dictionary became one
chunk; `normalize_line` then stopped at the first CR and produced
`1234dup /Private ...` without `/CharStrings`. `header_with_count` used
`find(...).expect("header contains key")` and panicked at
`type1subset.rs:276`. The panic was therefore in the reader, not a
malformed font or font-selection problem.

## Fix

- `newline_after` now terminates at LF, CR or one CRLF pair, matching
  `t1_getline` plus `append_char_to_buf`; normalisation, header lookup,
  entry scanning, `/lenIV` lookup and trailer scanning use it.
- `parse_cs_entry` stops the token suffix at CR as well as LF and consumes
  one CRLF pair.
- `header_with_count` returns a typed error when the parsed header still
  lacks the dictionary key; the previous panic path is gone.
- No whole-program embed fallback, fake subset tag, `.notdef`
  substitution, font/package-specific branch, or PostScript interpreter was
  added. Subrs index/reorder, lenIV, RD/ND token, hint-stack, seac and
  descriptor identity behaviour is unchanged.

## Tests

- Unit regression `cr_line_endings_and_prefixed_charstrings_header_subset`
  builds a small valid CR-terminated Type1 grammar with the `2 index
  /CharStrings` header, subsets it, and checks the rewritten counts and
  retained `/Subrs` header. On the retained baseline source it panicked at
  the exact reason above; it passes with the fix.
- Live oracle fixture `crates/lrs-vm/tests/pdf/m312-font-math-pazo.tex`
  loads the affected installed `fplmri`, `fplmr` and `fplmbb` programs.
  Committed oracle `m312-font-math-pazo.pdf` was produced by the pinned
  pdfTeX 1.40.29 with the same prelude/local map. The test requires the
  strict PDF gate plus byte-exact font program and descriptor profiles.
- `cargo test -j1 -p lrs-vm -p lrs-kpse` on the final source:
  **512 passed, 0 failed, 19 ignored**; no test failure or panic.

## Reproducer before/after

Using the retained baseline binary
`/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm`
(SHA-256 `3b0d9e8183576930417ff5af09a2e948427b55b2943cbc5441c5d4d4a03fe95f`)
and the unchanged schema-32 format
(SHA-256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`):

| fixture | baseline | fixed candidate |
|---|---|---|
| `main.tex` (mathpazo + math) | exit 101, panic, no PDF | exit 0, PDF |
| `main-amsmath.tex` | exit 101, panic, no PDF | exit 0, PDF |
| `control-noextras.tex` (mathpazo, no math) | exit 0, PDF | exit 0, PDF |
| `control-microtype.tex` (mathpazo + microtype, no math) | exit 0, PDF | exit 0, PDF |

Candidate binary used for the replay:
`target/debug/lrs-vm` SHA-256
`b311e2fdba6516c3bf0976820d999a3e57d4bed3681b89b655354135c481ddee`.
No format rebuild was needed; schema 32 is retained.

## Actual 2611.14032 replay

Only the actual paper was run, from a fresh source-only prepared tree using
the unchanged public `texbench.prepare`, the exact locked 3-pass schedule,
the immutable stage-3 reference intake, and the current public comparer.
Raw evidence:
`/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-native-pilot-2026-11-13-fix14032/`
(`results.json` SHA-256
`c50526c8054facaf5b0860428c707e601f4ca401b420e9a205d7039393532e8d`).

- Preparation hash equals the pinned source tree
  `693dbfb337afee17899f7f17438d88fb794fb18914129504c1a380882cd177e5`;
  no compile fixes, replacements, converted EPS or lmodern injection.
  The source-owned `.bbl` is present; no output PDF or reference workdir
  was seeded.
- Engine exits 0 on passes 1-3; 39/39 pages; no TeX error lines.
- Candidate PDF: **305,611 bytes**, SHA-256
  `1170bf6ede51beeae98f89c592ddf1cbae83703d29715c00e0cec35cbbf7157b`,
  valid under PyMuPDF and pikepdf (39 pages, not repaired/encrypted).
- Every-pass auxiliary names and SHA-256 maps match the reference on all
  three passes; final auxiliary bytes (`.aux`, `.bbl`, `.out`) are equal.
  Candidate external-tool runs: 0. Pass walltimes were about 6.08 s,
  6.08 s and 6.13 s (debug binary; not a performance claim).
- Strict gate: **pass** (39 pages, visual exact, structure/fonts exact).
  Target: **fail** on 34/39 pages from canonical content-stream token
  grouping, not layout. On page 1 the reference has 1,921 canonical tokens
  and the candidate 1,830; first difference at byte 3,115, token 625. The
  reference flushes `... (the) ] TJ [ -288 (117) ...` while the candidate
  keeps that segment in one TJ array. The page-1 target first difference is
  this previously separate TJ-array flush behaviour; it is not a
  destination, font or auxiliary difference, and was not expanded in this
  task.
- Source tree, pinned archive and reference PDF were rehashed after the
  replay and are unchanged.

## Not claimed

No reference rerun, no whole-11/full-49/benchmark run, no format rebuild,
no gate relaxation, no all-font audit, and no whole-PDF byte identity.
This is a fix for this valid Type 1 dictionary structure, not general
Type1/PFA/VF/TTF parity. The candidate branch remains unmerged pending the
manager's batched review.
