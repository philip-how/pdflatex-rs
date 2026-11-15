# Independent DeepSeek pre-review and repair disposition

Independent pre-reviewer: same `opencode-go/deepseek-v4.1-flash`, variant `max`,
separate tool-prepared isolated checkout.  Task ID
`node:delegated-task:command%3Amcp%3A03a740af-ccc9-4fb0-9ade-dd9efc75a978%3Adelegate-task%3A209dab57-a5ea-4336-9dad-cbffc2781b62`.
Report: `/var/tmp/review-v11-hyperref-2026-11-15/REVIEW.md` (HOLD on exact
`3e2848bd`).  The reviewer independently compiled and reproduced the positive
first/second-pass path and all older controls, and confirmed the supplied
primary PDF/aux/out hashes.

## Findings and repairs

### P1 — secondary output stream id was unbound (two repair stages)

The first repair attempt used a value-partition owner set; the focused recheck
showed it could be rewritten around a changed id.  The next repair (`372702dd`)
stored the exact `register_name`/`register_value`, but the recheck found that
resume still looked up the **capsule-supplied** name without requiring the
canonical role identity.  A caller could set the secondary `register_name` to
`or`, `register_value` to `4`, `id` to `4` (and, on pass 2,
`baseline.open_stream` to `4`), selecting an unrelated primitive numeric
meaning while the actual `\@outlinefile` remained `3`; the old code accepted
the resume and silently left `.out` at 0 B.

Final repair `3a3f4ab7` closes that path:

- `loaded_two_output.rs` requires the role-specific canonical name `@mainaux`
  or `@outlinefile` before the restored-eqtb lookup; a mismatch is the intended
  `restored write register` refusal;
- `eqtb.rs::named_numeric_register_value` accepts only
  `CHAR_GIVEN`+`Payload::Char`, matching LaTeX `\newwrite`, and rejects
  incidental primitive `Int`/count `IntReg` meanings;
- tests add a pass-1 name+value+id retarget and a pass-2 name+value+id plus
  `baseline.open_stream` retarget.

Runtime verification at exact `3a3f4ab7`: with old production restored plus
the new tests, the pass-1 renamed case was accepted (exit 0, PDF/aux
native-equal, `.out` 0 B versus native 251 B); with the repaired source both
new cases refuse with unchanged log/aux/out and no PDF.  See
`canonical-role-repair-2026-11-15/REPORT.md`.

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

- Exact final source head for this verification:
  `3a3f4ab713f0077d2d62e42ba1bc6f1808826b9b` (parent `d80265c7`; earlier
  tested heads include `3e2848bd`, `ac5c9700`, `9c695656`, `02a9855a`,
  `bf229db1`, `98277e5e`, `75b958e0`, `372702dd`).  Source/test commits
  through `3a3f4ab7`; docs-only tails follow.  The canonical-role repair
  verification is in the new `canonical-role-repair-2026-11-15/` subdirectory.
- Exact-source helper and format hashes are in
  `canonical-role-repair-2026-11-15/raw/provenance.txt`.  The historical
  `raw/provenance.txt` describes the earlier `d80265c7` run
  (`30b17d58…` helper) and is preserved for that run only.
- Console files retain stderr/`--nocapture` detail.
- Exact-source `primary/` retains all compared log/PDF/aux/out bytes for native
  and both fresh-restart variants, plus the genuine pass-1/pass-2 capsules.
  The two new mutated capsules are retained under `negatives/`.  Historical
  `primary/` remains the earlier capsule-name-count-only record.
- The stale nine-slot/one-outline discovery boundary was relabeled historical;
  the final capsule is 13 slots, two outlines, openaction 10, last_link 13.
- The earlier `41`-mutation inventory is historical; the exact-source negative
  process test produced 46 `TWO-OUTPUT-REFUSAL-OK` lines (4 first-pass + 42
  labelled second-pass/legal-neighbour checks), including the two new
  canonical-name retarget cases.

## Focused recheck

The authorized focused DeepSeek recheck ran against `80335e3e` (source
`bf229db1`) and returned HOLD on the first value-partition binding, while
independently closing count, attr, shell-level, SDE, position/alias/reverse/
State-token/outside-page/container, retry/rollback, old controls and the full
suite.  Report: `/var/tmp/recheck-v11-hyperref-2026-11-15/RECHECK.md`, copied
as `independent-recheck.md`.  A later repair (`372702dd`) still allowed the
capsule-supplied-name lookup; the manager repaired that remaining finding
directly at `3a3f4ab7` and this verification sub-agent independently ran the
behavioural RED, focused GREEN, controls, PDF parse and one full suite at that
exact source.  It is self-verified evidence, not an independent approval and
not a second pre-review child.  Final Sol HIGH approval remains with the root.
