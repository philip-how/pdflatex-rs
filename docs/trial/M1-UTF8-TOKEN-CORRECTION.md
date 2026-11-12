# M1 raw UTF-8 input correction

Status: fixed on `t3/repair-utf8-token-handling`, based on the margin-kern
query candidate `b8660ac5e795021624003250c57ec593cfecd41a` and trial
`991eb4f`.  The change restores genuine TeX format semantics; it does not
transcode source bytes or add a UTF-8 decoder.

## Repro and first divergence

`/home/philip/Developer/latex-rs-artifacts/margin-kern-2026-11-13/unicode-repro/u.tex`
prints the escaped form correctly in both engines, while the raw form
`Täckström` was mojibake in the candidate.  The same bytes are used by
Attention `ms.tex:326` (citation 27, page 12).

The first divergence was not the scanner.  A loaded LaTeX format reported:

```
> \UTFviii@two@octets=\string.
> \UTFviii@three@octets=\string.
> \UTFviii@four@octets=\string.
```

`latex.ltx:22584-22601` deliberately replaces those four macros with
`\string` while dumping a format and stores their restoration in
`\everyjob`.  With the hook missing, every raw UTF-8 byte was expanded
through `\string` instead of `inputenc`, so each byte became its own T1
glyph.  The escaped form never uses those active-character macros.

## Source contract and fix

`tex.web` §1029 starts `main_control` with:

```
if every_job<>null then begin_token_list(every_job,every_job_text);
```

`crates/lrs-vm/src/dispatch.rs` now inserts the persisted `\everyjob` token
list once at the start of `main_control`, before any command-line or file
token.  The token list uses the existing `EVERY_JOB_LOC` toks parameter and
`EVERY_JOB_TEXT` input type, so tracing/runaway diagnostics and format
dump/load are the ordinary ones.  No primitive, alias, group/expansion
rule, protected-macro rule, or case-shift path changed.

## Format consequences

- The everyjob hook is runtime behavior; schema 31 still loads and now
  typesets raw UTF-8 correctly.  The retained schema-31 format
  `lrs-vm-latex-fmt.Ei1oCt/ours/pdflatex.lfmt` (SHA
  `5ab957250d8199b9fb55aa614110a432915c941957b52cab80d32543ea3ec058`)
  remains loadable; the raw/escaped probe still passes gate/target 1/1 with
  it.  Only its `\write` high-byte spelling remains ASCII (`^^xx`), since
  schema 31 has no printable footer.
- A fresh genuine schema-32 format was built with the pinned
  `pdflatex.ini` recipe (`KEEP=1 scripts/vm-latex-fmt.sh none`).  Schema 32
  appends one footer to the unchanged bincode payload: the 256-bit
  build-time printable set.  pdfTeX bakes that set into the preloaded
  single-byte strings of the format pool, so a cp227-built pdflatex format
  prints bytes 128-255 verbatim even when no runtime `-translate-file` is
  given.  The footer makes `\write`, `\show` and diagnostics byte-faithful
  for active UTF-8 characters.  A schema-31 format has no footer and keeps
  TeX's ASCII `^^xx` default.
- Fresh format: `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  11,326,128 bytes, SHA256
  `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
  The known dump-statistics normalized tail difference is unchanged and is
  not caused by this fix.

## Tests

- `crates/lrs-vm/tests/format.rs::loaded_format_runs_everyjob_before_main_input`
  builds a format whose macro is clobbered before `\dump` and restored by
  `\everyjob`; the loaded run must see the restored meaning.
- `real_format_writes_raw_utf8_bytes` (ignored; requires a schema-32
  `LRS_REAL_FORMAT`) writes `Oscar Täckström` through `\write` and requires
  the exact UTF-8 bytes.
- Existing `format` and `trace` suites pass, including
  `format_reload_equivalence`, the active-tab `^^I` diagnostic and the
  multi-byte control-sequence traces.  Final `cargo test -j1 -p lrs-vm
  -p lrs-kpse`: 482 passed, 0 failed, 17 ignored; all 335 gated traces pass.
  The extra ignored test is the real-format UTF-8 write regression above.
- External probe `/home/philip/.cache/latex-rs-build-tmp/utf8probe/`
  compares raw and escaped forms, T1 and OT1, macros, aliases, groups,
  `\edef`, `\noexpand`, uppercase, and `\write` byte identity against
  `pdflatex`: gate 1/1, target 1/1, `bytes.txt` byte-identical.

## Exact Attention status

Run with the fresh schema-32 format and the unmodified corpus case, frozen
epoch (`SOURCE_DATE_EPOCH=946684800`), two reference passes:
`/home/philip/Developer/latex-rs-artifacts/utf8-token-fix-2026-11-13/attention-final/`.

- Every pass's aux/bbl/bcf/idx/ind/lof/lot/nav/out/snm/toc files match.
- All 15 normalized page content streams are identical (`target` 1/1).
- Page 12 is fixed; glyph counts match on every page and pages 1-12 have
  exact 144 dpi rasters.  The former shared T1 program/outline difference is
  gone.
- Remaining gate failure (next, unrelated blocker): five `/ExtGState`
  entries in form resources print `/CA` and `/ca` as `0.019607` where pdfTeX
  writes `0.019608` (pages 3, 4, 13-15).  Pages 13-15 consequently differ
  in raster.  This is a PDF numeric-rendering issue, not UTF-8 input or
  tokenization, and is reported rather than folded into this fix.

## Limits

- No claim of all-Unicode or arbitrary encoding support.  The covered input
  is ordinary UTF-8 source under the pinned LaTeX `inputenc`/`utf8.def`;
  invalid UTF-8 sequences remain handled as LaTeX errors.  Case-shifting
  raw multibyte characters (for example `\lowercase{Täckström}`) is a
  LaTeX/inputenc-level invalid-sequence error in both engines, not a
  supported Unicode case mapping.
- No source rewriting, font glyph substitution, host Unicode preprocessing
  or production TeX subprocess.
- The schema-32 footer only records pdfTeX's preloaded-string printability;
  it does not add a primitive or change the meaning of existing ones.

## Legacy printability reset correction

The integrated review found that schema31 inherited mutable host printability
from runtime TCX or a previous schema32 load. The loader now explicitly resets
legacy31 to ASCII, independently of both, while restoring the schema32 frozen
table as before. A unit tests TCX-like host settings and32-to31 reload history;
four CLI probes confirm31 writes ASCII `^^xx` with or without runtime TCX,
while32 writes its stored UTF-8 bytes with or without TCX. This is the declared
legacy compatibility rule, not an inferred bincode migration.
