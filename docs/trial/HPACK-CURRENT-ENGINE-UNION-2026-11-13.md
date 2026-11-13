# HPACK current-engine union — corrected every-pass evidence (2026-11-13)

Status: **exact reviewed source correction merged into the current engine, and
the paper acceptance protocol corrected.** The source review approved only the
narrow `d388222` hpack rule and explicitly rejected every-pass acceptance claims
from the older runs. This union preserves both reviewed engine fixes, records
one actual full suite, and runs four real cases in one bounded batch from fresh
source-only workdirs with the locked reference pass schedule. All four cases
pass the unchanged strict gate, normalized target and every-pass
auxiliary-byte/hash/presence checks. This is not a corpus-wide, full-parity or
benchmark claim.

## Exact code tested and source preservation

- Start main: `09b938f7ee7164fc819b7a18039dc0d91f5d3c5e` (current runtime
  `8aff613` merged as `4ed9679`; full 541 passed / 0 failed / 21 ignored;
  schema 33; genuine format below). This includes the reviewed
  `pre_display_size` margin-kern arm in `mathmode.rs`.
- Trial docs-only update fetched before work: `462650a` changed only
  `docs/trial/MANAGER-NOTES.md` (24+/10−); merged as `4a87925`. No engineering
  content imported.
- Exact reviewed candidate: `d388222100ffa2838ac520b3355b3a1654ba93c0`
  (directed base `0def38456db46f6093b0569583e86a7e914deede`), merged with
  `--no-ff` as `586e3a4`. Source review:
  `/var/tmp/review-d388222/REVIEW.md` — **GO for the narrow source only;
  NO-GO for every-pass acceptance of the old 14140/13962 runs**.
- Tested code head: `586e3a46b0fefe71ec8d2e918bdb72142c08afb3`. The report and
  evidence files in this commit are a docs-only delta; no engine rebuild after
  testing.
- Preservation, independently checked at the tested head:
  - `crates/lrs-vm/src/nodes.rs` SHA-256
    `0241460955e318071388691e6449e3b1465d4ae9e3010f3150b367b332873b18`,
    **byte-identical to `d3882221`**.
  - `crates/lrs-vm/src/mathmode.rs` SHA-256
    `733c9fe5ad71947e23b5353805e22051c865993dd2607159928e8c280723639e`,
    **byte-identical to `09b938f`**.
  - `git diff --name-only 09b938f..HEAD -- crates/lrs-vm/src crates/lrs-kpse/src
    vendor Cargo.toml Cargo.lock` reports only `crates/lrs-vm/src/nodes.rs`.
    Harness, vendor, Cargo, goldens, prelude, oracles, normalizer and schema are
    unchanged. No parent test was dropped: 541 → **542** adds exactly the new
    hpack unit.
- No new engine implementation: this task merges the reviewed correction and
  adds evidence only.

## Binary, format and actual full suite

- Fresh union debug binary: `target/debug/lrs-vm`, **63,821,512 B**, SHA-256
  `8d571c2b2e85f9439883a5347a7e3c5919a89f6dcd3d60c21368a963f83ffea3`.
  Retained binaries `252ce05c…` (current main) and `72514fc0…` (old hpack
  candidate) were not overwritten.
- Genuine schema-33 format reused unchanged:
  `/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt`,
  **11,326,404 B**, SHA-256
  `c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`;
  header `LRSFMT01`, schema 33. No format rebuild.
- One coherent full suite, jobs 1:
  `cargo test -j1 -p lrs-vm -p lrs-kpse` → **542 passed, 0 failed, 21 ignored**
  over 22 result groups. The expected 541+1 was measured, not forced. Focused
  units present and passing:
  `nodes::tests::cal_expand_ratio_zero_returns_natural_glue` and
  `mathmode::tests::pre_display_size_counts_margin_kern_widths`.
  Log `/var/tmp/hpack-union-2026-11-13/full-suite.log`, 47,323 B, SHA-256
  `0ecf94592f6da683a7b06c3b1607f000fd686a5efbab162a1b4903109ade9519`.

## Four real cases — exact schedule, every pass

All runs used the unchanged public `texbench.prepare`/`build`/`compare_pdfs`
APIs, fresh source-only workdirs, no reference work/aux/PDF seed, explicit
`-no-shell-escape`, jobs 1, `SOURCE_DATE_EPOCH=946684800`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`, 120 s per
serial engine pass. Reference trees were hash-verified before and after each
case and were never recompiled.

| case | locked passes | pages by pass | final pages | gate | target | every-pass aux | TeX errors | result |
|---|---:|---|---:|---|---|---|---:|---|
| arxiv-2611.14140 | 4 | 50, 52, 52, 52 | 52 | PASS | PASS | 4/4 exact | 0 | PASS |
| arxiv-2611.13962 | 3 | 25, 25, 25 | 25 | PASS | PASS | 3/3 exact | 0 | PASS |
| arxiv-2611.14508 | 2 | 23, 23 | 23 | PASS | PASS | 2/2 exact | 0 | PASS |
| arxiv-2611.14162 | 2 | 26, 26 | 26 | PASS | PASS | 2/2 exact | 0 | PASS |

Totals: **11/11 passes, 126/126 final pages, 4/4 valid PDFs, 0 TeX errors**.
Strict comparer unchanged (`dpi=144`, position tolerance
`0.001000001 bp`, resource/font/link/metadata checks; 500000-node inspection
budget and existing depth guard).
Each case reports 0 differing pages, 0 target-page differences and 0 document
issues. PDFs remain not byte-equal (first different byte 10), so no byte-parity
claim is made.

| case | candidate final PDF bytes | SHA-256 |
|---|---:|---|
| 14140 | 616,773 | `4ec48f2e413c7d5f2bd19593d7f1ef635d9c0635c62aa0ed2b17a4bbcafe19de` |
| 13962 | 662,077 | `1830ab9a09544354c08478a78503af8666db02a24a4efa0c69aa799b5c511d95` |
| 14508 | 622,140 | `4fc2821fc21036aa38b4e08860676aaeda6aac37a8385de010685257bbaf2585` |
| 14162 | 468,255 | `42435fea6fadbff4e0a873243c525ab257a39fe9e3fed2a6f691e5f339e5be33` |

For every pass, all **11** locked auxiliary suffixes (`.aux .toc .lof .lot .out
.bbl .idx .ind .bcf .nav .snm`) were recorded with presence, byte length and
SHA-256 on both sides. `pass-proof.tsv` records all 121 suffix-presence checks
(11 passes × 11 suffixes), alongside each pass's page count. `aux-proof.tsv`
records the 35 present-file pairs, all with equal bytes and hashes. There are
no missing, extra or changed files.

### 14140 — the corrected external-output timing (closes review finding E1)

- Before pass 1: fresh prepared tree asserted to have **no generated
  `Main.bbl`, no `Main.pdf`, no auxiliary file**.
- Pass 1 therefore ran exactly like the locked reference: **50 pages** and
  `Main.aux` **23,164 B**, SHA-256
  `63728922bd900f3b270375fcf71a376bfc4b62cf3d42e3cb0b8f8003ebed7770` —
  matching the reference pass-1 `aux` and `out`/`toc` byte-for-byte.
- The locked generated `Main.bbl` (**8,125 B**, SHA-256
  `f37fbbe2a38944f5b4c08d4c2ece522be3f012ca398d05e0966881cafb17b876`) was
  installed **only after pass 1**, reproducing the reference's BibTeX-after-
  pass-1 schedule. No external tool was run by the candidate.
- Passes 2–4 produce the locked 52-page result; every pass's aux/out/toc/bbl
  bytes and hashes equal the reference. Final PDF is the same fixed result as
  the reviewed candidate (`4ec48f2e…`), not the old seeded 52-page pass 1.

### 13962 — source-owned bibliography, every pass proved

The pinned source legitimately contains `ms.bbl` (**5,342 B**, SHA-256
`cafe1ab33c6a886e469e1ee803c0c7155441b2fa3b02aeaf3505865ac93b1137`) before
pass 1; the reference records no external command. All 3 passes match the
reference `ms.aux`/`ms.out`/`ms.bbl` bytes and hashes, closing the earlier gap
where only the final auxiliary files had been compared.

### 14508 — measured generic-fix impact, no assumed root

The stage-5 pilot's current-541 failure was page 22 glyph x `-0.010895 bp`
(gate and target fail; aux pass). With this exact union, 2/2 passes and the
final PDF pass the strict gate, normalized target and all auxiliary checks; the
pre-fix p22 divergence is gone. The source-owned `main.bbl` (**13,668 B**,
SHA-256 `82f89014cff1…`) is legitimate and no external tool ran. This is
reported as the measured generic impact of the reviewed zero-ratio return; it
is **not** a claim that 14508 shares a proved root cause with 14140, and no
additional engine edit was made for it.

### 14162 — vertical/pre-display-size control

The two locked passes with no external output confirm the reviewed
`pre_display_size` margin-kern fix is not regressed by the hpack union: gate,
target and every-pass auxiliary bytes all pass, 26 pages, final PDF SHA-256
unchanged from the earlier reviewed fix (`42435fea…`). Source inputs and
environment are unchanged.

## Historic evidence qualification (not rewritten)

The old `HPACK-EXPAND-RATIO-2026-11-13` runs are retained as **historic
final-only evidence**, and its report now carries an explicit qualification:

- 14140 seeded the generated `Main.bbl` before pass 1, while the pinned
  reference pass 1 had no `Main.bbl` and ran BibTeX only afterwards. The old
  pass-1 52-page/24,327 B `Main.aux` (`39623211…`) and part of pass 2 actually
  differed; passes 3–4 and the final files happened to match. Final equality
  cannot stand in for every-pass acceptance.
- 13962's source-owned bbl was legitimate, but its intermediate auxiliary
  equality was not captured then.
- Neither old run is counted as full paper acceptance; their outputs were not
  rewritten. The fresh runs above supersede the acceptance evidence for these
  four cases only.

## Immutability, raw evidence and manifests

- Per case: source tree, reference prepared tree, every reference auxiliary,
  external output, reference log and reference PDF all re-verified unchanged
  after the run; engine binary/format hashes unchanged; candidate external tool
  runs = 0. Raw cases are under `/var/tmp/hpack-union-2026-11-13/cases/`.
- Raw cache `/var/tmp/hpack-union-2026-11-13/` includes every candidate and
  reference auxiliary byte tree, per-pass PDFs and engine logs, full comparison
  files, `case.json`/`results.json`, build and suite logs. Self-excluded raw
  manifest: **328 files**, SHA-256
  `c4a16f5596a1325911769cd2e5b57f8a6f858cc33efaa17af49e4afa6cbb35c3`;
  `sha256sum -c` passes and the manifest does not list itself.
- Committed compact evidence in this directory:
  `run_union_cases.py`, `commands.sh`, `results-summary.json`,
  `pass-proof.tsv`, `aux-proof.tsv`, `manifest.sha256`.
- `docs/trial/MANAGER-NOTES.md` and `PLAN.md` were not edited by this task; the
  only `MANAGER-NOTES.md` change came from the fetched trial docs commit.
- No retained binary or format was overwritten. No merge to
  `tex-engine-trial`, main, master or any sibling branch; no PR, no new
  worktree, no corpus-wide rerun, no benchmark or full-parity claim. The
  user-deferred valid font-6 ignored RED remains unmodified and unwaived.
