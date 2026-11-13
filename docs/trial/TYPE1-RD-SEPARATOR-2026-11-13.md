# Type 1 `RD` / `-|` separator repair (2026-11-13)

Scope: this is the implementation report for the narrow generic Type 1
CharString dictionary parser repair diagnosed in
`STAGE7-FONT-RESIDUAL-DIAGNOSIS-2026-11-13.md`.  The change is confined to
`crates/lrs-vm/src/pdf/type1subset.rs`, additive regression tests, one new PDF
fixture and its committed pinned oracle.  No math-mode/scan/registry/dump file,
format, prelude, normalizer, comparer, tolerance, encoding or existing map was
modified.  No full paper or corpus was rerun and no acceptance/pass claim is
made beyond the tests listed here.

## Pinned inputs and retained state

| input | SHA-256 |
|---|---|
| base source `fb480ed` (stage-7 docs merge; supplied 549/0/23, schema 33) | commit only |
| canonical `pdftex.web` | `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6` |
| pinned `writet1.c` (TL2026) | `cb571e8a79c84988c0e6974c0fb8b92e035bf8c4cefe6c6c58cdb16f7999feb0` |
| oracle `pdftex` 1.40.29 | `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b` |
| retained pre-fix `lrs-vm` (`bibline-05280-target/debug/lrs-vm`) | `caf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9` |
| genuine schema-33 `pdflatex.lfmt` (`pdf-font-attributes-2026-11-13`) | `a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224` |
| fixed `lrs-vm` (`type1-rd-separator-target/debug/lrs-vm`) | `bc646a8257f132c36ed1e33ff99f720b2b5a52a34dbae0ec6b558cfb1b239bab` |
| new fixture oracle PDF, 27430 bytes | `10da4ea7fd66b2c4b58f0fb823a45b10b101ab54a4a7c3f8c5492d6c2ad1c7be` |
| new fixture candidate PDF, 27394 bytes | `535b236bdc1513ae25e5156736924fb9e290c6b5e3edd7f4b96085970474af97` |

The retained pre-fix binary and the genuine format were re-hashed after all
runs and are unchanged.  The format was reused as-is; no new format was built
and no schema/version change was made.

## Source contract

`writet1.c::t1_getline` (pinned source lines 402-441) detects the four-byte
suffix `" RD "` or `" -| "`, sets `cs_start` to the current line index
immediately after that single separator space, and then reads exactly
`t1_cslen` bytes through `t1_getbyte`.  `cs_store` (lines 960-1005) copies
`cs_start - 4` through `cslen` bytes, i.e. the token plus exactly one
separator space plus the encrypted payload.

Two consequences define the contract:

1. The separator is a header byte.  Exactly one whitespace byte after the
   two-character token belongs to the ` RD `/` -| ` suffix.
2. The next byte is CharString payload even when it is `0x20`, tab, CR or LF.
   Header normalization stops at the separator; the old `while data[pos] ==
   b' '` loop wrongly skipped every space, so a payload-leading `0x20` was
   deleted and one suffix byte was appended.

The implementation now consumes exactly one space or tab after the token,
rejects a missing separator (including a line ending) and a non-two-byte
token with typed errors, and uses a checked length addition so an overflowing
or truncated `cslen` cannot index out of bounds or panic.  Zero-length entries
remain structurally valid with their separator and following-line framing.
Subset marking/validation, stack checks, Subr closure, glyph selection and
embedding policy are untouched.

Canonical source references:
`/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`,
`~/.cache/latex-rs-font6-ref/texlive-20260301-source/texk/web2c/pdftexdir/writet1.c`.

## Observed real-font cases

All five installed physical programs have a first encrypted CharString byte of
`0x20`.  Source bytes and decryptions were produced independently of the Rust
parser (`probe_fonts.py`, `probe_old_parser.py`; raw output below).

| font | PFB SHA-256 | glyph | token | lenIV | header |
|---|---|---|---|---|---|
| `xyatip10` | `3d190a3d66ada9b17aad5ac549097410f9687ac6d8035710a3f2fdfbb83081a2` | `d124` | `RD` | 4 | `/d124 78 RD ` |
| `xybsql10` | `153d4ae0fe0df8b28ef2222e6edd2ea1992dd8db0adc9f54da490a185930288c` | `d124` | `RD` | 4 | `/d124 65 RD ` |
| `xybtip10` | `456c4ddf017eb8591d4a348a3dfa2724a45dde21e0cc6b3293d80e47b92021fb` | `d124` | `RD` | 4 | `/d124 79 RD ` |
| `xydash10` | `d610786201b2901e75657c392f37046398f074e0593b8d68eda18a700a3cb439` | `a116` | `RD` | 4 | `/a116 73 RD ` |
| `sfti1200` | `8f2534dca5f990f3cc4e79287c7103636fc167c349acef54e0d84622d9d03b02` | `divorced` | `-|` | 0 | `/divorced 316 -| ` |

Correct decrypted first bytes (including the `lenIV` prefix):

```
xyatip10 d124      30 ee d3 e4 77 8b 0d 77 af 01
xybsql10 d124      30 ee d3 e4 fb ba 8b 0d 78 b3
xybtip10 d124      30 ee d3 e4 77 8b 0d 8b f7 de
xydash10 a116      30 ee d3 e4 77 f8 89 0d 78 f7
sfti1200 divorced  30 ff 00 00 50 0f b4 0c 0c 0d
```

With the old skip-all-spaces behavior the data start is one byte late and
decryption after the `lenIV` prefix begins:

```
xyatip10 d124      5a 8b 5b 8c 40 67 c5 a2 4d 98  -> ten numbers, then vmoveto
xybsql10 d124      6a 08 e1 5b 7c 94 ...
xybtip10 d124      5a 8b a7 a8 1f f8 ...
xydash10 a116      29 0e 61 a7 36 22 ...
sfti1200 divorced  49 05 07 83 5f 35 57 2a 42 4c ...
```

The retained pre-fix binary reproduces each exact failure on a one-glyph
source and exits 1 without a PDF; the fixed binary exits 0 with a one-page PDF:

| font | pre-fix fatal | fixed |
|---|---|---|
| `xyatip10 d124` | `CharString stack has 10 entries, command 4 needs 1` | exit 0 |
| `xybsql10 d124` | `CharString stack has 1 entries, command 8 needs 6` | exit 0 |
| `xybtip10 d124` | `CharString stack has 3 entries, command 3 needs 2` | exit 0 |
| `xydash10 a116` | `CharString command not valid: 28` | exit 0 |
| `sfti1200 divorced` | `CharString stack has 1 entries, command 5 needs 2` | exit 0 |

`xyatip10 d124` is the exact first fatal observed in the 01700 stage-7 run.

## Regression coverage

New unit tests in `type1subset.rs`:

- `charstring_entries_keep_data_leading_whitespace`: synthetic `RD` and `-|`
  entries whose data begins with `0x20`, tab, CR, LF or a single whitespace
  byte; zero-length entry; tab used as the separator byte.  Every payload byte
  is preserved and the following entry still parses at the right offset.
- `malformed_charstring_entries_are_typed_errors`: truncated payload, missing
  separator (LF and CRLF), one-byte token, missing length and a u64-overflowing
  length all return typed errors; zero-length framing stays valid.
- `subset_preserves_charstrings_encrypted_to_leading_space`: end-to-end
  `subset_program` with a valid CharString whose first encrypted byte is
  `0x20`, for both `RD` and `-|`, checking the rewritten private dictionary
  carries the exact payload.

New real-font fixture:
`crates/lrs-vm/tests/pdf/m3x-type1-rd-separator.tex` plus an additive
`m3x-type1-rd-separator.d/pdftex.map` (five installed Type 1 mappings) and the
new pinned oracle `crates/lrs-vm/tests/pdf/oracle/m3x-type1-rd-separator.pdf`
(`10da4ea7...`).  The fixture paints `xyatip10/xybsql10/xybtip10 d124`,
`xydash10 a116` and `tcti1200` (physical `sfti1200.pfb`) TS1 code 99
`divorced`.  It is middle-free: no `\middle` primitive or TeX-undefined path is
involved.

Live baseline vs fixed, identical fixture source and map:

- retained pre-fix binary: exit 1, no PDF, exact
  `CharString stack has 1 entries, command 5 needs 2`;
- fixed binary: exit 0, one-page PDF; `scripts/pdf-verify.py` reports page,
  MediaBox, normalized content streams and 144 dpi rasters match the pinned
  oracle; `scripts/pdf-fonts.py` reports identity, encoding, Widths and
  ToUnicode match.

`font_object_facts` verifies exact subset program bytes and a matching
descriptor name/bbox/CharSet profile against the pinned oracle. Complete
descriptor metrics are not asserted exact; inherited `/StemV` differences
remain (for example, XYATIP: oracle 40, native 0). Program byte counts and
SHA-256:

| program | bytes | SHA-256 |
|---|---:|---|
| `SFTI1200` | 15286 | `89474c2451b8127a5c9bf09660fe868ed7d2f21026639dc3fd5443cecf37a4fa` |
| `XYATIP-Medium` | 2037 | `aec09287a90210c2543c629d49cd62304d3f7e34e64ac6cb9d207a2637c6bf1b` |
| `XYBSQL-Medium` | 1989 | `dcdc3e395bd38e78b202310bff0faa506a57f89b0fb3331b17dda9c71e0b0558` |
| `XYBTIP-Medium` | 2052 | `c2fc98941c8e85f131cb720167bec89d73e855e3095f6380cd6c68190663ad88` |
| `XYDASH-Medium` | 2060 | `efa5cc8117641e3effcad75ea4d778a0b114ed8857aeea343f7924f0ffdc82cc` |

Exact descriptor `/CharSet` strings also match: `/d124` for the three xyatip/
xybsql/xybtip faces, `/a116` for xydash, `/divorced` for SFTI1200.  Candidate
and oracle full-PDF bytes are not identical (`535b236b...` vs
`10da4ea7...`) and no PDF-byte equality is claimed; the font programs,
tested semantic font profile, streams and rasters match.

## Genuine-format middle-free reproduction

In addition to the committed INITEX fixture, the same five glyph selections
were run as a minimal `article` document with the existing genuine schema-33
format `a14707ec...` (reused, not rebuilt).  Both the oracle `pdflatex` and
`lrs-vm -fmt=...` exit 0 with a one-page PDF:

| engine | exit | PDF bytes | PDF SHA-256 |
|---|---:|---:|---|
| oracle `pdflatex` 1.40.29 | 0 | 34562 | `2737d1d3dc444a2dbb54acf959a90c5a4883b74fd34dee5ddb7c98fa0cae8c0e` |
| fixed `lrs-vm` | 0 | 34470 | `9e554e422f62c9c0369f63cb57a98f11b3a35feac870903851b5a6f074bc37bb` |

`scripts/pdf-verify.py` passes (page, MediaBox, normalized streams, 144 dpi
raster) and `scripts/pdf-fonts.py` passes (identity, encoding, Widths,
ToUnicode). Every subset program (CMR10 plus the five Type 1 faces) is
byte-identical to the oracle, and descriptor name/bbox/CharSet profiles match.
Complete descriptor dictionaries are not byte-identical: inherited `/StemV`
differences remain. The five program hashes are the same as the table above.  This is the middle-free real-format proof for the parser
repair; the 01700 paper itself was not rerun.

## Supplied suite

One run of `cargo test -j1 -p lrs-vm -p lrs-kpse` on the tested source:

```
553 passed; 0 failed; 23 ignored
```

That is the supplied base 549 passed / 0 failed / 23 ignored plus the three
new unit tests and one new `pdf_shipout` test; ignored groups are unchanged.
No Python test run was needed (no Python file changed).  Log:
`full-suite.log` SHA-256
`2d9d7fbd3c8c7316dd292bcc0ee19a2a43f6029fc99151efb0233f3f4d70ec02`,
copied to the raw cache.  Build used one job, own HOME target, `TMPDIR=/var/tmp`;
no retained binary/format was overwritten.

## Explicitly deferred / not claimed

- **01700 full paper was not rerun.**  The base still has the independent
  missing e-TeX `\middle` primitive (46 TeX errors, first `Undefined control
  sequence` at `\middle`); whole-paper acceptance remains blocked until that
  separate reviewed union lands.  This report claims only the middle-free
  parser case and the five real glyphs above.
- **02010 is not touched.**  Its CMEX10 outline-fingerprint difference was
  diagnosed as a legitimate glyph-inventory difference from the missing
  `\middle`/braket fallback (39 common CharStrings and Subr closures
  byte-identical; reference-only `vextendsingle`), not a font-program rewrite.
  No writer/font-program change is made for it here.
- No math-mode, scanning, registry or dump changes; no package/paper source
  fix, no lookup/font substitution, no embedding fallback/stub/empty glyph, no
  oracle rewrite, no stack-error suppression and no subset-validation
  weakening.
- No full-reference build, format rebuild, corpus rerun, 108/100-document or
  native-acceptance claim, no performance claim.  14505 remains RED, 08149
  still has no verdict, and the font-6 known gap is unchanged.  No gate waiver
  or history change.

## Evidence

Committed support directory
`docs/trial/type1-rd-separator-2026-11-13/`:

- `commands.txt` — exact build/test/probe commands;
- `results-summary.txt` — counts, per-font outputs and program hashes;
- `source-bounds.txt` — exact pinned `writet1.c` 402-441 and 960-1005
  excerpts plus the repaired Rust lines;
- `probe-fonts.txt`, `probe-old-parser.txt` — source boundary/decryption raw
  results;
- `oracle-font-facts.txt`, `candidate-font-facts.txt` — live PDF font objects;
- `real-format-{verify,fonts}.txt`, `real-format-{oracle,candidate}-font-facts.txt`
  — genuine-format pair comparisons (raw PDFs and logs stay in the raw cache);
- `baseline-fixture.stdout`, `fixed-fixture.stdout`;
- `probe_fonts.py`, `probe_old_parser.py`, `probe_pdf_fonts.py`;
- `manifest.sha256` — self-excluded manifest of the committed support files.

Raw evidence (outside git):
`~/.cache/latex-rs-build-tmp/type1-rd-separator-2026-11-13/`, including the
full-suite log, all per-font baseline/fixed logs and probe scripts.  Its
self-excluded `raw-sha256.txt` manifest hash is recorded in
`manifest.sha256` in the committed support directory.

No `MANAGER-NOTES.md` or `PLAN.md` edit was made.
