# Pre-review findings and fixes

Independent pre-review: one DeepSeek child (`opencode-go/deepseek-v4.1-flash`,
variant max) in an isolated tool-prepared checkout, reviewing commit
`2703e6e58c2882b8f7dae0b62536737e65bf3cac`; no source edits/commits by the
child. Full report: [PRE-REVIEW.md](PRE-REVIEW.md).

Final source after fixes: `bf1831eb9f37b148c7b49f098113365fae458de9`.
The final commit was **not** independently pre-reviewed; the implementing agent
verified the fixes with the V12 positive/negative tests and the final suite.

| Finding | Fix in final source | Verification |
|---|---|---|
| **BLOCKER**: prefix A could be paired with genuine inner B when the outer original identity was also rewritten; normalized lines matched while raw source/prefix differed (CRLF hybrid accepted). | V12 now admits only canonical LF sources and reconstructs the full original source from the nested V11 translated lines; `original_source.len/sha` must equal that reconstruction, and `original_prefix` must be its exact byte prefix. A CRLF V12 capture is refused. A genuine V11 CRLF capsule is refused even when the outer `original_source` is rewritten to it. | `loaded_two_output_edit_negatives_are_fail_closed`: `V12-NEGATIVE-B7-crlf-capture-refused-OK` and `V12-NEGATIVE-B7-normalized-equal-raw-different-OK` (`canonical LF reconstruction`). |
| **MEDIUM**: a source rewrite between V12's precheck and V11's capture could produce a typed refusal after V11 consumed `State`. | The nested V11 `source`/main-history row is rebound to the same prechecked read and live `FileData` lines after V11 capture. Normal V12 admission refusals all happen before consumption. Remaining post-capture failures are internal serialization/storage errors, documented as not admission refusals. | Code inspection; rejected-capture continuation test still proves a normal refusal leaves the VM usable and byte-identical. |
| **MEDIUM**: B24 late-lookup rollback did not grow both owned prefixes before the lookup, so truncation was not distinguishable from "nothing written". | Late suffix now performs `\immediate\write\@mainaux{...}` and `\immediate\write\@outlinefile{...}` before `\input{lookup-late.tex}`. Rollback asserts both captured prefixes and the log are restored, the attempt output is removed, the unrelated file is kept, and no PDF exists. | `V12-NEGATIVE-B19-B24-late-lookup-rollback-OK`. |
| **LOW**: field-diff reverted whole `source`/`file_history`/`state.files`, which could hide path/non-main changes. | Revert only `source.len/sha256`, `file_history[0].len/sha256/lines_sha256`, and `state.files[0].lines`; assert re-encoded bytes equal the original inner. Added explicit source-path, `file_history[1..]`, and non-main `FileData` equality checks. | Positive test field-diff passes. |
| **LOW**: PDF outline count/absence not pinned; summary hard-coded `outlines=2`. | Edited-pass proof now walks the actual PDF `/Outlines` tree: exactly two entries (`First section`, `First subsection`), and no title containing `Edited destination`. Summary reports `toc_entries=2`. Disclosed limit remains: the new `.out` bookmark is not claimed visible in pass-2 PDF outline. | Positive test PDF semantics assertions pass. |
| **INFO**: boxed decode/stack, no public surface, V11/V7 unchanged. | Confirmed. No public API/CLI/dispatch/schema change. V11/V7 files are byte-identical to the base commit. | `git diff 3445eb59 bf1831eb` limited to the new module, test hook and tests; final suite and older profiles pass. |

## Residual limits disclosed

- V12 accepts only canonical LF main sources; CRLF/trailing-space/final
  partial-line sources are refused at capture.
- Integrity is not authentication. A self-consistent re-frame of both the outer
  and nested identity fields is outside the non-hostile capsule model.
- Post-V11-capture serialization/storage failures are internal terminal errors,
  not normal admission refusals.
- No performance/latency, generalized hyperref, post-shipout, image or
  font-runtime claim.
