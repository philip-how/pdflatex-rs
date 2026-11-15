# V11 graph-repair verification (destination and outline closure)

Status: **PASS verification/evidence for the manager's narrow V11 graph repair; not
final approval, not a merge and not a self-GO.** This directory is new. The old
parent `hyperref-two-output-checkpoint-2026-11-14` artifacts and its
`canonical-role-repair-2026-11-15` child were preserved unchanged.

- Actual UTC start `2026-11-15T03:42:21Z`; verification finished about
  `2026-11-15T04:01Z` Sunday, allowed. Hard stop `2026-11-16T00:55Z`.
- Exact source/test fix: `0e4502b476801a74d8e2c4ba3cfedde33f173f83`
  (`fix: require complete checkpoint destination and outline graphs`), parent
  `ed05c69707de600a2547462849801ab14badb0f0`, tree
  `9a4d498ad5e95731b4be5795d7bce4fbe9a09e1a`, crates tree
  `f90d76da91b52ccaf9996298af5c646d08da9994`. `git diff ed05c697 0e4502b4`
  is exactly three files / 178 insertions: `pdf/object.rs` +36,
  `checkpoint/loaded_two_output.rs` +95, `checkpoint/tests.rs` +47. No other
  source or test change was made by this verification; the source/test tail is
  empty.
- Branch: `t3/verify-v11-graph-repair`, created at the exact source commit.
  Only this evidence directory is committed on top.
- Review read fully: `/var/tmp/review-v11-ed05c697/REVIEW.md` (77 lines). The
  two P2s were F1 (named Dest association checked in only one direction) and
  F2 (locally reciprocal outline components need not be rooted/acyclic).
- Retained format, no rebuild: `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- New helper built from this exact source, normal stack:
  `/var/tmp/hyperref-graph-repair-2026-11-15/helpers/lrs_vm-graph-0e4502b4`,
  91,159,640 B, SHA-256
  `c390e64576930e363b761e89deab938f678f857968dca7a0f42f443f6c97d901`.
  Retained old helper was preserved, not overwritten:
  `/var/tmp/hyperref-canonical-role-2026-11-15/helpers/lrs_vm-final-3a3f4ab7`,
  90,915,840 B, SHA-256
  `ce3fab95d99215fe1e657131ba44689d98f9a7d45eb0df01e9458aee508ce49a`.
- Build reused the finished inactive
  `/var/tmp/hyperref-canonical-role-2026-11-15/target` serially with
  `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`; no active
  writer. `RUST_MIN_STACK` was unset for every command (normal process and test
  stacks). Disk free was 3.9 GiB at evidence write; no storage blocker.

## Manager repair under test

1. `pdf/object.rs` V11-only runtime validation now checks both directions of the
   live association: every runtime `dest_names` entry must match a persistent
   named `Dest` slot (old direction), and every persistent `Name` Dest slot
   must appear in the runtime name table (new direction). Numeric destinations
   are deliberately exempt because pdfTeX does not place them in the name
   tree. The check is inside the `allow_outline` branch, so the older V10
   ordinary path is unchanged.
2. `check_meta_outline_links` now requires nonempty first/last root ends for a
   nonempty outline, then traverses the complete forest iteratively from the
   first root with a global visited set and expected parent at each edge. It
   rejects cycles, duplicate reachability, wrong parents, entries outside the
   outline, and any entry unreachable from the root chain. The prior
   reciprocal-link, root-chain, child-count, object/action/title and catalog
   checks were retained.
3. Two normal unit regressions and four new cases in the existing ignored V11
   negative process test were added. Every mutated case is re-digested and
   re-framed and uses `assert_two_output_failure`: exit 40, intended message,
   unchanged captured log/aux/out and no PDF.

## Verification results

### Build and normal library units

`cargo build -p lrs-vm --tests` finished successfully in 1m48s
(`raw/build.log`; one pre-existing unrelated `unused_imports` warning in a
different integration test). One `cargo test -j1 -p lrs-vm --lib` run:
**247 passed / 0 failed / 41 ignored** in 4.79s (`raw/lib-unit-tests.log`).
The run includes both new units:

- `checkpoint::loaded_two_output::unit_tests::outline_forest_requires_all_entries_to_reach_a_root`
- `pdf::object::tests::two_output_runtime_requires_every_named_destination`

and the affected old units
`checkpoint::loaded_two_output::unit_tests::outline_metadata_requires_consistent_root_ends`
and `pdf::object::tests::destination_page_and_thread_identifiers_survive_capture_and_load`,
all `ok`. The new outline unit exercises a rootless/reciprocal cycle, an
explicit disconnected cycle beside a valid root, a valid multi-root nested
forest, sibling/ancestry loop termination, and duplicate traversal. The new
destination unit exercises empty and partial runtime name tables plus the
numeric-destination exemption.

### Ignored V11 focused tests (retained genuine format)

All four passed once (`raw/focused.log` and per-test logs), normal stack:

| test | result |
|---|---|
| `loaded_two_output_hyperref_first_and_second_pass_resume` | 1 passed in 20.12 s |
| `loaded_two_output_negatives_are_fail_closed` | 1 passed in 116.11 s |
| `loaded_two_output_append_failures_retry_and_late_lookup_rollback` | 1 passed in 16.00 s |
| `loaded_two_output_outline_attr_is_owned_end_to_end` | 1 passed in 5.65 s |

The negative test produced **50** `TWO-OUTPUT-REFUSAL-OK` lines (4 first-pass
refusals followed by 46 labelled second-pass checks/legal neighbour; the
second-pass labels are copied to `raw/mutations.txt` from the run's evidence
root). The four new cases are present and refused with the intended messages:

```text
pdf-dest-table-empty: missing from the runtime name table
pdf-dest-table-incomplete: missing from the runtime name table
pdf-outline-ancestry-cycle: nonempty outline has no root chain ends
pdf-outline-disconnected-cycle: outline forest does not reach every entry
```

Each is a re-digested/re-framed capsule checked by
`assert_two_output_failure`, which asserted unchanged captured log/aux/out and
no PDF. Six `restored write register` refusals (including the two canonical
register-retarget cases) remained; the three log/aux/out append-acquisition
failures, same-VM retry, late-lookup rollback, TCX/craft/xord/digest/source
boundaries and attr/owner checks all remained green. Old V11 behavior was not
widened.

### V6–V10 affected positives

Five controls passed once (`raw/controls.log`, per-test logs):

| control | result |
|---|---|
| V6 `loaded_format_article_independent_process_resume` | 1 passed in 2.70 s |
| V7 `loaded_edit_suffix_reuse_matches_clean_edited_rebuild` | 1 passed in 5.13 s |
| V8 `loaded_aux_second_pass_matches_clean_edited_rebuild` | 1 passed in 5.38 s |
| V9 `loaded_para_open_paragraph_second_pass_edit` | 1 passed in 19.22 s |
| V10 `loaded_pdf_shell_independent_process_resume` | 1 passed in 3.72 s |

### Complete first/second-pass bytes and parsed final artifacts

Actual fresh artifacts are under `primary/`; native, full-load fresh-OS and
prepared-format fresh-OS are **byte-identical for all four artifacts in both
passes (8/8 comparisons)** (`raw/positive-bytes.json`, `raw/positive-bytes.log`):

| pass | artifact | bytes | SHA-256 (all three variants) |
|---|---|---|---|
| 1 | log | 9,113 | `294ac1ab304b94c8aec841b6e7dfc0de2e00624bbebe81c16117e25b030b09ae` |
| 1 | PDF | 49,368 | `638262cdd44c7726c1af81b6f8f11d39864fc1c654f564949f277b9d5e0e7c97` |
| 1 | aux | 462 | `1f22ecfb0441a89a2222845215d88f424efca3de4bbc94fb8bdc5a21e4fa1785` |
| 1 | out | 251 | `467ae7920fa5059513e2376e66bb6ef0ab6e53af948eed27287a360b97e6a2a5` |
| 2 | log | 8,966 | `fe2b8e120c4f83130030e76342bf77bdf239463e64e05a0c831c780e78ca2f34` |
| 2 | PDF | 49,299 | `21ce89fdb17fd4983145441457745624335b0f1b77cb70e9c0b27ab6fa03d810` |
| 2 | aux | 632 | `d2c552f919a029a4fec8f9b2ef3ad6c25bd5f02d9285e256f2c6abd2fac3eba2` |
| 2 | out | 367 | `9868297c37a35cec66951a1f7603f3ae1fca43c4d873f94e0b478c347140f97b` |

The two logs are 4 B shorter than the supplied canonical-role evidence because
the fresh job absolute path occurs twice in the log and this evidence root is
2 B shorter per occurrence. PDF/aux/out bytes match the supplied values. This
is a path effect, not a content difference; all comparisons above are within
one run's identical paths.

Independent parsing (`PyMuPDF 1.26.7`, `pdftotext 25.03.0`) of the actual
final PDFs confirms:

- pass 1: one page; no outline and no `/Outlines`; four named destinations
  (`Doc-Start`, `page.1`, `section.1`, `subsection.1.1`); a real URI link; and
  unresolved reference text `??`.
- pass 2: one page; the nested two-entry outline
  `First section` → `First subsection` on page 1; five named destinations;
  two real GoTo/named links resolving to `subsection.1.1` plus the URI link;
  and resolved reference text `1.1` (`Section 1.1` in the body).

Genuine fresh capsules are `primary/pass1.cap` (10,050,066 B, SHA-256
`0ad5b42016cbdd2c07f2f698db111323309aba3badb2f8fcbde4f264b9b0b153`) and
`primary/pass2.cap` (10,056,514 B, SHA-256
`e61a134f94c9b21f58312ce69446fc5acf396075b4fec5a6e539036c9f116193`).

### Fresh reproductions of the reviewer's exact mutations

The two original mutator scripts (`/var/tmp/review-v11-ed05c697/mutate-dest.py`
and `mutate.py`) were run read-only against this run's fresh pass-2 capsule;
their outputs and outer frames were rebuilt in this evidence run
(`raw/red-equivalent.json`, `raw/mutation-runs.py`, `mutations/`). Supplied
reviewer artifacts verify 198/198 against their own `SHA256SUMS` and were not
modified (`supplied-manifests.txt`).

| fresh mutation | capsule SHA-256 | new helper | old retained helper |
|---|---|---|---|
| empty runtime Dest name table | `47ec4cdaf81fc5728abaa1a3da283ec32877c609fd682feff0aa54f83ccf8637` | exit 40, `named destination PdfObjId(2) is missing from the runtime name table`, log/aux/out unchanged, no PDF | exit 0, PDF 49,290 B `daa8b4ade59f5efbcd48cb2979f71212879462f25d8c0c84785af5b0b0dc1415` |
| two-entry reciprocal ancestry cycle | `21c8c2a330f3ee7d4f42591167dbe87dc35558ce57a99c877492e80a9a9379d2` | exit 40, `nonempty outline has no root chain ends` + `outline forest does not reach every entry from its root chain`, log/aux/out unchanged, no PDF | exit 0, PDF 49,234 B `d3de5ddf2f37e6bb38f36e4dee860074a0a279ff12cf08477d929ecd947e123b` |

The old-helper runs reproduce both original F1/F2 acceptance REDs on fresh
artifacts: the empty-name-table PDF has only three names (missing `section.1`
and `subsection.1.1`) and both outline entries resolve to page 0; the cyclic
PDF has no outline (`get_toc()` empty, catalog has no `/Outlines`), while
named destinations and ordinary links still resolve. The new helper refuses
both before creating a PDF or changing any captured output. Explicit
rooted/disconnected-cycle and numeric-destination policy are additionally
covered by the two new normal units above.

### Preserved evidence and supplied accounting

The parent 54-entry and child 82-entry manifests both verify 54/54 and 82/82 at
this exact checkout; the old helper and format hashes verify as retained; the
reviewer tree verifies 198/198. No supplied raw capsule, job, manifest or
artifact was overwritten. The self-excluded `MANIFEST.sha256` was generated
after all evidence files and verified from a fresh `git archive` of the final
evidence commit; the external check log is
`/var/tmp/hyperref-graph-repair-2026-11-15/raw/archive-manifest-check-final.log`.

The supplied native accounting remains **579 passed / 0 failed / 66 ignored /
24 sections** from the prior run; it was not rerun here. No new full-suite,
108-document corpus, reference or performance campaign was performed, and no
new full count is inferred. This verification does not approve the feature.

## Limits

Scope is the private pre-first-shipout article+hyperref first/second-pass,
two-owned-output checkpoint profile and only the graph/receipt invariants
affected by this narrow repair. No source edit, public API, suffix edit,
post-shipout, PDF/filesystem transaction, microtype, images/imports,
performance, security or general-hyperref claim. Root remains reviewed V10
(577/0/62/schema 33). Corpus remains 106 verified full passes plus the accepted
14505 reference-memory limitation and 08149 form-budget NOVERDICT. The
font-six-only deferral and the Fable-unused status are unchanged. This pass is
verification, not self-GO; one focused Sol HIGH affected-invariant recheck
follows.
