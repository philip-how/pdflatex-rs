# Independent final correctness review: private publication continuity

**Verdict: HOLD — one reproduced medium-severity physical-lineage defect (R1).**
The original pre-review F1 coverage defect is repaired and its actual-commit
regressions pass. This HOLD is a new finding from independent execution, not a
restatement of that pre-review. No semantic artifact mismatch was reproduced.
Do not merge/promote this exact candidate until R1 is addressed.

Candidate: `591d7b81828af92406fa7a6d6a76e3f3ce3e7bc7`.
Source: `2b4cfd3f9f262907c00a45f4be6627ae5a9e05c7`.
Crates tree: `872fe6ac5231e3ebcef89142889cc1a5e41e2ddd`.
Accepted comparison base: `37581f6275e60231fcc604b4dde385f79a11d990`.
Reviewer: native Codex / Sol HIGH, independent review sub-agent.
Actual UTC start: 2026-11-16 23:14:57; manager notes read first.
Root repair remains unmerged; accepted trial stays 705/0/66 pending GO.

## R1 — MEDIUM / blocking: replacement captured root is silently accepted

Primary location: `crates/lrs-vm/src/session/io.rs:538–539` in
`rebind_output_preconditions`. Supporting locations:
`continuity.rs:1238–1267` (world construction), `:1322–1323` (root exception in
coverage), `:1378–1418` (current validation), and `:1690–1790` (directory-delta
application); `observation.rs:404–531` supplies child entries but no root inode.

The expected world binds descendant inodes but stores its roots only as paths.
Current validation scans/compares children, not the root directory's identity.
`covers_publication` accepts the root once it is a real non-symlink directory,
without comparing `(dev,ino)` to an established identity. Physical rebinding
then replaces each captured output's `publication_parent` with a fresh **live**
`directory_identity`, rather than an identity justified by the captured world
or a verified own-write receipt. This defeats the old parent precondition.
Receipt production compares that newly adopted root before/after this commit;
it does not prove continuity from the preceding verified head.

### Independent reproduction (real retained executable, no build/source edit)

I used GDB only to stop execution at a deterministic call boundary and perform
filesystem operations in my own disposable scratch tree. No process memory,
return value, assertion, ticket, VM, format or helper was patched. The inferior
was stopped throughout the mutation, so this is not a race experiment.

1. Run the existing `continuity_p2_independent_oracle_p0_p1_p2` test normally
   through original publication P0 and creation of the E1 ordinary oracle.
2. While stopped before E1 admission, rename `run` to `run-old-root`, create a
   new directory at the exact `run` path, and rename every child back into it.
   Keep the old empty directory outside the captured root. This preserves
   every child inode, byte sequence, length and nanosecond mtime; there are no
   output deletions, copies, timestamp rewrites or source changes in the probe.
3. Resume ordinary admission/derivation/execution/commit.
4. **Actual:** the complete test passes, including E1/E2 commits, heads 2/3,
   unchanged C and exact candidate/oracle assertions. Root inode changed
   `11321673 → 11452735`; all five child records compared equal at mutation.
5. Repeat with the stop at `FileLayer::rebind_output_preconditions`, i.e.
   **after successful E1 admission and before rebinding**. Same outcome:
   complete test passes; root inode `11452735 → 11452732`, all children unchanged.

Evidence and executable recipes are adjacent to this report:
`root-replacement.{gdb,log,json}`, `post-admission-root.{gdb,log,json}`,
`root-probe-proof/`, and `post-admission-root-proof/`.
Run either recipe with the pinned helper and its corresponding unique TMPDIR;
the exact commands/environment are recoverable from the script and logs.
These are two deliberately perturbed positive tests: their success demonstrates
that the replacement was accepted. They are not two additional regression
passes establishing correct refusal.

### Expected behavior, impact, repair

A root replacement not attributable to our own publication must refuse before
any subsequent durable write. The feature promises publication parent identity
preconditions, immutable scope and verified own-delta continuity; changing the
physical root between coordinator calls is the root-level analogue of the
already-supported replaced-output-parent negative. This is within that
physical-world contract, not a request for hostile-input or race-free support.

The reproduced consequence is successful publication under an unverified new
root identity and head advancement. Outputs in these probes remained exact;
I do not claim incorrect PDF bytes, arbitrary write escape or a race exploit.
Severity is medium because the private prototype fails closed for other
unsupported parent changes but silently adopts this one.

Capture and retain root `(dev,ino)` identities at initial-world establishment,
include them in the binding/digest, and validate them at admission, rebinding
and before the first write. Preserve/derive `publication_parent` from verified
facts instead of adopting live metadata. Root len/mtime need separate own-delta
handling if tracked; do not add a blanket metadata waiver. Add deterministic
real-commit regressions for replacement before admission and between admission
and instantiation, asserting refusal, unchanged prior artifacts/head, and no
Unknown unless writes actually began. Retain all existing no-reset proofs.

## Whole-feature assessment

I reviewed the entire seven-file feature diff against the accepted base
(+5364/−45), the actual owner/ticket/world, admission, runtime guard,
physical-rebind and commit/Unknown implementations, and the tests. I read the
ROOT-IMPLEMENTATION-PLAN, ROOT-P0-ASSESSMENT, updated CONTRACT, P2 STATUS and
proof/evidence, and the root repair REPORT, complete pre-review, manifest and
final evidence. Earlier staged/design language is qualified by the later root
plan and implemented scope notes.

- Owner/request/head are outside the checkpoint VM. Snapshot continuity data
  is plain captured data. A commit guard temporarily carries the handle in
  the consumed layer only after it is taken out of the VM; the normal
  snapshot/deep-clone path has no owner handle to copy.
- Explicit request registration increments with checked arithmetic before
  minting. Same-byte requests revoke old tickets. Admissions use the latest
  request/current head without advancing either, while C's old capture epoch
  alone does not invalidate C. Scope change refuses and requires a fresh
  Session. Actual main SourceOpen/job/origin/bytes bind the ticket.
- Captured SourceOpen/Read/OpenInput/Stat/Lookup/absence facts remain
  authoritative. Derived world supplies physical/future-read facts; ordinary
  aux Stat mtime changes still invalidate C. No extension/path/mtime/absence
  waiver or aux injection was found. Late lookup/resource checks remain.
- Commit validates the edit epoch, owner/head/request/world/main and all
  planned outputs before its write loop. The F1 repair associates canonical
  id and entry spelling with the same root entry and checks non-symlink
  parents. Exact own-file/directory receipts and checked caps update derived
  data without a wholesale scan adoption. R1 is the exception concerning
  root identity and live parent rebinding.
- Partial writes and failed post-verification become sticky Unknown; there
  is no rollback or crash-atomic promise. Ordinary disabled commits skip
  continuity ownership, scans and receipt work.

## Earlier pre-review repairs

F1: independently passed all three real-commit uncovered-output cases (absent
outside, existing outside, symlink parent), with exact ContinuityRefused and
preserved log/PDF/outside state/head/request. Static ordering also places this
check before the first write. F4: both source-name/hardlink negatives require
exact ContinuityRefused and passed. F2: fresh-Session scope wording now matches
the implementation. F3: subdirectory atomic-save parent metadata refusal is
explicitly conservative; no mtime waiver was added. Those repairs are accepted
within this review; they do not resolve R1.

## Independently executed / verified

Pinned helper, before execution:
`/var/tmp/lrs-continuity-root-repair-2026-11-16/helpers/lrs_vm-libtest-continuity-final`
105132240 B, SHA256
`cd353351ec0256bec04b0625fd2d4267cf83e0337ccae87586b87050140bf61d`.
Actual `--list` contains 443 test names, 32 continuity names.
Retained format SHA256 independently matches
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
Source-to-candidate crates tail is empty and HEAD has the requested crates tree.

All test execution used the retained helper, TinyTeX PATH, unique review TMPDIR,
TZ=UTC, SOURCE_DATE_EPOCH=946684800, FORCE_SOURCE_DATE=1,
LRS_SNAPSHOT_PROOF=1, and `--test-threads=1 --nocapture`:

- `session::continuity_tests::`: **32/32 passed**, 43.70 s (`focused.log`).
  Real02010 control executed without a skip, as did the no-reset proof.
- `session::edit_admission_tests::`: **37/37 passed**, 100.64 s
  (`edit-neighbours.log`), including source/output aliases, late reads and byte
  lookup precedence.
- `session::tests::`: **40/40 passed**, 41.53 s (`ordinary-neighbours.log`),
  including ordinary symlink/hardlink and replaced-parent behavior.
- `session::observation_tests::`: **17/17 passed**, 0.80 s
  (`observation-neighbours.log`).
- **126 unmodified focused regression tests passed; no failures.**
- Two independent deterministic root-replacement probes accepted the mutation,
  as described in R1.
- A third GDB probe changed disk source after E1 admission, before rebinding.
  It correctly hit `EditEpochChanged / MainSourceChangedAfterAdmission` at P1
  commit. The positive harness intentionally failed its success expectation;
  all three prior durable artifact hashes remained unchanged. See
  `stale-disk-source.{gdb,log}` and `stale-disk-before.json`. This is a successful
  negative experiment, not an unmodified-regression failure or an extra pass.

I independently verified the final packet's 9/9 hashes and original P2's 40/40
hashes plus its verifier. The supplied final full-suite log reconciles to
**737/0/66 across 25 result sections**, with trace/reload/genuine proof names
present. That full suite and the helper's build provenance were **not rebuilt
or independently rerun** here. Source/helper association is supplied provenance
plus independently matched pins/tree/tail, not a claim of a fresh build.

## Proof strength and limits

The unmodified no-reset proof is honest: one C, original P0 then two distinct
edits in the same production directory; separate ordinary oracles copied from
each real prepass filesystem, exact artifact-name/byte, terminal, status,
page-count and published-byte comparisons. The production path has no reset,
delete, timestamp repair or prefix replay. Oracle timestamp preservation is
input copying only. Artifact comparison does not normalize contents; evidence
filename sanitization is only a retention step after comparison.

I independently compared retained candidate/oracle artifact files, terminal
bytes and summary fields for each pass. All three output sets are
`main.log/main.pdf/main.side`, exactly equal to their own oracle. Side inode
`11321680` is unchanged over P0/E1/E2 while its edition bytes change 0/1/2.
Independent pdftotext confirmed original/edited/alternate page-two text.
Snapshot fingerprint/capture-id, request and head assertions execute in the
same test. Stable external seed input and absent-at-C prefix-opened side output
exercise real physical rebinding without normal aux Stat exemptions.

Normal-aux refusal/fresh pass/C2 and real02010 unchanged-P0 exact plus old-C
refusal/recovery are separate controls. They do not establish repeated
real-paper positive reuse. Fixed-clock, captured terminal, serial same-Session,
one-job, covered single-link regular output scope remains essential. No public
API, editor, performance, general hostile-input, crash-atomic or race-free
approval is given. No other blocking defect was found in the reviewed scope.

No source/docs edits, build, full-suite/corpus/benchmark/format run, child/model,
PR or push was performed. All reviewer scripts/evidence are under this standalone
review directory; helpers/formats/proofs were preserved. Checkout remains clean.

Review artifact completed actual UTC: 2026-11-16T23:22:50.952356+00:00.
