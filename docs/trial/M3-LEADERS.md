# M3.3b native PDF leader rendering

Status: implemented on `t3/native-pdf-leader-rendering`, based on reviewed
`origin/tex-engine-trial` 2b6f6c4 (source bef08af), schema **17**.  Leader
construction/list/packing was already reviewed; this slice replaces the
visible `unsupported shipout node leaders` boundary with the source output
branches.  No serialized layout or format version changes.

## API and source

- `Vm::hlist_leader` ports `pdftex.web:18855-18896`: adjusted glue width,
  rule leader versus box leader, 10sp rounding slop, A/C/X first-position
  placement from the enclosing list's `left_edge`, `leader_wd+lx` advance,
  and `cur_h = edge-10`.
- `Vm::vlist_leader` ports `pdftex.web:18995-19044`: `rule_ht` from glue,
  `top_edge` alignment, A/C/X placement, `leader_ht = height+depth`,
  `cur_v = edge-10`.  A vlist rule leader paints one rule whose thickness is
  the adjusted glue height and whose width is the rule width (running width
  resolved against the containing vlist), exactly as source `fin_rule`
  (`rule_dp:=0`).
- Hlist rule leaders use the rule's own height/depth (running values resolved
  against the containing hlist) and the adjusted glue width.
- A box replica re-enters the ordinary recursive output routine with the
  saved parent coordinates: hlist replicas use `base_line + shift`, vlist
  replicas use `left_edge + shift` and `top + height`.  Parent cursor and
  text state are restored after every replica; nested boxes and leaders use
  the same paths.  Nested text/font state is canonicalized through the normal
  `pdf_font_for` resource path.
- Nonpositive glue widths/heights, box dimensions and rule thicknesses never
  divide: they follow source `move_past`, advancing the parent by the
  adjusted glue (rule leaders still advance even when unpainted).  Running
  dimensions from a negative/zero parent simply fail the `>0` paint test.
- The stored `Node::Glue { leader }` is only read.  Rendering never takes or
  frees the leader per replica; the consuming shipout root is still flushed
  exactly once.

## Deferred I/O

`Vm::doing_leaders` mirrors `pdftex.web`'s `doing_leaders`.  While one
replica is being output, deferred `\openout`/`\write`/`\closeout` whatsits
are skipped (`pdftex.web:36179-36198`); nested replicas inherit the flag and
each replica restores the previous value.  Immediate operations during
construction and ordinary deferred writes before/after leader glue still run
in list order.  Unknown/PDF whatsits and specials remain visible errors.

## Oracles and tests

- `s5-leaders` — design S5: horizontal running `\hrule`, `\c`/`\x` repeated
  2pt squares, exact MediaBox, decompressed source stream, 144dpi raster and
  font gate against pinned pdfTeX 1.40.29.
- `s5v-leaders` — vertical A/C/X columns: rule leaders painting the full
  adjusted glue height and box leaders replicating height+depth boxes.
- `s5t-leaders` — text/ligature leader boxes (two `office` boxes with the
  ff/ffi ligature, two cmr10 sizes sharing one canonical `/F1` resource) and
  a nested leader box that itself replicates 14 rule pairs.  Font/CMap gate.
- Tests assert independent MediaBox/stream facts (80 squares at exact source
  x positions; three full-height rule strokes; 51 vertical box replicas), not
  merely a mirror of renderer internals.
- `deferred_writes_are_suppressed_inside_replicated_leaders` checks actual
  aux bytes: an ordinary before-write and after-write execute, while writes
  in the replica and in a nested replica produce no bytes/files.
- `cargo test -p lrs-vm --test pdf_shipout`: 53 passed.  Full VM/kpse/trace
  and format-reload checks are manager-finalization work.

## Remaining gaps

- No new fixture yet for expanded fractional glue rounding as a standalone
  gate, an explicit `xleaders` quotient/remainder edge table, or leader shift
  stored on the leader box itself (nested `\raise` replicas are exercised).
  Horizontal A/C/X rules/boxes and aligned non-zero origins are covered;
  vertical A/C/X rules/boxes are covered.
- Resources/links/images/specials/subsetting/map-scope creep is intentionally
  out of scope; PDF whatsits still fail visibly.
- `\leaders` in output routines/inserts uses the same renderer but has no
  separate oracle in this slice.
