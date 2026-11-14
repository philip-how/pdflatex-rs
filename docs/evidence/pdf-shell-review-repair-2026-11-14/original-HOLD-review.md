# HOLD — ordinary serialization and continuation review of V10

Candidate: **c6f24c85b54cf8b80f50978bc61078f2437ebe68**, base **75ec3df6**, implementation/test commit **1e7924e6**. The only later commit is the docs/evidence tail. Verdict applies solely to the private unchanged-source, pre-first-shipout, one-created-new-main-aux PDF-shell checkpoint. It is not a corpus, performance, hyperref, public API, second-pass, suffix-edit, or filesystem/PDF transaction verdict.

**HOLD: two independently reproduced semantic validation failures permit publication and output from unsupported saved data.** The principal unchanged-source fresh-process proof succeeds. The successful fixture and supplied 23 semantic negatives do not cover the failures below.

## Blocking findings

### F1 — P1: validate CsIds in the restored pending PDF token lists, not only the separate catalog table

Location: `source/crates/lrs-vm/src/checkpoint/loaded_pdf.rs:803`, and the StartLink/Annot branches at lines 324–381. `check_token_table` validates only `capsule.pdf_tokens`, which owns the catalog. Pending StartLink action/attribute lists, Annot data, destination names, and raw-object definitions use the separate `FormatState.token_lists`. `FormatState::restore` resolves their TokenRefs but does not establish that their CsIds have names in the restored eqtb. The new PDF whatsit validation discards the action/attribute fields with `..`.

Independent reproduction, without any engine source changes: capture the genuine 539-byte fixture in a separate OS process; in its saved State token table, change the `S` in the pending link's `/Subtype` to `Token::cs(CsId(10_000_000))`; recompute the outer frame SHA-256. The shell and its digest are unchanged because the pending-node token table is in State, not the shell. This is well-formed bincode with a resolvable TokenRef but an invalid interpreter CsId, exactly the semantic association that must be refused.

Fresh prepared-format resume returns success (exit 0, `RESUME-LOADED-PDF-FRESH-OK`), appends log/aux, and produces 18,675 bytes instead of the native 18,662. MuPDF reads the annotation key as `/\\IMPOSSIBLE.ubtype` rather than `/Subtype`; it finds **no link**. The native and unmodified resumed PDF both have the valid URI Link. Thus this is observable structure loss, not merely a checksum or hypothetical malformed-input concern.

Evidence: `token-negative.py`; `evidence/token-negative-console.txt`; `evidence/token-negative/{original.cap,saved.cap,captured.log,captured.aux,article.log,article.aux,article.pdf,resume-pdf-loaded-fresh.console}`; `evidence/pdf-inspection.json`. Bad PDF SHA-256: `58acfbd489d127d624865cd7083a6459be2bab0f4abe090bf6ba7fa7f90f9439`.

Required correction: validate restored PDF-owned token lists and every referenced CsId against the restored interpreter before acquiring append handles. Cover pending node action/attribute/data/name and accepted raw-definition owners, including non-page roots. Add a framed semantic negative requiring refusal with unchanged prefixes and no PDF. The supplied `unknown-cs` case only changes catalog tokens and misses this route.

### F2 — P1: reserve the active object-stream container against pending annotation/link ownership

Location: `source/crates/lrs-vm/src/checkpoint/loaded_pdf.rs:342–379`, jointly with `source/crates/lrs-vm/src/pdf/object.rs:597–612`.

The active container is an Other slot with no body and `used=false`. Those are also the only properties the pending StartLink/Annot target checks demand. Consequently a pending link may name the active container itself. Each local validator passes, but the roles conflict when continuation writes the link into the object stream.

Independent reproduction: capture the unchanged fixture in another new directory; change the pending StartLink object from 3 to **2**, the captured active container; change shell `last_link` to 2 so it agrees with that node; recompute the canonical shell digest and outer frame hash. The script independently reconstructs the digest and asserts it matches the original before mutating it. It changes no object membership, body, source/history/resource identity, or output prefix.

Fresh prepared-format resume again returns success and appends both prefixes. It writes an 18,661-byte PDF. MuPDF cannot read its catalog (`bad xref`), reports zero pages and resolves objects 1–3 as null. This is a missing cross-owner invariant: preventing an existing member from being its own container is insufficient when a *pending* writer can later claim the container.

Evidence: `container-negative.py`; `evidence/container-negative-2-console.txt`; `evidence/container-negative-2/{original.cap,saved.cap,captured.log,captured.aux,article.log,article.aux,article.pdf,pdf-inspection.json}`; `inspect-container.py`. Bad PDF SHA-256: `1702ce07e18a839f4ee7126af301312caab1ab975bde6ee661b112e49860357f`.

Required correction: reject active-container ownership by pending StartLink/Annot targets and validate incompatible pending-writer roles jointly with the object-runtime table. Add semantic negatives for both node kinds with correctly refreshed digests and unchanged-output assertions. No fix was made here.

## Additional refusal-coverage finding

**F3 — P2, scope enforcement:** `check_page_pdf_whatsits` starts only at `state.page_head` (line 282). Stored box registers survive State restoration and can be inserted later. A legal neighboring fixture that saves `\hbox{\pdfliteral{q Q}boxed}` in box 0 before capture and emits `\box0` afterward is accepted and resumes byte-exactly, although Literal is explicitly outside this profile's accepted whatsit variants. Its script and full outputs are under `neighbors.py` and `evidence/neighbors/boxed-unsupported-literal/`.

This execution does **not** demonstrate geometry loss or corrupt output; it demonstrates that the advertised explicit refusal applies only to one root. Validate all reachable pending PDF nodes (including box registers and other retained node owners), or explicitly refuse those roots. Page-only scanning also leaves their reference/token/geometry checks outside the validation boundary. Treat this separately from the two proven corrupt-output cases.

## Independent execution and successful controls

First actual UTC was **2026-11-14 22:10:54 UTC**, before reading manager notes; PLAN followed. The supplied tool-prepared worktree was clean at 79194f51, not the candidate. To avoid changing its checkout, I inspected an exact `git archive` of c6f24c85 in `/var/tmp/review-v10-c6f24c85/source`. This is an isolated source snapshot, not an independently switched git checkout. Git confirmed no crates/scripts/Cargo/vendor delta from 1e7924e6 to the candidate. No source edits, fixes, merges, commits, pushes, PRs, other agents, or retained-artifact overwrites/deletions occurred.

I reused the retained helper **without independent compilation**:

- `/var/tmp/v10-pdf-shell-target/debug/deps/lrs_vm-a7deaa6d1f4f3644`, SHA-256 `bbf0fb2730c7e3aa560902807a7ff6d6bf28b3945fb31d183ac20492f6e181c2`.
- Genuine schema-33 format `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

Both hashes were independently verified. All runs used new evidence directories, TinyTeX on PATH, the fixed test date, and **RUST_MIN_STACK unset**; no extra stack setting was introduced. The historical commands.sh was read, not executed.

Own executions using that helper:

- V10 independent-process positive test: **1 passed**. Native baseline, capture OS exit with no PDF, fresh full-load resume, fresh prepared-format resume, and old V6 refusal. Complete actual final log/PDF/aux bytes were independently reread and compared equal. The final resumed PDF is retained here, closing the supplied archive's missing-PDF limitation.
- V10 negative/retry test: **1 passed**, exercising the supplied 23 saved-data mutations, live geometry refusal, same-VM append-acquisition failure/retry, and late unrecorded resource lookup rollback with unrelated keep.txt preserved.
- New PDF-shell unit tests: **2 passed**.
- Older V6 independent-process article control: **1 passed**. Older V9 open-paragraph second-pass/edit control: **1 passed**. These are controls, not expansion of V10's scope.
- Own neighboring fixtures: multiple links, deferred/raw immediate objects, numeric destination, stored boxed link, and zero compression each captured/restored with complete log/PDF/aux equality. Object compression disabled, live info metadata, and live color state were refused. A catalog without OpenAction did not initialize the required shell and was refused. Two exploratory fixtures (cross-paragraph open link and attempted expandable pageref) failed native compilation and supply **no** legal-input acceptance evidence.
- An additional everyjob fixture set `\everyjob` before capture; native and resumed outputs matched exactly and its sentinel occurred zero times. The original prefix marker and startup banner each occurred once in the main positive test.

Positive retained PDF: `evidence/loaded-pdf-shell/capture/article.pdf`, **18,662 bytes**, SHA-256 `91eb41adf2cb4c4870ea9db89c0e4e3b69a7d91624293bfbb4674cf41101b8da`. Independent PyMuPDF inspection confirms one page, catalog `/OpenAction 1 0 R`, a real `/S /URI` dictionary with the fixture URI, annotation 3 `/Subtype /Link` with the same URI action, and extracted `SAVED-MACRO` / `4242`. The supplied test additionally parses the object stream with lopdf. Path-dependent log/capsule hashes differ from the historical archive as expected; equality is compared within matched runs.

## Source assessment and supplied evidence

Reviewed the meaningful seven-file delta: checkpoint module/test-hook registration; loaded validator decomposition; complete loaded_pdf capture/restore/publication flow; new helper/tests; read-only TokenTable accessors; PdfDocument shell methods; ObjectStore runtime table capture/validation/application. Ordinary writer changes outside the added methods are formatting. No format DTO/schema-33 serialization change was introduced by this delta.

The shared old validator extraction preserves the previous check set and call order. V10 keeps exact source, file-history, format, environment, positive/negative dependency lookup, raw receipt, log and one-created-new-aux ownership checks. Serialized image-table/counter preflight runs before generic State restoration can reopen paths. It checks the actual restored State, restores object runtime locally, constructs document/catalog/image owners locally, then acquires append handles before publication. The exercised append failure leaves preparation, State, handlers, guard and streams untouched and supports same-VM retry. The existing rollback path restores prefixes and preserves the unrelated file in the exercised late-lookup case.

Object validation covers slot counts, allowed kinds/identifiers, raw/form counters, definition flags, written-body consistency, active member uniqueness/order/index/debug associations, absent completed streams/write log/destination names, and openaction/last-link references. Document pages/fonts and omitted metadata/scalar/color/graphics/font/VF/image/import/traversal owners are guarded. These substantial checks do not resolve F1/F2; frame and digest correctness cannot substitute for the missing semantic associations.

Read the candidate REPORT, MANIFEST, positive/negative RESULTS and raw positive/negative/unit/old-control/suite logs, plus the prior runtime research report and its invalid-OpenAction qualification. Independently verified all **28** candidate manifest entries. Parsed the supplied full suite's **24 sections: 576 passed / 0 failed / 62 ignored**; this was supplied evidence, **not my own suite execution**. No full suite, 108-corpus, reference engine, format rebuild, or performance campaign was rerun.

Documentation correction: the new 539-byte `dc0d687f...` fixture does not differ from the historical 432-byte generic fixture only in OpenAction syntax. It also introduces saved macro/register definitions and their rendered text, plus the prefix typeout instrumentation. The corrected dictionary is valid; the historical fixture remains only a raw runtime-ownership/State-only-red demonstration. This minor prose error is independent of the blocking findings.

## Handoff

HOLD exact c6f24c85. Repair F1/F2 and close the declared refusal coverage in F3, then obtain a focused re-review with correctly framed semantic negatives and the existing positive/rollback controls. The private single-fixture fresh restart itself is independently reproduced; no broader support follows. Corpus accounting remains **106 verified passes plus the accepted 14505 compatibility and 08149 verification limitations**; font-six deferral is unchanged.

All own scripts, capsules, complete resumed outputs and consoles remain under `/var/tmp/review-v10-c6f24c85/`. Early exploratory script failures (python alias absent, JSON Rect encoding, and the first container parser's field-size assertion) are retained; corrected scripts/results are explicitly named above. They did not modify candidate source or retained artifacts.
