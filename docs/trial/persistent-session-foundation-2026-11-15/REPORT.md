# Persistent session and transactional Host I/O — first foundation

Status: **private crate-internal foundation implemented and exercised**.  It is
not a public daemon, editor API, CLI flag, checkpoint profile or speed result.
V12 remains parked/unmerged; only its fixture bytes are used as test input.

## Provenance

| Item | Value |
|---|---|
| Prepared checkout base | `181f621f27c09e5f1620944df66364e22b55fe06` |
| Feature source/test commit | `7595e90000f3bc3742493d7c590fd562674e62c1` (docs commit is separate) |
| Reviewed engine before this slice | `fac9153f` / source `8efa96c0`, schema 33 |
| Manager-supplied suite before | `587/0/66` |
| Format | `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Frozen ordinary baseline | `~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate`, SHA-256 `04fa128243ebb060f78aa195b4249bcfadada310bba3763da682ebd88fdb73671a` |
| Current ordinary release helper | `/var/tmp/hyperref-canonical-role-2026-11-15/target/release/lrs-vm`, SHA-256 `868f000934b2bbcd9e35471348470b36b66def4fe25b31ce73d306870d69b291` |
| Campaign evidence | `/var/tmp/lrs-session-campaign-head-2026-11-16/` |
| Retained debug unit helper | `/var/tmp/lrs-session-foundation-2026-11-16/helpers/lrs_vm-libtest-session`, SHA-256 `0d96f4753e95049ac369970098b69fe0264c04b272be0156912aef13dbbb7b67`; 327 listed tests = 294 old + 33 new session tests (nonzero inventory) |
| Retained ordinary release helper | `/var/tmp/lrs-session-foundation-2026-11-16/helpers/lrs-vm-release`, SHA-256 `868f000934b2bbcd9e35471348470b36b66def4fe25b31ce73d306870d69b291` |

No manager/PLAN edit, PR, new worktree, main/trial-sibling push, format build,
reference campaign, Arena call, GPT/Fable call or corpus promotion was made.

## What exists

`crates/lrs-vm/src/session/` is a crate-private module (`Session`,
`CompileAttempt`, `FileLayer`, `Journal`) with no new dependency:

- **`Session`** binds a canonical cwd (recorded output root is unrestricted,
  matching the current engine), a captured environment, one invocation/progname,
  one resolver baseline (`lrs_kpse::Kpse` built with `with_env_at`, config and
  `ls-R` captured once) and immutable genuine format bytes (canonical path,
  length, SHA-256, framing).  Framing is checked once; the full bincode/printable
  validation happens per attempt before side effects.  Session creation does not
  call `set_current_dir` or mutate the process environment.
- **`CompileAttempt`** owns a fresh `State`, a fresh `Vm`/`Host` runtime and an
  attempt-local overlay/journal/clock.  It runs `Vm::run` and returns
  `AttemptStatus`.  Dropping it discards every attempt effect.
- **`FileLayer`** owns all attempt outputs in memory: `\openout` handles and
  positions, log, PDF, and the main-source shadow entry.  Reads consult the
  overlay first and then the current filesystem; there is no path exemption.
- **Commit** publishes log, ordinary outputs (path-sorted), then PDF.
  Preexisting regular files and symlink targets are written through directly
  (native inode/hardlink content semantics); a path absent at open uses a
  same-directory short-named temp + rename, and a dangling symlink is written
  through its target so the link is preserved.  Preflight verifies parent
  searchability/writability as required by the publication mode and that the
  directory entry/inode/type did not change.  Fatal attempts return
  `CommitError::FatalAttempt`; a mid-commit error is a typed `Partial` naming
  the files already published and the failing target.  No crash-atomic
  multi-file promise is made.
- **Format:** bytes are read and hashed once; every attempt still runs the full
  bincode decode, restore, validation, scrub and handler rebuild.  The format
  loader now rebuilds handlers without constructing a scratch `Host`; ordinary
  decode/validation/scrub behavior is shared.  A format carrying dumped runtime
  image rows is refused explicitly in session mode because restoring it would
  reopen external files outside the attempt view.
- **Recovered vs cancelled:** a recovered TeX error leaves native-like outputs
  and `exit_failure=true`; the caller may commit them.  Cancellation is simply
  no commit (discard).  A discarded attempt cannot publish aux/out/log/PDF.
- **Journal:** per-attempt, runtime-only, bounded and non-serialized; successful
  commits return it in `Committed.journal`, including publication events.  It
  distinguishes lookup origin (overlay/local/direct/database/disk/absent),
  prefetched source bytes vs consumed source lines, whole/range/digest/stat raw
  observations, output open/write/close, log open, PDF write and publication
  outcomes.  It is not a checkpoint capsule and does not refuse
  unrecorded normal inputs.

## Supported profile and explicit limits

Supported/verified in this slice:

- nonstop/batch-style ordinary compilations with `StdinPolicy::Closed`; the
  restored format's interaction/e-TeX launch state wins exactly as in ordinary
  `load_format`, so a format dumped in an interactive mode is outside the
  supported profile and can still prompt (closed stdin sees EOF);
- a bound cwd and per-session captured `TEXINPUTS`/`KPSE_DOT`/`TEXMF*`
  environment, including two interleaved sessions with different cwd and
  `TEXINPUTS`; relative search elements keep relative display paths, and an
  overlay-created file in a disk-search element resolves through the overlay;
- regular files, absent files, directories as normal open errors, symlinks
  (including dangling links) and one logical entry per inode; multiple handles
  to the same path are supported, while two concurrent handles through distinct
  hardlink names and log/PDF/source hardlink aliases are explicitly refused;
- main-source unsaved bytes at one logical path; the disk source is never
  written by the session;
- log/named-output/PDF/zero-page-PDF transaction, including recovery errors.

Explicitly unsupported/refused, not silently faked:

- interactive interaction modes in the private API (process stdin is global);
- device/FIFO/socket output targets (native `File::create` would accept some;
  the session profile refuses them before side effects);
- formats whose restore would reopen dumped runtime image files;
- format dumps from an attempt;
- crash-atomic multi-file publication, fsync/recovery manifests, hardlink/inode
  identity promises for temp+rename creation;
- live-clock file mtime equality.  Attempt-created and unsaved-source
  `\pdffilemoddate` is defined by the attempt clock, not by the eventual durable
  wall time;
- per-session `TZ`/localtime isolation (process-global; a `TZ` override is
  rejected rather than silently captured);
- terminal live-forward rollback; terminal bytes are explicitly not
  transactional (`Capture` is used for exact tests);
- exact `\pdfelapsedtime` equality with the current ordinary engine: the session
  resets its timer at attempt start (fixed clock reports 0) to avoid process/
  session uptime; ordinary load restores the dumped timer.  Timer-using documents
  are outside the six-case exactness claim.  `\pdfrandomseed` starts from the
  restored format state exactly like an ordinary load; `\pdfsetrandomseed`
  mutations are attempt-local, and no daemon uptime is mixed into either;
- arbitrary unsaved package overlays (only the requested main logical source in
  this slice);
- system `ls-R` change detection after session creation (configuration/database
  are a session baseline; file-tree/disk changes are re-observed per attempt by
  clearing volatile scan caches).

## Route audit

The per-seam map and the remaining native/static paths are in
[`ROUTE-AUDIT.md`](ROUTE-AUDIT.md).  It covers source/input/openin, raw
`\pdffilesize`/`\pdfmdfilemoddate`/`\pdfmdfivesum file`/`\pdffiledump`,
TFM/map/Type1/encoding/VF, images and PDF-import rereads/stat, `\pdfobj file`,
log/`\openout`/`\write`/`\closeout`, terminal, final and zero-page PDF.  It is a
targeted audit, not a proof that every future file path is routed.

## Acceptance evidence

### 1. Six fixed cases, three sequential attempts (release helper)

The predeclared campaign in `incremental-foundation-measurement-2026-11-15`
was reproduced with the same six cases and schedules:
`hello`, `gx`, `arxiv-2611.14493`, `arxiv-2401.02010`, `arxiv-2611.14140` and
`arxiv-2611.14514` (including retained `main.listing`/`main.ptc`).  One session
per case ran three sequential clean attempts.  Every attempt's PDF, log, and
full auxiliary-suffix union were byte-equal to three frozen ordinary runs of the
same inputs/schedule; all frozen repeats were byte-equal too.  The campaign
director asserts no `!` line in any session log.

| case | attempts | PDF | log | aux union |
|---|---:|---|---|---|
| hello | 3/3 | exact | exact | exact |
| gx | 3/3 | exact | exact | exact |
| 2611.14493 | 3/3 | exact | exact | exact |
| 2401.02010 | 3/3 | exact | exact | exact |
| 2611.14140 | 3/3 | exact | exact | exact |
| 2611.14514 | 3/3 | exact | exact | exact |

Raw per-attempt hashes are in `evidence/summary.tsv`; frozen runs are in
`evidence/frozen.tsv`.  The gated test prints `ok` in the ordinary debug log
because it skips without `LRS_SESSION_CAMPAIGN`; that line is not campaign
evidence.  The release campaign run and its retained TSVs are.  Representative PDF hashes:
hello `cd288fde…`, gx final-pass `4fba29d9…`, 14493 `8efeabda…`,
02010 `f929b9a3…`, 14140 `4ec48f2e…`, 14514 `a8e0f5ca…`.

### 2. Discard, cancellation and recovered errors

Focused tests prove: a discarded attempt after log/aux/out/PDF work leaves all
previously durable artifacts byte-identical; the next clean attempt still
matches; a recovered TeX error commits native-like outputs and reports
`exit_failure=true`; a cancelled/failed attempt publishes nothing.  Zero-page
PDF is published as an explicit empty output entry.

### 3. Changed source and hyperref

- A memory source matches the same bytes staged on disk for PDF/log/aux; the
  disk source stays byte-identical.
- The reviewed V11 `article-original.tex` → `article-edited.tex` pair runs as a
  genuine pass 1 in one session and pass 2 from the exact pass-1 aux/out in the
  same session.  A separate clean session starting from the exact same pass-1
  aux/out produces byte-identical pass-2 PDF/log/aux/out.  The source files are
  not rewritten.
- A changed image/PDF import between attempts is re-read; no stale cache is
  reused.

### 4. Native/attempt probes

Covered by focused tests: openout truncation; read-after-write; a read opened
before a later truncation keeps its buffered baseline; generated `\input`;
missing→present; symlink publication preserving the link and retarget preflight
refusal; hardlink direct-write semantics and unchanged link count; unwritable
parent refused at `\openout`; typed late partial publication; raw utilities on
source/missing/generated files including ranges, past-EOF and zero length;
`\pdfobj file` reading overlay bytes; image and imported-PDF rereads; two output
handles with independent positions/truncation; terminal capture; clock/random/
job/register/font/map/glyph/PDF-object state isolation; two interleaved sessions
with different cwd and `TEXINPUTS`; fixed-clock elapsed time reports zero and a
live attempt reports only its own duration.

### 5. Ordinary CLI regression (representative, not a new pdfTeX campaign)

Against the frozen reviewed ordinary binary (already pinned to pdfTeX
1.40.29), the current ordinary CLI is byte-exact on PDF, log and the complete
auxiliary-suffix union for: `hello`; `gx` pass 1 and pass 2; `long.tex`
(55 pages); real 2611.14493 (10 pages); real 2401.02010 (27 pages).  Evidence is
in `evidence/ordinary-gates.tsv`; all statuses are 0.  This is a representative
regression against the reviewed baseline, not a full 108/reference campaign.

### 6. Suite

The final required run is `cargo test -j1 -p lrs-vm -p lrs-kpse`.  Actual:
**621 passed / 0 failed / 66 ignored**, versus the reviewed `587/0/66`: +34
tests (33 session tests + one cwd-bound resolver test), with all existing
ignored controls unchanged.  Four explicitly gated private checkpoint controls
were also rerun with `LRS_CHECKPOINT_FORMAT`: three loaded raw-file observation
tests and the source/environment/aux/open-stream negative test, all green.  The
checkpoint code itself is not modified.  The full log is
`evidence/full-suite.log`.

## Tests added

33 crate-private session tests:

- 32 focused tests run in the ordinary suite (clean repeats, discard, memory
  source, openout order/truncation, generated input, raw utilities, pdfobj,
  image/import reread, symlink/hardlink/retarget, multi-handle positions,
  unwritable/late publication, journals, fonts/maps/type1/enc/VF, clock/leaks,
  two sessions, hyperref changed source, zero-page/terminal).
- 1 six-case campaign test that returns immediately unless
  `LRS_SESSION_CAMPAIGN=1` is set.  The retained campaign was run explicitly
  with that variable; the ordinary suite still lists/counts the test but does
  not repeat the 30-second campaign.

No new test depends on sample selection after outcomes: all cases and schedules
come from the predeclared measurement seed file.

## Timing (release helper, 3 exploratory runs, warm cache)

Session startup is paid once per session; attempt setup is format
decode/restore/scrub and VM/host construction; compile is `Vm::run`; publication
is commit.  Raw values are in `evidence/startup.tsv`, `evidence/summary.tsv` and
`evidence/frozen.tsv`.

| case | frozen median run (ms) | session startup (ms) | setup median | compile median | publication median | attempt total median |
|---|---:|---:|---:|---:|---:|---:|
| hello | 68.0 | 33.3 | 16.8 | 20.9 | 0.17 | 39.4 |
| gx | 191.8 | 26.7 | 16.9 | 154.0 | 0.20 | 171.1 |
| 2611.14493 | 907.4 | 25.6 | 17.0 | 937.8 | 0.67 | 954.9 |
| 2401.02010 | 388.1 | 26.7 | 19.6 | 377.0 | 0.29 | 396.9 |
| 2611.14140 | 706.7 | 23.7 | 17.0 | 728.3 | 10.55 | 755.9 |
| 2611.14514 | 1890.9 | 22.9 | 16.9 | 2099.8 | 0.65 | 2117.4 |

End-to-end 3-attempt total including one session startup versus the three raw
frozen runs in this sample: hello −24.5 %, gx −6.7 %, 14493 +5.4 %, 02010
+7.3 %, 14140 +4.1 %, 14514 +11.5 %.  Absolute timings moved materially under
host load across exploratory runs; only this final-head raw campaign is
retained, no sample is discarded or spliced, and the observed real-paper
slowdowns (up to +11.5 %) are reported as measured.

Interpretation: the one-time 41–48 ms fresh-process fixed cost is **not**
claimed to disappear.  Session startup is 23–34 ms here and each attempt still
pays ~17 ms of decode/restore/construction plus its compile.  The foundation
wins on the tiny fixture and is slower on the four real papers in the final
sample by +4.1 % to +11.5 % (14493/14514 included).  This is not a performance
exit.
Publication is sub-millisecond in this sample but cold-write outliers were
observed in earlier exploratory runs and remain raw.  No 20–40 ms daemon,
faster-than-pdfTeX or snapshot claim is made.

## Non-claims and omissions

- No V13 capsule, suffix reuse, page snapshots, whole-VM `Clone`, fork/COW,
  preview, accelerators or edit reuse.
- No public daemon/API/CLI flag; `session` stays crate-private.
- No whole-VM snapshot independence proof: the attempt has fresh owners, and the
  route audit is targeted, not a journal-completeness proof.
- No crash atomicity, fsync protocol, hardlink/inode preservation for newly
  created targets, or arbitrary external-observer transparency.
- No live-clock file-date equality; no claim that all clock/random utilities are
  deterministic.
- No full corpus/reference/format-build campaign.  Corpus scope remains 106
  verified + accepted 14505/08149 limitations + font-six-only deferral.
- No ordinary CLI output-directory/TEXMFOUTPUT feature; outputs remain
  process/session-cwd relative as before.

## Independent pre-review and repairs

One authorized independent DeepSeek pre-review inspected commit `3d2d7ae6`.
It found no P0 in the normal attempt path, three P1 correctness issues and a
set of P2 exactness/evidence issues.  The material findings were repaired and
covered by focused tests before handoff:

| Finding | Resolution |
|---|---|
| P1-1 overlay-created file in a disk/relative `TEXINPUTS` element was invisible to lookup | `Kpse::find_with_overlay` probes disk/explicit candidates with the attempt view; relative spellings are preserved. Covered by `relative_texinputs_finds_overlay_and_keeps_relative_display`. |
| P1-2 preexisting writable outputs in a non-writable parent were wrongly refused | Preflight now requires search permission on the parent generally, write permission only for creation; existing targets need target write permission. Covered by `existing_writable_outputs_work_in_a_read_only_directory`. |
| P1-3 `CompileRequest.job_name` was cleared by format restore | Job identity is installed after format restore. The V11 pass-1/pass-2 test uses job `article` with different source stems and verifies exact pass-2 outputs. |
| P1-4 dangling symlink was replaced by a regular file at commit | Dangling-link targets publish through the link target path; preflight checks the target parent and the link is preserved. Covered by `dangling_symlink_is_written_through_and_preserved`. |
| P2-1 hardlink aliases had separate read views | Overlay entries are resolved by device/inode as well as canonical path; reopening a closed inode through another hardlink moves the logical entry, and two concurrent handles are refused. Covered by the hardlink test and its read/dump assertion. |
| P2-2 long native-valid names failed through the temp suffix | Temp names are short and hash-based; a 250-byte basename (old scheme would exceed `NAME_MAX`) publishes. `Partial` reporting is exercised by a crate-private injection; a real OS late-write failure is not forced. |
| P2-3 same-length overlay rewrite of an imported PDF reused stale parsed state | Released-PDF identity includes a content digest and entry generation. Covered by the file-layer identity assertion. |
| P2-4 relative search elements were displayed as absolute paths | Disk search returns the relative spelling while probing under the bound cwd; the relative-`TEXINPUTS` test asserts `./extra/...` diagnostics. |
| P2-5 relative `!!` database roots did not match the cwd-bound DB | Database matching uses the cwd-resolved root while preserving display spelling; `crates/lrs-kpse/tests/relative_cwd.rs` covers it. |
| P2-6 profile interaction/e-TeX was silently overwritten by the format | The exact ordinary-loader behavior is retained deliberately: the format launch state wins. The limitation is documented; non-batch formats are outside the supported clean-compile profile. |
| P2-7 `TZ` override was captured but had no effect | A session `TZ` override is explicitly rejected; process-global `TZ` remains documented. |
| P2-8 elapsed/random claims were too broad | Docs now separate the session timer reset (deliberate divergence for timer-using documents) from random state restored from the format; `\pdfsetrandomseed` changes are attempt-local. |
| P2-9 format baseline wording was too broad | Baseline is framing-validated, SHA-identified and canonicalized; full decode/printable validation happens per attempt before side effects. |
| P2-10 zero-page ordinary CLI error behavior changed | Native zero-page write-error suppression was restored; ordinary `hello`/`gx`/`long55`/real gates remain byte-exact. |
| P2-11 evidence/test gaps | Generated 14514 `main.listing`/`main.ptc` are included in the campaign union; exact-output tests assert nonempty log/PDF/aux; gated skips print a reason; the campaign `ok` line is explicitly not campaign evidence; four ignored checkpoint controls were rerun. |
| P2-12 startup/total/journal/API mismatches | Startup duration is captured at construction; setup includes host/VM construction; successful commits return the journal; the Memory no-extension source is normalized to the file TeX opens; output buffering follows native `BufWriter` visibility. |

A focused independent recheck of `e01f50a8` found no P0 and confirmed P1-2,
P1-3 and the functional part of P1-4 closed, with P1-1 still partial for
case-insensitive overlay lookup.  Its exact coverage was `e01f50a8`; the final
head `7595e900` includes the remaining repairs below but was verified by the
focused tests and final full suite, not by a second independent recheck.  The
remaining material edges were repaired in the final head:

- case-insensitive disk search now consults overlay paths in the searched
  directory (`overlay_casefold`), so a generated `Gen.tex` is found by
  `\input{gen.tex}`;
- relative `!!` database and casefold disk hits now keep their relative
  diagnostic spelling; the Kpse and session tests assert this;
- the long-name test uses 250 bytes so the old temp suffix would exceed
  `NAME_MAX`;
- dangling-symlink direct-write failure reports `target_may_be_partial=true`;
- PDF/log hardlink aliases and output/log aliases are refused with typed
  `Unsupported` errors before publication;
- an absent output under an executable regular-file parent fails at `\openout`
  as `ENOTDIR`, not only at commit;
- retained checkpoint-control and zero-page-edge logs are in `evidence/`.

The P2-6 format-interaction limitation, the injection-only (not every `errno`)
late-publication test, and the explicit device/FIFO, crash-atomicity,
live-mtime, stdin, and TZ limits remain documented.  Root still owns the final
independent Sol HIGH review; this report does not claim GO.
