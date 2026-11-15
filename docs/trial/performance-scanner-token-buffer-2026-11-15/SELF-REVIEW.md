# Self-review checklist (implementation sub-agent)

Launch: actual UTC `2026-11-15T05:49:31Z` (Sunday).  `docs/trial/MANAGER-NOTES.md`
and `docs/trial/PLAN.md` were read first.  Pause task
`75b3d8e5-e3ff-45ee-bf56-ee5278c612be` was re-verified enabled, bound to
manager `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next run
`2026-11-16T00:55:00Z`, before any paid work.  This is an implementation
sub-agent result, **not** a self-GO, merge, PR or independent review.

| # | Check | Result |
|---|---|---|
| 1 | One narrow production hunk, `scan.rs::scan_toks` only | yes; 14 insertions / 18 deletions |
| 2 | All return paths audited (6 exits), outer head restored every time; finished buffer moved out only at exit | `SOURCE-CONTRACT.md`; code review + unit tests |
| 3 | `runaway` still shows innermost scan text, including nested/outer/EOF errors | new trace EOF `Runaway definition?` exact; existing runaway/outer traces pass |
| 4 | Nested scans own independent lists and cannot clobber the outer buffer | unit `scan_toks_nested_scans_keep_their_own_list`; new trace nested `\pdfescapestring`/`\pdfstrcmp` exact |
| 5 | Token order, `END_MATCH`, brace/hash/parameter markers, protected/expanded/no-expand/`\the` paths unchanged | source contract table; new trace; focused `vm-diff` set |
| 6 | `scanner_status`, warning index, error recovery unchanged | only entry/normal-exit writes remain; missing-brace/runaway/EOF traces |
| 7 | Checkpoint boundary meaning (`scan_toks_head` non-empty) and format snapshot unchanged | same field type/writers/readers; full suite incl. format reload and checkpoint unit tests; no format rebuild |
| 8 | No `TokenList`, input/IO, representation, schema, global cache, unsafe or dependency change | `git show 72b3d12b`; only two test files + PASSING + scan.rs |
| 9 | Counter ceiling from exact site, untimed, with definitions retained | `evidence/instrumentation/` includes both diffs and both module copies; `evidence/counters/` |
| 10 | Candidate counters show no copy shifted elsewhere (one buffer only) | 7,698,416 shadow pushes removed exactly; total 17,065,541 → 9,367,125 |
| 11 | Paired timing: fresh process, CPU 3, warm cache, n=7, alternating order, 2 warmups, 0 discarded | `evidence/raw/raw-paired.json`; primary and replication |
| 12 | Key real rows replicated once | 14493 0.964, 02010 0.971 (replication paired) |
| 13 | Controls reported honestly; no universal claim | startup/`\csname`/`\ifx` +0.3–1.1 % slower; long neutral; stated in REPORT |
| 14 | No old medians spliced, no clock-tail hiding | primary/replication raw ratios all listed; outlier pairs retained |
| 15 | Representative PDFs byte-equal baseline/retained; strict oracle gate all pages/text/fonts/CMap | `evidence/verification-scanner-buffer.json`; 55/55 long, 10/10, 27/27 real |
| 16 | Full aux suffix union and status probe exact | verification JSON; 11 suffixes, 11 `STATUS-` markers |
| 17 | One full native suite at stable final source | 581 passed / 0 failed / 66 ignored, 24 binaries |
| 18 | Final ordinary release rebuilt byte-identically from committed source | SHA-256 `52ba33e1…`; log `logs-build-final2.log` |
| 19 | Fresh `git archive` manifest verification, self-excluding | 29 entries, `sha256sum -c` OK |
| 20 | Branch pushed, remote equals local, clean tree | `c25a3cba`, `origin/t3/scanner-token-buffer` same |
| 21 | No Fable/other-model call, no child review, no PR, no main/master change | yes |
| 22 | Storage: target reused serially, inactive old target released after no-writer check, free space ≥ 1.4 GiB | `REPORT.md` storage section |
| 23 | Corpus/waiver/schema state untouched | 106 + accepted 14505 FAIL / 08149 NOVERDICT; font-six-only deferral; schema 33 |

Decision: keep the change for the manager's gate because the two real documents
improve consistently in primary and replication (2.7–4.0 % wall) with byte-equal
outputs; the small control regression is disclosed and is not claimed away.
This checklist deliberately does **not** claim independent review or GO.
