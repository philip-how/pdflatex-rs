# Loaded-format LaTeX unchanged-source checkpoint (2026-11-14)

Status: **compiled crate-private experimental profile.**  It is a separate,
versioned V4 capsule family (`loaded-format-stable-vmode-latex-article-oneaux`)
for one genuine loaded-format `article` run with one captured auxiliary output.
It is not a public checkpoint API, CLI flag, editor feature, general LaTeX
support claim, source-editing feature, crash/observer transaction, or a
replacement for the existing INITEX V2/V3 profiles.  No self-GO.

- First actual UTC `2026-11-14T07:38:16Z`, Saturday.  Manager actual
  `2026-11-14T07:33:37Z`.  The bound pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`,
  next `2026-11-16T00:55:00Z`) was verified by the manager before launch; it
  was not polled here.  That hard stop applied throughout.
- Base `c7e2f77` (compiled reviewed V2/V3 source `00d5b74`, schema 33).
  `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read and not
  modified.
- Genuine retained format reused, never rebuilt:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  `11326570 B`, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Existing V2/V3 capsule magic, layout, engine identity, requirements, tests
  and `.lfmt` schema 33 are unchanged.  The V4 capsule cannot decode through
  the V2/V3 decoders and vice versa.

## Fixture and selected boundary

The fixture is a minimal genuine `article` file.  A bold word loads the bold
face before capture so the later `\ref` cannot request an unrecorded future
font.  The marker is an active character `|` bound to `\relax`; the main file
itself is the top input at the hook, so no live macro/token-list frame is
admitted.  The label/reference are after the boundary.

```tex
\documentclass{article}
\begin{document}
\def\savedmacro{SAVED-MACRO}
\newcount\savedcount
\savedcount=42
First paragraph uses \savedmacro{} and register \the\savedcount; \textbf{bold text} loads the bold face before capture.

\catcode`\|=13 \let|=\relax
|
Second paragraph writes a label\label{sec:first} and references \ref{sec:first}.

\end{document}
```

Measured boundary (captured in `RESULTS.txt`):

```
mode=1 input_levels=2 files=4 active_file=0 file_next=9
input_index=1 start=165 loc=166 limit=166 token_len=0 backed_up=false
page_contents=2 page_head=true page_total=1441792 total_pages=0
clang=0 cond_depth=0 save_depth=0 group_level=1 interaction=3
```

This is the preferred return-to-main-file shape: terminal + one main file,
four retained `FileData` records (main source plus closed `article.cls`,
`size10.clo`, `l3backend-pdftex.def`), no live token list, no save group,
conditional, parameter stack or nest.  The page builder already holds the
first paragraph and no page has shipped.  The loaded format restores
interaction `3`; the profile records and requires that exact value instead of
adopting the INITEX batch requirement.

## Contract and ownership

- **Format provenance.** `Vm::load_format` records the canonical path, exact
  byte length, SHA-256 and `format_ident`/interaction of the bytes it actually
  read.  Capture binds that identity; a fresh resume process loads a format
  ordinarily, then requires its recorded identity to equal the capsule's.
  Caller filenames alone are never trusted.
- **Source and history.** One main source must match its full path, length and
  SHA-256.  Every retained `FileData` record is bound to its canonical path,
  length and SHA-256; the first record must be the main source.  Future
  unknown file/font lookups remain refused.
- **Dependencies.** All resolved TFM, map, Type 1, encoding and recorded-absent
  VF lookups present at capture are revalidated by canonical path and bytes.
- **Auxiliary output.** Exactly one output stream may be open.  Capture
  flushes it and records the actual `\openout` stream id, the exact opened
  path spelling, canonical identity, durable length, SHA-256, durable prefix
  bytes and stream position, requiring `position == durable length` with no
  buffered tail.  The stream id must equal LaTeX's captured `\@mainaux`
  register value, so a mutated capsule stream id is detected against restored
  state.  Only the expected `article.aux` is allowed.
- **Log.** Existing log-prefix capture is reused; resume requires exact bytes
  and appends, never truncates or replays.
- **State.** The complete schema-33 `State` is captured into the V4 envelope
  and restored without `load_format`'s scrub.  `clang` is restored explicitly;
  `delim_ptr` must be absent.  The restored boundary/cursor report must equal
  the captured report, and the restored `\@mainaux` value must equal the
  captured stream id.
- **Fresh VM launch.** The resume VM must be non-INITEX, must have no job/log/
  input use, must load the capsule's exact format, and must have pristine PDF/
  font/runtime state.  Resume then opens the log append handle and the one
  auxiliary append handle only after source, file history, dependencies,
  environment, log prefix, auxiliary identity/prefix, PDF absence and restored
  state have all validated.
- **Dynamic auxiliary input.** The one captured auxiliary file is allowed as a
  dynamic LaTeX input at `\enddocument` only when the lookup resolves to its
  bound canonical path.  Its legitimately appended bytes are not treated as an
  immutable font dependency and arbitrary input is not allowed.
- **Ownership/rollback.** At resume, the captured auxiliary is a pre-existing
  owned input, not an output created by the attempt.  A late unrecorded lookup
  closes attempt streams, removes only attempt-created new files and the
  partial PDF, restores the captured auxiliary prefix in place (never deletes
  it), restores the committed log prefix, and leaves unrelated existing files
  untouched.  The existing second-open ownership behavior is preserved.  No
  crash-recovery, observer-isolation or general binary-transaction promise.

## Fresh-process acceptance

Three independent OS processes: uninterrupted native, capture (`OS exit` at
the boundary), and fresh `Vm`/fresh `Host` resume from the serialized capsule.
The resume process loads the retained format itself; it does not reuse the
capture `Vm`/`Host`, does not call `load_format` with scrubbed state, does not
replay startup/`\everyjob`, and does not seed from a reference/candidate aux.
Final artifacts are byte-identical to native:

| artifact | bytes | SHA-256 |
|---|---:|---|
| `/log` | 2916 | `ad764bcb55e20e78c4ea889510cf48b56bfb5cb986914d1580b6c7fa343a65f4` |
| `article.pdf` | 28647 | `c664854001e6d23a3bc4b1c3d6b99db117ca39ccdb414b3ab8c3162c663afce3` |
| `article.aux` | 66 | `b330e8117a80d4435e85d4984025467625fad3457603a9c930e771fadf73b184` |

Captured durable auxiliary prefix: 8 B,
`5c72656c6178200a` (`\relax ` + LF), SHA-256
`3345a075a22fb3bbc04567a1e5660ed0240d53f5881f458a2234dcd42a78d335`.
Captured log prefix: 2131 B, SHA-256
`596ab3a32beb1d23c97fe518036b2bda3eb99c291a66fc5517744a83213d93e9`.
The fixture is one pass: the unresolved `\ref` warning is expected and is
**not** two-pass converged-reference support.

## Focused negatives (all refused, files preserved where applicable)

- changed source bytes; changed format path/hash binding; changed environment
  (`SOURCE_DATE_EPOCH`); altered log/aux prefixes; altered auxiliary path,
  stream id and position; missing/extra open output stream; dangling
  auxiliary symlink; altered V4 frame, version and payload; a V4 capsule
  cannot decode as V2/V3.
- live group, conditional, PDF object, `pdf_font_attr` runtime, and already
  shipped page are rejected at capture with the typed category/detail.
- a late unrecorded `\openin` after attempt-created auxiliary-appending and
  after a second owned/reopened output rolls back to the captured aux/log
  prefixes, removes the attempt's new files and partial PDF, and leaves an
  unrelated `keep.txt` unchanged.

The INITEX V2/V3 positive, edit-prefix and fail-closed controls remain green
(`checkpoint::tests`, 16 passed / 0 failed / 5 ignored in the focused run).

## Actual tests and limits

- Final full Rust suite (`cargo test --workspace`, one run on the coherent
  code): **618 passed / 0 failed / 30 ignored**, log
  `full-suite.log`.
- Focused loaded-format run:
  `cargo test -p lrs-vm --lib checkpoint::tests::loaded_ -- --ignored
  --nocapture --test-threads=1`: **5 passed / 0 failed**, log `focused.log`.
- One own target `/var/tmp/latex-loaded-checkpoint-target`,
  `CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`; no retained target,
  binary, format or evidence was modified.  No format rebuild, benchmark,
  full-108 campaign, PR-wide agent/review loop, or polling.

Limits: unchanged source only; one `article` fixture; one auxiliary output;
one-pass unresolved reference is labelled; package file history is bound to
the exact bytes present at capture; future fonts/files remain refused.  The
capture-side pre-existing-output check is post-`\openout` (`created_new`
evidence), so TeX's own `\openout` may already have truncated a pre-existing
path before the checkpoint refuses it; this slice makes no pre-open
filesystem-transaction promise.  Resume-side collisions/dangling symlinks are
refused and preserved.  There is no general LaTeX/checkpoint API, editor,
source editing, after-shipout, PDF-object, image/import, group/save-stack
serialization, or same-Vm-as-fresh-proof claim.

## Evidence

Directory `docs/trial/latex-loaded-format-checkpoint-2026-11-14/`:
`focused.log`, `full-suite.log`, `run.sh`, `source-diff.patch`,
`MANIFEST.sha256` (self-excluded), and `evidence/green/` with `RESULTS.txt`,
the source fixture, and the native/resume log/PDF/aux artifacts.  The large
captured capsule is reproducible evidence, not committed.
