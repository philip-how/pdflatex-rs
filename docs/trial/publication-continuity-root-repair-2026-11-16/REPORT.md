# Root repair after coherent publication-continuity pre-review

Private/default-off candidate only; UNMERGED, final Sol HIGH pending.
Accepted trial remains37581f62/705/0/66/schema33 until final GO.
Held source5c230b59/docs084dcce9 is preserved unchanged on owner branch and
in Git. Root repair source **2b4cfd3f9f262907c00a45f4be6627ae5a9e05c7** is
on t3/continuity-root-repair, prepared by a merge preserving all feature history.

The full independent DeepSeek pre-review and its actual logs are retained in
pre-review/. It independently passed144 focused/affected tests, the real02010
control and no-reset candidate/oracle proof, but held one pre-write coverage
contract defect. The finding was static, not an independently executed
outside-output reproduction. No extra repair agent was launched.

## Findings closed or scoped

- F1: plan_own_writes now checks the verified world's publication coverage
  before any durable write. Canonical id and entry spelling must resolve to
  the same captured-root entry, no parent escapes; all parents through the
  captured root must be real non-symlink directories, nested parents must be
  captured directories. It refuses uncovered absolute outputs and parent
  aliases before even the log is published. Pure receipt application and
  semantic admission/guard checks are unchanged. No root/path waiver added.
- Actual-commit regression covers absent outside target, existing outside
  target and a symlinked output parent; every case requires ContinuityRefused,
  preserves existing log/PDF/outside bytes or absence, and preserves owner
  head/request epoch. Tests use the real continuity commit entry.
- F2: contract now states that a second document/job in an enabled Session
  is ScopeChanged and requires a fresh Session. No silent downgrade or
  retirement is promised; disabled ordinary Session behavior is unchanged.
- F3: source-reader comment and contract now clarify that an inode change
  alone can be permitted while captured parent-directory metadata still
  refuses an atomic save in a subdirectory. This is an explicit conservative
  compatibility limit, not a metadata waiver or generalized editor promise.
- F4: the two main-source alias/hardlink tests now require exact
  ContinuityRefused. Both passed; readiness fallback is no longer accepted.

Positive scope stays the same: nofiles + stable external input + changing
owned prefix-opened side output, one immutableC/original/two edited exact
publications without production resets. Normal-aux Stat mtime refusal and
freshC2 remain; real02010 is unchangedP0 exact plus oldC refusal/recovery,
not repeated-real-document success. No speed/editor/publicAPI claim.

## Reproduction and execution provenance

Root focused continuity run passed32/32,41.71s, after functional repair and
before a formatting-only helper layout delta. Final full native run uses
exact committed source2b4cfd3f and repeats all32 within its units, with:

```sh
PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH \
CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target \
CARGO_INCREMENTAL=0 TMPDIR=/var/tmp TZ=UTC \
SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 LRS_SNAPSHOT_PROOF=1 \
cargo test -j1 -p lrs-vm -p lrs-kpse
```

Actual logs/pins/list are retained in this packet once the run completes;
final accounting is recorded below after reconciling every result section.
No format rebuild/corpus/reference/timing campaign. Canonical build target
only, serial job, no cleanup; headroom stayed above1.5GiB. All prior helpers/
source/history/proofs/format preserved.

## Final exact-source results

Full native exited0: **737 passed / 0 failed / 66 ignored**,25 result
sections, at source2b4cfd3f with LRS_SNAPSHOT_PROOF=1. This is accepted705
plus32 new continuity tests. Unit inventory443 names,402 active+41ignored;
all32 continuity tests are active and passed. Genuine plain/hyperref/02010
snapshot and edit tests, real02010 continuity control, trace_logs and format
reload equivalence are present and passed. No failure markers.

Final frozen helper:
`/var/tmp/lrs-continuity-root-repair-2026-11-16/helpers/lrs_vm-libtest-continuity-final`
105132240B, SHA256
`cd353351ec0256bec04b0625fd2d4267cf83e0337ccae87586b87050140bf61d`.
Actual --list has443 names including32 continuity names. Helper was copied
from the final full-suite unit executable after unit completion. No binary
is committed. Source/docs tail will be verified before final review.

All independent pre-review findings addressed by the owner/root actions
above; this is not a self-GO. One coherent final SolHIGH review remains.
