# Independent DeepSeek pre-review and repair disposition

Independent pre-reviewer: same `opencode-go/deepseek-v4.1-flash`, variant `max`,
separate tool-prepared isolated checkout.  Task ID
`node:delegated-task:command%3Amcp%3A03a740af-ccc9-4fb0-9ade-dd9efc75a978%3Adelegate-task%3A209dab57-a5ea-4336-9dad-cbffc2781b62`.
Report: `/var/tmp/review-v11-hyperref-2026-11-15/REVIEW.md` (HOLD on exact
`3e2848bd`).  The reviewer independently compiled and reproduced the positive
first/second-pass path and all older controls, and confirmed the supplied
primary PDF/aux/out hashes.

## Findings and repairs

### P1 — secondary output stream id was unbound

First repair attempt used a value-partition owner set; the focused recheck
showed it could be rewritten around a changed id.  Final repair (commit
`372702dd`) binds each output to the **exact named write register**:
`@mainaux` for the main aux and `@outlinefile` for the secondary `.out`.
`OwnedOutput` carries the exact `register_name` and `register_value`; capture
requires the live register value to equal the actual open stream id, and
resume recomputes that named meaning from the restored State and requires the
same value.  Rewritten owner data no longer exists.  Real pass-1 and pass-2
id-retarget negatives (including a pass-2 id plus `baseline.open_stream`)
refuse before continuation with unchanged log/aux/out and no PDF.

### P2 — outline count sign/topology

Repair: accepted outline shape requires leaves `count == 0` and parents a
negative closed count whose magnitude equals the direct-child chain length.
The `-1 → +1` mutation now refuses; the real two-entry outline passes.

### P2 — catalog / outline-attr token owner sharing

Repair: an outline `attr` reference equal to the catalog reference refuses.
An end-to-end real `\pdfoutline attr {/C [1 0 0]} ...` fixture captures the
attr token owner and resumes byte-equal to native.

### P2 — TCX/environment closure

Repair: any selected TCX translation profile (including identity `natural.tcx`)
or non-identity xord refuses at capture.  Resume additionally requires no
selected translation profile and identity xord in both the captured host and
the fresh VM, before any effect; a resume with `natural.tcx` and a crafted
non-identity-xord capsule both refuse.  A raw V11 TCX-refusal run and resume
TCX case are in the final evidence.  `SOURCE_DATE_EPOCH` mismatch has a
capsule negative.

### P2 — shell object-stream configuration / missing negatives

Repair: runtime object-stream level and stream compression must equal the
frozen document snapshot and the restored eqtb parameters.  Added negatives
for level 2→3, output position, output-spelling alias, created-new reversal,
State-owned PDF token roots (StartLink action), outside-page PDF node,
container-vs-pending-writer role collision, and real secondary stream
retargets.  Written object-stream members must have an accepted role.

### Evidence / process

- Final frozen source head: `372702dd` (source/test commits `3e2848bd`,
  `ac5c9700`, `9c695656`, `02a9855a`, `bf229db1`, `98277e5e`, `75b958e0`,
  `372702dd`).  Final evidence was regenerated from this head; docs are the
  only later tail (`0186c041`).
- Final helper hash and format hash are in `raw/provenance.txt`.
- Console files now retain stderr/`--nocapture` detail.
- `primary/` retains all compared log/PDF/aux/out bytes for native and both
  fresh-restart variants.  Capsule bytes are deliberately not retained; the
  limitation is stated in `raw/capsule-hashes.txt`, and capsule owner counts
  are recorded in `primary/RESULTS.txt`.
- The stale nine-slot/one-outline discovery boundary was relabeled historical;
  the final capsule is 13 slots, two outlines, openaction 10, last_link 13.

## Focused recheck

The authorized focused DeepSeek recheck ran against `80335e3e` (source
`bf229db1`) and returned HOLD on the first value-partition binding, while
independently closing count, attr, shell-level, SDE, position/alias/reverse/
State-token/outside-page/container, retry/rollback, old controls and the full
suite.  Report: `/var/tmp/recheck-v11-hyperref-2026-11-15/RECHECK.md`, copied
as `independent-recheck.md`.  The final exact-register repair and resume-TCX
closure are source commit `372702dd`, self-verified by the expanded frozen
evidence; no second pre-review child was launched.  Final Sol HIGH approval
remains with the root; this is not approval.
