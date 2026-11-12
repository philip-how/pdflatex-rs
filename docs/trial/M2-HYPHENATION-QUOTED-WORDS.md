# M2 quoted-word hyphenation (2026-11-12)

Status: the ordinary-prose failure exposed by `shor` `main.tex:174-176` is
repaired at the pre-hyphenation word scan.  The exact quoted paragraph and
its unquoted control now match pinned pdfLaTeX at the strict PDF gate, font
gate, 144 dpi raster and auxiliary-file level.  The actual `shor` 3-pass run
still differs on pages 17 and 20, which are independent display-math
delimiter/vertical-metric defects; this is **not** a whole-paper pass.

## Source identity

| Item | Value |
| --- | --- |
| branch | `t3/fix-quoted-word-hyphenation` |
| array candidate input | `e58a7161d6241c831dfac05765d2e9042de276c3` (`t3/fix-math-array-rules`) |
| trial parent at fetch | `4e51870` |
| merge commit | `f18f095` |
| source fix | `b7787c7` (`fix(vm): skip nonletters when seeking a hyphenatable word`) |
| regression tests | `74762bc` (`test(vm): cover quoted and punctuated word-start hyphenation`) |
| schema | **31**, unchanged; no serialized layout or primitive changed |
| retained format | `/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt`, 11,325,970 bytes, SHA-256 `5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769` (reused; no fresh format) |
| release binary | `target/release/lrs-vm`, SHA-256 `251307b5720730233bb69b5cdd78ee683c50a268aa2229403382b6299eff8f68` |
| oracle | pinned pdfTeX 3.141592653-2.6-1.40.29 (TinyTeX, TeX Live 2026) |
| canonical WEB | `.spec/pdftex.web` SHA-256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6` |

The array correction remains an input to the later batched review; this
branch does not alter its dispatch fix, trace gate or PDF oracle.

## Root cause and source contract

`tex.web` §894 (`<Skip to node |ha|...>`) starts at the glue before a word
and advances over nonletters until the first letter:

```text
set_lc_code(c);
if hc[0]<>0 then
  if (hc[0]=c)or(uc_hyph>0) then goto done2
  else goto done1;
continue: prev_s:=s; s:=link(prev_s);
```

Our first scan returned as soon as `hyph_lc_code(c)==0`.  In the `shor`
passage ` ``physical'' ` the opening `` is a cmr10 **ligature node**; its
first reconstructed character is a backtick with `\lccode=0`.  Returning
there skipped the following `physical` entirely, so no discretionaries were
created and the line breaker moved the whole token instead of taking
`phys-`.  The unquoted control starts with `p`, which is why it matched.

The fix follows the WEB loop: a nonletter advances `prev_s`/`s` and continues
the search, leaving `ha=prev_s` to carry the punctuation/opening ligature into
`reconstitute`.  The same pass now also skips left/right math-direction
nodes (`subtype>=L_code`, §894) and permits them after the word (§897), as
the source does.  No pattern, language, `\lefthyphenmin`,
`\righthyphenmin`, `\uchyph`, ligature-boundary or reconstitution rule was
weakened or special-cased.  There is no forced hyphenation and no bypass of
the pattern engine.

## Regression coverage

- `crates/lrs-vm/tests/trace/12-paragraphs-prefix-hyphenation.tex` + live
  normalized `.log` (gated in `PASSING`, 331 trace names).  Its boxes cover
  the opening-quote ligature, `(`, `*`, punctuation after a word,
  `ffabcabc` (letter-containing ligature), an explicit `\discretionary`,
  and `\uchyph=0`/`1`.  Before the fix the old array-candidate binary failed
  this log; evidence
  `/home/philip/Developer/latex-rs-artifacts/quoted-hyphenation-2026-11-12/red/prefix-trace-old-normalized.log`.
- `crates/lrs-vm/tests/pdf/s3hyphquotes.tex` + committed oracle
  `tests/pdf/oracle/s3hyphquotes.pdf` (SHA-256 `71e06b9e...`).  Four pages:
  quoted word, unquoted control, `(abcabc`, and `ffabcabc`; strict
  media/stream/144 dpi/font/CMap gates.  The old candidate fails the first
  and third pages.
- `crates/lrs-vm/tests/quoted_hyphenation.rs` (ignored, real format): the
  exact `main.tex:174-176` passage and the unquoted control, with PDF, font
  and byte-equal `.aux` checks.
- Existing array trace/PDF oracle bytes were not modified.

Commands used:

```text
scripts/vm-oracle.sh crates/lrs-vm/tests/trace/12-paragraphs-prefix-hyphenation.tex
scripts/pdf-oracle.sh crates/lrs-vm/tests/pdf/s3hyphquotes.tex
LRS_REAL_FORMAT=... LRS_SHOR_QUOTED_PARAGRAPH_ORACLE=... \
LRS_SHOR_PLAIN_PARAGRAPH_ORACLE=... \
cargo test --release -p lrs-vm --test quoted_hyphenation -- --ignored
```

## Exact paragraph acceptance

Both live probes use the retained format above, `SOURCE_DATE_EPOCH=946684800`
and `FORCE_SOURCE_DATE=1`:

- quoted `/tmp/opencode/shor-linebreak/para.tex`: exit 0, one page,
  `scripts/pdf-verify.py` and `scripts/pdf-fonts.py` both pass against the
  pinned pdfLaTeX PDF; `.aux` is byte-equal.
- unquoted control `para2.tex`: same strict result.

Line break now matches pdfLaTeX at `not ``phys-` / `ical,''` and all following
lines.  Evidence:
`/home/philip/Developer/latex-rs-artifacts/quoted-hyphenation-2026-11-12/paragraph/`.

## Actual `shor` 3-pass status

Command: unmodified `bench/texbench ./run.sh run --candidate vm --suite all
--cases shor --format /tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt`, fixed
3 passes, frozen environment, retained format.

- Candidate exits 0 on all 3 passes; **0** `!` errors; 28 pages, same as
  reference.
- **Pages 2 and 3 are target-identical** (2020/2020 and 2146/2146 tokens)
  and their 144 dpi rasters are exact.  The prose defect is gone.
- 26 of 28 page content streams are token-identical overall; only pages 17
  and 20 differ.
- Pass 1 `main.aux` differs only at `\newlabel{logintegral1}` (reference
  page 22, candidate page 21, first different byte 2852), caused by the
  remaining page 17/20 vertical displacement.  The final candidate `.aux`
  SHA-256 is `3fb89421...`, identical to the reference; passes 2-3 have no
  auxiliary difference.
- Report:
  `/home/philip/Developer/latex-rs-artifacts/quoted-hyphenation-2026-11-12/shor/report.json`.

This is targeted prose acceptance, not a paper gate pass.

## Remaining independent display-math defects (diagnosed, not fixed)

Both bounded extractions reproduce the paper failures and contain no prose
or alignment issue.

1. **Page 17.** `display-extract/p17seq.tex` is `main.tex:1214-1304`
   (equations 5.4-5.10).  It still fails the strict target/raster gate.
   The tall `\left|...\right|` bars around the displays are under-built:
   reference 5-bar delimiter (33.87 pt) vs candidate 4 bars (27.9 pt), then
   reference 6 bars (39.85 pt) vs candidate 4; the resulting height changes
   shift each display and the following text by 0.835 pt, 1.670 pt, etc.
2. **Page 20.** `display-extract/p20b.tex` is exact equation (6.4)
   (`main.tex:1746-1753`).  Reference builds 7 delimiter segments per side
   (45.83 pt); candidate builds 4 (27.9 pt), the equation baseline is
   `-8.966 pt` high, and following lines shift.

Likely source location for the later display-math slice:
`crates/lrs-vm/src/mathmode.rs:2656-2680` sets `done_with_noad = true` for
an `OP_NOAD` with `NOAD_LIMITS` and skips `check_dimensions`.  `tex.web`
§1118 (`pdftex.web:22542-22544`) instead does:

```text
op_noad: begin delta:=make_op(q);
  if subtype(q)=limits then goto check_dimensions;
  end;
```

Thus display-style `\sum` limits are omitted from `max_h`/`max_d`; the later
`make_left_right` passes an undersized `delta` to `var_delimiter`, which
under-builds the extensible bars and changes the display's vertical
accounting.  This is a diagnosis only; no display-math code was changed.

## Limits and final verification

No schema bump, font DTO, persistence, PDF/VF or paper-specific change was
made.  The unmodified random/hyphenation tests and array trace/PDF oracles
remain intact.  Full final `cargo test --release -p lrs-vm -p lrs-kpse -j1`
on the source/test head `74762bc` passed **461/461, 0 failed, 16 ignored**
(173 VM library tests, 242 PDF tests, 331 gated traces), preserving the
array correction's 460-pass baseline and its trace/PDF oracle bytes.  Log:
`/tmp/opencode/quoted-hyph-full-suite.log`, copied to
`/home/philip/Developer/latex-rs-artifacts/quoted-hyphenation-2026-11-12/full-suite.log`;
this document commit changes no code.  No broad paragraph-parity claim is
made beyond the quoted-word scan and its focused cases.
