# Optional Warm Poppler Preview Worker

Standalone out-of-process Poppler C++ rasterizer helper consumed by the
crate-private `WarmPopplerPreviewRasterizer` backend in `crates/pdflatex-rs`.

- **Optional / out-of-VM**: not built by Cargo, no `build.rs`, no default
  native dependency, no automatic fallback or built-in deployment.
- **Supported scope**: Linux with Poppler `25.03.0` (`libpoppler-cpp.so.2`).
  The worker verifies exact runtime-vs-header Poppler version equality at
  startup and reports `(25, 3, 0)` in its `LRSH` protocol-v1 handshake.
- **Protocol v1 & compact pixel negotiation**:
  - By default, the worker emits `LRSH` flags `0x0001` (`HELLO_FLAG_CAN_RENDER`)
    and accepts standard v1 requests returning `Status::Ok` (`0`) RGBA8888
    payloads, preserving strict compatibility with older v1 clients that reject
    unknown handshake bits.
  - Compact-capable clients pass the per-child environment marker
    `PDFLATEX_RS_WORKER_ADVERTISE_COMPACT_PIXELS=1` when spawning the worker
    (safely ignored by older workers and shell wrappers). When set, the worker
    advertises `HELLO_FLAG_COMPACT_PIXELS` (`0x0002`) in `LRSH` and accepts
    `REQ_FLAG_COMPACT_PIXELS` (`0x0002`) in `LRSQ`, returning lossless
    `Status::OkGray8` (`0x0100`, 1 byte/pixel) for monochrome pages or
    `Status::OkRgb24` (`0x0200`, 3 bytes/pixel) for colored pages.
  - Clients that prove a single-page preview is strictly DeviceGray also set
    `PDFLATEX_RS_WORKER_ADVERTISE_GRAY_HINT=1`; when set, the worker advertises
    `HELLO_FLAG_GRAY_HINT` (`0x0004`) in `LRSH` and accepts
    `REQ_FLAG_GRAYSCALE_HINT` (`0x0004`) in `LRSQ` to render directly via
    `poppler::image::format_gray8`. Clients still gate each request flag on
    the worker's advertised `LRSH` capability bits.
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
