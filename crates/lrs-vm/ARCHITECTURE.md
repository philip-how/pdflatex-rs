# lrs-vm architecture

`lrs-vm` is a port of `tex.web`, `etex.ch` and pdfTeX's changes.  Comments cite
the WEB section (`// tex §366`).  Every state field is plain data so the whole
`State` can become a format snapshot; host I/O lives outside it.

## Modules

- `lib.rs` - `State` (serializable interpreter data), `Vm = State + Host`,
  driver, grouping/save-stack entry points.
- `host.rs` - terminal and log buffers, open files, kpathsea lookup, clock.
- `token.rs` - opaque `Token(u32)`; constructors `char`, `cs`, `param`,
  `match_marker`, `end_match`; `kind()` and accessors.  No other module touches
  token bits.  Control-sequence names are bytes everywhere.
- `ids.rs` - shared handles: `CsId`, `TokenList` (Rc-backed), `NodeId`,
  `GlueSpecId`, `FontId`.
- `cmd.rs` - command/catcode, group, mode and history constants (§207-211).
- `eqtb.rs` - interned control-sequence table, typed meanings, typed parameter
  and register families (dense 0..255, sparse to 32767), typed save stack and
  checked `Level`.
- `registry.rs` - `Registry::primitive` / `Registry::frozen`; owner modules
  register only what they implement.
- `input.rs` - buffer, input stack, `get_next`, control-sequence scanning,
  `^^` reduction, `\input`, `back_input`, token-list stack (§300-365).
- `expand.rs` - `expand`, macro parameter matching, `\csname`, `\the`,
  `\string` conversion (§366-399, §466-474).
- `cond.rs` - conditional stack and `\if...` handlers (none registered yet).
- `scan.rs` - `scan_int`, `scan_dimen`, `scan_keyword`, `scan_something_internal`,
  `scan_toks` (§403-474).
- `assign.rs` - prefixed commands, `\def` family, `\let`, codes, registers,
  `\lowercase`/`\uppercase` (§1208-1280).
- `io.rs` - `\message`, `\errmessage`; `\write`/`\openout` stay undefined until
  whatsit nodes exist.
- `fonts.rs` - TFM loading (`read_font_info`), typed `FontInfo` records in
  `State::fonts`, and the font primitives (`\font`, `\fontdimen`, ...).
- `print.rs`, `error.rs` - byte printing, `^^` escaping, diagnostics, context.
- `tracing.rs` - `\show`, `\showthe`, `\showgroups`, assignment/group tracing.
- `dispatch.rs` - `main_control` and the small central command dispatcher.

## Adding a primitive

1. Port the handler from the cited WEB section into its owner module.
2. Add one line to that module's `register(r: &mut Registry)`.  Use
   `r.primitive(name, command, value)` or `r.frozen(...)` for reserved ids.
3. Give `Registry` a typed payload through `Payload::for_command` (macro
   handle, register index, code table, font id, ...).  Never invent an
   untyped index.
4. If it is not implemented, do not register it: `\ifdefined` must be false.
5. Add or extend a trace test; regenerate the oracle with
   `scripts/vm-oracle.sh`; keep `tests/trace/PASSING` green.
