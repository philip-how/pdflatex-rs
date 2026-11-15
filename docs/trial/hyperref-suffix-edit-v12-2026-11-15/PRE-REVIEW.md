# Independent pre-review: V12 hyperref suffix-edit checkpoint profile

Reviewer: one independent DeepSeek pre-review (review-only).
Checkout: `/home/philip/.t3/worktrees/latex-rs/t3-61c56ed6-e4db2378e2575665`
HEAD verified: `2703e6e58c2882b8f7dae0b62536737e65bf3cac` (parent `3445eb59`).
Working tree clean. No source/test/doc files were modified by this review.

Date: 2026-11-15 (UTC). Storage at start 2.1 GiB; never below 1.8 GiB.
No `cargo build/test/clippy/rustfmt`, no new target, no format/corpus build.

## Verdict

**One BLOCKER (contract-level, not an honest-edit bypass):** the outer V12
prefix is not actually bound to the original source identity for
normalized-equal/raw-different sources. A genuinely captured CRLF V12
capsule's inner bytes can be paired with a genuinely captured LF capsule's
prefix (and the LF capsule's edited source) by also taking the CRLF capsule's
`original_source`. The resume succeeds and produces exactly the clean LF
edited pass-2 PDF/aux/out. This directly contradicts the manager's explicit
"reject prefix A + inner B including normalized-equal/raw-different captures"
acceptance criterion and the module's own doc claim; the `B7` negative test
does not cover this variant. The honest in-place edit path is sound.

**No other BLOCKER.** One MEDIUM capture-lifecycle defect (a late V12
refusal can occur after V11 has consumed `State`, contradicting "typed
refusal leaves the VM usable"), plus MEDIUM/LOW negative-matrix and
test-strength gaps. Details and counterexamples below.

## Frozen objects / commands used

| Object | Value |
|---|---|
| libtest executable | `/var/tmp/hyperref-canonical-role-2026-11-15/target/debug/deps/lrs_vm-a7deaa6d1f4f3644` |
| executable SHA-256 | `e42f57aebe10968600631679b39cda4b5d0e62bf2ac4ca225d4b54780438fcd0`, 91,691,984 B |
| format | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` |
| format SHA-256 | `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, 11,326,570 B |
| evidence root | `/var/tmp/hyperref-v12-pre-review-2026-11-15/` |

The executable predates the commit by ~7 min (23:24 vs 23:31 local) and was
**not rebuilt** (forbidden); it lists the four V12 test names, so it is a
near-identical build, but the committed bytes were not independently
compiled. `RUST_MIN_STACK` was unset; libtest's normal stack was used.

Executed (with private evidence roots):

- `checkpoint::loaded_two_output_edit::unit_tests::*` (2 tests): pass.
- `checkpoint::tests::loaded_two_output_edit_suffix_reuse_matches_clean_edited_pass2`
  (`--ignored`): pass, 24.74 s. Raw: `positive/run.out`; summary:
  `positive/loaded-two-output-edit-positive/evidence/RESULTS.txt`.
- `checkpoint::tests::loaded_two_output_edit_negatives_are_fail_closed`
  (`--ignored`): pass, 89.30 s. Raw: `negative/run.out`.
- Unchanged V11 positive `checkpoint::tests::loaded_two_output_hyperref_first_and_second_pass_resume`
  (`--ignored`): pass, 19.83 s. Raw: `v11/run.out`.
- Manual unchanged-V11 control: restore captured pass-2 prefixes, replace
  source with the edited fixture, run `resume-two-output-loaded-fresh`
  -> exit 40, `SourceMismatch { captured 557 B ... found 629 B ... }`, no PDF.
  Raw: `v11-edit-refusal.out`.
- **Counterexample**: built and ran the prefix-A/inner-B hybrid described
  below -> exit 0, `RESUME-TWO-OUTPUT-EDIT-OK`, PDF 50,513 B
  `c32b0cdc...`, aux 827 B `8b5c7a98...`, out 517 B `55f80647...` (the clean
  LF edited pass-2 values). Raw: `hybrid/hybrid-run.out`; artifacts:
  `hybrid/result-*`; reproduction: `hybrid/REPRO.md` + `hybrid/build_hybrid.py`.

Artifact checks used PyMuPDF 1.26.7 on the actual PDFs (not only test
assertions).

## 1. BLOCKER: prefix A + inner B is accepted when `original_source` is B's

### Code path

`crates/lrs-vm/src/checkpoint/loaded_two_output_edit.rs`:

- `:538-538` requires `inner.source == original_source` (path/len/SHA).
- `:545-549` requires `original_prefix.len == prefix.len` and
  `sha256(original_prefix) == prefix.sha256`.
- `:560-567` requires main history path/len/SHA == `original_source`.
- `:589-593` requires `split_lines(original_prefix) == inner main lines[..next_line]`.
- `:606-612` calls V7 `validate_edit_source` with the **current edited**
  source and the prefix.

There is no check that `original_prefix` is a raw prefix of the source
identified by `original_source`. `original_source` carries only path/len/SHA,
not bytes, so the only cross-check is normalized `split_lines` equality.
`split_lines` (`crates/lrs-vm/src/host.rs:578-603`) strips CR before LF and
trailing spaces, so CRLF-vs-LF and trailing-space-vs-none prefixes are
indistinguishable.

The module doc at `:70-73` says the fields "bind the prefix to the original
source identity rather than only to a recomputable inner-byte digest"; that
is not true for this variant. `MANAGER-NOTES.md:363-370` explicitly requires
rejecting prefix A + inner B, including normalized-equal/raw-different
captures.

### Counterexample (executed)

1. Genuine LF capsule A: source 597 B, prefix 512 B `365e1dbe...`, inner A.
2. Genuine CRLF capsule B: source 613 B, prefix 526 B `38074c29...`, inner B.
   Both translate to the same 16 lines / `next_line=14` (B7 itself creates B).
3. Re-frame outer: A's magic/version/engine/profile/prefix/`original_prefix`;
   B's `original_source` (B's path/len/SHA) and exact `inner_capsule` bytes
   (+ SHA). Recompute the outer frame SHA.
4. Resume with A's edited LF source (669 B, `cd9bf88d...`) in B's job
   directory, with B's captured pass-2 log/aux/out prefixes.

Result: **accepted**, exit 0, outputs exactly the clean LF edited pass 2.
Evidence: `hybrid/hybrid.cap`, `hybrid/hybrid-run.out`,
`hybrid/result-article.*`, `hybrid/REPRO.md`.

The `B7` test (`tests.rs:12178-12215`) only swaps B's inner into an outer
that retains **A's `original_source`**, so it is refused earlier by the
source-identity check ("not associated with the nested V11 original source
identity"). It does not exercise the raw-prefix association it names.

### Impact / classification

- Not reachable by editing the source alone: the current source's first
  `prefix.len` bytes must hash to `prefix.sha256`, so honest CRLF/trailing-space
  prefix edits are still refused (B1-B4 pass).
- Reachable by re-framing the unsigned capsule. The capsule model is
  explicitly non-adversarial/non-authenticated, so this is not a new
  cryptographic boundary; but it is exactly the structural association the
  manager required, and the implementation/test currently claim it.

### Minimal direction for a fix (needs a design decision)

Under "do not store the original full source" and "no authentication", the
requirement is not satisfiable: normalized lines lose CRLF/trailing spaces,
and `original_source` has no bytes. Choose one:

1. Retain the original full source bytes (or a Merkle/commitment over
   prefix+suffix) in the V12 envelope and verify the prefix against them; or
2. Authenticate the outer capsule (MAC/signature) so re-framing fails; or
3. Explicitly relax the requirement to "reject A+B when A's
   `original_source` is retained", update `SOURCE-CONTRACT.md` / the module
   doc, and replace B7 with a test of that weaker property (or mark the
   strong property as out of scope).

If option 3 is chosen, this drops to HIGH/INFO (documentation/test only).
If the manager's criterion is literal, this blocks merge.

## 2. MEDIUM: capture can refuse after V11 has consumed `State`

`loaded_two_output_edit.rs:403-405` claims all V12 admission/association
checks run before V11 consumes `State`, and "a typed refusal leaves the VM
usable." The actual order is:

```
:425  check_live_capture_association(...)      // before V11
:427  loaded_two_output::capture_loaded_two_output(vm, ...)  // consumes State on success
:428  check_inner_capture_association(...)     // AFTER consumption, fallible
:429  encode_loaded_two_output(&inner)         // AFTER consumption, fallible
:430-434  inner_capsule.len() > MAX ...        // AFTER consumption, refusal
```

If any of `:428-434` fails, `capture_loaded_two_output_edit` returns `Err`
with `vm.state` already replaced by `State::new` inside V11 capture. A
concrete trigger is a source race: V12's first `source_snapshot` reads LF,
then V11's `source_snapshot` reads a CRLF rewrite with identical translated
lines; V11 capture succeeds, then `check_inner_capture_association` fails
`inner.source == original_source`, leaving the VM empty. A >512 MiB valid
inner or a serialization error has the same shape.

The reject-continue test (`tests.rs:12581-12618`) uses a **missing** source,
which fails at `source_snapshot` before consumption; it does not cover a late
failure.

Minimal fix: make the post-V11 checks non-failing/internal (the live-state
checks already cover the same invariants), or restore `vm.state` from
`inner.state` on late failure; then add a forced late-mismatch
`reject-continue` control that asserts the VM remains usable. At minimum,
correct the doc claim.

## 3. MEDIUM: B24 late-lookup rollback does not meaningfully exercise both prefixes

`tests.rs:12499` uses the V11 late fixture: `\newwrite\lateattempt`,
`\openout lateattempt=attempt.txt`, write, `\input{lookup-late.tex}`. The
continuation writes nothing to the owned `.aux`/`.out` before the lookup; the
captured `.out` prefix is 0 B (`tests.rs:12497-12498`), and the .aux does not
grow before the lookup. The rollback assertion (`:12520`) therefore cannot
distinguish a correct two-prefix truncation from "nothing was written".

Add a control that writes to `\@mainaux` and `@outlinefile` (stream 3) before
the late `\input`, then assert both captured prefixes are restored, the
attempt file is removed, the log is restored, and no PDF exists. This is
test-only; V11's rollback code is unchanged.

## 4. MEDIUM/LOW: negative-matrix gaps vs NEGATIVE-PLAN B1-B24

Executed rows: B1, B2, B3 (one trailing-space variant), B4, B5
(current-line/buffer-byte/loc/endlinechar), B6, B7 (weak form only), B8, B9
(alias only), B10 (register only), B11 (aux bytes only), B12 (phase only),
B13 (`\pdffilesize` only), B14 (format SHA/TCX/alternate path), B15
(non-main history digest only), B16 (cycle only), B17 (empty token table
only), B18 (log bytes only), B19/B24 (`\input` only), B20-B23 (all three
append failures and same-VM retry). All passed.

Missing high-value controls (underlying V11 code is unchanged, so these are
verification gaps rather than evidence of a defect):

- **B7 strong hybrid** as above (the only BLOCKER variant).
- **B9** output-row swap (only same-id alias tested).
- **B10** output path/spelling mutation (only register name/value tested).
- **B11** out baseline, len/SHA, read sequence, read `file_index`, open
  stream, path, `created_new`; the current test is caught by file-history,
  not by `validate_output_baseline`.
- **B12** `raw_files` role retarget, Missing/Present mismatch, post-openout
  owned-output receipt (only a phase flip tested).
- **B5** `limit` and `first` mutations, clear-the-unread-line variants.
- **B3** CR insertion (only trailing space tested).
- **B13** `\pdfmdfivesum file`, `\pdffiledump`, `\pdffilemoddate` on the main
  source (only `\pdffilesize`).
- **B14** TFM/VF/map/encoding/Type1, output dir, log policy, source-date
  policy, shell-escape status.
- **B15** changed non-main package bytes (only history digest).
- **B16** empty/partial `dest_names`, out-of-range destination, reused object
  role, unrooted/disconnected outline.
- **B17** outline attr owner corruption.
- **B18** log path/job name.
- **B19** `\usepackage{microtype}` / new font after capture.
- **B24** non-empty owned `.aux`/`.out` before the late lookup.

## 5. LOW: field-diff proof is coarser than the claimed allowlist

`tests.rs:11757-11765` reverts the **entire** `source`, `file_history`, and
`state.files` before re-encoding and comparing. That would also hide an
accidental change to `source.path`, non-main history rows, or non-main
`FileData` rows. Code inspection confirms `derive_edited_inner_in_place`
(`loaded_two_output_edit.rs:620-635`) only changes:

- `source.len`, `source.sha256`;
- `file_history[0].len`, `.sha256`, `.lines_sha256`;
- `state.files[0].lines`.

So the allowlist is correct, but the test should revert only
`source.len/sha256`, `file_history[0]`, and `state.files[0]` and then assert
byte equality. As written, the test's "only allowlisted fields" claim is
stronger than its evidence.

Also note: `state.files[0].lines` is replaced wholesale, not only
`[next_line..]`; V7 `validate_edit_source` proves `[..next_line]` unchanged,
so this is semantically equivalent, but a granular test would make it
explicit.

## 6. LOW: PDF semantics are only partially asserted

The positive test checks named destinations (including `subsection.2.1`) and
the helper checks the first/child outline and links. It does **not** assert:

- the page text contains `2.1 Edited destination` / `Sections 1.1 and ??`;
- the total number of outline entries (the helper's summary hard-codes
  `outlines=2` at `tests.rs:9940`, which is a constant, not a count);
- that the new `.out` bookmark is **not** visible in the pass-2 PDF outline
  (the disclosed limit), or, after natural pass 3, that it is.

The resume proof is byte equality with the clean edited pass 2, which is
stronger than text checks for the resume itself, but the clean pass's
semantics are only partly pinned. Independent PyMuPDF check of the actual
evidence: edited pass 2 text contains "Edited destination"/"2.1";
destinations are `Doc-Start, page.1, section.1, section.2, subsection.1.1,
subsection.2.1`; TOC has exactly `First section -> First subsection` (2
entries); no new bookmark is visible. This matches the docs' disclosure.

## 7. INFO: stack, allocation, and surface

- The boxed decode (`loaded_two_output_edit.rs:649-651`) removes the 22 KB
  capsule return slot from the V12 wrapper, but it does **not** reduce
  `decode_loaded_two_output`'s own `FormatState` frame. Both V12 ignored tests
  and the V11 control passed on the default libtest stack with
  `RUST_MIN_STACK` unset; no hidden retry/recursion was found.
- No storage-bound bypass found. `decode_loaded_two_output_edit` caps the
  outer length at ~513 MiB (`:239-246`); bincode/serde's cautious Vec
  capacity prevents a tiny payload from preallocating a huge inner vector.
  Caveats: the caller reads the whole file before the cap, and bincode
  accepts trailing bytes (V11 too). Neither is a functional defect for this
  private profile.
- Not a public surface: `mod loaded_two_output_edit;` is private,
  `checkpoint` is private in `lib.rs`, every item is `pub(crate)`, the test
  hook is under `#[cfg(test)]`, and the only files changed are
  `checkpoint.rs`, the new module, and `tests.rs`. No CLI/API/primitive/
  dispatch/schema/lfmt change.
- `derive_edited_inner` (`:637-644`) exists only for the test field-diff;
  consider `#[cfg(test)]` or making it private to the test module to avoid a
  production-pub(crate) test helper.
- V11 `loaded_two_output.rs` hash is unchanged (`466fa1b9...` at both
  parents); V7 `loaded_edit.rs` (`fa3bc22a...`) and `loaded.rs`
  (`14d9f21a...`) are unchanged. The checkpoint.rs diff is test-hook-only
  plus `mod loaded_two_output_edit;`; the success/error `matches!` refactor
  preserves old-mode behavior.
- Old V11 ordinary resume still refuses an edited source: confirmed by the
  manual control above (exit 40, `SourceMismatch`, no PDF).

## 8. What was independently checked vs only inspected

**Executed / parsed:**
- HEAD, clean tree, exact changed-file/diff scope, V11/V7 hashes.
- Both V12 unit tests; both V12 ignored tests; V11 positive; manual V11
  edited-source refusal.
- The strong hybrid counterexample end-to-end, with actual output hashes.
- PyMuPDF extraction on native/resumed/unedited/second-edit PDFs (text,
  destinations, TOC).
- Evidence hashes vs `FIXTURE.md`/`OBSERVATIONS.md` (pass-1 aux/out, pass-2
  PDF/aux/out, capsule sizes; log hashes are path-dependent as documented).
- Disk stayed above 1.8 GiB; no build/target/format created.

**Only inspected (not executed):**
- Compilation of the committed bytes, full suite, clippy/rustfmt (forbidden).
- The late-capture state-loss path (code proof; not raced).
- Trailing-space hybrid (same `split_lines` argument as CRLF; not separately
  run).
- The missing negative controls in section 4.
- PDF text/TOC checks were done by this reviewer, not by the committed test.

## 9. Evidence map (after pruning bulky duplicate capsules)

- `positive/run.out`, `positive/loaded-two-output-edit-positive/evidence/`
  (RESULTS + pass1/pass2 native, full-load, prepared, second-edit artifacts).
- `negative/run.out` (all B1-B24 refusal/rollback lines).
- `v11/run.out`, `v11-edit-refusal.out`.
- `hybrid/` (A/B/genuine capsules, hybrid capsule, build script, REPRO,
  hybrid run output, result artifacts).
