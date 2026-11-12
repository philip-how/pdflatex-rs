# M3 imported-PDF real precision

Status: fixed on `t3/preserve-pdf-real-precision`, based on trial
`6adb3da` plus the UTF-8 correction `443bfc3` and margin-query `b8660ac`.
The change preserves the source PDF's `f64` real value through parsing and
the copied object graph, then uses the already-ported pinned
`convertNumToPDF` without calibration, epsilon changes or value-specific
rules.

## First divergence and exact numbers

Attention includes `vis/anaphora_resolution*.pdf`; five copied Form
resource dictionaries contain the source lexeme

```
/CA 0.0196075 /ca 0.0196075
```

Pinned pdfLaTeX/xpdf parses that as a C `double`,
`0.0196074999999999999289...`, and `convertNumToPDF` produces
`0.019608`.  Upstream `lopdf 0.38.0` parsed `Object::Real` as `f32`;
the nearest `f32` is `0.019607499241828918...`.  Adding the same
`epsilon = 0.5e-6` gives `19607.999241...`; flooring six digits yields
`19607`, i.e. `0.019607`.  The parser, not the formatter, was the first
divergence.  The old candidate output had five `/CA 0.019607` and five
`/ca 0.019607`; the fixed candidate has five `/CA 0.019608` and five
`/ca 0.019608`, identical to the reference.

## Source contract

- `pdftoepdf.cc:551-598` (`convertNumToPDF`) takes a `double`, handles
  `fabs(n) < 0.5e-6` as `0`, negates before conversion, adds `0.5e-6`,
  floors the integer and six-digit fraction, and removes trailing zeros.
  The existing `crates/lrs-vm/src/pdf/import.rs::copy_real` is that
  routine; it was not changed.
- xpdf/poppler object reals are `double`; `copyObject` writes them through
  `convertNumToPDF`.  Pinned `pdftex.web` SHA256
  `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
  and `pdftoepdf.cc:600-676` are the source contract.
- No special case for `/CA`, `/ca`, `ExtGState`, Attention paths or any
  numeric value exists.

## Fix

`vendor/lopdf` is an MIT-licensed, checksum-pinned copy of upstream
`lopdf 0.38.0` (crates.io checksum
`c7184fdea2bc3cd272a1acec4030c321a8f9875e877b3f92a53f2f6033fdc289`).
The semantic diff is limited to numeric representation:

- `src/parser/mod.rs`: `real()` parses `f64` with `str::parse::<f64>`.
- `src/object.rs`: `Object::Real(f64)`; `From<f64>` is exact,
  `From<f32>` widens; `as_f64`/`as_float64` expose the stored value,
  while the existing `as_f32`/`as_float` accessors narrow explicitly.
- `src/xobject.rs`: its `Vec<f32>` helper inputs widen at construction.

The crate keeps its original `LICENSE`, `README`, `CHANGELOG`, tests and
examples; only the upstream 7.4 MB test-image `assets/` directory is
omitted.  Root `Cargo.toml` selects it with `[patch.crates-io]`.
No registry cache, build-time download, unreviewed fork or new PDF parser
is involved.  Workspace blast radius is the `lopdf` API: `lrs-vm` reads the
copied graph as `f64`; legacy `lrs-layout`/`lrs-pdf` compile and their
tests pass.

## Tests

- Unit test `pdf::import::real_format_tests::copy_real_matches_pinned_convert_num_to_pdf`
  covers the source boundary, sign, near-zero, integer carry and
  trailing-zero cases.
- Oracle fixture `m311-pdf-real-precision` imports a committed source PDF
  whose ExtGState values include `0.0196075`, `0.019607499`,
  `-0.0196075`, `0.0000004`, `0.0000005`, `1.9999996`, `1.9999994`,
  `0.123456789`, `0.1200004` and `42.0`.  The oracle PDF was generated
  live with pinned pdfTeX 1.40.29 by `scripts/pdf-oracle.sh`; the test
  compares the full object graph and asserts the emitted numbers.
- External raw/escaped UTF-8 probe re-run with the fresh schema-32 format:
  gate 1/1, target 1/1, `bytes.txt` byte-identical.
- `cargo test -j1 -p lrs-vm -p lrs-kpse`: 484 passed, 0 failed, 17 ignored;
  all 335 committed gates pass.  Legacy
  `lrs-layout lrs-pdf lrs-tex lrs-engine lrs-cli`: all tests pass.

## Final Attention status (unmodified, fresh schema-32)

Format: `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
11,326,128 bytes, SHA256
`32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
Evidence: `/home/philip/Developer/latex-rs-artifacts/pdf-real-precision-2026-11-13/attention/`.

- All 15 normalized page content streams match; every pass's aux/bbl/bcf/
  idx/ind/lof/lot/nav/out/snm/toc files match.  Pages 1-12 and 13-15
  rasters are exact at 144 dpi; the former `/CA`/`/ca` envelope diff is gone.
- Remaining gate difference: pages 3-4 image `size` metadata only.  The
  image pixels/digests, dimensions, transforms and colorspaces match; the
  Flate stream lengths differ because `lrs-vm` uses flate2/miniz_oxide
  level 9 (for example 96,533 vs zlib's 88,300 bytes), so PyMuPDF's
  `get_image_info().size` differs.  This is pre-existing image-compression
  metadata, independent of PDF real parsing, and was not changed in this
  numeric task.

## Limits

No claim of all-paper parity.  No font fallback, source conditionals,
production TeX subprocess, golden/normalizer changes or TeX coordinate
arithmetic changes.  The vendored patch changes only PDF real storage and
parsing; it adds no primitive and no persistent format field.
