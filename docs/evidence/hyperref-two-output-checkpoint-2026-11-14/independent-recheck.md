> Historical record: this review targeted an earlier commit and is preserved
> unchanged. The exact-source 3a3f4ab7 verification is in
> canonical-role-repair-2026-11-15/REPORT.md; see PRE-REVIEW.md for disposition.

# RECHECK — V11 hyperref two-output checkpoint repairs

**HOLD on the P1 repair.** Exact source/test head `bf229db1a8c57b9b6785ed1d7cd1ac4ab532e706`; final docs commit `80335e3eb937cf6d3296bf505d2bed59c670be1f`; base `22a30e3a`. The outline-count and catalog/attr repairs are closed, the positive path and the broadened negative/control set reproduce, but the secondary output stream is still bound to a **value partition**, not to the actual restored write register. A capsule retargeted `3 → 4` with `register_owners` rewritten to the names whose restored eqtb value is 4 is accepted with exit 0 and silently leaves `.out` at 0 B (native 251 B pass 1 / 367 B pass 2) on both passes. The actual `\@outlinefile` register remains 3. This is the prior P1 silent-output-loss class, not a new style of attack.

First actual UTC `2026-11-15T02:10:08Z` (Sunday, allowed). Review completed by `2026-11-15T02:36Z`; Monday `2026-11-16T00:55Z` hard stop not approached. I read `docs/trial/MANAGER-NOTES.md` and `PLAN.md` first, then the prior HOLD and V10 GO/original HOLD reviews, the candidate PRE-REVIEW/REPORT/DESIGN/PREDECLARED-MATRIX/commands, `raw/` and `primary/`, and the changed source/tests. No source edits, fixes, commits, pushes, PRs, other worktrees, children, or retained-artifact changes. Checkout stayed clean at `80335e3e`; all output is under `/var/tmp/recheck-v11-hyperref-2026-11-15/`.

## Identity and build

- Branch topology: `22a30e3a → 3e2848bd → ede15e78 (docs) → ac5c9700 → 9c695656 → 02a9855a → bf229db1 → 80335e3e (docs)`. `ede15e78` is docs-only but is an ancestor, not a tail; `git diff --name-status bf229db1..80335e3e` is docs-only and `git diff bf229db1..HEAD -- crates` is empty.
- My independent build of `bf229db1`/`80335e3e`: `/var/tmp/recheck-v11-hyperref-2026-11-15/target/debug/deps/lrs_vm-a7deaa6d1f4f3644`, 90,918,008 B (SHA-256 `d119dc062f75fa195de00d13df40142097d362a4b8f88c4110cc6aea0d3e5e2f`). `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`, normal stack (`RUST_MIN_STACK` unset), TinyTeX PATH, retained format `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` (11,326,570 B), `SOURCE_DATE_EPOCH=1763000000`, `FORCE_SOURCE_DATE=1`.
- This build is an independent compilation of the same source, not an independent engine or oracle. The supplied final helper hash `7f4716a5…` does not match the artifact currently at its documented path (`b58c149d…`, mtime after the evidence run); the archive does not retain the helper. My build reproduces the supplied primary PDF/aux/out bytes and path-normalized logs exactly, so the behavioral evidence is independent even though the reported helper hash is unverifiable.

## Executed vs read

Executed:

- `loaded_two_output_hyperref_first_and_second_pass_resume`: **1 passed** (25.95 s), generating my own `pass1.cap`/`pass2.cap`. Native/restart PDF, aux, out are byte-equal to supplied primary; logs are line-equal after substituting the absolute job path (8/8 cases, including both captured-prefix logs).
- `loaded_two_output_negatives_are_fail_closed`: **1 passed** (165.05 s), 43 `TWO-OUTPUT-REFUSAL-OK` lines; all intended reasons, unchanged log/aux/out, no PDF.
- `loaded_two_output_outline_attr_is_owned_end_to_end`: **1 passed** (8.61 s); real `\pdfoutline attr {/C [1 0 0]} goto name{section.1} …` fixture capture/resume byte-equal.
- `loaded_two_output_append_failures_retry_and_late_lookup_rollback`: **1 passed** (24.74 s).
- Five older V6/V7/V8/V9/V10 controls: **5/5 passed**.
- `cargo test -j1 -p lrs-vm -p lrs-kpse`: **579 passed / 0 failed / 66 ignored across 24 sections**.
- Own capsule mutations on the frozen fixture: pass-1 and pass-2 id-only retargets refused; `outline[0].count −1 → +1` refused; `attr = catalog` refused; shell object-stream level `2 → 3` refused; real `SOURCE_DATE_EPOCH` mismatch refused; resume with selected `natural.tcx` accepted; crafted xord swap accepted/failed after publication (P2); **id + owner-list retarget accepted on both passes (P1)**. The required id-only/count/attr/level/SDE probes are in `mutations.log` (each exit 40, intended needle, unchanged log/aux/out, no PDF); only the owner-list-rewritten retarget bypasses.
- Manifest/archive: 52 manifest entries, self-excluded; `sha256sum -c` passes; fresh `git archive 80335e3e` has 53 files and the same manifest check passes.

Read:

- MANAGER-NOTES, PLAN, prior V11 HOLD and probes, V10 GO and original HOLD, PRE-REVIEW, REPORT, DESIGN, PREDECLARED-MATRIX, commands, `raw/` and `primary/`.
- Source: `loaded_two_output.rs`, `eqtb.rs`, `checkpoint.rs`, `tests.rs`; diffs `3e2848bd..bf229db1` and `bf229db1..80335e3e`.

Not run: full-108, reference-engine, format-build, or performance campaign. No pdfLaTeX oracle comparison; “native” below is the uninterrupted `lrs-vm` ordinary path. Corpus accounting remains 106 verified passes plus the accepted 14505 compatibility and 08149 verification limitations; font-six deferral unchanged.

## Acceptance matrix

| row | result | notes |
|---|---|---|
| 1. Real hyperref first pass | **PASS** | Own run; PDF `638262cd…`, aux `1f22ecfb…`, out `467ae792…`; native/full-load/prepared byte-equal; logs path-normalized equal; 1 page, 4 destinations, URI link, no outline. |
| 2. Genuine second pass | **PASS** | Own run; pass-2 PDF `21ce89fd…`, aux `d2c552f9…`, out `9868297c…`; pass-1 462/251 seeds advance to 632/367; two-entry outline, 5 destinations, GoTo+URI; all three variants byte-equal. |
| 3. Saved-data / unsupported-shape / IO negatives | **HOLD** | 43 framed/source refusals pass, but the P1 id+owner-list retarget is accepted with exit 0 and `.out` loss; resume-side TCX/xord remains open (P2). |
| 4. Append failure / retry / rollback | **PASS** | Own run; log/aux/out acquisition failures leave prefixes/no PDF; same VM retries and reproduces native pass 2; late lookup restores log and both prefixes. |
| 5. Controls and framing | **PASS** | Own 5/5 older controls; V11/V10 frame separation; ordinary capture and V10 second-pass shape refuse; source immutable; format hash/schema unchanged. |
| 6. Suite | **PASS** | Own 579/0/66 across 24 sections; matches supplied aggregate. |

## Findings

### P1 (blocking) — `register_owners` is a value partition, not the actual write register

`OwnedOutput.register_owners` is captured by `eqtb.count_register_owners(id)` (`crates/lrs-vm/src/checkpoint/loaded_two_output.rs:480-489`) and resume requires exact equality with the same function (`:2530-2540`). The field is `:100-103`. But `count_register_owners` (`crates/lrs-vm/src/eqtb.rs:1700-1717`) matches **every** `Payload::Int`, `Payload::Char`, and `Payload::IntReg` whose numeric value equals the id, regardless of whether the meaning is a write register, a primitive command, or an incidental counter:

```rust
Payload::Int(current) | Payload::Char(current) => current == value,
Payload::IntReg(register) => self.int_regs.get(register) == value,
```

For the frozen fixture, the value-3 secondary owner set contains `@outlinefile` plus many primitives/counters; the native log records `\@outlinefile=\write3`. The value-4 set contains **46** names, almost all primitives or counters: `or`, `global`, `hskip`, `vtop`, `mathopen`, `c@mv@bold`, `c__fp_block_int`, etc. No `@outlinefile`.

A mutator can therefore change only three secondary-output fields — `id = 4`, `baseline.open_stream = 4` (pass 2), and `register_owners = <the 46 value-4 names>` — leaving the State, PDF digest, source, format, host, file history, log, and all other capsule fields byte-identical. The validator recomputes value-4 owners from the unchanged restored State and accepts. The actual `\@outlinefile` is still 3, so the continuation's bookmark writes go to a closed stream.

Evidence (`/var/tmp/recheck-v11-hyperref-2026-11-15/`):

- `probes/pass1-id4-owners4.cap`, `probes/pass2-id4-owners4.cap`; `bypass-probe.py`, `bypass-console.txt`, `bypass-probe.json`, `bypass-fields.txt`, `value4-owners.txt`.
- Pass 1: exit **0**, PDF 49,368 B native-equal `638262cd…`, aux 462 B native-equal `1f22ecfb…`, **out 0 B vs native 251 B** (`467ae792…`), log differs.
- Pass 2: exit **0**, PDF 49,299 B native-equal `21ce89fd…`, aux 632 B native-equal `d2c552f9…`, **out 0 B vs native 367 B** (`9868297c…`), log differs.
- Field diff: only `id`, `register_owners`, and pass-2 `input.open_stream` changed; `state` SHA equal, PDF digest equal, source/format/host/log/file-history/raw equal, main-aux output equal.

The negative tests do not cover this: pass-1 `secondary-id` changes only `id` (`tests.rs:10207-10220`); pass-2 `secondary-id-retarget` and `secondary-id-with-baseline` do not rewrite `register_owners` (`:10563-10587`); `register-owners` only pushes a fake `b"X"` (`:10316-10325`). The primary test's `@mainaux`/`@outlinefile` assertions (`:9836-9843`) are assertions about the genuine capture, not a validator requirement; the validator accepts a list that lacks them. This is the same “incidental owner” failure mode as the prior P3, just with `Char`/`Int` added.

A real repair needs to bind the id to the actual write register(s) used by the continuation, not to all names equal to the id: filter to write-register meanings (e.g., chardef/countdef roles, excluding primitive command payloads), require the captured write register(s) to still be present at the same value, and add a negative that retargets `id` + `baseline.open_stream` + rewrites `register_owners` on both passes and must refuse with unchanged log/aux/out and no PDF.

### P2 (residual) — capture-side TCX refusal does not close the resume environment

The capture guard (`loaded_two_output.rs:2678-2685`) refuses a selected TCX/non-identity xord, and the positive test's `TWO-OUTPUT-TCX-REFUSAL-OK` reproduces. But resume still checks only the **length** of the captured `xord`/`xprn` (`checkpoint.rs:1384-1388`) and then copies the captured mapping (`:1781-1782`); it never requires `xord == identity` or `translate_display.is_none()`.

- Resume of a genuine capsule with `LRS_CHECKPOINT_TCX=natural.tcx`: exit 0; log/PDF/aux/out native-equal. The host-selected TCX is silently ignored, using the captured identity mapping. If environment selection is meant to be closed, this should refuse; the report/design wording “any selected TCX … is refused” should say “at capture” or be enforced at resume.
- Crafted non-identity xord (`probes/pass2-xord-swap.cap`): exit 41, **PDF created**, log differs from native, aux/PDF/out native-equal. The unsupported environment is accepted through validation/publication, so the fail-closed “no PDF/unchanged outputs” contract is not met. Evidence: `tcx-console.txt`, `tcx-probe.json`.
- Add a resume-side identity check and a crafted-xord negative; the current negative set covers only `source_date_epoch`.

### P3 — evidence/provenance nits (non-blocking)

- The REPORT says “40 capsule/source-level mutations” (`REPORT.md:141`), but `raw/negatives-console.txt` has **43** `TWO-OUTPUT-REFUSAL-OK` lines: 3 pass-1 cases + 39 pass-2 checks + legal neighbour. `raw/negatives-mutations.txt` has 40 lines because the 3 pass-1 cases are not recorded there. The test really executed 43 refusals; state the count and record the pass-1 cases.
- The REPORT/provenance “final test binary” `7f4716a58b31…` is not the binary at the documented path (`b58c149d…` after the evidence run), and the archive does not retain the helper. My independent build reproduces the artifact bytes, but the exact binary claim should be corrected or the helper retained.
- The negative suite's `assert_two_output_failure` (`tests.rs:9518-9552`) does assert unchanged log/aux/out and no PDF for its cases; that part is sound.
- `ede15e78` is docs-only but an ancestor, not a tail. The exact order is above; this is a brief/topology correction, not a source issue.

## Closed repairs (independently reproduced)

- **Outline count sign/topology:** `check_outline_counts` (`loaded_two_output.rs:1849-1888`) requires leaf `count == 0` and parent negative count equal to the direct-child chain length; called from `check_runtime_targets` at `:2274`. Own `−1 → +1` mutation refuses with “count”, unchanged outputs, no PDF; the real two-entry outline (`−1`, `0`) passes. `−1 → +1` is closed.
- **Catalog / outline-attr sharing:** `check_token_table` rejects `catalog == entry.attr` (`:1335-1344`) and requires every list referenced. Own `attr = TokenRef(0)` mutation refuses with “reuses the catalog”; the real `\pdfoutline attr` fixture captures a second 10-token list and resumes byte-equal. Closed.
- **Shell object-stream level/compression:** capture compares `objects.object_stream_level/stream_compress_level` to the frozen document (`:2323-2334`); resume also compares both to the restored eqtb (`:2494-2503`). Own `2 → 3` mutation refuses with “object-stream configuration”, unchanged outputs, no PDF. Closed.
- **SDE/environment:** capsule `source_date_epoch` mutation and real `SOURCE_DATE_EPOCH=1763000001` resume both refuse with “SOURCE_DATE_EPOCH”, unchanged outputs, no PDF. Closed except the TCX/xord resume side above.
- **Position / alias / reverse-created-new / State-token / outside-page / container-pending-writer:** all executed in the 43-refusal negative suite with intended reasons, unchanged log/aux/out, no PDF. My independent pass over the same suite reproduced them.
- **Retry/rollback:** own run passes; log/aux/out acquisition failures leave prefixes/no PDF, same-VM retry succeeds, late lookup restores both prefixes and preserves `keep.txt`.

## Counts/hashes verified

- Retained format: 11,326,570 B, `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`; schema 33; unchanged before/after.
- Fixture: 557 B, `bda796bab65e70adf49f4ea90a2968ff0aaacfb6c04ea6bca919063acd43c38a`; source unchanged.
- Supplied primary PDF/aux/out hashes match my run exactly for passes 1 and 2; path-normalized logs match for native, captured-prefix, full-load, and prepared-format variants (8/8).
- Suite: **579/0/66/24**; controls **5/5**; focused positive **1/1**, negatives **1/1** (43 refusals), attr **1/1**, retry **1/1**.
- Manifest: 52 entries, self-excluded, verify; fresh archive 53 files, verify.
- Checkout clean at `80335e3e`; no source/evidence writes.

## Handoff

Do not certify `bf229db1` / `80335e3e` as-is for the declared two-output fail-closed contract. Close the P1 owner binding with a true write-register check and an id+baseline+owner-list retarget negative on both passes; add a resume-side TCX/xord identity refusal and a crafted-xord negative; then re-run the focused evidence at a frozen commit. The positive first/second pass, outline count, real attr fixture, shell level, SDE, position/alias/reverse/State/outside-page/container negatives and older controls are independently reproduced and do not need re-litigating. No source edits, fixes, commits, pushes, PRs or other worktrees were made; all probes and logs are under `/var/tmp/recheck-v11-hyperref-2026-11-15/`.
