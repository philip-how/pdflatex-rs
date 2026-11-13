# Runtime shell-escape policy repair (2026-11-13)

Status: **bounded runtime repair complete and tested.  The former Tufte
`hardwrap.sty` pipe-input failure is gone under the corrected disabled profile.
Both official Tufte cases now stop in pass 1 at the next, independent primitive
gap: microtype's `\letterspacefont` / `\tagcode`.**  This is not a Tufte pass,
not a five-case reacceptance, and not a paper/corpus acceptance claim.

Actual UTC checked at start and finish: `2026-11-13T10:46:19Z` /
`2026-11-13T11:06Z`.  The verified one-time paid pause is
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, enabled/bound to the
manager, `nextRunAt=2026-11-16T00:55:00.000Z`; Monday hard stop was respected.

## Source contract

- Base head: `781d23175571dd3736c83fa632f90f7e862dfe77`.
- Branch: `t3/runtime-shell-escape-policy`.
- Tested code head: `d5554691a437309018095748cc34af3d195b4c1e`
  (`d555469`), author Philip Howard
  `<161447541+philip-how@users.noreply.github.com>`.
- Candidate binary: `target/debug/lrs-vm`, **63,590,936 bytes**, SHA-256
  `368da2837d80d459022f5f3a49104ac2311ba0022fc7f4eddb8df4b3f781fa1d`.
- Format: the retained genuine schema-32
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  **11,326,128 bytes**, SHA-256
  `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
  It was not rebuilt.  No format layout field changed and the schema stays 32.
- Pinned canonical WEB remained
  `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`, SHA-256
  `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`;
  matching source was `/home/philip/.cache/latex-rs-font6-ref/texlive-20260301-source/`.
- No package, corpus document, gate, normalizer, tolerance or held-ligature
  file was touched.  `MANAGER-NOTES.md` and `PLAN.md` were not modified.
- Trial fetched at handoff: `origin/tex-engine-trial` is
  `33a0fdd591dfc14b7fb90c415f0802da2c51b640`.  Its code diff from the tested
  base is empty (`git diff --stat 781d231..origin/tex-engine-trial -- crates
  bench/texbench`), so this branch was not rebased or merged over the
  manager-owned notes; integration is left to the manager after review.

### Semantics implemented

`\pdfshellescape` now reads a runtime launch policy instead of the old
hardcoded `2` (`scan.rs`).  The policy is a `Vm` field, outside serialized
`State`, so `load_format` keeps the process policy rather than a dump-time
capability.  The corrected Tufte replay is also the retained-format proof:
that format was dumped under the old default-2 profile, yet both pass-1 logs
show `shellesc`/ifplatform taking the disabled path because the new process
was launched with `-no-shell-escape`.

| request | CLI forms | `\pdfshellescape` | execution behavior |
|---|---|---:|---|
| default | none | **2** | source-compatible TeX Live `shell_escape=p` status; no command execution |
| explicit disabled | `-no-shell-escape`, `--no-shell-escape`, `-disable-write18`, `--disable-write18` | **0** | `\write18` reports `runsystem(...)...disabled.`; nothing runs |
| explicit restricted | `-shell-restricted`, `--shell-restricted` | **2** | status accepted; an actual `\write18`/pipe request raises an explicit unsupported error |
| unrestricted | `-shell-escape`, `--shell-escape`, `-enable-write18`, `--enable-write18` | rejected at launch | exits non-zero; never advertises status 1 |

Enable/disable options update web2c's `shellenabledp` in order, while
`-shell-restricted` also sets a separate sticky `restrictedshell` flag.
A later enable option does not clear that restriction. For example,
`-shell-restricted -no-shell-escape -shell-escape` reports 2, while a lone
`-shell-escape` still requests unsupported unrestricted mode. A final
`-no-shell-escape` disables either mode.  A real pipe `\input`
under status 2 is now an explicit "pipe input is not supported under
restricted shell escape" fatal error, not a misleading missing-file error.
The startup/log banner prints `restricted \write18 enabled.` only when the
effective status is 2, matching pdfTeX.

The source-compatible default remains 2, so the existing `08-pdftex-versions`
golden and every other existing oracle are preserved.  The supported
differential profile is the one the reference already uses:
`-no-shell-escape` on both sides.

## Verification

- Full native suite on final source: **518 passed, 0 failed, 19 ignored**
  (`cargo test -j1 -p lrs-vm -p lrs-kpse`; all 338 gated traces and
  format-load equivalence passed).  Log:
  `/var/tmp/lrs-shell-full-tests.log`.
- New process tests: **5 passed** (`crates/lrs-vm/tests/shell_escape.rs`),
  plus **3 unit tests** in `shellescape.rs`.  They cover:
  aliases, default 2, disabled 0, `-shell-restricted`, enable/disable option order,
  `\the`/`\meaning` expansion, banner suppression, format dump/reload under
  both policies, explicit unrestricted rejection, disabled `\write18`
  reference wording, restricted `\write18` explicit failure without execution,
  and a genuine minimal hardwrap-style pipe probe that skips the pipe only
  under the disabled profile.
- Python harness after the public `vm` adapter change: **70 tests, 69 passed,
  1 skipped** (`bench/texbench`; no failures).
- Live pinned pdfTeX cross-check (not a reference rerun) confirmed the
  source semantics used above: default `2` with the restricted banner,
  `-no-shell-escape`/`-disable-write18` `0`, `-shell-restricted` `2`, and
  enable/disable ordering in the initially tested combinations.
  Review identified and the follow-up corrects the separate sticky restriction
  flag; the original tests did not cover that combination.

## Corrected Tufte replay

Driver:
`docs/trial/runtime-shell-escape-policy-2026-11-13/run_tufte_corrected.py`.
It reuses the immutable class-breadth intake and the exact locked 3-pass
schedules, verifies every pinned source/prepared/archive/reference/PDF/aux/
external hash before running, installs only locked external bytes, and uses
the public strict `texbench.compare.compare_pdfs` and every-pass aux
comparison.  No reference was rerun.

Candidate command (both it and `texbench.build.REFERENCE` explicitly use
`-no-shell-escape`; other command arguments differ):

```
lrs-vm -no-shell-escape -fmt=<retained schema32 pdflatex.lfmt> \
  -interaction=nonstopmode <main>
```

Environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
`LC_ALL=C`, `TMPDIR=/var/tmp`, `openin_any=p`, `openout_any=p`.  Both cases
started source-only, with no final-aux seed.

| id | locked passes | attempted / not run | exit | PDF | gate | target | every-pass aux | result |
|---|---:|---:|---:|---|---|---|---|---|
| `ctan-tufte-handout` | 3 | 1 / 2 | 1 | invalid (no pages) | not measured | not measured | not measured | candidate error |
| `ctan-tufte-book` | 3 | 1 / 2 | 1 | invalid (no pages) | not measured | not measured | not measured | candidate error |

Actual counts: **2 selected / 2 engine starts / 2 passes attempted / 4 not
run; 0 gate passes, 0 target passes, 0 auxiliary matches measured, 0 valid
PDFs, 0 byte-equal PDFs; 2 candidate errors; 40 log error lines.**  Locked
reference pages remain **47**; candidate pages emitted **0**.  The raw
`results.json` field `passes_emitted` is the inherited schedule-slot
aggregate for executed cases (2 x 3 = 6), not attempted passes; the actual
attempted count is `passes_attempted = 2`.

Locked external bytes were re-verified but no external tool ran and pass 2 was
not reached: `sample-handout.bbl` 814 B
`ba775432f2cc611e8f5dec655beb11626b3ca8fc171a5f4ac3635d60fe57c490`;
`sample-book.bbl` 1,341 B
`a40e0ed8f906b10e871ec32fd5f981ca5765c03c5018fdec41efc77ec1bd5c99`;
`sample-book.ind` 8,820 B
`b40cc2774f8706460efec5b02e4107d44e7bd55278bb82621d981c08d2458457`.

The disabled policy is genuinely exercised: both pass-1 logs contain
`Package shellesc Warning: Shell escape disabled` and ifplatform's disabled
message, and **0** occurrences of the old
`I can't find file '"|kpsewhich ...` failure.  The pipe branch is not taken.

### Actual next blocker

Both classes now reach the same independent microtype letterspacing gap:

```
! Undefined control sequence.
<recently read> letterspacefont
l.55 This style provides \textsc{a}- and \textsc{b}-heads ...
...
! Undefined control sequence.
<argument> tagcode
```

Source sites in installed TeX Live 2026:
`microtype/letterspace.sty:283` (`\letterspacefont`) and
`:291` (`\tagcode`).  This is a new primitive/letterspacing implementation
gap, not a shell-escape or document error.  It was recorded, not implemented
in this bounded slice.  No later Tufte page or PDF gate is claimed.

## Immutable inputs and evidence

- Intake hashes unchanged: `source-lock.json`
  `f480e4c8fcbae28ba494285ae09b457f73354e00353ab8d840eaeb83a0998912`,
  `reference-results.json`
  `b64f2e99b26c2ea7eff3ed48b583a0f4726b760d2c66d18c7aac8dbf7e4dc299`,
  `reference_inventory.py`
  `7fb3c91155fe7c097d3ba8eec70c7b9cdb0dcec8aa016c365c84d17f7bc179db`,
  `commands.sh`
  `769839937df8d4df041a6e0124c00ad8fccdf1fc8b61a859258b58826eac1c97`.
- Reference raw manifest `logs/raw-sha256.txt` is self-excluded, **409
  files**, SHA-256
  `07011a69667f15d45aae9537dd875d2daefed3838d06cf3abc9355da517fc213`;
  `sha256sum -c` passed 409/409 after the replay.
- Historical evidence was left byte-identical:
  `CLASS-BREADTH-NATIVE-PILOT-2026-11-13.md`,
  `class-breadth-native-pilot-2026-11-13/{run_native_pilot.py,input-lock.json,results.json,commands.sh}`.
  The historical failed result is not rewritten.
- Raw corrected output:
  `/home/philip/.cache/latex-rs-build-tmp/runtime-shell-escape-policy-2026-11-13/`
  (`cases/*/case.json`, pass-1 logs, PDFs, `results.json`,
  `reference-verify.json`, `engine.json`).
- Report-local artifacts and hashes are in `SHA256SUMS` (which excludes
  itself): `run_tufte_corrected.py`, `input-lock.json`, `results.json`,
  `commands.sh`, `NEXT-BLOCKER.txt`.

## Not claimed

- Not a Tufte/handout/book pass; both stop in pass 1 at `\letterspacefont`.
- Not 5/5 or 49/49 native, not a 100-document result, not a combined-corpus
  rerun, not a reference rerun or benchmark.
- No shell, pipe, restricted or unrestricted execution was implemented.
  Status 2 is a policy query; actual restricted execution fails explicitly.
- No package/document patch, format rebuild, schema bump, gate/normalizer/
  tolerance exemption, source-specific heuristic, or held-ligature use.


## Manager review corrections (2026-11-13)

The focused HIGH review of exact `1111daf` found one P2 disabled-write log
printing defect and one P3 option-order discrepancy. Both are corrected in
the follow-up, without implementing external execution:

- `write_shell_escape` prints command bytes through WEB `print`
  (`print_byte`), as `tex.ch` explicitly requires, preserving `^^I`, `^^A`
  and `^^?` rather than writing those control bytes raw.
- CLI parsing keeps the explicit restriction flag independently of the
  latest enable/disable setting. Later enable options do not clear it.
- The earlier trace count is corrected to 338. Both compared commands
  explicitly disable shell escape; their complete argument lists differ.

Focused verification after these corrections: **6 process/format tests and
3 policy unit tests passed**. A fresh pinned-reference comparison exercised
all 40 option sequences of length zero through three using disable, enable
and restricted flags: 33 effective supported modes matched status/exit;
7 effective unrestricted modes were explicitly rejected by this engine.
No command executed. A control-byte probe is red on the original candidate
and now produces the exact reference disabled diagnostic. Evidence:
`/var/tmp/lrs-shell-review-fix-proof/result.json`, its `prove.py` and scratch
inputs/outputs; logs `/var/tmp/lrs-shell-review-fix-{tests,unit-tests}.log`.

The supplied 518/0/19 full suite above belongs to the original implementation;
it is not a claim that the corrected union was fully rerun here. Combined
verification with the independently reviewed Type1 fix and the approved
partial ligature correction follows in a separate integration checkpoint.
