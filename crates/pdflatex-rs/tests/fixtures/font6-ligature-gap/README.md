# Valid font-ID-6 ligature-interior known gap

Permanent, ordinary-input reproduction of the deferred P2 documented in
`docs/trial/FONT6-MERGE-DECISION.md` and `FONT6-ADJACENCY-BOUNDARY.md`.
It is **not** malformed input, and its failing output is **not** a pass.

## Files

- `main.tex` — exact minimized source from the focused review, SHA256
  `d143ca7ba169eba0ffafbdc91471965048f13d1df7e125d38b43c03829d99cb1`.
- `reference-trace.txt` — expected first-pass paragraph trace from pinned
  pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026), SHA256
  `a9c95dcc0c547a7bed882e274687c09d431becccf2d04df26d5ec1fd61204c5e`.
  The decisive oracle line is `@ via @@0 b=3323 p=0 d=11042329`; current
  lrs-vm reports `b=10000` there and selects a different line layout.

## Oracle command

Both engines run in separate directories with identical source and flags:

```text
pdftex -ini -etex -no-shell-escape -interaction=nonstopmode main.tex
lrs-vm -ini -etex -no-shell-escape -interaction=nonstopmode main.tex
```

The ignored integration test `tests/font6_ligature_known_gap.rs` performs this
live differential comparison. Run it deliberately:

```text
LRS_PDFTEX=/home/philip/.local/bin/pdftex \
cargo test -p lrs-vm --test font6_ligature_known_gap -- --ignored --nocapture
```

It is red by design until the source's physical-adjacency path is modelled; it
never counts as a normal-suite pass. Do not hide the mismatch with a normalizer,
gate relaxation, guessed constant, neighbor shortcut, or `should_panic`.
