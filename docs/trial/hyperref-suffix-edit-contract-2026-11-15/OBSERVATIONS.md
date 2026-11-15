# Actual observations and provenance

All runs used the retained actual libtest helper and the unchanged genuine
format. **No build, no new Cargo target and no source/test/bench change was
made.** Scratch capsules/outputs were written under tmpfs `/tmp` and are not
part of this docs commit.

## Retained binaries and format

| Object | Path | Size | SHA-256 |
|---|---|---|---|
| actual libtest helper | `~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/helpers/lrs_vm-libtest-flush` | 91,102,104 B | `cfdb34ad08ae6f49859123769e8c810e56e46b4153803bea0643a37a7b80708e` |
| ordinary candidate | `~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate` | — | `04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a` |
| debug CLI helper | `~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/helpers/lrs-vm-debug` | 65,079,568 B | `26cd677b7f513e68ab9d5c7babe8c52caa57f9d6064f091952b695ce8916bbb7` |
| genuine format | `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` | 11,326,570 B | `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |

The brief calls the helper directory `actualhelpers/`; the retained path is
`helpers/lrs_vm-libtest-flush`. The hash is the briefed
`cfdb34ad...`, and `--list` reports **294 tests, 0 benchmarks**. The debug
helper basename from the retained evidence is `lrs-vm-debug`.

## Existing V11 positive/boundary capture

Command (full command in [REPRO.md](REPRO.md)):

```sh
LRS_CHECKPOINT_EVIDENCE_ROOT=/tmp/hyperref-suffix-observation-2026-11-15/v11test \
SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 \
  <helper> --exact checkpoint::tests::loaded_two_output_hyperref_first_and_second_pass_resume \
  --ignored --nocapture --test-threads=1
```

Result: **1 passed / 0 failed** in 20.23 s. This is the unchanged reviewed V11
test on the reviewed fixture (no `\everyjob` line). It exercised native pass 1,
V11 capture, full-load and prepared fresh resumes, genuine pass 2, and byte
equality. Raw output is [observations/v11-positive.out](observations/v11-positive.out)
and the test's own summary is
[observations/v11-positive-RESULTS.txt](observations/v11-positive-RESULTS.txt).

Key actual values:

- pass 1: aux 462 B `1f22ecfb...`, out 251 B `467ae792...`, PDF 49,368 B
  `638262cd...`; PDF semantics one page, four named destinations, no outline.
- pass 2: aux 632 B `d2c552f9...`, out 367 B `9868297c...`, PDF 49,299 B
  `21ce89fd...` (all exactly the supplied reviewed values); PDF semantics one
  page, two-entry nested outline, five named destinations, two named links.
- captured pass-2 prefixes: log `a5c32010...` (path-dependent), aux 138 B
  `c11b9095...`, out 0 B `e3b0c442...`.
- real capsules: `pass1.cap` 10,049,996 B `2842c938...`; `pass2.cap`
  10,056,404 B `069c499f...`. The capsule summary printed
  `slots=13 outlines=2 openaction=Some(PdfObjId(10)) last_link=13 dests=2`.
- The test asserts both pass-2 `OwnedOutput.input.bytes` are exactly the pass-1
  aux/out, and the two owned stream ids/registers are `1/@mainaux` and
  `3/@outlinefile`.

## Predeclared everyjob fixture capture

The V12 fixture is the same V11 fixture plus
`\everyjob={\message{REPLAYED-EVERYJOB}}` before `\begin{document}`. Manual
independent-process captures used the retained helper roles
`capture-two-output-loaded` and `resume-two-output-loaded-fresh` with the same
format and `SOURCE_DATE_EPOCH=1763000000`, `FORCE_SOURCE_DATE=1`.

Capture output ([observations/capture.out](observations/capture.out)):

```text
checkpoint-test: captured 10055770 bytes at mode=1 input_levels=2 files=32
active_file=0 file_next=14 input_index=1 start=64 loc=65 limit=65
token_len=0 backed_up=false input_line=14 input_first=66
buffer_sha256=82e0eee7f2c28ce408b384e75af51b44f13824f597778a57a6f7441970b9044a
page_contents=2 page_head=true page_total=7034190 total_pages=0 clang=0
cond_depth=0 save_depth=0 group_level=1 interaction=3
```

This is the natural returned-main positive outer-vertical boundary before the
first shipout: mode 1, `total_pages=0`, positive page contents/head, empty
current list at the seeded top-level state. The capsule was 10,055,770 B
`9e0857c24547b4c36111035b9eee50c8a6142a1ef1dcfd74836cb199f2707be6`.
Captured new output prefixes were aux 138 B `c11b9095...`, out 0 B
`e3b0c442...`, log 7,842 B `c2b425f8...`.

## Clean edited pass 2 and old V11 refusal

The clean edited pass 2 started from the **same pass-1 aux/out** (`1f22ecfb...`
/ `467ae792...`) as the capture. Actual results
([observations/pass2-edited.out](observations/pass2-edited.out)):

| Artifact | Unedited pass 2 | Edited pass 2 |
|---|---|---|
| log | 8,892 B `3be1c46d975b9b36c7f5ac0585036578ce11111eb37c5a033920a7d23a718b49` | 9,020 B `2386402b1b9aba82097bc505823a923cf3efb4e1fcb52ef1879037d322137f81` |
| PDF | 49,299 B `21ce89fdb17fd4983145441457745624335b0f1b77cb70e9c0b27ab6fa03d810` | 50,513 B `c32b0cdcfdda07f1b84f40f0490904b9a777913d2575ea7b0708eff0a27b4091` |
| aux | 632 B `d2c552f919a029a4fec8f9b2ef3ad6c25bd5f02d9285e256f2c6abd2fac3eba2` | 827 B `8b5c7a98e05e7296bb803c2303b6255d6a7276a2c2c5213a9b080f4eb2b87355` |
| out | 367 B `9868297c37a35cec66951a1f7603f3ae1fca43c4d873f94e0b478c347140f97b` | 517 B `55f80647de27247ef0f39491a68d072f72802e5790d4b3d55f751e3fe814d4ea` |

`REPLAYED-EVERYJOB` count: **0** in both clean runs. `HYPERREF-PREFIX-ONCE`
count: **1**. `This is lrs-vm` startup banner count: **1**.

Then the captured pass-2 prefixes were restored and the source was replaced by
the edited fixture. Ordinary V11 fresh resume refused
([observations/edited-source-refusal.out](observations/edited-source-refusal.out)):

```text
RESUME-TWO-OUTPUT-REJECT: SourceMismatch { detail: "source bytes changed
(captured 597 B / f53c6239572296d815421ee5a2a5f1b87872ea9e4a7bd867d6a95aeffa5083ab,
found 669 B / cd9bf88d6160f9d011ab0d2b2e415c39df7455d40f957cd79ca23100492ea2f8)" }
```

Exit 40. No PDF was created; log/aux/out byte hashes remained exactly the
captured prefixes. This is the old V11 unchanged-source refusal, not a V12 edit
result.

## Semantic deltas (independent parsing)

Using PyMuPDF 1.26.7 on the actual PDFs:

- Unedited pass 2: named destinations `Doc-Start`, `page.1`, `section.1`,
  `section.2`, `subsection.1.1`; `.out` has 3 bookmarks; PDF `/Outlines` tree has
  two entries.
- Edited pass 2: named destinations add `subsection.2.1`; `.out` adds the
  `subsection.2.1` / `Edited destination` bookmark; text adds
  `2.1 Edited destination`; PDF `/Outlines` tree remains the two-entry
  `First section → First subsection`.
- Optional natural pass 3 from the edited pass-2 aux/out (not part of the
  resume comparison): PDF outline becomes `First section → First subsection`,
  `Second section`, `Edited destination`, and `\ref{sec:second}` resolves to 2.
  This shows the `.out` outline delta is real and settles on the next natural
  pass. It is not a V12 proof and not a generalized claim.

## Limits of these observations

- The retained helper exposes V11 only, not a V12 entry point. There is **no**
  fresh-VM V12 edited positive and no claim that such a run has been executed.
  The implementation plan below is source-derived from the reviewed V11/V7/V8
  code.
- The V11 positive run is the unchanged reviewed test; it is not a new
  independent approval.
- No full suite, corpus, reference, format build, benchmark or timing campaign
  was run. Current accounting remains supplied 587/0/66, schema 33; corpus
  scope remains 106 verified + accepted 14505/08149 + font-six-only deferral.
