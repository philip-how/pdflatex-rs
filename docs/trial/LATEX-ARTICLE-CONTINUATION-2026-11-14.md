# Loaded-format LaTeX article continuation: boundary research (2026-11-14)

Status: **research/diagnostic only.** Base `d0c0d78d2e00b9963775e4ee7820ee32c16db856`
(reviewed V3 compiled-source checkpoint profile). No production profile, guard,
schema, format or harness change. No independent-restart or LaTeX support claim;
no self-GO. Any code below is `#[cfg(test)]`-only and remains unmerged for later
review.

First actual UTC `2026-11-14T07:10:30Z`, final write `2026-11-14T07:31Z`,
Saturday. Manager-supplied pause `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`,
bound to `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next
`2026-11-16T00:55:00Z`, was not independently polled; that hard stop applies.
Manager notes and PLAN were read and not modified. Branch
`t3/latex-article-continuation-research`; one own target
`/var/tmp/latex-format-boundary-target`, `CARGO_INCREMENTAL=0`, `-j1`,
`TMPDIR=/var/tmp`.

Genuine retained format (not rebuilt):
`/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
`11326570 B`, SHA-256
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

## Fixture and baseline

New article fixture, SHA-256
`d00dcf33baa5a4886fff1bd028e36539071ceab583ea7df33b077905f0eab849`:

```tex
\documentclass{article}
\begin{document}
\def\savedmacro{SAVED-MACRO}
\newcount\savedcount
\savedcount=42
First paragraph uses \savedmacro{} and register \the\savedcount.\label{sec:first}

Second paragraph references \ref{sec:first}.

\end{document}
```

One native uninterrupted loaded-format run and two diagnostic runs used exactly
this source, `SOURCE_DATE_EPOCH=1763000000`, `FORCE_SOURCE_DATE=1`, no shell
escape, no external tool, no package beyond `article` and its normal
`l3backend-pdftex.def`. Native produced one valid PDF page, `26458 B`, log
`2763 B`, aux `66 B`; the single pass reports the expected undefined-reference
warning, so this is one-pass parity, **not** two-pass reference resolution.
Artifacts:

| artifact | native SHA-256 |
|---|---|
| `article.log` | `5f6e41ec1c84cc2f2cf8d662497fcc0026928dea0cb103b8303c4ccf8d375ceb` |
| `article.pdf` | `7609a1f8e4dc50948756e11d051368ceb43ce063601fc44933e60398b28ef17b` |
| `article.aux` | `b330e8117a80d4435e85d4984025467625fad3457603a9c930e771fadf73b184` |

## Boundary actually selected

The cfgtest hook fires at the top of `main_control_loop`, before the next token
fetch, only when:

- `!reswitch`, outer `VMODE`, empty `nest`, empty `cur_list.head/tail`;
- `total_pages == 0`, `page_contents == PAGE_BOX_THERE`, page head present;
- `page_total > \topskip` (excludes the transient empty `\hbox{}` that
  `\onecolumn`/`\clearpage` creates while `article.cls` loads);
- `in_open == 1`, empty parameter stack, conditional depth 0 and empty eqtb
  save stack.

Measured boundary:
`mode=1 nest=0 input_levels=4 files=4 page_contents=2 page_head=true total_pages=0`.
The page already holds the first paragraph; no page has shipped. `cur_list`
reports `mode=1 head=None tail=None prev_graf=0 clang=0 delim_ptr=None`.
The first attempt selected the class-loading empty box (`page_total=655360`,
i.e. exactly `\topskip`, with 19 input levels and 14 saved parameters); that
transient candidate was rejected by the final predicate.

## Measured production refusals at this real boundary

`validate_boundary` returned exactly (typed values, not guesses):

```
UnsupportedBoundary([
  Input("input stack has 4 levels, expected terminal + one file"),
  Input("top input is Macro(CsId(22229)), not the one main file"),
  Input("top input holds a live token list"),
  Input("top input file index 5 does not match in_open 1"),
  Input("buffer cursor is inconsistent: start=0 loc=6 limit=0 buffer=208"),
  Input("4 file records with in_open 1, expected one and one"),
  Environment("profile requires e-TeX and batch interaction"),
  Environment("profile requires INITEX mode"),
  Environment("format identity \" (preloaded format=pdflatex 2026.11.14)\" is not INITEX"),
  Host("1 output streams are open"),
  Output("output files were already created: [\"article.aux\"]")
])
```

Classification:

| refusal | captured in `FormatState`? | actual missing data? |
|---|---|---|
| 4-level input stack; top `Macro(CsId(22229))`, 142 tokens; file index 5 | yes: `input_stack` + one interned token table entry | no; guard is INITEX one-file/one-token-list conservative |
| `buffer start=0 loc=6 limit=0`, buffer 208 | yes: buffer/input cursor | no; the file-buffer formula is invalid for token-list input, not lost state |
| 4 `FileData` records with `in_open=1` | yes: all four records (`article.tex`, `article.cls`, `size10.clo`, `l3backend-pdftex.def`) | no; closed-file history is retained; guard demands exactly one record |
| interaction `3` (nonstop), though e-TeX and pdfoutput=1 | yes: `interaction` | no; loaded format restored its run interaction; profile requires batch |
| `vm.ini=false` | launch mode, not `State` | no; loaded format is not INITEX |
| `format_ident=" (preloaded format=pdflatex 2026.11.14)"` | yes | no; needs a distinct loaded-format identity, not INITEX acceptance |
| aux stream 1 open; `article.aux` created | **no** | **yes**: stream id, path, position, bytes and ownership are Host/runtime, not in the capsule |
| log open at position 1979 | yes via `LogIdentity` (name/path/len/prefix) | no |

The production profile's PDF/font/runtime guards did **not** fire. Measured at
the boundary: `pdf_doc=false`, PDF objects/images/imports empty, PDF font cache
pristine, `font_codes` unbound, expansion/VF runtime empty, color/graphics/
regex/marks/metadata pristine, `pdf_objects` last object/xform 0. `fonts=41`,
`font_param_tables=41`; 43 font dependencies all resolve (map, 10 TFMs, 10
PFBs, 14 recorded-absent VFs). The `Host` identity fields (clock, printing
limits, identity xord, xprn, epoch, log-openout policy, shell policy) are already
captured; they did not produce a refusal.

## State DTO / bincode / restore roundtrip

At the real boundary the diagnostic performed **one** ordinary path:
`State -> FormatState::capture -> bincode -> deserialize -> restore -> bincode`.
It is explicitly **SAME-PROCESS diagnostics, not an independent restart and not
support**. The same `Vm`/`Host` runtime was retained; no save group, token list,
input level, page node or stream was discarded to make the guard green.

Measured result:

- serialized `FormatState`: `8095047 B`;
- token-table entries: `19629`; eqtb meaning entries `30506`;
- reserialized fixed point: **equal**, byte-for-byte
  (`roundtrip_detail=serialized bytes are a capture/restore/capture fixed point`);
- restored `check_state` failure vector exactly equals the live vector;
- `SemanticNest::clang`/`delim_ptr` are serde-skipped; `clang=0` was restored
  explicitly and `delim_ptr=None` is the asserted boundary;
- `pdf_image_data`/`pdf_imports` are runtime-only and empty here.

Continuation then used the restored state in the same process. Its log, PDF and
aux are byte-identical to the separate uninterrupted native process:

```
compare native=article.log diag-state=article.log equal=true
compare native=article.pdf diag-state=article.pdf equal=true
compare native=article.aux diag-state=article.aux equal=true
```

This establishes serialized **State** coverage at this boundary under retained
runtime. It does not establish fresh-process continuation, because the aux
stream/log handle and launch identity were still inherited.

## Auxiliary stream measurement and actual handle replacement

At the boundary:

- open output stream IDs: `[1]`; path `article.aux`; stream position `8`;
- durable aux bytes: `8`, SHA-256
  `3345a075a22fb3bbc04567a1e5660ed0240d53f5881f458a2234dcd42a78d335`,
  exactly `\relax ` plus LF (the committed prefix);
- `created_out_files=["article.aux"]`; no input stream open; aux is not
  pre-existing (new job directory);
- log stream position/durable length `1979`.

A same-process boundary test flushed stream 1, checked position equals the
on-disk length, removed that handle and reopened the same path with
`OpenOptions::append(true)`, then continued the same article. Result:
`replaced stream 1 path=article.aux old_position=Some(8) preserved_bytes=8`,
and the final 66-byte aux remained byte-identical to native. So **on this flow**
ordinary append with a fresh handle suffices, because the committed prefix is
already durable and `stream_position == file_length`. This is a local
successful-I/O statement only: it does not promise crash recovery, observer
isolation, general binary/transaction semantics, or a pre-existing-path policy.

## Smallest next implementable slice

1. **Loaded-format article boundary contract:** one separate capsule/profile
   identity bound to the exact loaded-format path/hash and
   `format_ident=" (preloaded format=...)"; accept `vm.ini=false` only under
   that identity. Accept one active main file (`in_open=1`), retained closed
   `FileData` history and one active token-list input at positive outer VMODE
   with empty groups/conditionals/parameters, normal scanner, a page box and
   `total_pages=0`.
2. **One auxiliary output:** capture stream id, canonical path, durable prefix
   length/SHA-256 and stream position; require `position == durable length` and
   no buffered tail. On resume, revalidate the exact bytes/path, reopen append
   (never truncate), install the handle at the same id, and refuse a stream-id
   or path collision. Reuse the existing log-prefix capture.
3. **Red -> green acceptance:** RED is the measured refusal above. GREEN is a
   fresh-process resume from the captured capsule at this article boundary with
   unchanged source, producing byte-identical log/PDF/aux to native. Negative
   matrix: changed aux prefix, wrong/duplicate stream id, wrong path, pre-existing
   aux, more than one open output, `position != length`, nonempty PDF/font/PDF
   object runtime, group/conditional/scanner active, `total_pages>0`, changed
   source and unrecorded font/input lookup. Each must refuse with no PDF/aux
   writes and the committed log prefix preserved.

Remaining Host/Vm ownership needed for a fresh restart is therefore the aux
runtime object above plus the loaded-format launch identity; the log is already
owned. The PDF/font stores are not required at this boundary, but must remain an
explicit fresh-boundary precondition. No crash/observer/general transaction
guarantee is implied.

## Evidence and limits

Evidence directory:
`docs/trial/latex-article-continuation-2026-11-14/` (`article.tex`,
three run directories, `boundary.txt`, `focused.log`, `RESULTS.txt`,
`source-diff.patch`, `run.sh`, `MANIFEST.sha256`). Self-excluded manifest:
17 entries, SHA-256
`43df0cf2ce055e55d884450c3c55e2f362ec64623b162b9666390ee4b35c2bf8`.

Focused test only:
`checkpoint::tests::latex_loaded_article_boundary_diagnostic` —
**1 passed / 0 failed / 238 filtered**, one own target; no full suite, no format
build, no benchmark, no 108-document campaign. Source delta is `#[cfg(test)]`
diagnostic code only (three files); no retained binary/target/evidence was
modified. The test is same-process and the fixture is one short one-pass
article; no independent restart, editor/edit-prefix claim, multi-pass reference
resolution, other class/package, second shipout or production support is proved.
No PR or self-GO.
