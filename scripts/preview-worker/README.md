# Optional Warm Poppler Preview Worker

Standalone out-of-process Poppler C++ rasterizer helper consumed by the
crate-private `WarmPopplerPreviewRasterizer` backend in `crates/pdflatex-rs`.

- **Optional / out-of-VM**: not built by Cargo, no `build.rs`, no default
  native dependency, no automatic fallback or built-in deployment.
- **Supported scope**: Linux with Poppler `25.03.0` (`libpoppler-cpp.so.2`).
  The worker verifies exact runtime-vs-header Poppler version equality at
  startup and reports `(25, 3, 0)` in its `LRSH` protocol-v1 handshake.
- **Runtime selection**: callers explicitly pass the local executable path to
  `WarmPopplerPreviewRasterizer::start`.
- **Parity scope**: viewport crops match `pdftoppm` bit-for-bit; full-page
  renders use `poppler-cpp` fractional-pixel rounding (may differ by 1 px on
  fractional page edges vs `pdftoppm`'s `ceil`, with identical overlap pixels).
- **Warm FreeType glyph cache**: on Linux x86_64 with FreeType 2.x, the worker
  maintains a bounded, exact-byte content-keyed cache of embedded font glyph
  CBoxes and rendered bitmaps across Poppler Splash `render_page` calls,
  avoiding redundant `FT_Load_Glyph` / `FT_Render_Glyph` work while preserving
  bit-for-bit identical output.

## Manual build

```bash
POPPLER_CPP_INCLUDE_DIR=/path/to/poppler/cpp \
POPPLER_CPP_LIB=/usr/lib/x86_64-linux-gnu/libpoppler-cpp.so.2 \
  ./scripts/preview-worker/build.sh /var/tmp/pdflatex-rs-poppler-worker
```
