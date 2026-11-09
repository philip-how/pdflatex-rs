# M3.9 document info, catalog, names and outlines

Status: implemented on the isolated `t3/epoch-core-case-fix` feature branch
from reviewed `origin/tex-engine-trial` `aefcab1` (schema 23, 307 trace
gates, 118 PDF tests), with schema **24** for the new
`PdfObjectKind::Outline` slot.  This slice adds genuine `\pdfinfo`,
`\pdfcatalog` (including `openaction`), `\pdfnames`, `\pdftrailer`,
`\pdftrailerid` and `\pdfoutline`, the default Info dictionary, source
dates and trailer `/ID`.  The reviewed
`origin/t3/pdf-catalog-info-outline` `dec6091` outline-parent capture is
merged.  It is not a form/image/thread/object-stream/font-subsetting/
metadata-XMP claim.

Source references are to the authoritative `.spec/pdftex.web` SHA256
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
plus `pdftexdir/utils.c`, `lib/texmfmp.c`, `utf8.def` and the pinned
pdfTeX 3.141592653-2.6-1.40.29.  The cached `pdftex2026.web` was not used.

## API, primitives and source contract

Extension codes are source-exact: `\pdfoutline` 18, `\pdfinfo` 24,
`\pdfcatalog` 25, `\pdfnames` 26, `\pdftrailer` 31, `\pdftrailerid` 32
(`pdftex.web:33781-33794`).  Every argument uses `scan_pdf_ext_toks` =
`scan_toks(false, true)`, so macros expand when the primitive runs; the
expanded `TokenList` is kept and rendered with `tokens_to_string` only at
the source write point.  Raw bytes are never decoded through UTF-8.

- `\pdfinfo`, `\pdfcatalog`, `\pdftrailer` and `\pdftrailerid` use the
  source `check_pdfoutput(..., false)` warning-and-ignore path in DVI mode.
  `\pdfnames`/`\pdfoutline` are source fatals in that mode.
- Repeated calls concatenate with `concat_tokens` and no separator
  (`pdftex.web:35234-35252`).  Duplicate dictionary keys in the user's raw
  bytes are preserved; the host does not parse or clean them up.
- `\pdfcatalog ... openaction <action>` scans after the general text and
  writes its action object immediately.  A duplicate openaction is the
  source fatal `pdf_error("ext1", "duplicate of openaction")`.  The action
  object exists before `write_action` creates any destination/page objects,
  so object allocation order matches pdfTeX.
- `\pdfoutline [attr {...}] <action> [count <int>] {title}` allocates the
  action object, title object and outline object immediately
  (`pdftex.web:34959-35031`).  Titles are printed through the source
  `pdf_print_str`: existing `(…)`/hex spellings are emitted unchanged,
  otherwise the exact caller bytes are wrapped in parentheses without
  escaping.  `count` may be negative (closed node).  The parent/first/last/
  prev/next links and `open_subentries` visibility counts are ported from
  source; no flat-list or silent-drop shortcut exists.
- `\pdfnames` bytes are appended verbatim inside the generated `/Names`
  dictionary after `/Dests`; `Some(empty)` still creates the source's
  non-null empty dictionary.
- `\pdftrailer` bytes are emitted verbatim in the trailer dictionary.
  `\pdftrailerid{seed}` replaces `/ID` with `md5(rendered seed bytes)`;
  an empty argument omits `/ID` entirely.  Default `/ID` is
  `md5(start_time_string || output_file_name)`, as `utils.c:printID`.

## Default Info and dates

`pdf_print_info` (`pdftex.web:20331-20378`) is ported in source order:
`/Producer` (unless the rendered custom bytes contain `/Producer`),
custom raw bytes, `/Creator` (unless given), `/CreationDate` and
`/ModDate` (unless given or `pdf_info_omit_date != 0`), `/Trapped /False`
(unless given), and `PTEX.Fullbanner`/`PTEX_Fullbanner` unless
`pdf_suppress_ptex_info mod 2 != 0`.  Producer version/revision come from
the existing `pdfutil` constants.  `pdf_omit_info_dict != 0` omits the
whole Info object and the trailer `/Info` reference.

The key-presence test ports `substr_of_str` including its strict
`k < end - len(key)` bound.  `SOURCE_DATE_EPOCH`/`FORCE_SOURCE_DATE`
semantics come from `init_start_time`/`makepdftime`; no writer path calls
`SystemTime::now`.  The fixture gate compares the complete Info object
with a pinned oracle under `SOURCE_DATE_EPOCH=0`, not a weakened
normalizer.

`SOURCE_DATE_EPOCH` is a C string parsed by the source contract, not
`trim().parse()`: `strtoull(value, &endptr, 10)`, then
`*endptr != '\0' || errno != 0` (`texmfmp.c:2448-2462`).  A present empty
value is zero; an absent value is the wall clock.  Leading C whitespace
and one `+`/`-` sign are accepted; trailing bytes, whitespace-only or
sign-only values, no conversion, and unsigned overflow
(`18446744073709551616`, `ERANGE`) are fatals.  The unsigned result is
assigned to `time_t`; on the pinned 64-bit target that conversion wraps,
so `-1` and `18446744073709551615` both mean one second before 1970.
There is no trim/parse fallback and an invalid value is never replaced by
the wall clock.

The fatal is reported before the banner, log and PDF: exit status 1 and
the exact stderr bytes `pdftex: fatal: invalid epoch-seconds-timezone
value for environment variable $SOURCE_DATE_EPOCH: <value>.`, with the
original environment bytes preserved up to the C NUL view.  `Host::new`
and `Vm::new` return `Result<_, host::StartupError>`; the CLI writes the
diagnostic and exits, while reusable library code neither panics nor calls
`process::exit`.  `FORCE_SOURCE_DATE=1` uses the source epoch broken down
with `gmtime` for `\year`/`\month`/`\day`/`\time`; `0` or absent keeps the
local startup clock for those primitives.  `\pdfcreationdate` and the
default `/ID` use a present `SOURCE_DATE_EPOCH` (UTC) even when
`FORCE_SOURCE_DATE` is not `1`.

## Object allocation and finalization

The finalization order matches source: fonts, pages tree, outlines, name
tree, catalog, Info, then xref/trailer.  Outline root and entry objects are
allocated at their source scan points; action/title objects are written
immediately.  `PdfObjectKind::Outline` is the typed `obj_type_outline`
slot.  A reserved-but-unwritten slot remains a conventional free xref
entry; no fake IDs or empty in-use objects are emitted.

The catalog is built as `/Type /Catalog`, `/Pages`, optional `/Outlines`,
optional `/Names`, raw `\pdfcatalog` bytes, optional `/OpenAction` — the
source `<Output the catalog object>` order.  The name tree keeps the
reviewed decoded-`str_less_str` quicksort, six-name leaves, `/Limits` and
source allocation order.

## Persistence split (schema 24)

The source format dumps `obj_tab` and `pdf_mem` but **does not dump**
`pdf_info_toks`, `pdf_catalog_toks`, `pdf_names_toks`, trailer token
lists, `pdf_catalog_openaction`, `pdf_first_outline`, `pdf_last_outline`
or the outline linked list.  The typed port keeps the same split:
`PdfMetadata` is runtime state in `Vm`, reset by format load; only the
typed object slots (including `Outline`) survive.  Schema 24 adds that
object kind, so headers `0..=23` are rejected with
`has format version N, expected 24`; the DTOs stay exhaustive over the
object kinds.  The start-time global is reinitialized from the current
`Host` after load, so dates/IDs use this run's environment rather than the
format build's clock.  A committed format test builds with epoch 0, loads
with epoch 86400, and checks `\pdfcreationdate`, the Info dates and the
default `/ID` hash; it fails if the dump-time epoch survives.

## Oracles and tests

Committed pinned-oracle fixtures (regenerated by `scripts/pdf-oracle.sh`,
which now supports an optional `NAME.env` sidecar shared with the test
runner):

- `m39-info` — custom fields, duplicate `/Title`, non-UTF-8 bytes,
  user-supplied Producer/Creator, concatenated calls, exact Info body.
- `m39-info-default` — default Producer/Creator/dates/Trapped/banner and
  default `/ID` under `SOURCE_DATE_EPOCH=0`.
- `m39-info-omit` — `\pdfinfoomitdate=1` and
  `\pdfsuppressptexinfo=1`.
- `m39-omitinfo` — `\pdfomitinfodict=1`, no Info object/trailer reference.
- `m39-catalog` — raw catalog bytes with duplicate `/PageMode`, forward
  page-2 openaction, exact action/catalog object IDs.
- `m39-names` — dest name tree plus raw `\pdfnames` entries.
- `m39-names-empty` — `\pdfnames{}` still creates the source's non-null
  empty `/Names` dictionary.
- `m39-outlines` — nested/open/closed counts, local numeric/named/page
  and URI actions, attr, non-ASCII/NUL/escaped/hex/empty titles, forward
  destination objects, exact object graph and PyMuPDF hierarchy.
- `m39-outlines-nested` — the reviewed 1,2,3,2,1 topology: closing the
  Grandchild list returns to Child, ChildSibling stays under Parent and
  the final pop reaches RootSibling; complete `/Parent`/`/Prev`/`/Next`/
  `/Last`/`/Count` object map plus PyMuPDF levels.
- `m39-trailer` — raw duplicate trailer keys, non-UTF-8 bytes, explicit
  deterministic `/ID`; an inline gate covers empty `\pdftrailerid` and
  omitted `/ID`.
- `m39-meta-text` — real `cmr10` text/ligature plus Info/catalog/outline;
  the content stream, 144 dpi raster and font/CMap gates are unchanged.

`cargo test -p lrs-vm --test pdf_shipout` runs 139 PDF gate tests (the
earlier 118 plus this slice and the new epoch/outline regressions); the
library suite runs 125, and all 308 trace gates/reload remain green.  The
epoch gates are process-scoped (child `Command` environments), so they do
not mutate the test process's global environment.  Every marker still
checks page count, all MediaBoxes, normalized streams independent of the
raster, and the same 144 dpi raster; `scripts/pdf-fonts.py` gates font identity/encoding/
widths/ToUnicode.  Outline/catalog/name objects are compared as complete
object maps, not by title text alone.  Negative gates pin duplicate
openaction, invalid outline actions and the existing unsupported
boundaries.

## Real pdflatex evidence and limits

A fresh schema-24 format was built after the case fix with
`KEEP=1 LRS_VM=target/release/lrs-vm scripts/vm-latex-fmt.sh none`
(11,324,417 bytes, work dir `/tmp/lrs-vm-latex-fmt.b86A4X`).  Both engines
exited 0; the known dump-statistics tail remains the first normalized
difference.  Loading it reproduces the pinned 5,617-entry glyph map
(5,404 numeric, 213 raw, 953 TFM keys), and both engines' `\show~` agree
byte for byte on the loaded format:
`\protected macro:->\ifincsname \expandafter ~\else \expandafter \nobreakspace \fi`.

The previously reported active-CS case-shift blocker is fixed in the core
algorithm, not by a package/format patch.  `shift_case` now ports
`tex.web` §1296 over all tokens below `cs_token_flag+single_base`:
character tokens keep their command and change the byte; the low byte of
`out_param` participates; active-character CS tokens
(`active_base..single_base-1`) are replaced by the active slot
`cs_token_flag+active_base+equiv`, preserving that identity rather than
the one-character control-symbol slot.  `match`/`end_match` are above
that threshold in `tex.web`, and names at/above `single_base` and
control words/control symbols are untouched.  The new gated trace
`03-expansion-case-active` covers t/u codes, zero and 255, non-letter
targets, groups, `\let` aliases, protected definitions, absence of macro
expansion during the shift, and control word/symbol identity.  The
reviewed minimal repro now prints source's
`TILDE=undefined` and `ACTIVEA=\protected macro:->NEW`.

A two-pass hyperref article using the **actual** active `~` in section
titles, section references and body (`Section~\ref`, `page~\pageref`, a
nonbreaking~space), plus `xcolor`, `graphicx` (`\scalebox`/`\rotatebox`),
table of contents, URI links and nested bookmarks, runs unmodified with
pinned pdfLaTeX and this format: both passes exit 0 with no `!` errors,
pass-2 `.aux` is byte-identical, pages/media/streams/144 dpi raster and
font gates match, and link rectangles, annotations, named destinations and
outline hierarchy/actions/destinations match semantically.  No `~` alias,
input stub or package patch is present.

Explicit later boundaries: XMP/`\pdfinfo` extension dicts beyond the raw
source bytes, general `\special`, forms/images/threads/structure
destinations, object streams (`\pdfobjcompresslevel` still conventional
xref), VF/TTF/PK, font subsetting and runtime font-map additions.  Info/
catalog/name/trailer dictionaries are raw source bytes; this port does not
validate or repair the user's PDF syntax, matching pdfTeX.

### Invalid FORCE_SOURCE_DATE warning

Absent, empty, 0 and 1 do not warn. Other nonempty byte values emit the
source warning at interpreter date initialization, preserving successful
status and error history. INITEX has two initialization sites; normal format
runs have one. Scratch hosts and generic date/file queries do not warn.
Process regression cases cover the exact warning text/count and clean PDF
output. The source/candidate normal-format warning was independently checked.
