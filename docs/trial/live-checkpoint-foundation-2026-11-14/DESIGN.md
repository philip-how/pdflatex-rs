# Live checkpoint foundation (PLAN milestone 5, first slice)

Status: **crate-private experimental prototype; no CLI flag, no TeX primitive,
no `.lfmt` schema change, no general incremental-edit support.**

Base `f1470c4`, current engine `85b210d`, schema 33. The research spike
(`c02b111`) is referenced for its measurements only; its guard is not used
verbatim and its same-Vm roundtrip is not the acceptance proof.

## V1 profile: `inittex-stable-vmode-prefirstshipout`

A checkpoint may be captured only when **all** of these hold. They are
recomputed from live state; a test-only trigger only selects the call site.

- INITEX (`vm.ini`, `format_ident == " (INITEX)"`), e-TeX enabled, batch
  interaction. No loaded format.
- Positive outer vertical mode (`mode == VMODE`), empty `nest`, current
  contribution list empty (`cur_list.head/tail == None`). The page builder may
  hold an unshipped page (`page_contents` empty or `BOX_THERE`).
- **No live groups:** `eqtb.save_stack` empty, `cur_level == ONE`,
  `cur_group == BOTTOM_LEVEL`, `cur_boundary == 0`. This explicitly checks the
  gap the spike left open; ordinary LaTeX (which opens document groups and aux
  streams before first shipout) is therefore **rejected**, not claimed.
- No conditionals: `cond.depth() == 0`, `NORMAL_LIMIT`, per-file group/if
  bookkeeping at its top-level zero boundary.
- Exact input profile: terminal + exactly one `File` level; one `FileData`;
  top level not a token list, no backed-up token, no pseudo file, no `\read`
  stream, no forced EOF, positions in buffer range.
- No alignment/box-spec context, no scanner state, no `\afterassignment`, no
  primitives payload/reswitch/cancel boundary, no discretionaries, eqno,
  scan-toks, leaders, name/csname scan.
- No output routine active, no inserts/marks, `clang == 0`, `delim_ptr` absent.
- No PDF document, empty object runtime, no shipped page (`total_pages == 0`),
  no images/imports, no PDF form traversal.
- Every uncaptured Vm/PDF runtime store must be at its post-`Vm::new` default:
  font codes/expansion/attributes/VF cache/color/graphics/regex/marks/metadata,
  image config, transparent groups, last-annot/link, savepos, counters. These
  are asserted, not serialized.
- Host `open_out`/`open_in` empty; shell policy recorded (this engine executes
  no shell command); output directory is the process cwd and must match on
  resume.

Rejections are typed and happen before any capsule/output write. Capture
success ends that VM session at the boundary (the test hook exits the OS
process); a rejected capture leaves the VM usable and all outputs untouched.

## Capsule

Distinct bincode envelope (`LRSCKPT1`, envelope version 1, engine id, profile
id/version). It contains:

- `FormatState` (existing schema-33 DTO) for structural state, token/node/font
  identity, buffered source + cursors, eqtb/save stack (empty), page builder.
- source canonical path, full SHA-256 and length; full source equality is
  required, edits after capture are unsupported.
- committed log path, byte length and exact prefix bytes; log prefix is a
  transaction record, not replayed terminal output.
- Host printing/TCX/clock configuration needed for deterministic continuation
  (year/month/day/time, max print line, TCX display/maps, SOURCE_DATE_EPOCH
  presence/value and FORCE_SOURCE_DATE).
- a dependency allowlist: the source, each loaded font's TFM, `pdftex.map`
  (if resolvable) and the Type1/encoding files its entries reference for the
  loaded fonts. Path + SHA-256 are validated on resume; a changed/missing
  dependency rejects rather than being assumed unchanged.

Loaded font metrics stay in `State`; deferred map/PFB dependencies are the
explicit allowlist above. No OS handle or function pointer is serialized.

## Resume

`checkpoint::resume_and_finish` validates envelope, source, dependencies,
environment, output-directory binding, log identity and absence of pre-existing
PDF/aux before touching outputs. Then it restores `State` without
`load_format` scrub, reapplies Host configuration, opens the log in append
mode at the committed prefix, and runs a dedicated `main_control_resume` loop
that skips the `everyjob` injection, followed by the normal
`final_cleanup`/`close_files_and_terminate`. Startup banner, first input line
and executed tokens are not replayed; only the logged prefix is reconstructed
on disk. Ordinary compile/`load_format` behavior is unchanged.

## Evidence

Separate OS processes (test-binary helper): uninterrupted, capture, fresh-Vm
resume. The source typesets before capture, defines a macro/register used
after capture, opens/writes aux only after capture, and ships PDF. Final
log/PDF/aux bytes must match. Negative controls cover changed source, wrong
engine/profile/version, corrupted capsule, live group, conditional, macro
input level, open stream, non-default font runtime, and a shipped page. The
spike's post-shipout loss is retained as a rejected checkpoint. No speed
claim and no incremental-edit claim.
