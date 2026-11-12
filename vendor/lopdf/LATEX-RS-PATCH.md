# latex-rs patches for lopdf 0.38.0

- Upstream: `lopdf` 0.38.0, MIT, https://github.com/J-F-Liu/lopdf
- crates.io checksum:
  `c7184fdea2bc3cd272a1acec4030c321a8f9875e877b3f92a53f2f6033fdc289`
- Vendor source: local Cargo registry copy of that exact crate, with the
  upstream `LICENSE`, `README.md`, `CHANGELOG.md`, `Cargo.toml`,
  `Cargo.toml.orig`, `src/`, `tests/`, `examples/` and `benches/`.
  The 7.4 MB upstream `assets/` test-image directory is omitted; the
  library build does not reference it.

## Why: real precision

PDF real numbers are C `double` values in xpdf/poppler and feed
`pdftoepdf.cc:convertNumToPDF`.  Upstream 0.38.0 parses and stores
`Object::Real` as `f32`, which already loses the source lexeme at the
parser boundary (for example `0.0196075` becomes
`0.019607499241828918...`).  latex-rs needs the original `f64` until its
existing pinned formatter emits the copied object.  This is a precision
change only; it is not PDF validation, encryption or content policy.

## Semantic diff: real precision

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

## Why: xref-selected object streams

PDF 32000-1:2008 §7.5.7/§7.5.8 makes the cross-reference entry authoritative:
a compressed object is found through its entry's object-stream number and
index.  In an incrementally updated PDF, the same object number may occur in
object streams from several revisions; the latest xref section selects which
container is current.  Upstream `Reader::load_objects_raw` instead collected
every object from every object stream and inserted the first one encountered
while walking containers in ascending object-number order.  A stale revision
whose container had a lower number therefore won even when the latest xref
pointed at a later container.

This was the first divergence for the DenseNet figure `denseNet.pdf`.  Its
final xref section points object 9 (`/Info`) at object stream 37, whose
`/ModDate` is `D:20160819212342-04'00'`; the initial revision's object stream
4 has the same object with `ModDate` equal to `CreationDate`
(`D:20160819212327-04'00'`).  poppler/xpdf fetch the xref-selected object 37,
while vendored lopdf returned object stream 4's stale dictionary.  latex-rs's
generic `copyObject` then faithfully copied the wrong source bytes; there is
no date-key branch in `pdftoepdf.cc` or `crates/lrs-vm/src/pdf/import.rs`.

`src/reader.rs` semantic diff:

```diff
-let object_streams = Mutex::new(vec![]);
+let object_streams = Mutex::new(vec![]);  // (container, embedded id, object)
...
-    object_streams.extend(obj_stream.objects);
+    object_streams.extend(
+        obj_stream.objects.into_iter()
+            .map(|(id, object)| (object_id.0, id, object)));
...
-for (id, entry) in object_streams.into_inner().unwrap() {
-    self.document.objects.entry(id).or_insert(entry);
-}
+for (container, id, entry) in object_streams.into_inner().unwrap() {
+    let selected = match self.document.reference_table.get(id.0) {
+        Some(XrefEntry::Compressed { container, .. }) => Some(*container),
+        _ => None,
+    };
+    if selected.is_some_and(|selected| selected != container) {
+        continue;
+    }
+    self.document.objects.entry(id).or_insert(entry);
+}
```

Objects without a compressed xref entry keep upstream's add-if-absent
behavior.  No container/index parser, page parser or crypto code changed.

## Audit

To reproduce the audit diff from a clean registry copy:

```sh
diff -ru ~/.cargo/registry/src/*/lopdf-0.38.0/src vendor/lopdf/src
```

Only `src/parser/mod.rs`, `src/object.rs` and `src/xobject.rs` (real
precision) plus `src/reader.rs` (xref-selected object streams) differ.  No
other library file, license, dependency or feature selection changed.
