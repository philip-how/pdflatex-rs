# M3.0: persistent `\pdfglyphtounicode` map

Status: **M3.0 implemented and verified on this slice, no PDF writer.**
Combined integration: `M3-INTEGRATION.md`; the merged tree takes fresh
schema 17, while this standalone slice recorded schema 14.
Branch `t3/pdfglyphtounicode-persistence`, based on reviewed main `238cbba`
(format schema 12, PASSING=290).  The persistent map uses **format schema
14**; schema 13 is reserved for the separate leaders layout and is rejected
by this tree.  This document is the focused M3.0 record; it does not approve
or describe the M3.1 shipout design.

## Contract

`\pdfglyphtounicode` is an immediate, **global** map update, not a whatsit
and not a shipout-time action.  Group exit does not restore it, `\immediate`
before it is harmless (the non-file extension is backed up and executed
normally), and `\let` aliases work because the primitive has an ordinary
extension meaning.

Source: `pdftexdir/tounicode.c:61-131` (`deftounicode`) and
`tounicode.c:497-556` (`dumptounicode`/`undumptounicode`), called from
`pdftex.web:35355-35368` (`glyph_to_unicode`).  Both arguments are expanded
balanced general text (`scan_pdf_ext_toks` = `scan_toks(false,true)`,
`pdftex.web:34159-34162`) converted with `tokens_to_string`
(`pdftex.web:15777-15786`).  The fetched trunk source identifies itself as
pdfTeX 1.40.29 (`pdftex_revision=="29"`, `pdftex_version_string=='-1.40.29'`),
matching the pinned binary.

Storage is `crate::tounicode::GlyphToUnicode`, a `BTreeMap<Vec<u8>, ...>`
inside `PdfState` (therefore inside `FormatState`).  It is not a Host cache
and the glyph-list files are not reloaded at run time.

### Keys

- Exact bytes, never normalised, case-folded, UTF-8-validated or trimmed.
- `tfm:<font>/<glyph>` is an ordinary key; the real format has 953 such
  entries.  Trailing spaces and non-UTF-8 bytes are distinct keys.
- C `makecstring`/`strlen` semantics: the key and value stop at the first
  NUL byte.
- Empty names and the exact name `.notdef` are rejected with the parser
  warning; no entry is created or changed.

### Values (`glyph_unicode_entry.code`)

The tagged Rust value is `Numeric(u32) | RawHex(Vec<u8>) | Undefined`.

- `Numeric(code)`: one all-uppercase-hex token in `[0, 0x10FFFF]`,
  including surrogate code points (`D800` is accepted).  Future ToUnicode
  emission applies `utf16be_str` (`tounicode.c:171-188`): `1F600` becomes
  the surrogate pair `D83D DE00`.
- `RawHex(digits)`: the value contained at least one ASCII space.  The
  stored bytes are the **exact uppercase hex digits with every space
  removed**.  This is deliberately not a Unicode scalar list or a
  `Vec<u16>`: `0041 00` stores `004100`; `1F600 0041` stores the
  nine-digit `1F6000041`; `1 2` stores `12`; `0041  0042` stores
  `00410042`.  Odd digit counts are legal and survive.
- `Undefined`: a syntactically valid numeric value above U+10FFFF.  The
  parser warns `ToUnicode: value out of range [0,10FFFF]: ...` and
  **replaces** an earlier usable entry with `Undefined`; a later valid
  assignment replaces it again.  An overflowing unsigned long saturates at
  `FFFFFFFFFFFFFFFF` exactly like glibc `sscanf("%lX")`.

Edge spaces follow C: leading spaces are skipped before validation and
trailing spaces are trimmed for the scan; internal ASCII spaces select the
raw form and are removed.  A tab or any other non-`[0-9A-F]` byte is
invalid (only upper-case A-F is accepted, so `abcd` warns and preserves the
old value).  Invalid input (empty value, malformed value, empty name,
`.notdef`) warns and preserves the old entry; it is not a deletion request.

Assignment-time warnings are the only warnings emitted by the M3.0 slice.
The M3.2 writer (`M3-FONTS.md`) now emits
`no GlyphToUnicode entry has been inserted yet!` once when
`\pdfgentounicode>0` and the map is NULL.  `GlyphToUnicode` has no separate
initialized flag: an empty map is treated as NULL.  A non-null empty tree is
unreachable through `deftounicode` (invalid input never materializes the
tree), and undump count 0 restores NULL, so this is observationally
equivalent to `tounicode.c` in the pinned source.

## Format persistence

`PdfState` gained `glyph_to_unicode`; `FormatState` already captures the
whole `PdfState`, so the table is serialized with every value variant and
exact key bytes.  On this standalone slice `dump::VERSION` was **14**; the
combined leaders + map + shipout tree takes **17** and rejects 0..=16.  In
both layouts the header check rejects every other version.  The rejection test covers 0 through 13, including the
reviewed schema 12 and the reserved leaders schema 13.  A future combined
leaders + map layout must take a fresh version (15), not reuse 14.

Tests cover: all three value variants, numeric/surrogate/non-BMP values,
raw odd/even digit strings, duplicate replacement, malformed/empty
preservation, out-of-range replacement, lower-case rejection, `.notdef` and
empty names, font-qualified keys, non-UTF-8 keys, group exit, expanded
arguments, `\immediate`, `\let`, EOF runaway diagnostics, DTO bincode
round-trip, `FormatState` snapshot round-trip, and a real `.lfmt` written by
`store_fmt_file` and reloaded by `load_format`.

Live traces (generated by `pdftex -ini -etex`, gated in PASSING):

- `16-pdf-glyphtounicode-args` — expanded arguments, duplicates, raw odd
  length, surrogate and non-BMP numeric values, namespaced key, trailing
  space key, `\immediate`, group, `\let` alias.
- `16-pdf-glyphtounicode-warnings` — lower-case, empty, `ZZZZ`, `.notdef`,
  empty name, out-of-range numeric (including leading zeroes and
  saturation), empty value, edge/internal spaces.
- `16-pdf-glyphtounicode-eof` — missing second argument: runaway text,
  `???` scanner diagnostic, parser warning, emergency stop.

`cargo test -p lrs-vm -p lrs-kpse` is green.  `PASSING` is **293**
(290 reviewed gates plus these three).  The format-reload equivalence test
still runs every gated trace twice.  The scanner diagnostic fix needed by
the EOF trace also makes `print_cs`/`sprint_cs` print pdfTeX's `???` for
`cur_cs = 0`, and `runaway` now prints the partial `scan_toks` list for
absorbing/defining scans.

## Real format result (measured)

`scripts/vm-latex-fmt.sh none` with `KEEP=1`, using the release binary and
the real `pdflatex.ini`:

- The unstubbed run gets past `latex.ltx:22488`, reaches `Beginning to
  dump on file pdflatex.fmt`, and writes `pdflatex.lfmt`.
- Measured `.lfmt` size: **11,317,622 bytes**.  Oracle `pdflatex.fmt`:
  2,314,282 bytes.
- First normalized log difference: line 1399/1400, where pdfTeX prints its
  dump memory-statistics block (`31005 strings ...`, `437592 memory
  locations ...`, `29237 multiletter control sequences`, ...) and this
  engine does not.  This is the previously known dump-statistics gap, not a
  `\pdfglyphtounicode` error.  Later normalized differences are the same
  dump tail (font-info words, hyphenation-trie lines, `No pages of output`
  and PDF statistics) and the expected `.lfmt` versus `.fmt` filename; they
  are not glyph-map errors either.
- Loading that actual `.lfmt` through the public `load_format` API and
  inspecting `vm.pdf.glyph_to_unicode` gave **5,617 unique entries**:
  5,404 `Numeric`, 213 `RawHex`, 0 `Undefined`, 953 `tfm:` keys.  This is
  the expected result of 5,505 `glyphtounicode.tex` calls plus 132
  `glyphtounicode-cmex.tex` calls = **5,637 calls**, with 20 duplicate keys.
  `ff` is `RawHex("00660066")`, `Digamma` is `RawHex("D875DFCB")`, and
  `tfm:cmbsy10/heart` is `Numeric(0x2661)`.
- Measured reload time of that file in the release scratch inspector:
  **27.937 ms**.  This is one measured load on this machine, not a promise
  about format-load performance.

## Remaining gap

- No shipout, PDF objects, content streams or ToUnicode CMap emission yet;
  an article still needs the M3.1/M3.2 writer.  This slice does not claim
  generated CMap equality, only the persistent source table.
- The real format log still differs at the known dump-statistics block.
  M1 acceptance (article output, format reload acceptance) is not claimed.
- M3.2 must consume the table by glyph name, including `tfm:<font>/<glyph>`,
  suffix/components and `uniXXXX` fallbacks; the storage API exposes exact
  keys and values for that work but does not implement it here.

## Sol-high diagnostic review corrections

The mapping parser, exact-byte table and real format persistence passed the
completed review. Four diagnostic defects were corrected: pdftex_warn no
longer changes error history, the emulated pdftex invocation identity is
independent of the resolver's progname override, warning bodies truncate at
1023 bytes like vsnprintf, and print_cs(0) prints IMPOSSIBLE while sprint_cs(0)
retains ???. New terminal/API checks and a long-warning live log regression
pass; full VM/kpse/trace/reload checks are green (PASSING=294).

Manager independently rebuilt the genuine LaTeX format (both engines exit0,
comparison exits1 on the dump-statistics tail), measured11317622bytes, and
loaded that actual file through Vm::load_format:5617entries,5404numeric,
213raw,953font-qualified,0undefined. A debug load measured376.935ms; this
is distinct from the earlier release27.937ms and review58.8ms measurements.
No same-build comparative performance benchmark or PDF/CMap parity is claimed.
