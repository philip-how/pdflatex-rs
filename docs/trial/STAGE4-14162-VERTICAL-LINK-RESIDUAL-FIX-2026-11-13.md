# Stage-4 `2611.14162` vertical position / link residual — source fix

Status: **root-caused and fixed in the VM.** The current 540 engine was
rechecked first, the first actual remaining difference was reproduced exactly,
the first wrong scalar was located in the engine's `\predisplaysize`
computation, and a one-line generic correction (plus a permanent unit test)
makes the actual paper pass the strict gate, normalized target and every-pass
auxiliary checks. No paper-specific constant, source edit, forced break,
comparer change or schema change was used.

Actual UTC: start `2026-11-13T14:40:58Z`; final replay `2026-11-13T15:05Z`;
hand-off check `2026-11-13T15:06:36Z`. Friday paid window open. The brief's
one-time pause `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` remains
`verified enabled / bound to c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47 /
nextRunAt 2026-11-16T00:55:00.000Z`; no blocked window was entered.

## Scope

Only `arxiv-2611.14162`, only the two locked reference passes, one pristine
fresh source-only work directory, no external tools, no seeded final
auxiliary files or output PDF, and the public strict comparer. No other paper,
no full-65 campaign, no benchmark, no package installation, no reference
re-run, no sibling checkout/branch inspection, and no PR/review launch. The
user-deferred font-six gap is unchanged; no other waiver was applied.

## Current-540 recheck (first, before diagnosis)

Retained baseline binary (not overwritten):
`/home/philip/.t3/worktrees/latex-rs/t3-4570e39a/target/debug/lrs-vm`,
63,820,880 B, SHA-256
`5b9982ef420c0ee0c5b089c7605b5c88998bbdfa31f7b9aee4c9ff57af65d692`.
Genuine schema-33 format (not overwritten):
`/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt`,
11,326,404 B, SHA-256
`c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`.

The 540 recheck produced the **same candidate PDF as the old 538 pilot**,
SHA-256 `74c7bd4cf5244775c80701223364efb273de08df4a4ba404aa1f9e0902de4341`,
468,221 B, 26 pages: the reviewed TJ writer change does not affect this
paper. Result: gate FAIL, target FAIL, every-pass aux PASS (2/2 exact).

Actual first remaining differences (unchanged from the pilot, recorded from
the current-540 run):

- gate `document_semantics`: five named destinations, all anchored on page
  17 — `429.855` vs `433.281`, `322.582` vs `320.708`, `158.725` vs `158.35`,
  `595.942` vs `597.655`, `613.769` vs `615.268`.
- links on pages 3, 9 and 18 point at those same page-17 anchors; page-3 and
  page-9 link targets change from `595.942` to `597.655` and from `613.769`
  to `615.268`.
- first target difference: page **17**, canonical byte **1,923**, 6,318
  tokens on both sides. Page 17 records 2,015 `glyph_position` differences,
  one path, one link, one page-envelope and one raster difference. The first
  recorded glyph is `∆` with y-origin displacement **−0.375 bp**.
- every-pass auxiliary bytes/hash/presence are exact for both passes.

## Source root

The first wrong scalar is `\predisplaysize` for the primitive display after
the one-word paragraph `where` (display opened at pinned source line 1485;
`\everydisplay` reported input line 1486, the displayed
`Φ1(v)=…, Φ2(v)=…, Φ4(v)=…` formula):

| scalar | reference pdfTeX | current 540 engine |
|---|---|---|
| `\predisplaysize` | **49.51964 pt** | **49.91383 pt** (before fix) |
| display displacement `d+s` | 49.69876 pt | 49.69876 pt |

`49.51964 pt` is `2·quad (21.90005) + 27.61959` (natural width of the line
`where`). That line begins with microtype's pdfTeX margin kern
`\kern-0.3942 (left margin)`. The engine's `pre_display_size` loop counted
ordinary `kern`/`math` nodes but fell through on `margin_kern_node`, so it
reported `49.91383 pt` — exactly `0.39419 pt` too wide.

The short/long display test is `(d+s <= \predisplaysize) or l`: with the
correct value the display is **short** (`49.69876 <= 49.51964` is false);
with the too-large value it is **long**. The first wrong box nodes on page 17
are therefore:

```
reference: \glue(\abovedisplayshortskip) 0.0 plus 4.54997
           \glue(\belowdisplayshortskip) 2.27498 plus 4.54997
candidate: \glue(\abovedisplayskip) 4.54997 plus 4.54997
           \glue(\belowdisplayskip) 4.54997 plus 4.54997
```

The wrong choice adds 6.82495 pt of natural page height. The page's top-level
vbox glue set changes from reference `0.20126` to candidate `0.11859`, which
redistributes all stretchable vertical glue on page 17. That moves the
display and later lines by the observed staircase amounts, shifts all
page-17 glyphs/paths/anchors, and makes the named destinations and the links
that target them differ. The earlier `\predisplaysize` difference at input
line 1400 (`270.92409` vs `271.31828 pt`) has the same root but does not cross
a short/long threshold, so the first observable output divergence remains
page 17.

This is a generic VM state/scalar defect (pdftex.web §1137 `init_math` /
`pre_display_size`), not a box-layout, delimiter, rule, math-construction,
PDF-origin, filename, word, class or paper-specific defect.

## Fix

`crates/lrs-vm/src/mathmode.rs`, `pre_display_size` (§1137), matching
pdftex.web:30657-30673 (`margin_kern_node: d:=width(p);` — counted, not
visible):

```rust
Some(Node::Kern { width, .. })
| Some(Node::MarginKern { width, .. })
| Some(Node::Math { width, .. }) => (width, false),
```

Permanent test `mathmode::tests::pre_display_size_counts_margin_kern_widths`
builds two hlists differing only by a `-3942 sp` `MarginKern` before a rule
and asserts the natural-width difference is exactly `3942 sp`. It is
**RED** on the unpatched source (`left: 0, right: 3942`) and **GREEN** after
the fix. Ordinary `Kern` behavior is unchanged.

No schema bump, format rebuild, harness, golden, prelude, normalizer,
comparer, key, alias or tolerance change. The retained schema-33 format
loads and runs unchanged.

## Verification at final source

- `cargo test -p lrs-vm -p lrs-kpse`: **541 passed, 0 failed, 21 ignored**
  (baseline 540 + the new unit test).
- Exact `14162` replay with the fixed binary and the same retained format:
  pristine source-only start, exactly 2 passes, no external tool, no final
  aux seed, `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `TMPDIR=/var/tmp`, explicit `-no-shell-escape`.
- Result: **gate PASS, target PASS, near PASS**, 26/26 pages, **0 pages with
  any difference**, **aux 2/2 exact** (same bytes/hash/presence as the locked
  reference on both passes), 0 TeX errors, valid PDF.
- Fixed candidate: SHA-256
  `42435fea6fadbff4e0a873243c525ab257a39fe9e3fed2a6f691e5f339e5be33`,
  468,255 B.
- The complete page-17 `\showbox` vertical-list dump from the fixed engine is
  identical to pdfTeX (3,675 lines; only truncated `\write` diagnostics were
  excluded), including glue set `0.20126`. The `\predisplaysize` probe now
  matches pdfTeX exactly at both input-line 1400 and 1486.
- Fixed binary: SHA-256
  `252ce05c60fc3282d89b688229bf8a39befb39de2868baf59f9993ad7affab18`,
  63,820,968 B, built from the current trial head plus the fix. Format
  unchanged at
  `c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`
  (schema 33).

## Immutability

- Pinned `14162` source tree hash: `9160811241d885b915d6f19c60d20b290aeec6c84246f78c988e42e2cbe01d5f`
  before and after; the prepared tree equals the same hash; `compile_fixes=[]`,
  `replacements=[]`, `converted_eps=[]`, `latin_modern_injected=false`.
- Reference PDF SHA-256
  `d50f5e476ea5efb9aef3411915c1eda1b1444546c31a90051dc4a0e6e6105f36`
  before and after; no reference pass or external output was run or changed.
- Reference-intake raw manifest `logs/raw-sha256.txt` (790 files, SHA-256
  `ba4534dd7df2f2a139122a939d7346fc7a8844e4aca3bb37656be5149ef0c561`)
  and pilot raw manifest `raw-sha256.txt` (718 files, SHA-256
  `5373073cbf4948029d9241a2a0af47b99d3a5d2526c838fbe027a4613e59f655`)
  both pass `sha256sum -c` after this work.
- The retained 540 baseline binary and the genuine schema-33 format were not
  overwritten. Only this feature worktree's `target/debug/lrs-vm` was built.

## Artifacts

- Report: `docs/trial/STAGE4-14162-VERTICAL-LINK-RESIDUAL-FIX-2026-11-13.md`
- Report-local evidence:
  `docs/trial/stage4-14162-vertical-link-residual-2026-11-13/`
  (`replay_14162.py`, `results.json`, `baseline-540-results.json`,
  `box17-diagnosis.txt`, `predisplaysize-diagnosis.txt`, `commands.sh`,
  `SHA256SUMS` self-excluded).
- Raw candidate/aux/compare bytes and diagnostic copies:
  `/home/philip/.cache/latex-rs-build-tmp/stage4-14162-recheck-2026-11-13/`,
  with a self-excluded `raw-sha256.txt`.
- Tested source: current trial head `b2fc39da227ff12fc5ec9e7976db2df20fccfa70`
  (docs-only after `ce79306`) plus this fix commit. The source-relevant tree
  is the 540 engine plus the one match arm and one test.

## Remaining limits

This is a fix for the actual `14162` residual only. It is not a full-65
result, not a re-run of the other stage-4 papers, not a benchmark, and not a
general display-skip or hyperref conclusion. The single deferred font-six
valid-input gap remains RED; no waiver was changed. The paper's remaining
26 pages and all five named destinations/links now pass, so no `14162`
RED-minimum or waiver remains.
