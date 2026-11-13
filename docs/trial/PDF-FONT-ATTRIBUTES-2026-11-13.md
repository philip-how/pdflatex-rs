# pdfTeX font attributes and cmap package mappings (2026-11-13)

Status: **implemented, tested and replayed on exactly one paper**. Branch
`t3/pdftex-font-attributes-cmap-mappings`; source head
`f148056bcd4d6edf5de54cfb5a7037e777613946` (plus this report/commands-only
commit). Author `Philip Howard <161447541+philip-how@users.noreply.github.com>`.
Branch is unmerged and no PR/master/trial/sibling push was made.

Actual UTC start `2026-11-13T16:20:14Z`; report closed
`2026-11-13T17:00:30Z` (Friday, paid window open; outside Mon–Fri
`[01:00,04:00)` and `[06:00,10:00)`). The next scheduled pause is
`2026-11-16T00:55:00.000Z`
(`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`), far beyond this bounded run.

## Contract pinned from source and live oracle

Canonical WEB: `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`,
SHA-256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.
Matching TeX Live 2026 source:
`~/.cache/latex-rs-font6-ref/texlive-20260301-source/texk/web2c/pdftexdir/`.
Pinned oracle: `~/.TinyTeX/bin/x86_64-linux/pdftex` 1.40.29, SHA-256
`1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`.

The cmap package's pdfTeX path is exactly:

```tex
\immediate\pdfobj stream file {<encoding>.cmap}
\pdffontattr\font@name{/ToUnicode \cmap@lastobj}
\pdfnobuiltintounicode\font@name   % or \pdfgentounicode=0 fallback
```

`cmap.sty` probes `\pdffontattr` first and only uses `\pdfextension` when it is
absent. `\pdfobj stream file`, `\pdflastobj` and `\pdfgentounicode` already
existed, so the required pdfTeX additions are only `\pdffontattr` and
`\pdfnobuiltintounicode`.

Contract from source:

- `\pdffontattr` (`pdftex.web:35375-35383`, extension code 27): checks
  `\pdfoutput`, scans a font identifier, rejects `null_font` with
  `pdf_error("font", "invalid font identifier")`, scans an expanded
  general-text argument (`scan_pdf_ext_toks` = `scan_toks(false,true)`), and
  **replaces** `pdf_font_attr[k]` with `tokens_to_string`. It is a C array, not
  saved in `eqtb`, so group exit does not restore it and an empty argument
  clears it.
- `\pdfnobuiltintounicode` (`pdftex.web:35407-35415`, extension code 44):
  checks `\pdfoutput`, scans the font identifier, and sets the one-way
  `pdf_font_nobuiltin_tounicode[k]` flag.
- Both arrays are allocated/initialized in the dump and undump sections of
  `pdftex.ch` but are never written into the format (`pdftex.ch:183-215`,
  `:302-334`). A genuine format load starts every slot empty/false.
- `<Output fonts definition>` (`pdftex.web:20103-20121`) merges attributes
  between a representative font `i` and each used alias `k` with
  `pdf_font_num[k] < 0`: an empty side receives the nonempty side; if both are
  nonempty and differ it emits `pdfTeX warning (\pdffontattr): fonts ...
  have conflicting attributes; I will ignore the attributes assigned to ...`
  and keeps both arrays as they are.
- `writefont.c:546-590` writes the built-in ToUnicode object first
  (`fixedgentounicode > 0 && !pdffontnobuiltintounicode[fo->tex_font]`), then
  `/ToUnicode n 0 R` if generated, then `pdfprint(pdffontattr[fo->tex_font])`
  and a newline immediately before `pdfenddict`. Custom attribute bytes are
  therefore printed **after** the built-in entry; a custom `/ToUnicode` can
  intentionally produce a duplicate key and wins in readers that keep the last
  key.

Live-oracle probes (pinned pdfTeX, raw files under
`probe/` in the evidence cache) confirmed the source reading:

| probe | oracle result |
| --- | --- |
| three same-TFM sizes, attrs on size 1 and 2 | one font object; warning; representative `/AOne` still written |
| alias attr only, representative empty | one font object carrying the alias bytes |
| two aliases, representative empty | ascending alias order copies first alias, then warns on second |
| attribute set inside `{}` | persists (no save stack) |
| attribute then empty attribute | erased |
| macro argument | expanded before storing |
| built-in ToUnicode + custom `/ToUnicode 999 0 R` | built-in first, custom second (duplicate key) |
| `\pdfnobuiltintounicode` after shipout | suppresses the built-in CMap of the still-unfinished document |

## Implementation

- `crates/lrs-vm/src/pdf/font_attr.rs`: runtime-only `FontAttrStore` for
  `pdf_font_attr`/`pdf_font_nobuiltin_tounicode`, plus the source alias merge
  and conflict warning. It lives outside serialized `State`, is reset by
  `load_format`, and is keyed by internal `FontId`.
- `crates/lrs-vm/src/pdfext.rs`: `\pdffontattr` (extension 27) and
  `\pdfnobuiltintounicode`. pdfTeX's public source code for the latter is 44,
  but the pre-existing native-only `\partokenname` already owns modifier 44.
  Primitive and let-alias meanings persist their numeric modifier; using 45
  preserves old schema-33 formats' stored `\partokenname` dispatch at 44. A fresh format
  registers the new public name by name.
- `crates/lrs-vm/src/print.rs`: `\meaning` now prints `\pdffontattr` and
  `\pdfnobuiltintounicode`, matching the oracle trace.
- `crates/lrs-vm/src/pdf/mod.rs`: built-in ToUnicode is suppressed only for the
  representative font with the flag; custom bytes are appended verbatim after
  all built-in dictionary entries, byte-for-byte (not UTF-8 decoded).
- `crates/lrs-vm/src/lib.rs`, `dump.rs`: runtime field initialization and
  format-load reset. Attribute placement follows the existing same-TFM
  map-identity resource sharing, including automatically expanded fonts.

No schema bump: every changed value is a runtime-only pdfTeX C array, exactly
like the adjacent `pdf_font_*` arrays. Old schema-33 headers are still accepted;
the fresh format adds the new public primitive names.

## Permanent tests

- `crates/lrs-vm/tests/pdf/m3x-fontattr-cmap.tex` + committed oracle PDF:
  general/grouped/empty attributes, same-TFM size aliasing, conflicting alias
  warning with representative bytes, built-in/custom ToUnicode order, cmap
  package OMS/OML CMap objects for `∙`, `𝑟`, `𝑚`, a normal font's builtin CMap
  left untouched, and an automatically expanded `cmr7` resource shared with its
  base. The test runs `pdf-verify.py` (streams/raster), `pdf-fonts.py`
  (identity/encoding/widths/ToUnicode) and additional strict attribute checks.
- `16-pdf-fontattr-args` and `16-pdf-fontattr-invalid`: live-oracle traces for
  the public meanings and the fatal null-font error.
- Unit tests: empty replacement, reset, and a real `.lfmt` round trip proving
  attributes are cleared while `GlyphToUnicode` persists.
- Focused results during development: font-attribute unit tests 4/4; PDF
  fixture 1/1; trace suite 340/341 (one pre-existing, ungated
  `15-page-tracingoutput` mismatch; all gated traces pass).
- Final source suite:
  `cargo test -j1 -p lrs-vm -p lrs-kpse` →
  **547 passed, 0 failed, 21 ignored** (568 total). Known font-6 ignored RED was
  not touched or waived.

## Genuine format and binary

- Fresh format built by `scripts/vm-latex-fmt.sh none` with the release binary
  and the real `pdflatex.ini`; no patch, stub or fallback. Retained at
  `/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt`,
  `11,326,528` bytes, SHA-256
  `a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224`,
  schema 33. The previous genuine format (SHA
  `c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`) was
  not overwritten.
- First normalized format-log difference is the known dump-statistics tail at
  line 1399 (`\font\nullfont=nullfont` vs `31005 strings ...`); everything
  before it matches. Raw logs and `first-diff.txt` are in the evidence cache.
- Release binary `target/release/lrs-vm`, `4,107,040` bytes, SHA-256
  `db045b8c265366c57d03c01779c31a2ab3995092cf5301ee28e1a893c1274ab8`.
- New binary + old genuine format: loads, still has `\partokenname`, and reports
  `\pdffontattr`/`\pdfnobuiltintounicode` undefined. New binary + fresh format:
  both defined. This is the declared old-format behavior; no old format
  magically acquires new names.

## One bounded 14493 replay

One fresh source-only replay of `arxiv-2611.14493` with the new format, using
the reviewed stage-5 driver's public `prepare`/`build`/`compare_pdfs` path and
immutable reference locks (`run_14493_replay.py`; no pilot/harness edit). Frozen
environment `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
`LC_ALL=C`, `TMPDIR=/var/tmp`, 120 s timeout, `-no-shell-escape`, exactly three
locked passes.

- Result: `passed`; **10/10 pages**, 3/3 passes, **0 TeX errors**, gate PDF,
  target and all 11 auxiliary-suffix presence/hash/byte checks exact on every
  pass. Candidate PDF SHA-256
  `8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f`
  (585,407 bytes); reference retained PDF SHA-256
  `8990b4254559772f39412e313105ec545abb895e5dbca86c3c99d191a8958ea6`
  (577,493 bytes). Byte equality is not claimed; gate/target/raster/structure
  match.
- All ten page-target token counts are identical; `issues` is empty;
  `first_font_divergence`, `first_gate_divergence` and
  `first_target_divergence` are null.
- Candidate and reference now expose the same CMaps:
  `TeX-MI-H`, `TeX-OMS-0`, `TeX-OT1-0`, `TeX-OT1TT-0`,
  `TeX-cmr10-builtin-0`, `TeX-cmr9-builtin-0`,
  `TeX-tcrm0900-cm-super-ts1-0`. Extraction contains U+2219 (`∙`), U+1D45F
  (`𝑟`) and U+1D45A (`𝑚`) in both.
- Source-owned `main.bbl` was present before pass 1 and after every pass:
  6,381 bytes, SHA-256
  `1ae83830451234361e30c6066c87581deae9da23ce3be5a0a36c48644ec85c2f`;
  no external tool ran in the candidate (`candidate_external_tool_runs = 0`).
- Source, prepared tree and immutable reference artifacts verified unchanged
  after the run.

Raw replay root:
`/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/replay-14493/`.

## Evidence manifests

- Raw evidence (probes, format logs, replay PDFs/logs/aux snapshots, full-suite
  log): 95 files, self-excluded manifest SHA-256
  `23eecb4f5cf4550539916253c5e374c3853ebcef109a10a19b12d5667978489a`.
  Root:
  `/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/`
  (`raw-sha256.txt` is excluded from its own listing).
- Committed helper directory
  `docs/trial/pdf-font-attributes-2026-11-13/`: `commands.sh`,
  `run_14493_replay.py`, and self-excluded `SHA256SUMS`.

## Remaining limits / not claimed

- Only the pdfTeX primitives actually required by the cmap source path were
  added. LuaTeX's unrelated `\pdfextension`/`\pdffeedback` family is not
  emulated, and no broad font-query wrapper (`\pdffontname`,
  `\pdffontobjnum`, `\pdffontsize`) was added.
- The new format is required for the new primitive names; the old schema-33
  format correctly lacks them. No fake serde-default compatibility was added.
- Known dump-statistics-tail difference and known font-6 ignored RED remain
  untouched.
- Only 14493 was replayed. No other case, 49/65/76 corpus rerun, reference
  campaign, performance claim, merge or PR is claimed.
- This branch remains unmerged pending one focused manager review.
