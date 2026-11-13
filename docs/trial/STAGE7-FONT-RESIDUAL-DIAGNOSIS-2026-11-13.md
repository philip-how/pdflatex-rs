# Stage 7 font residual diagnosis (2026-11-13)

Scope: the two remaining stage-7 native-pilot font failures. This report is
diagnosis and reproduction only. No engine, harness, vendor, Cargo, format,
golden, normalizer, tolerance or budget file was edited; no Rust build or full
corpus paper was rerun; no acceptance or pass claim is made.

## Pinned inputs and result

| input | SHA-256 |
|---|---|
| retained `lrs-vm` (`bibline-05280-target/debug/lrs-vm`) | `caf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9` |
| genuine schema-33 `pdflatex.lfmt` | `a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224` |
| oracle `~/.TinyTeX/bin/x86_64-linux/pdftex` 1.40.29 | `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b` |
| canonical `pdftex.web` | `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6` |
| pinned `writet1.c` (TL2026 source) | `cb571e8a79c84988c0e6974c0fb8b92e035bf8c4cefe6c6c58cdb16f7999feb0` |
| 01700 reference PDF (28 pages) | `60f69ff7c13dbeee35c869ddb870dce80e7246d80a9cc87df376b56b4b36e0c8` |
| 02010 reference PDF (27 pages) | `7d66687a4a648faada7fea62f18704ed3874ec707ac16574768255c8ff99bf4c` |

Both pins were re-hashed after the probes and are unchanged. `MANAGER-NOTES.md`
and `PLAN.md` were not edited.

Result:

- **01700 root is a generic Type 1 CharString dictionary parser gap**, not the
  missing `\middle` primitive, not different glyph selection from math
  recovery, and not an unrelated latent font. The failing physical glyph is
  `d124` in `xyatip10.pfb`; its first encrypted byte is `0x20`, and our parser
  consumes that byte as separator.
- **02010 root is a delimiter layout difference caused by the absent e-TeX
  `\middle` primitive**: `braket.sty` falls back to a `\vrule` for `\Set`
  middle bars. The CMEX10 outline fingerprint difference is a legitimate
  glyph-inventory difference (`vextendsingle` absent), not a rewritten outline
  program. The two roots are independent.

## 01700 — exact physical font, glyph and stack failure

Retained facts: candidate exit 1 after page 28; 46 TeX errors, first
`! Undefined control sequence.` at `\middle`; no candidate PDF; final line
`lrs-vm: CharString stack has 10 entries, command 4 needs 1`.

An independent read-only `t1_interp` scan of every CharString in the 36 Type 1
fonts loaded by the 01700 reference run found **zero** standalone stack
failures (`probes/01700-t1-scan.json` is `[]`). A byte-for-byte Python mimic of
`lrs-vm`'s `type1subset.rs` parsing, compared against fontTools' independent
t1Lib decryption, found exactly five parser mismatches in five fonts
(`probes/01700-parser-mimic.txt`):

| font | glyph | first data byte | engine parse result |
|---|---|---|---|
| `xyatip10.pfb` | `d124` | `0x20` | **`CharString stack has 10 entries, command 4 needs 1`** |
| `xybsql10.pfb` | `d124` | `0x20` | `stack has 1 entries, command 8 needs 6` |
| `xybtip10.pfb` | `d124` | `0x20` | `stack has 3 entries, command 3 needs 2` |
| `xydash10.pfb` | `a116` | `0x20` | `command not valid: 28` |
| `sfti1200.pfb` | `divorced` | `0x20` | `stack has 1 entries, command 5 needs 2` |

Only `xyatip10 d124` produces the exact fatal message. The reference PDF
(valid, 28 pages) embeds `/XVQLXK+XYATIP-Medium` with `d124` in its subset
charset, so this is a glyph genuinely selected and used by the oracle too.

Physical source, at
`/home/philip/.TinyTeX/texmf-dist/fonts/type1/public/xypic/xyatip10.pfb`
(SHA-256 `3d190a3d66ada9b17aad5ac549097410f9687ac6d8035710a3f2fdfbb83081a2`):

```
/d124 78 RD  H0B...          <- two spaces after RD: separator + first data 0x20
```

`writet1.c` fixes `cs_start` immediately after the single ` RD ` suffix and then
reads exactly `cslen` encrypted bytes, so a data-leading `0x20` is retained
(`t1_getline`, lines 402-441; `cs_store`, lines 960-1005). Our
`parse_entry_rest` (`crates/lrs-vm/src/pdf/type1subset.rs:583-647`, the
`while data[pos] == b' '` loop after the two-character token) skips **all**
spaces, so the engine drops the first encrypted byte and appends one byte from
the ` ND`/` NP` suffix.

Trace, decrypted and parsed with the pinned `cc_tab` rules:

```
correct: 77 8b 0d 77 af 01 f8 8e ...   -> hsbw/... -> empty stack, valid
engine:  5a 8b 5b 8c 40 67 c5 a2 4d 98 04 ...
         ten number tokens, then byte 0x04 = vmoveto (needs 1, stack has 10)
```

The first wrong operation is therefore the **data-start offset**; the first
operator rejected is `vmoveto` (command 4) after ten decoded numbers:
`[-49, 0, -48, 1, -75, -36, 58, 23, -62, 13]`.

### Minimal middle-free pair

`repro-01700-d124/main.tex`:

```latex
\documentclass{article}
\begin{document}
\font\xyatip=xyatip10 at 10pt
\xyatip\char124
\end{document}
```

Same source, both engines (no `\middle` anywhere):

| engine | exit | output |
|---|---:|---|
| oracle `pdflatex` | 0 | 1-page valid PDF `e6bbe5a453f503f0a5be303dcde6d8bc34fdfd689aa2f279f01e70d2698f2f5f`; XYATIP subset `['.notdef','d124']` |
| retained `lrs-vm` | 1 | no PDF; exact `CharString stack has 10 entries, command 4 needs 1` |

Oracle PDF fontfile SHA-256:
`54311c2a28beda900b34496abdcb02e3a50f74e7f22637f3818011eacbabafe7`.
This independently verifies the physical font/glyph is valid and that the
oracle produces a legitimate PDF; the candidate failure does not depend on the
missing `\middle` primitive.

## 02010 — CMEX10 fingerprint is inventory, not outline rewrite

The candidate is a valid 27-page PDF, exit 0, zero TeX error lines, all 3
auxiliary passes byte/presence exact (stage-7 pilot record). The first gate
difference is the page-3 CMEX10 outline fingerprint; the first target
difference is page 4, `Td` x `58.13` (reference) vs `58.927` (candidate),
+0.797 bp.

Extraction from the retained PDFs:

| | reference | candidate |
|---|---|---|
| CMEX10 BaseFont | `/GKVKFL+CMEX10` | `/FEJXNU+CMEX10` |
| CharStrings | 40 | 39 |
| `vextendsingle` | present | **absent** |
| FontFile SHA-256 | `3f8c965eed82251f05ea495850ced24504d9f4b960a7bed9b541823b9e1f23d0` | `591b7cca421fea0e38a7a72d9424cbb01421c9452cc472acc377fb07634cf754` |
| CMEX8 FontFile SHA-256 | `94d2f59006bd20e0d06505d75ac3cbd7fdd8fac4a1974ed4bbfb05ec1cda256f` | identical |

All **39 common CMEX10 glyphs have byte-identical decrypted CharStrings**, and
all Subrs in their call closures are byte-identical. The only program
difference is reference-only `vextendsingle` and its exclusive Subr 5
(reference 25 bytes, candidate a 1-byte `return` stub). CMEX8 is byte-identical
in both PDFs. Thus no common glyph outline was rewritten; the fingerprint
difference is exactly the extra `vextendsingle` outline.

Content-stream usage (read-only, `probes/pdf_font_usage.py`):

| font/code | reference | candidate |
|---|---:|---:|
| CMEX10 code 12 `vextendsingle` | 41 | 0 |
| CMSY10 code 106 `bar` | 36 | 23 |

Candidate page 4 contains, at the corresponding `\Set` position where the
reference has CMSY10 `/F78 (j)` (code 106, `bar`):

```
q
1 0 0 1 329.655 57.255 cm
[]0 d 0 J 0.398 w 0 0 m 0 11.955 l S
Q
```

`braket.sty` lines 81-88 select `\middle|` only if `\meaning\middle` equals
`\string\middle`; otherwise it defines
`\mid@vertical = \mskip1mu\vrule\mskip1mu`. With the e-TeX primitive absent,
`\Set` middle bars become rules: the small ones replace CMSY10 `bar`, the tall
ones replace CMEX10 `vextendsingle`. This maps to the target-different pages:
4/7/21/22 lose short CMSY10 bars, 10/12/18/19/23 use tall CMEX10 extensions,
and page 23 also loses short bars. The retained reference PDF is a valid
27-page pdfTeX output whose CMEX10 subset contains `vextendsingle`; no
PDF-byte equality is claimed.

The first differing math/layout scalar is therefore the **`\Set` middle
vertical**, not a font-program byte or PDF-writer choice: the centered display
width changes when the reference CMSY10 `bar` (277/1000 em) is replaced by the
candidate `1mu + 0.4pt rule + 1mu` construction, shifting the display origin by
the observed +0.797 bp. Exact source-atom width accounting beyond this
identified scalar is not claimed.

## Controls and negative checks

- 01700: middle-free minimal input; both engines receive identical source;
  oracle exits 0 with a valid PDF, candidate exits 1 with the exact fatal.
- 01700: reference subset contains `d124`; all 36 loaded fonts parse cleanly
  under exact `t1_interp` semantics in the independent probe.
- 02010: CMEX8 subset byte-identical; 39/39 common CMEX10 glyphs and their subr
  closures byte-identical; candidate content does not reference the missing
  `vextendsingle`.
- No PDF-byte equality claim, no source-calibration/fallback/fake-stub, no
  dropping of stack validation, embedding fallback, or Subr checks.
- No full-paper rerun, no engine build, no corpus acceptance claim.

## Evidence, commands and hashes

Committed support files:
`docs/trial/stage7-font-residual-diagnosis-2026-11-13/`
- `repro-01700-d124/main.tex` and both run logs
- `probes/{t1_scan,rust_parser_mimic,leading_space_entries,pdf_cmex_probe,pdf_font_usage}.py`
- `commands.txt`, `results-summary.txt`, `01700-leading-space-entries.txt`,
  `02010-font-usage.txt`
- `manifest.sha256` (self-excluded; lists these files and the raw manifest hash)

Raw cache:
`~/.cache/latex-rs-build-tmp/stage7-font-residual-diagnosis-2026-11-13/`
- 36 files, `raw-sha256.txt` self-excluded
- raw manifest SHA-256
  `c14318208c0b9aac8da622a8d1e139eb97002ad092041db6fdf5b59c0eacf685`
- includes full parser-mimic output, CMEX10 bytecode dumps, both embedded-font
  JSONs, and the reduced-pair oracle PDF/logs.

## Practical next scope (ranked; no implementation here)

1. **Narrow generic Type 1 parser fix (small, recommended first).** In
   `type1subset.rs::parse_entry_rest`, consume exactly one separator byte after
   the `RD` or `-|` token and keep any following byte as CharString data; do not
   skip a data-leading `0x20`. This is a source-format parser rule, not a
   font/glyph special case. Add a unit with a synthetic CharString whose first
   encrypted byte is `0x20` and a real-font regression for `xyatip10 d124`
   (plus the `-|` variant). Scope is `type1subset.rs` + tests; no output
   formatting, subset-tag, or embedding-policy change.
2. **Cover the five observed real-font cases** read-only as regression inputs
   (xyatip10/xybsql10/xybtip10/xydash10/sfti1200). They exercise both `RD` and
   `-|`.
3. **Re-run the 01700 corpus case** after that fix and a fresh build. Not done
   here; it needs a new engine build and a full paper pass.
4. **Separate e-TeX `\middle` primitive work** (worker-independent) would
   remove 02010's braket fallback and restore `\middle|`/CMEX10 selection.
   It is explicitly out of scope for this diagnosis and must not be replaced by
   a braket/package special case or delimiter calibration.
5. **Re-run 02010** only after `\middle` is implemented or a deliberate
   compatibility decision is made. No font-subsetter/PDF-writer change is
   indicated by the evidence.
