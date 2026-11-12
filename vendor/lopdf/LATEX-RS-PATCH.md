# latex-rs precision patch for lopdf 0.38.0

- Upstream: `lopdf` 0.38.0, MIT, https://github.com/J-F-Liu/lopdf
- crates.io checksum:
  `c7184fdea2bc3cd272a1acec4030c321a8f9875e877b3f92a53f2f6033fdc289`
- Vendor source: local Cargo registry copy of that exact crate, with the
  upstream `LICENSE`, `README.md`, `CHANGELOG.md`, `Cargo.toml`,
  `Cargo.toml.orig`, `src/`, `tests/`, `examples/` and `benches/`.
  The 7.4 MB upstream `assets/` test-image directory is omitted; the
  library build does not reference it.

## Why

PDF real numbers are C `double` values in xpdf/poppler and feed
`pdftoepdf.cc:convertNumToPDF`.  Upstream 0.38.0 parses and stores
`Object::Real` as `f32`, which already loses the source lexeme at the
parser boundary (for example `0.0196075` becomes
`0.019607499241828918...`).  latex-rs needs the original `f64` until its
existing pinned formatter emits the copied object.  This is a precision
change only; it is not PDF validation, encryption or content policy.

## Semantic diff

`src/parser/mod.rs`:

```diff
-fn real(input: ParserInput) -> NomResult<f32> {
+fn real(input: ParserInput) -> NomResult<f64> {
...
-    convert_result(f32::from_str(...), i, ErrorKind::Digit)
+    convert_result(f64::from_str(...), i, ErrorKind::Digit)
```

`src/object.rs`:

```diff
-    Real(f32),
+    Real(f64),
...
 impl From<f64> for Object {
-        Object::Real(number as f32)
+        Object::Real(number)
 }
 impl From<f32> for Object {
-        Object::Real(number)
+        Object::Real(number as f64)
 }
...
     pub fn as_f64(&self) -> Result<f64> { ... }
     pub fn as_float64(&self) -> Result<f64> { ... }
```

`as_f32` and `as_float` keep their upstream names and signatures and
narrow explicitly, so existing callers that request `f32` are unchanged.

`src/xobject.rs`: the two `Vec<f32>` helper arguments widen with
`|v| Object::Real(v as f64)` when constructing `Object` values.

To reproduce the audit diff from a clean registry copy:

```sh
diff -ru ~/.cargo/registry/src/*/lopdf-0.38.0/src vendor/lopdf/src
```

Only the three files above differ.  No other library file, license,
dependency or feature selection changed.
