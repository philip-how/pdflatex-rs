# Corpus expansion stage 6: new real arXiv reference intake (2026-11-13)

Reference-only intake of a **new** official arXiv metadata catalogue.  The
original 100-entry catalogue is exhausted (`0` metadata-only remainder), so
this batch does not recount it.  No native engine, format build, engine test,
corpus gate, target comparison, performance run or review was performed.
`native_status` is `not_run` for all 30 selected IDs.  The current trial engine,
format pins, other worktrees and delegates were not inspected or used.

## Provenance and paid window

- Actual UTC at launch: **`2026-11-13T19:31:32Z`** (Friday; paid window open).
  The new metadata selection was written at `2026-11-13T19:38:01Z`; the final
  lock/results were written at `2026-11-13T19:43:37Z`.  The report/evidence
  set was complete at `2026-11-13T19:46:33Z`, inside the 35–45 minute budget.
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read first.
  MANAGER-NOTES records the one-time pause at
  `2026-11-16T00:55:00.000Z`, scheduled task
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to manager thread
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`.  No launch occurred inside a blocked
  paid window.  No polling, manager wake, sleep loop or background launch was
  used.
- Worktree/feature: `/home/philip/.t3/worktrees/latex-rs/t3-44ce5a4d`,
  branch `t3/stage6-arxiv-intake`, base `e7059e6`.
- Pinned reference: pdfLaTeX `3.141592653-2.6-1.40.29` (TeX Live 2026),
  `~/.TinyTeX/bin/x86_64-linux/pdftex`; measured SHA-256
  **`1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`**,
  measured SHA-1 **`2b535a32eafbb3c8f257dae63a74bd1335cecb25`**.
- Reference command:
  `pdflatex -no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1 {main}`.
- Frozen environment: `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `openin_any=p`,
  `openout_any=p`, `TMPDIR=/var/tmp`.  Timeout 120 s, 2–4 passes, convergence
  required.  BibTeX/makeindex/biber only if actually requested and installed;
  no shell escape, no package install.
- Only report-local helper code was added.  `crates`, `Cargo.toml`,
  `Cargo.lock`, `vendor`, `scripts`, `bench/texbench`, normalizers, goldens,
  PASSING, packages, PLAN, MANAGER-NOTES and all prior locks/raw intakes have
  zero diff from this work.  The unchanged public
  `texbench.prepare.prepare(variant="unmodified")` and
  `texbench.build.build` APIs were used; no engine, harness or vendor code was
  edited.
- Only the 30 selected official `/src` archives and their official `/abs`
  metadata pages were downloaded.  There was no vendor/release download, no
  TeX Live upgrade and no package/tool install.

## New catalogue and de-duplication

This is a **new** metadata catalogue, not a recount of the original 100
records.  The inventory is a fixed official arXiv API query:

- Query: `cat:math.GM AND submittedDate:[202301010000 TO 202303312359]`
- Sort: `submittedDate` ascending; `start=0`; `max_results=40`
- Official endpoint: `http://export.arxiv.org/api/query?...`
- Pinned API response: **56,161 bytes**, SHA-256
  **`27086c573d717a226ef5376d1d8a0e4879695e37e29b02c98a1dfd402bb5f3b1`**
  (API `updated` `2026-11-13T19:38:00Z`).
- **40** metadata entries returned; the **first 30 de-duplicated entries**
  were selected once, before any source archive download or compilation.
  Selection used metadata only: no source inspection, archive size, source
  availability, generated variant or compile outcome.  No failure was
  replaced, and no hidden outcome filter was applied.

De-duplication was checked against every prior attempted/pinned/inventory ID,
not only the 76 successful ready documents:

- stage-1 lock: 23 items (`b15cae76…a376d9`)
- stage-2 lock: 20 items (`1ebae35c…34e14`)
- stage-3 lock: 20 items (`cc331f38…337f51`)
- stage-4 lock: 20 items (`380f7d49…9dc04e`)
- stage-5 lock: 20 items (`82b11fbf…719ae2`)
- class-breadth lock: 8 official-class examples (`f480e4c8…998912`)
- original 100-entry metadata catalogue (`16debbf5…e7d799`)
- original eight papers (`98feb5d0…9b22d8`)

After normalizing every `arxiv-IDvN` to its version-stripped document key,
there are **111 distinct prior arXiv IDs** (103 in the locks/catalogue plus
the eight originals) and **8** prior non-arXiv class examples.  The 30 new
selected IDs have **zero overlap** with all 119 prior inventory IDs.  The
prior-ID set hash recorded in the lock is
`04649af55a5c2a12a6eee08676b5e63b888268675d9c6cfbb4fbdaa931d472eb`.
No old case or source was rerun.

Selected IDs (exact versions; all `primary_category=math.GM`):

`2301.02599v2`, `2301.04640v1`, `2301.01192v1`, `2301.01550v1`,
`2301.02290v1`, `2301.02430v2`, `2304.14139v4`, `2301.06006v1`,
`2301.05280v1`, `2301.07588v1`, `2301.07534v3`, `2301.08133v1`,
`2301.06224v1`, `2301.06797v1`, `2301.07466v1`, `2302.01911v4`,
`2301.08149v3`, `2301.08747v1`, `2301.08900v1`, `2301.08901v1`,
`2301.09643v4`, `2301.09677v1`, `2302.01912v3`, `2301.11809v4`,
`2301.12078v1`, `2302.01907v1`, `2302.01905v2`, `2302.01341v1`,
`2302.01685v1`, `2302.02378v1`.

Official provenance for every entry: `https://arxiv.org/abs/<revision>` and
`https://arxiv.org/src/<revision>`.  Abs-page metadata was fetched for all 30
selected IDs (bytes/SHA-256 retained in the lock); no ID or source
availability was invented.

## Intake limits and source pinning

- 30 archives pinned; **20,247,832 bytes** compressed total (**19.31 MiB**,
  below the 100 MiB aggregate cap).  Largest archive: `2302.01907` at
  **6,463,566 bytes** (below the 20 MiB per-archive cap).
- **25,471,076 bytes** extracted total (**24.29 MiB**, far below the 2 GiB
  extracted-cache cap).  Caps were checked before download/extract; no
  selected ID was limit-skipped.
- 30 official `/src` archives pinned; **22** TeX source trees extracted.
  Eight official `/src` responses are PDF documents, not TeX archives:
  `2304.14139`, `2301.07588`, `2301.08133`, `2301.07466`, `2301.08900`,
  `2301.08901`, `2301.11809`, `2302.01685`.
- `2302.01907` extracted an AMS template bundle with three toplevel templates
  (`amsart-template.tex`, `amsbook-template.tex`, `amsproc-template.tex`);
  the main input is ambiguous and was **not** forced.  It remains
  `reference_unavailable:main_input_not_unique`.
- 1 source declared `pdflatex` in `00README.json` (`2301.09643`); 20 had no
  README declaration and were attempted with pdfLaTeX because the source has a
  unique TeX toplevel.  No source declared XeLaTeX/LuaLaTeX, so no exclusion
  was needed.
- Every prepared tree is byte/hash identical to its pristine source tree
  (`variant=unmodified`, no compile fixes, replacements, EPS conversion or
  Latin Modern injection).  Official source-owned `.bbl` files were allowed
  and are recorded separately.
- `texbench.build` runs the engine pass, then any requested external tool,
  then takes the auxiliary snapshot.  Therefore no generated `.bbl` is
  pretended to exist on pass 1; a source-owned `.bbl` is present from
  extraction and is labelled `source_owned` in the results.

## Results

Status accounting for all 30 selected new IDs:

- selected: **30**
- downloaded / archive pinned: **30 / 30**
- source tree pinned: **22**
- declared pdfLaTeX: **1**
- declared XeLaTeX/LuaLaTeX: **0**
- reference compile attempted: **21**
- reference compile not attempted: **9** (8 PDF-only, 1 ambiguous main)
- reference-ready: **13**
- reference-unavailable: **17**
- excluded-not-pdflatex: **0**
- limit-skipped: **0**
- not-run: **0**
- native run: **0** (`native_status=not_run` for all 30)

Unavailable reasons (first actual reason; no retry or source fix):

| reason | count |
|---|---:|
| `source_is_pdf_only_not_tex` | 8 |
| `missing_package` | 3 |
| `missing_class` | 1 |
| `missing_font_encoding` | 1 |
| `missing_input_encoding` | 1 |
| `eps_requires_conversion_without_shell_escape` | 1 |
| `source_compile_error` | 1 |
| `main_input_not_unique` | 1 |

Distinct reference-ready count:

- existing real reference-ready before this batch: **76** (8 original + 13
  stage 1 + 12 stage 2 + 5 official classes + 11 stage 3 + 16 stage 4 +
  11 stage 5; the five generated smoke fixtures remain separate).
- new distinct ready in this batch: **13**.
- distinct ready after this batch: **89** (76 + 13).
- This is **not** 100, **not** a 24-new-ready threshold, **not** a native
  pass count, **not** a fresh combined corpus run and **not** a milestone
  claim.  New-ready is below 24, so no 100-milestone eligibility is claimed.

## Ready cases

All 13 ready cases have a nonempty valid PDF, zero `!`/`Fatal error` lines in
the final engine log, an `Output written on` line, and converged auxiliary
files.  Exit code alone was not used.

| ID / version | pages | passes | tools | warnings | source-owned .bbl |
|---|---:|---:|---:|---:|---|
| `2301.02430v2` | 14 | 3 | 0 | 32 | no |
| `2301.06006v1` | 17 | 2 | 0 | 4 | no |
| `2301.05280v1` | 20 | 2 | 0 | 3 | no |
| `2301.07534v3` | 50 | 3 | 0 | 41 | no |
| `2301.06224v1` | 11 | 2 | 0 | 1 | yes, `Applied_math_review.bbl` |
| `2301.06797v1` | 16 | 2 | 0 | 2 | no |
| `2301.08149v3` | 21 | 2 | 0 | 3 | yes, `polynomials.bbl` |
| `2301.09643v4` | 7 | 2 | 0 | 18 | no |
| `2301.09677v1` | 14 | 2 | 0 | 0 | no |
| `2302.01912v3` | 22 | 3 | 0 | 9 | no |
| `2302.01905v2` | 12 | 2 | 0 | 5 | no |
| `2302.01341v1` | 12 | 2 | 0 | 13 | no |
| `2302.02378v1` | 2 | 3 | 0 | 4 | yes, `main.bbl` |

Ready totals: **218 pages**, **30 reference passes**, **0 external tools**,
**135 recorded warnings**.  Two cases needed 3 passes; the other eleven
needed 2.  No ready case requested BibTeX, makeindex or Biber: the source-owned
`.bbl` files were already present and no `.idx`/`.bcf` demanded a tool.  The
three source-owned `.bbl` hashes are:

- `2301.06224`: 9,777 B, `2617bc045ef98e41003ee6e4a287571d5fda6fe3a73e793a2286942697b71d8f`
- `2301.08149`: 6,341 B, `48faf067cc4938b278d4815fe4623d406ba69abdc26b7c5b408f59e4f3979c8c`
- `2302.02378`: 213 B, `f7336176caacbebb32ed3d534b94dad87f66114ff7c69cd414b936a39fc44bf8`

Warnings are recorded separately per case in `reference-results.json`
(`warnings_count` plus up to 20 exact warning lines).  They include Overfull
boxes, Underfull boxes, hyperref Unicode-string warnings and epstopdf
"shell escape not enabled" notices; none is a TeX error and none was hidden.

## Unavailable / excluded first reasons

| ID / version | status / reason | first actual reason |
|---|---|---|
| `2301.02599v2` | unavailable: `missing_package` | `! LaTeX Error: File 'ascmac.sty' not found.` |
| `2301.04640v1` | unavailable: `eps_requires_conversion_without_shell_escape` | `Package pdftex.def Error: File 'Fig1-eps-converted-to.pdf' not found` |
| `2301.01192v1` | unavailable: `missing_class` | `! LaTeX Error: File 'IEEEtran.cls' not found.` (source `.bbl` 11,292 B recorded) |
| `2301.01550v1` | unavailable: `missing_input_encoding` | `! LaTeX Error: File 'cp1251.def' not found.` |
| `2301.02290v1` | unavailable: `missing_package` | `! LaTeX Error: File 'dsfont.sty' not found.` |
| `2304.14139v4` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is an 11-page PDF, not a TeX archive |
| `2301.07588v1` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is a 16-page PDF |
| `2301.08133v1` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is a 20-page PDF |
| `2301.07466v1` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is an 8-page PDF |
| `2302.01911v4` | unavailable: `missing_font_encoding` | `fontenc Error: Encoding file 'ot2enc.def' not found` |
| `2301.08747v1` | unavailable: `missing_package` | `! LaTeX Error: File 'eulervm.sty' not found.` (source `.bbl` 927 B recorded) |
| `2301.08900v1` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is a 7-page PDF |
| `2301.08901v1` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is a 3-page PDF |
| `2301.11809v4` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is an 11-page PDF |
| `2301.12078v1` | unavailable: `source_compile_error` | `Paragraph ended before \author was complete` (source-owned `.bbl` 592 B recorded) |
| `2302.01907v1` | unavailable: `main_input_not_unique` | three AMS template toplevels; no alternate main invented |
| `2302.01685v1` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is a 35-page PDF |

No missing bibliography database, missing image or package-definition conflict
occurred.  Unavailable labels come from the first actual stored error, not a
pre-compile guess.  No package/tool was installed, no class/source was changed,
no shell escape or EPS conversion was enabled, and no alternate main was
chosen.

## Per-pass and replay evidence

For every ready case the raw evidence retains:

- every pass's **all 11 auxiliary suffixes** (`.aux`, `.toc`, `.lof`, `.lot`,
  `.out`, `.bbl`, `.idx`, `.ind`, `.bcf`, `.nav`, `.snm`) as a presence map,
  plus exact bytes and SHA-256 for every present file;
- every engine log (bytes, SHA-256) and the exact wall-clock start, finish and
  duration of every engine invocation;
- every external-tool invocation with argv, pass number, log bytes/hash and
  duration (none occurred here);
- external-output snapshots keyed by pass number, and source-owned `.bbl`
  provenance recorded separately;
- archive, extracted-tree, prepared-tree, main-input and PDF SHA-256 values.

Ready-case totals in the raw evidence: **30 engine-pass logs**, **51
auxiliary-file records**, **330 suffix-presence entries** (30 passes × 11
suffixes), **7 external-output snapshots** and **135 warnings**.  The exact
pass/tool schedule is in `reference-results.json` under
`cases[].passes_detail` and `cases[].external_commands`.

Runtime proof: official-archive fetch/extract ran `19:38:18Z`–`19:40:03Z`;
abs metadata ran from `19:40:12Z`; reference compilation ran
`19:41:20Z`–`19:41:35Z` with **12.949 s** total engine time across the 13
ready cases (per-case 0.329–4.888 s); the one-case replay ran at
`19:42:11Z`.  All timings are actual wall-clock values in the results JSON,
not estimates.

### One-case replay

The cheapest ready case `arxiv-2301.06224` was replayed once in a fresh cache
directory; the whole batch was not repeated and no old case was rerun.

- exact match: **true**
- passes: 2, tools: 0
- archive match: true; source-tree match: true; prepared-tree match: true;
  every auxiliary hash and external-output map identical; tool count identical
- PDF: 158,897 B, SHA-256
  `0f7434eb838b25c7d4022e8d9c8b9247529f978eec3ef4a13c34a523c93074be`
- replay record:
  `replay-20261113T194211Z/arxiv-2301.06224/replay.json` in the raw cache

## Evidence locations and hashes

- Report: `docs/trial/CORPUS-EXPANSION-STAGE6-ARXIV-2026-11-13.md`
- Committed stage-6 directory:
  `docs/trial/corpus-expansion-stage6-arxiv-2026-11-13/`
  - `source-lock.json` SHA-256
    **`d386771e4e95b0ac966a0f2a75f7a084bf9e37b2123d4f5e5e0d74198ed7c43a`**
  - `reference-results.json` SHA-256
    **`c4269de3777fcbda306341ac35591fe782be3dbc9ea80fcb8aa478e2daf531ad`**
  - `commands.sh` SHA-256
    **`893ac46b4283659dacb6a0c68ab774a8d4d1c98c2065590d72c356215b2e2395`**
  - `reference_inventory.py` SHA-256
    **`e4dab5239997f10103b98462bb198b8e8db34094f801b3c4d3f5eab5d9f4370d`**
  - `new-catalogue-metadata.json` SHA-256
    **`af9a7597581c270efea82e83d1ef5ace220db2811addba3faffd0ef7c6362cdd`**
- Raw HOME cache:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13/`
  (75 MiB, 828 files including the manifest).
- Raw manifest: `logs/raw-sha256.txt`, **827 entries**, excludes itself,
  SHA-256 **`6ff26fec0ba791279dcd7af77c97fd96461b459d030916fec0ecb2449f365be3`**.
  `sha256sum -c logs/raw-sha256.txt` passed after the final write.
- Prior stage-1–5 and class-breadth locks/results/helpers were not modified.
  The original 100-entry catalogue remains exhausted and unchanged.

## Limits

This is a reference-only intake.  The 13 new cases are reference-ready under
the pinned pdfLaTeX only.  No claim is made about native gate/target/aux
equality, 100-document completion, 24-new-ready completion, performance, TRIP,
allocator/matrix destinations, GitHub attribution or any scope waiver.  The
17 unavailable cases are source/package/encoding limitations reported with
their first actual error, not forced through with patches, alternative fonts,
installed packages or alternate main files.  Out-of-scope items named in the
brief (14505 destination memory, font6, current engine 548/format pins, other
worktrees/delegates) were deliberately not re-investigated.

## Appendix: ready source pins

All source URLs are `https://arxiv.org/src/<revision>`; metadata URLs are
`https://arxiv.org/abs/<revision>`.  Tree hashes use the harness
`tree_digest` (names and bytes, symlink-free).  Prepared-tree hashes equal the
pristine tree hashes for every ready case and are recorded in
`reference-results.json`.

| revision | archive SHA-256 | source tree SHA-256 | PDF SHA-256 |
|---|---|---|---|
| `2301.02430v2` | 56c15779ede285d884ce8a91da103c8a954af454e2a687a522153e65cb4ed4e3 | 716ab173f44f47eb779adec5666c1ba7e9af972cb9c399b3da818b690031bffa | b6ba2c155325857ca33adef2e659c6310404cb0cbd71e5f11b80228aa2e85355 |
| `2301.06006v1` | adaaf4cd42f7e5022108c2f8ddf39ae373d046ff113bf218cbd75374cbbd58cf | 0105bdf8c251b50931b7e5550f43e6808f394336bb4e4fe756215ed6cf9d5304 | 6c6543968e3fedd1c237ea421c8d0bd9331cab2bb91a76f1a0a0915555aefe47 |
| `2301.05280v1` | 5e58bb115923ff80763c276a4fbebf3efd30f492d9da7acc09c89b4d7aae5225 | 14bc314a42c915a122d0925f00158380e3b21b8ae229a811c8e0f61c0799875c | d178ce0f4a08e8f26d6fba2661890611104e37e1c084b06305268b37b67e0cfa |
| `2301.07534v3` | 08f22a370b82c859c4fc18f0649656ed8c2dee339b5b781cf5262fff7755bc95 | 2f8355ba5a0e9ab9a30dbe204d4a4c3e0eff5efff0953b5f300aaef76ec54ff8 | 4298b86816a21b01e2c35dbeb700b0874414dccbd7729e82a55ae39b5a4fa625 |
| `2301.06224v1` | ab749a90cf60db3f8f18ed37f1ebbafbdc1554b1a4281d649ae35881e3ae4834 | d5bc8a039c5b4cea4ca28ad61f00bf0f6ce7dd5ae0b35039ed73ea4b14307ae0 | 0f7434eb838b25c7d4022e8d9c8b9247529f978eec3ef4a13c34a523c93074be |
| `2301.06797v1` | 856781aa4485c4e5ab234403ea6109034a0aeb7511d6ddc3933244349cabb93e | e55ba2bcb52a5b30ee697e63260a22d8ed2b1ebfd571181c40750430fad12498 | ea478fb7a09f9d19e149d703669cf20e44f771592e7d92869ba10aa285479ea0 |
| `2301.08149v3` | c80e929f935c41bfab861ab71dcc332070376f2314c4698c7ecae7c6993fd477 | 4571fecfb22d3276e99fe6bf65be42ec8179521730a896a4036bcbfe16e2718e | df24c919ab446566da916f642a07aa77d58e819fb4cc6ef65546b5569e6adafb |
| `2301.09643v4` | 692b66db6ba68b7daee89d09392817b98dd7f7b4392c3d1186a6d6d5ae5774c4 | 184cb97260e244ca9963af8b4847691cc0bc7fdacefa5b780e4b7f396ea54a56 | f48d9b503d3fac55112b4c422ccc836cf0fdbeaa1050f46a320c43f7031423d7 |
| `2301.09677v1` | fffb506fea6f42a5df9dba17568bf94e2bea0922e43332a50270b7fa78b4459f | c8134363266a4725ad5c89d405a6034e4196097d91dd41cb25fcbabfa062e621 | a82cb3b7dd0779d28a987c85df5b5d17c3209422114fe6cc3045e91fd57062c6 |
| `2302.01912v3` | 0941db299036abe57c319aed846bda70461446938c7048159492506b22e5fd87 | 19cf66163d99fced5710dd40beabd1a19dc95682c7523e61d77f0e0c67154452 | c73d00d6f9416982d58b38507a82a0d5fc268ed466c14cc2b817d0a11c11562f |
| `2302.01905v2` | 280a2d5bcc6bb1f0b31266df9db2ed980489e0972aff7e093c63212a0dcd3700 | f72959ab4b966ee526df38d74beec356c17cefd8213ea1330c4ed822582ce66d | ef2c0842101895558ae614fe5e69b28e7766a78c5d0ba7a94fa208a5150a27c3 |
| `2302.01341v1` | cfb326d2ca3dd807dd977949ef85475c3d7201951e73c54018b14ee7a23d1605 | 6a10cb28277859667410b96d6e92a76aaa62776f12f16f34e6cfa03bcbd52013 | 1a31bf7ed67af9f18c451c9cedf31e9a37ab3d422487e559d9aa6536323a0013 |
| `2302.02378v1` | ffb9e9a7e5c1b04e51ffcefa89390e42d04f56b626714274b408fc18ef4e5419 | b06f2945e61e9889a38b18d98a53f0af7af420c5c940a0f20e8694ffe33cae1e | 35a9bac5e3d6e43ca7e143c24836e8265168a6916703919426194a1f3699c12f |

Archive/tree/PDF hashes for the 17 unavailable cases are in
`source-lock.json` and `reference-results.json`; no absent source was
invented.
