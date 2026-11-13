# Middle delimiters + Type 1 `RD` separator: isolated union verification

Date: 2026-11-13. Branch: `t3/integrate-middle-type1-features` (own explicit
feature branch, unmerged, **not reviewed, not authorized for trial merge**).
Trial base: `dab4fe1` (`tex-engine-trial`, Rust 549/0/23, schema 33,
Python 71 pass/1 skip, harness `b88bcaf`).  This is the test sub-agent's
isolated union of exactly two PENDING source-review candidates; the parent
manager will run one batched Sol HIGH review of the entire union before any
trial merge.

## Result

Two `--no-ff` merges, both clean, integrate exactly:

- middle: `0cbe67a9262da5c1588a8a9db3d9f31260e00fab` (`origin/t3/etex-middle-delimiters`, base `6117fb4`)
- Type 1 RD: `81547c8ebf3b2c1740e1ad172311aca38099a4a7` (`origin/t3/fix-type1-rd-separator`, base `fb480ed`)

Measured on the integrated head `40c362d`:

- full `cargo test -j1 -p lrs-vm -p lrs-kpse`: **554 passed, 0 failed, 25 ignored**, exit 0 (expected additive 549 + 1 middle unit + 4 RD tests).
- both new ignored real-format middle probes pass against the reused genuine middle format: **2/2**.
- the RD real-font PDF/program regression passes in the full suite and again filtered: **1/1**.
- actual arXiv:2401.01700: **2/2 locked passes, 28 pages, exit 0, 0 TeX errors, valid PDF, gate + target + aux PASS**.
- actual arXiv:2401.02010: **3/3 locked passes, 27 pages, exit 0, 0 TeX errors, valid PDF, gate + target + aux PASS**.
- total actual: **55 final pages, 5 passes, 55/55 auxiliary suffix flags exact, 7/7 present auxiliary byte pairs identical, 0 candidate external tools**.
- CMEX10/CMSY10 subset charsets and per-page code usage match the reference exactly; the 01700 `xyatip10` `d124` decrypted CharString also matches exactly.
- immutable reference manifest 610/610 and pilot manifest 617/617 still verify; both manifests unchanged before/after.

No engine fix, schema change, gate/waiver change, package install, source
edit, seeded reference/aux/PDF, sibling checkout mutation or review was made.
`MANAGER-NOTES.md` and `PLAN.md` are unchanged.

## Merge and ancestry proof

```
40c362d Merge commit '81547c8...' into t3/integrate-middle-type1-features
        parents a3f18f7 81547c8
a3f18f7 Merge commit '0cbe67a...' into t3/integrate-middle-type1-features
        parents dab4fe1 0cbe67a
```

`git merge-base --is-ancestor` confirms both `0cbe67a` and `81547c8` are
ancestors of the tested head.  The two feature merge-bases with the trial are
`6117fb4` (middle) and `fb480ed` (RD); each feature is an ancestor of its
remote ref at the exact requested SHA:

| ref | SHA-256 commit |
|---|---|
| `origin/t3/etex-middle-delimiters` | `0cbe67a9262da5c1588a8a9db3d9f31260e00fab` |
| `origin/t3/fix-type1-rd-separator` | `81547c8ebf3b2c1740e1ad172311aca38099a4a7` |

Only public static refs/source hashes were inspected; no sibling checkout was
read, mutated or polled.

## Additive union and byte identity to owning parents

Each integration delta is exactly the owning feature delta; no extra edit was
needed and no conflict resolution changed a feature file.

| engine file | owner | SHA-256 at tested head = owning parent |
|---|---|---|
| `crates/lrs-vm/src/mathmode.rs` | middle | `0a223707425f2b31768ab7c79d03fc312e91a7f762a2ec1aa4db5deaa6d15112` |
| `crates/lrs-vm/src/nodes.rs` | middle | `fe1192e1a1e3a4ec36ef35ec8ac701bb3af8f8a6e27b0f67ae50d16c2650753a` |
| `crates/lrs-vm/src/print.rs` | middle | `07a0c7bd21407aa6c97d114a1afbf6e1a09ae5a74baee9e7becfb870180f9f3d` |
| `crates/lrs-vm/src/pdf/type1subset.rs` | RD | `e2abbc4bb60e0dc0d9f53412321aad547c0d555892d19ebad19ca3af47ffa65d` |

`git diff --name-only 0cbe67a..HEAD -- crates/lrs-vm/src crates/lrs-kpse/src
Cargo.toml Cargo.lock vendor` is exactly
`crates/lrs-vm/src/pdf/type1subset.rs`; the reverse diff from `81547c8` is
exactly the three middle files.  No other engine, Cargo or vendor path
differs.

Shared test files resolved additively without touching a parent test body:

- `crates/lrs-vm/tests/trace/PASSING`: only `+13-math-middle-delimiters` and
  `+13-math-middle-delimiter-errors`.
- `crates/lrs-vm/tests/pdf_shipout.rs`: only one new test function appended
  (`pdf_type1_rd_separator_keeps_leading_space_charstrings`); no existing
  test, oracle, prelude or helper line changed.
- New files only: middle `etex_middle.rs`, two trace `.tex`/`.log` pairs and
  the physics/braket fixtures; RD `m3x-type1-rd-separator` fixture, map and
  oracle PDF.
- `git diff --diff-filter=D 0cbe67a..HEAD -- crates/lrs-vm/tests` is empty;
  every parent fixture, trace, golden and ignored RED case is retained.
- Middle test/trace sources and RD fixture/oracle are byte-identical to their
  owning parent (`git diff --quiet <owner> -- <paths>`), so the full tests are
  source-exact.

## Format reuse proof (no rebuild)

The union reuses the genuine middle schema-33 format (not overwritten):

- path `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
- 11,326,570 bytes, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`
- magic `LRSFMT01`, schema 33.

Proof that persisted layout and primitive meanings are exactly the middle
parent's, relying on the additivity result above:

- `dump.rs` (format writer/loader, `VERSION = 33`) and every other format-state
  file are byte-identical to the middle parent; `nodes.rs` (which owns the
  serialized `NoadNode`/`SemanticNest`/`Payload` layout and the serde-skipped
  runtime `delim_ptr`) is byte-identical; `mathmode.rs`/`print.rs` own the
  `\middle` primitive registration and meaning printing and are byte-identical.
- The only engine delta from the middle parent is `pdf/type1subset.rs`, the
  pure PDF Type 1 CharString dictionary parser, downstream of format
  dump/load and primitive registration.
- `lrs-vm --list-primitives` is byte-identical between the middle binary
  (`c746f0db...`) and the union binary: 517 lines, empty diff.
- Union binary + middle format: `MIDDLE-DEFINED=YES`, exit 0, zero `!` lines.
- Union binary + retained old format `a14707ec...` (11,326,528 bytes): still
  loads, `MIDDLE-DEFINED=NO`, exit 0, zero `!` lines — no magic primitive
  injection and no serde-default shim.
- Both format files were re-hashed after all controls and are unchanged; the
  suite's existing `format_reload_equivalence` also rebuilt/loaded a format and
  reran both new middle traces on the loaded format (green).

## Suite

Command:

```sh
CARGO_TARGET_DIR=~/.cache/latex-rs-build-tmp/middle-type1-union-target \
TMPDIR=/var/tmp cargo test -j1 -p lrs-vm -p lrs-kpse
```

Measured **554 passed / 0 failed / 25 ignored**, exit 0.  The 25 ignored are
the prior 23 plus the two new `etex_middle` real-format probes, which were run
separately with:

```sh
LRS_REAL_FORMAT=.../etex-middle-delimiters-2026-11-13/pdflatex.lfmt \
cargo test -j1 -p lrs-vm --test etex_middle -- --ignored --nocapture
```

Measured **2 passed, 0 failed**.  The RD real-font test
`pdf_type1_rd_separator_keeps_leading_space_charstrings` passed both inside the
full suite and filtered (`1 passed, 0 failed`); it verifies the five observed
leading-encrypted-space fonts, five subset programs and descriptor profile
against the pinned pdfTeX oracle.

Harness source `b88bcaf` is unchanged over `bench/texbench/texbench` and
`bench/texbench/tests`, so the comparer/normalizer/prelude/golden/guard surface
is exactly the reviewed one: strict resource/font/program/Encoding/CMap/
image/link/metadata/raster, 0.001 bp target and 500,000 form/node/depth guards
are untouched.  No Python harness rerun was needed (bench unchanged); the
existing 71 pass/1 skip source proof stands.

## Actual papers

Input is the immutable stage-7 pristine prepared source; no source edit, no
package install, no bbl, no external tool, no PDF/aux seeding.  Public
`texbench.prepare`/`build`/`compare_pdfs`, explicit `-no-shell-escape
-interaction=nonstopmode`, 120 s serial per pass, `SOURCE_DATE_EPOCH=946684800`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`.

| case | locked passes | pages | exit | TeX errors | PDF valid | gate | target | aux | candidate PDF |
|---|---:|---:|---:|---:|---|---|---|---|---|
| arXiv:2401.01700 | 2 | 28 | 0 | 0 | yes | PASS | PASS | PASS | 592,347 B `23e5d8daaf52ebea012bf9983f30c3ed0d30e8ef0d8d745a02cb48c29e0a3036` |
| arXiv:2401.02010 | 3 | 27 | 0 | 0 | yes | PASS | PASS | PASS | 389,815 B `f929b9a3f7d1a75a9ad36977a8d9bcb733802f012825cc66fa5d2ce0a1113139` |

Reference PDFs (immutable): 01700 592,550 B
`60f69ff7c13dbeee35c869ddb870dce80e7246d80a9cc87df376b56b4b36e0c8`;
02010 389,941 B
`7d66687a4a648faada7fea62f18704ed3874ec707ac16574768255c8ff99bf4c`.
Both loose byte identity is **not** claimed (different trailer/ID metadata);
both public gates and the target gate pass page by page.

Auxiliary evidence: all 11 suffixes were captured at every actual pass
(55/55 presence flags exactly equal).  Presence is `.aux`+`.out` for 01700 and
`.aux` only for 02010; all 7 present file pairs are literal-byte equal, not
merely hash-equal:

| case | pass | present aux bytes |
|---|---:|---|
| 01700 | 1 | `main.aux` 11,492 B `52d9393b803688ce...`; `main.out` 9,410 B `434dac714e5c09fa...` |
| 01700 | 2 | same two files, same bytes |
| 02010 | 1 | `main.aux` 9,160 B `905ec28549b91473...` |
| 02010 | 2 | `main.aux` 9,160 B `d34aa778f1881091...` |
| 02010 | 3 | same `main.aux` bytes as pass 2 |

Engine exit/error, PDF validity, gate, target and aux are recorded separately;
there is no aggregated "pass" that hides a gate.  Neither case has a reference
external tool run or source-owned bbl, so there was nothing to install after a
pass and no generated bbl was ever present.

## Font inventory restored

`probe_union_fonts.py` extracts the embedded Type 1 programs and the per-page
text-code usage from the retained candidate/reference PDFs (read-only):

- 02010 CMEX10: 40/40 glyph charset names and usage counts identical, including
  `vextendsingle` code 12 used 41 times and code 41 used twice.
- 02010 CMSY10: 41/41 charset and usage identical (middle bar inventory no
  longer differs from the reference).
- 01700 CMEX10 28/28 and CMSY10 35/35 charset/usage identical.
- 01700 `XYATIP-Medium` `d124`: decrypted CharString 74 B SHA-256
  `6b161d6cf7ae9f0c41299a9fa1e8617cc3a2c8d172dd734fe47c5cd746f04c67` in
  both candidate and reference — the exact formerly failing glyph now embeds
  the same valid program.  No glyph stub, map override or calibration exists.

## Reference immutability

- stage-7 reference bytes: 610-entry self-excluded manifest
  `ace2f5a2d2b38c0881465637abeeda0ab881375cb9b3b469cafbba7da97f49ac`,
  610/610 verify before and after.
- stage-7 native pilot: 617-entry self-excluded manifest
  `9c62c9411324f9e5d38c5cd12dc70b0d05a9920362bf232a7f42c5ff55a8b97a`,
  617/617 verify.
- every reference archive/source/prepared tree, per-pass aux byte, log and PDF
  re-hashes equal in the per-case before/after records.
- retained binaries/formats were only read:
  middle `c746f0dbdbf1bde6d0003164392dbaccbb4ca56b0751c7c9450b1442281f3620`,
  baseline 549 `caf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9`,
  old format `a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224`.

## Limits and hand-off

- Both source candidates remain **PENDING review**.  This report claims only
  measured integration/verification, not source GO or trial acceptance.
- The union is on one isolated feature branch; no PR, main/trial/master or
  sibling push, no new worktree, no review, no subagent.
- No out-of-scope fix was implemented.  The known 14505 destination RED,
  08149 NOVERDICT and font-6-only waiver are untouched; no full 108/current
  100, benchmark or reference campaign is claimed.
- The next step is the manager's one batched Sol HIGH review of the entire
  union, then a separate trial-merge decision.

## Evidence

Committed in this directory: `run_union_replay.py`, `probe_union_fonts.py`,
`commands.sh`, `results.json`, `run-lock.json`, `font-inventory.json`,
`SHA256SUMS`.

Raw, outside git:
`~/.cache/latex-rs-build-tmp/middle-type1-union-2026-11-13/` — one full-suite
log, ignored/filtered test logs, format controls, primitives diff, per-case
prepared/candidate work, pass logs, all aux reference/candidate bytes,
comparer diffs, retained PDFs, per-case before/after immutability records,
results/run-lock/union-identity JSON, and the self-excluded
`raw-sha256.txt` (**83 entries**; SHA-256
`bf4e46191a87e6ef4652a575735d8007f10b217e8ce81ce2231652d7a901e8e3`).

Engine/tested-head facts: union binary
`~/.cache/latex-rs-build-tmp/middle-type1-union-target/debug/lrs-vm`,
64,312,352 B, SHA-256
`fbd86fda58bc5482a105cd8375dd6dc26a0926a5ca2a54fa46e5237620ca762c`;
tested source head `40c362dcedc909ba855301cf47204d2af090aecc`; the evidence
commit is docs-only (no engine/test/harness delta after `40c362d`).
Suite log SHA-256 `30bc79af9c25d5c2b74b370335425f79c47685b1cbf0b623412432872b37f51e`;
ignored-probe log `0180821d22b9679d4d38bfb9aa460caff882d89fd63cd17ce7eac28e7ad19de1`.

## Pricing / stop

Actual UTC at launch 2026-11-13T22:45Z (Friday, paid window open; not inside a
blocked window).  One-time pause `scheduled-task:75b3d8e5-e3ff-45ee-bf56-
ee5278c612be` was verified enabled and bound to
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next run
**2026-11-16T00:55:00.000Z** — hard stop for this work.  No further paid run
may start at/after that boundary; no polling of the pause is performed here.
