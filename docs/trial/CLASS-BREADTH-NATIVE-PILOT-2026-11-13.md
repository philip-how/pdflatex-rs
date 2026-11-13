# Class-breadth native differential pilot (2026-11-13)

Status: **bounded native differential pilot complete for exactly the five new
reference-ready class-breadth cases.**  Three of five cases pass the strict
gate, normalized target and every-pass auxiliary check.  Two of five are
genuine candidate errors in pass 1 caused by one retained-engine primitive
difference (`\pdfshellescape=2`); they are not document or package errors.
This is not a fix, milestone-4 acceptance, a 100-document claim, or a combined
corpus result.  The held ligature candidate `1acef17` was not touched,
approved or counted.

Actual UTC: the five-case run was `2026-11-13T10:33:46Z` to
`2026-11-13T10:34:03Z`, immediately after the cheap primitive diagnostic.
The task checkpoint and the verified Monday `2026-11-16T00:55:00Z` pricing
pause were not approached.

## Scope and provenance

- Worktree: `/home/philip/.t3/worktrees/latex-rs/t3-bed9dbeb`, branch
  `t3/native-class-breadth-pilot`, starting head
  `d94db420f8c2741862f9a63d4ef24dedb2f990d4` (`d94db42`).
- Author: Philip Howard
  `<161447541+philip-how@users.noreply.github.com>`.
- Runtime: **retained reviewed current engine**
  `/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm`,
  **63,572,576 bytes**, SHA-256
  `3b0d9e8183576930417ff5af09a2e948427b55b2943cbc5441c5d4d4a03fe95f`.
- Format: **genuine retained schema-32 format**
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  **11,326,128 bytes**, SHA-256
  `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
- Source/runtime proof: `git diff e7960bc..HEAD -- crates Cargo.toml
  Cargo.lock vendor scripts` is empty.  The only later code change is the
  current Python strict comparer `e7ab953` (merged below `06310e8`):
  `bench/texbench/texbench/semantics.py` and its tests.  There was no Rust
  build, format build, full suite or benchmark in this pilot.
- Author identity and branch are recorded; the pilot pushed its own feature
  branch only.  No main/master/trial/sibling push, no new worktree, no review,
  no agent.

## Reference integrity and exact schedules

The reference side is the immutable class-breadth intake, not a rerun.  All
five sources are `reference_ready`, `variant = unmodified`, with
`native_status = not_run` before this pilot.

| id | class | locked pages | locked passes | external at pass 1 |
|---|---|---:|---:|---|
| `ctan-memoir-trims` | memoir | 4 | 2 | none |
| `ctan-tufte-handout` | tufte-handout | 5 | 3 | BibTeX `.bbl` |
| `ctan-tufte-book` | tufte-book | 42 | 3 | BibTeX `.bbl` + makeindex `.ind` |
| `ctan-koma-scrlttr2-letter` | scrlttr2 | 1 | 2 | none |
| `ctan-europecv-template` | europecv | 2 | 2 | none |

Verified before any candidate pass:

- Intake hashes: `source-lock.json`
  `f480e4c8fcbae28ba494285ae09b457f73354e00353ab8d840eaeb83a0998912`,
  `reference-results.json`
  `b64f2e99b26c2ea7eff3ed48b583a0f4726b760d2c66d18c7aac8dbf7e4dc299`,
  `reference_inventory.py`
  `7fb3c91155fe7c097d3ba8eec70c7b9cdb0dcec8aa016c365c84d17f7bc179db`,
  `commands.sh`
  `769839937df8d4df041a6e0124c00ad8fccdf1fc8b61a859258b58826eac1c97`.
- Reference raw manifest `logs/raw-sha256.txt` is self-excluded: **409
  files**, SHA-256
  `07011a69667f15d45aae9537dd875d2daefed3838d06cf3abc9355da517fc213`.
  `sha256sum -c` passed **409/409** both before and after the pilot; the
  manifest hash is unchanged.
- Every archive, source tree, main TeX, retained prepared tree, reference PDF,
  every-pass auxiliary byte set and external-output byte set was re-verified
  against the intake.  Every prepared tree hash equals its source tree hash.
  The reference PDFs are 29,697 / 223,434 / 444,592 / 19,058 / 33,845 bytes.
- The three reference-unavailable items (`ctan-moderncv-template`,
  `ctan-dinbrief-example`, `ctan-g-brief2-example`) and the inventory-only
  `exam` manual were excluded.  No prior 33 reference-ready document was
  selected or rerun.

## Method

- Report-local driver:
  `docs/trial/class-breadth-native-pilot-2026-11-13/run_native_pilot.py`.
  It uses the public `texbench.prepare.prepare` (`variant="unmodified"`),
  `texbench.build.build` (`passes=` exact schedule,
  `external=` locked pass outputs, `run_tools=False`) and
  `texbench.compare.compare_pdfs` (strict gate and normalized target, 144 dpi,
  fonts, media boxes, links, annotations, paths, images and document
  semantics).  No weaker copied comparison was used.
- Candidate command:
  `lrs-vm -fmt=<retained lfmt> -interaction=nonstopmode {main}`.
  No shell escape, no shell string.  Serial cases; 120 s per engine pass.
- Environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`,
  `TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`, `openin_any=p`,
  `openout_any=p`.
- Each case got a fresh prepared tree and a source-only candidate workdir.
  The pre-pass-1 file sets were recorded; no case had an auxiliary-suffix file
  before pass 1.  No final-reference auxiliary file was seeded.
- Every pass's auxiliary bytes, SHA-256 values and suffix presence were
  snapshotted and compared exactly with the locked reference pass snapshots
  and with the retained `pass-aux/pass-N/` bytes.  This is not a final-only
  check.
- External outputs were resolved from the locked reference bytes and keyed to
  the same pass number.  The candidate tools were never run.
- The reference pass count and external outputs were reused.  The candidate
  received the same number of passes and the same locked bytes; no compression
  forcing, resource alias, key skip, tolerance change or gate exemption was
  applied.

## Actual result

| id | class | pages locked / emitted | passes locked / attempted / not run | exit | PDF | gate | target | every-pass aux | status |
|---|---|---:|---:|---:|---|---|---|---|---|
| `ctan-memoir-trims` | memoir | 4 / 4 | 2 / 2 / 0 | 0 | valid, 29,620 B | pass | pass | 2 / 2 | **passed** |
| `ctan-tufte-handout` | tufte-handout | 5 / 0 | 3 / 1 / 2 | 1 | none | n/a | n/a | 0 / 0 not reached | **candidate error** |
| `ctan-tufte-book` | tufte-book | 42 / 0 | 3 / 1 / 2 | 1 | none | n/a | n/a | 0 / 0 not reached | **candidate error** |
| `ctan-koma-scrlttr2-letter` | scrlttr2 | 1 / 1 | 2 / 2 / 0 | 0 | valid, 19,028 B | pass | pass | 2 / 2 | **passed** |
| `ctan-europecv-template` | europecv | 2 / 2 | 2 / 2 / 0 | 0 | valid, 33,796 B | pass | pass | 2 / 2 | **passed** |

Totals: **5 selected / 5 engine starts / 12 passes locked / 8 attempted /
4 not run; 3 exits 0 and 2 exits 1; 3 valid PDFs; 3/3 measured cases pass
gate, 3/3 pass target, 3/3 pass every-pass auxiliary; 6/6 measured passes
match; 0/3 byte-identical PDFs; 0 timeouts; 2 candidate errors; 6 candidate
log error lines (all in the two tufte pass-1 failures); 0 log error lines in
the three passing cases.**  Locked pages **54**; candidate pages emitted and
measured **7** (4 + 1 + 2).  The tufte 5 + 42 pages were not emitted because
pass 1 failed before page 1.

Passing candidate PDFs:

- `ctan-memoir-trims`: 4 pages, 29,620 bytes,
  `baaac85240cf323d006c6c6a456085129084efd19a7962f577c1b65e7192f816`.
- `ctan-koma-scrlttr2-letter`: 1 page, 19,028 bytes,
  `dcee787aee7c97a113f24bda102444aeb3600006d86ced26ad28576842f45d03`.
- `ctan-europecv-template`: 2 pages, 33,796 bytes,
  `2ac37a9479b41c7a4abe81767c6f22dbe53a29376a1dfd99c5d1aa48fb0e9635`.

These are size/hash differences from the reference PDFs, not byte-equal; the
strict gate, normalized target and every-pass aux checks pass on all measured
pages.  Candidate warning counts were memoir 12, scrlttr2 0, europecv 0; no
candidate log error line was found in those three.

### Every-pass auxiliary proof

Each row is the locked reference value and the measured candidate value; the
last column is the exact byte comparison with the retained
`pass-aux/pass-N/` files.  Suffix presence was `.aux` in both sides on every
measured pass; no extra or missing auxiliary suffix was observed.

| id | pass | reference state SHA-256 | candidate state SHA-256 | bytes equal to retained | suffix sets |
|---|---:|---|---|---|---|
| `ctan-memoir-trims` | 1 | `35c8136f62677589b70de26bac23096d6b5877a7d0e6cd1f55ced49ca7f363ea` | same | yes | `.aux` = `.aux` |
| `ctan-memoir-trims` | 2 | `35c8136f62677589b70de26bac23096d6b5877a7d0e6cd1f55ced49ca7f363ea` | same | yes | `.aux` = `.aux` |
| `ctan-koma-scrlttr2-letter` | 1 | `829f3698d1b40edf91b7aa741dee5c09174d8cca8dcc0af383968a21b754dc13` | same | yes | `.aux` = `.aux` |
| `ctan-koma-scrlttr2-letter` | 2 | `829f3698d1b40edf91b7aa741dee5c09174d8cca8dcc0af383968a21b754dc13` | same | yes | `.aux` = `.aux` |
| `ctan-europecv-template` | 1 | `9b669cbf852e19e958d5f8aa40496aa30c9788f6d6b97f3f11741cb6b457be43` | same | yes | `.aux` = `.aux` |
| `ctan-europecv-template` | 2 | `9b669cbf852e19e958d5f8aa40496aa30c9788f6d6b97f3f11741cb6b457be43` | same | yes | `.aux` = `.aux` |

Final auxiliary file hashes also match exactly, for example:
`trims-example.aux` 245 B
`80901671ae61663890ba721f30c98d8fecbc804d5d1e175093f93e32fcd6dc28`;
`letter-example-07-en.aux` 230 B
`b1437929f8f9af78041af0aa43007dfd8c9775d847e46434aeba9fb6afae0b49`;
`cv_template_en.aux` 2,036 B
`20fac93bce21f4cba1dda6b38e5ac87f2e9f058b33432d9b25d900440418ac77`.

### External outputs

The locked reference bytes were verified but **no external output was
installed natively**, because the only two external-output cases failed in
pass 1 before the external-tool step.  No BibTeX or makeindex tool was run
anew, and no different tool invocation was used.

- `ctan-tufte-handout`, locked pass 1 BibTeX:
  `sample-handout.bbl`, 814 B,
  `ba775432f2cc611e8f5dec655beb11626b3ca8fc171a5f4ac3635d60fe57c490`.
- `ctan-tufte-book`, locked pass 1 BibTeX + makeindex:
  `sample-book.bbl`, 1,341 B,
  `a40e0ed8f906b10e871ec32fd5f981ca5765c03c5018fdec41efc77ec1bd5c99`;
  `sample-book.ind`, 8,820 B,
  `b40cc2774f8706460efec5b02e4107d44e7bd55278bb82621d981c08d2458457`.

The locked bytes were keyed to pass 1 in the driver and are retained in
`reference-verify.json`; the candidate never reached that point.  This is a
limitation of the run, not a claim that the external output was exercised.

## First blocker (ranked)

1. **`\pdfshellescape` / pipe `\input` in `hardwrap.sty` (2/5 cases, both
   tufte classes).**  The first error in both cases is:

   ```
   ! I can't find file `"|kpsewhich -var-value=max_print_line"'.
   l.57 ...kpsewhich -var-value=max_print_line"\relax
   ! Emergency stop.
   ! Missing number, treated as zero.
   ```

   Both tufte classes load `tufte-common.def`, which loads `hardwrap.sty`.
   `hardwrap.sty` line 56 tests `\ifnum\pdf@shellescape>0`, then line 57
   executes `\@@input"|kpsewhich -var-value=max_print_line"\relax`.  A cheap
   minimal diagnostic (`diagnostic/shellescape.tex`, 202 B,
   `18a82213b7c7e553e5b65e5f1c7388ec68c5e40a55127ef164048e4090b4ebeb`,
   with retained native/reference logs) measured:

   - retained native engine: `\pdfshellescape=2`;
   - same native engine with `-no-shell-escape`: still `2` — the native CLI
     ignores unknown options;
   - reference `pdflatex -no-shell-escape`: `\pdfshellescape=0`.

   The retained source hardcodes the value at
   `crates/lrs-vm/src/scan.rs:861` (`PDF_SHELL_ESCAPE_CODE`) as `2`; it does
   not implement the reference's zero value under `-no-shell-escape`.  The
   reference therefore skips the pipe and uses the default `max_print_line`,
   while the candidate takes the pipe branch and has no pipe-input primitive:
   it treats `"|kpsewhich ..."` as a file name and stops before page 1.  This
   is a genuine engine primitive/root difference.  No stub, package edit,
   source edit, format rebuild, shell-escape workaround or forced break was
   applied.

   Both tufte cases share this one first failure.  That does not imply it
   explains every possible later PDF difference; no later tufte page was
   reached.  The next untested uncertainty is the tufte/microtype letterspacing
   and related package surface; it is not measured and is not claimed.

No other first blocker was observed: memoir, scrlttr2 and europecv each passed
the full gate, target and every-pass auxiliary check.

## Immutability and source preservation

- All five pinned source trees, main TeX files, archives, prepared trees and
  reference PDF/aux/external artifacts are unchanged.  Post-run source tree
  hashes equal the pinned hashes for every case.  The reference raw manifest
  is **409/409 OK** after the run, with the same manifest SHA-256.
- Every pre-pass-1 candidate workdir was source-only: no `.aux`, `.toc`,
  `.lof`, `.lot`, `.out`, `.bbl`, `.idx`, `.ind`, `.bcf`, `.nav` or `.snm`
  file was present.  Preparation reported no compile fixes, no EPS conversion,
  no replacements and no Latin Modern injection.
- No engine, harness, normalizer, golden, package, paper, PLAN, MANAGER-NOTES,
  Cargo, vendor or build file was modified.  The only repository changes are
  this report and the small report-local runner/locks/results/commands.
- The public `compare_pdfs` from the current checkout was used unchanged:
  strict 144 dpi gate, normalized target, font/outline, media boxes, links,
  annotations, paths, images and document semantics; the 500,000-node/depth
  limits and other gates were not weakened.  No resource alias, key skip,
  compression forcing or tolerance change was introduced.

## Retained evidence

Raw candidate evidence is outside git under
`/home/philip/.cache/latex-rs-build-tmp/class-breadth-native-pilot-2026-11-13/`:
per-case `case.json`, `comparison.json`, full page diff directories, every-pass
candidate aux bytes, candidate PDFs, pass logs, `reference-verify.json`,
`engine.json`, `results.json`, `run.log`, `verification.txt` and the
`diagnostic/` directory.

- Raw manifest `raw-sha256.txt`: **102 files**, SHA-256
  `ed3c3a63cbf26ae27bb9e2e7eadb80feaf64bfd60d3a557cba3016cf412a7126`.
  The manifest excludes itself; `sha256sum -c raw-sha256.txt` passed 102/102.
- No determinism repeat was run.  The retained binary/format and every
  reference artifact were hash-verified, and the source trees are unchanged;
  the two tufte failures were covered by the cheap primitive diagnostic above
  rather than a second full pilot.

Committed report-local artifacts (SHA-256 recorded in `SHA256SUMS`, which
excludes itself):

| artifact | SHA-256 |
|---|---|
| `run_native_pilot.py` | `521d6d21ba2fe75e72b4b6166697c265146c531e981e58e4fa3e99c7e24c9cc5` |
| `input-lock.json` | `e264cec3924b259f04ba4a7aec4eb597b7a310e20a451223b46c3ec2cfa54e0a` |
| `results.json` | `78c673a0b019a0dc743f8c6632f0b94a59ff05998f1a476d4f584727fad6b4df` |
| `commands.sh` | `478ca9838714e25a3bb2447dd71f1c1816cd3f44a41b0fda7dce2183fcc2c377` |

## Not claimed

- Not 5/5 native pass: **3/5** measured cases pass gate + target + every-pass
  aux; 2/5 are genuine candidate errors.
- Not 38 native passes: this pilot measured **8/12 attempted** locked passes
  and **6/6** every-pass auxiliary matches for the three completed schedules.
- Not 54 native pages: **7** candidate pages were emitted and measured; the
  tufte 47 pages were not emitted.
- Not a native external-tool run: no BibTeX/makeindex was run; the two locked
  external schedules were not reached.
- Not the 33 prior reference-ready documents, not the 38 reference-ready
  subtotal, not a 100-document milestone or acceptance, not TRIP/e-TRIP, not
  performance, and not a reference rerun or new reference hash.
- No source fix, package mutation, stub, format rebuild, gate relaxation or
  held-ligature approval is implied by this pilot.
