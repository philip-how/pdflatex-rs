# Failed/development runs — retained honestly

All failures below are research-harness defects or operator invocation
mistakes. No engine source, guard, profile, renderer flag or acceptance
criterion was changed to obtain any green result. Raw dev out trees and
cargo logs are retained under `/var/tmp/lrs-preview-latency-2026-11-18-1056/
dev-runs/` and `commands/`.

| UTC | profile | test | failure | disposition |
|---|---|---|---|---|
| 11:14Z | dev | determinism control | refused pre-existing OUT root (operator had mkdir'd it; the test refuses to reuse existing roots by design) | fresh OUT dir; passed 4.95s |
| 11:19Z | dev | stale control | invocation missing `LRS_PREVIEW_LATENCY_STALE_OUT` (fresh shell) | env re-set; passed 2.99s |
| 11:19–11:20Z | dev | primary row (first attempt) | pre-created OUT root, then, after a fresh OUT, the preview text gate failed: harness `pdftotext` call omitted the stdout `-` argument, so text extraction returned empty and a stray `preview-1.txt` landed beside the preview PDF inside the dev out root (no repo file touched) | added `-` to the pdftotext invocation; rebuilt; passed 18.27s |
| 11:22Z | dev | probe (attempts 1–3) | invocation env missing; then `PROBE-PREDECLARED.txt` written before the probe root directory existed | probe root created first; passed 7.67s |
| 11:13Z | dev | cargo check | 3 compile errors in the new test module: wrong struct field type (`Option<Committed>` vs `CommittedAttempt`), array `dedup`, and use of `edited_owner` after `commit(self)` consumed it | fixed: correct type, `Vec` for dedup, artifacts/terminal captured before commit; check clean 7.5s |

Release executions had no failures: all four tests exited 0 on the frozen
helper (`commands/test-execution.log`).
