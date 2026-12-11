# pdflatex-rs architecture

`pdflatex-rs` is a port of `tex.web`, `etex.ch` and pdfTeX's changes.  Comments cite
the WEB section (`// tex §366`).  Every state field is plain data so the whole
`State` can become a format snapshot; host I/O lives outside it.  Command
handlers are `fn` pointers in `Vm`, not in `State`: a format reload restores
`State` and calls `init_primitives` to rebuild the handler tables.

## Modules and ownership

`scan.rs` and `nodes.rs` are **shared**; changes there are additive only, and
the owning track must be consulted first.  Everything else has one owner:

| module | owner | contents |
|---|---|---|
| `lib.rs` | shared | `State`, `Vm`, driver, grouping/save-stack entry points, typed assignment wrappers |
| `host.rs` | track D (do not edit from other tracks) | terminal/log buffers, open files, kpathsea lookup, clock |
| `token.rs` | shared | opaque `Token(u32)`; constructors `char`, `cs`, `param`, `match_marker`, `end_match`; `kind()`/accessors.  No other module touches token bits.  Control-sequence names are bytes everywhere |
| `ids.rs` | shared | shared handles: `CsId`, `TokenList` (Rc-backed), `NodeId`, `GlueSpecId`, `FontId`; snapshot-only `TokenRef` table |
| `cmd.rs` | shared | command/catcode, group, mode and history constants (§207-211) |
| `eqtb.rs` | shared | interned control sequences, typed meanings/payloads, typed parameter/register families, typed save stack, checked `Level` |
| `arith.rs` | shared | TeX's checked arithmetic: `mult_and_add`, `nx_plus_y`, `x_over_n`, `xn_over_d` (§453-455) |
| `registry.rs` | shared | primitive registration and the per-command handler tables |
| `input.rs` | track D / shared input | buffer, input stack, `get_next`, control-sequence scanning, `^^` reduction, `\input`/`\read`/pseudo files, `back_input`, token-list stack (§300-365, §482-486) |
| `expand.rs` | track B | macro parameter matching, `\expandafter`, `\noexpand`, `\csname`, `\the`/`\number`/`\string`/`\meaning` (§366-399, §466-474) |
| `cond.rs` | track B | conditional stack, `\if...`, `\else`, `\fi`, e-TeX `\unless`/`\ifdefined`/`\ifcsname`, pdfTeX expandable utilities |
| `scan.rs` | shared | `scan_int`, `scan_dimen`, `scan_glue`, `scan_keyword`, `scan_something_internal`, `scan_toks`, typed `ScannedValue` (§403-474) |
| `assign.rs` | track A | prefixed commands, `\def` family, `\let`, codes, registers, glue/toks/box registers, `\lowercase`/`\uppercase` (§1208-1280) |
| `nodes.rs` | shared | node arena (§133-160), `copy_node_list`/`flush_node_list` (§202-204), semantic nest (§211-219), box specs and `hpack`/`vpack` (§649-679), node display (§173-198), minimal `\hbox`/`\vbox`/`\setbox` |
| `fonts.rs` | track C (done) | TFM loading (`read_font_info`), typed `FontInfo` records, font primitives (§1253-1258) |
| `io.rs` | track D | `\message`, `\errmessage`, deferred writes, `\write`/`\openout`/`\closeout` |
| `dump.rs` | track D | versioned `.lfmt` snapshot/load (serde + bincode) |
| `snapshot.rs` | track D | narrowly scoped format representation: owned token-list table plus `TokenRef` leaves |
| `print.rs`, `error.rs` | shared | byte printing, `^^` escaping, diagnostics, context |
| `tracing.rs` | shared | `\show`, `\showbox`, `\showthe`, `\showgroups`, assignment/group tracing |
| `dispatch.rs` | shared | `main_control` and the small central command dispatcher |

Track A owns registers and assignments (`assign.rs`); track B owns
conditionals and e-TeX/pdfTeX expansion (`cond.rs`, `expand.rs`); track C owns
fonts (`fonts.rs`, complete); track D owns I/O, deferred writes and format
dumps (`io.rs`, `dump.rs`).  `scan.rs` and `nodes.rs` take additive changes
from every track.

## Command handlers

There are two handler tables, both in `Vm::handlers`:

- `AssignHandler = fn(&mut Vm, a: i32, global: bool)` for command codes that
  `prefixed_command` reaches (§1208).  `a` is the prefix bit set (`long`/`outer`
  /`global`).
- `ExpandHandler = fn(&mut Vm)` for expandable commands above `max_command`
  (§366).

`prefixed_command` and `expand_inner` do a table lookup and nothing else.  A
module adds an assignment or expansion by calling

```rust
r.assign_handler(ASSIGN_FOO, Vm::assign_foo);
r.expand_handler(IF_TEST, cond::expand_if);
```

in its `register` function.  Never add a new arm to a match in another
module's dispatcher.  `Registry::primitive(name, cmd, value)` defines the
primitive itself; `Payload::for_command(cmd, value)` gives it a typed payload.

## Scanner values

`scan_something_internal` and the other scanners return one typed value in
`State::cur_val`, not a `(tag, i32)` pair:

```rust
pub enum ValueLevel { Int, Dimen, Glue, MuGlue, Ident, Toks } // §413 order
pub enum ScannedValue {
    Int(i32),
    Dimen(i32),            // scaled points
    Glue(GlueSpec),        // by value: width, stretch, stretch_order, shrink, shrink_order
    MuGlue(GlueSpec),
    Font(FontId),          // identifier value, §575
    Toks(TokenList),
}
```

- The `ValueLevel` order is TeX's `int_val..tok_val`; coercion lowers a value
  one level at a time (§413).  Glue loses its width into `Dimen`; `MuGlue`
  first reports `Incompatible glue units` and becomes `Glue`; `Dimen` becomes
  `Int` without changing the scaled number.
- `ScannedValue::negate()` negates all three glue components (§429).
- `scan_glue` (§461-463) scans `width [plus stretch] [minus shrink]`, storing
  the infinity order from `cur_order`; `\skip`/`\muskip` and the glue
  parameters store the whole spec by value.
- `cur_order` remains a separate `State` field because `scan_dimen` reports
  the order of an infinite unit to its caller (§456).
- `the_toks` prints `Glue` with `print_spec(spec, "pt")` and `MuGlue` with
  `print_spec(spec, "mu")` (§466).

## Nodes and the semantic nest

`State::nodes` is a `NodeArena` of `u32` handles.  Nodes are singly linked
through `NodeSlot::link: Option<NodeId>` exactly as TeX links nodes;
`Option<NodeId>` replaces the null pointer and slot 0 is permanently void.

```rust
let id = vm.nodes.alloc(Node::Kern { width, subtype: EXPLICIT });
vm.nodes.set_link(id, None);
let copy = vm.nodes.copy_node_list(Some(id)); // §204, deep sublists
vm.nodes.flush_node_list(Some(id));            // §202, frees sublists
```

The `Node` enum covers every core type of §133-160: `Char`, `HList`, `VList`,
`Unset`, `Rule`, `Ins`, `Mark`, `Adjust`, `Ligature`, `Disc`, `Whatsit`,
`Math`, `Glue`, `Kern`, `Penalty`.  Box registers hold `Option<NodeId>`
(`RegFile<Option<NodeId>>`, void = `None`).  Whatsits are an enum with
`Open`/`Write`/`Close`/`Special`/`Language` plus `Pdf(PdfWhatsit)` for the
pdfTeX backend.

The semantic nest is `State::cur_list` plus saved levels in `State::nest`
(`SemanticNest`: mode, head, tail, prev_depth, space_factor, prev_graf,
mode_line).  Use `push_nest`, `pop_nest` and `tail_append`; `State::mode` is
kept in sync with `cur_list.mode`.  `hpack`/`vpack` take a list and return a
box node; `scan_spec`/`package` handle `to`/`spread`.

Node display follows §173-198: `short_display`, `show_box`/`show_node_list`,
`print_glue`, `print_spec`, `print_rule_dimen`, and one display arm per node
type.  `\showbox` prints through this path, so new node types must extend it.

## Format snapshots

A `.lfmt` is a `snapshot::FormatState`, not a serialized `State`.  The live
state keeps `TokenList` as `Rc<[Token]>`; the format representation replaces
every token-list position with a typed `TokenRef` and stores each distinct
list once in an owned `TokenTable`.  Capture consumes `State` and assigns ids
in a fixed field order, so dumps are deterministic; restore recreates exactly
one `Rc` per table entry, preserving `ptr_eq` sharing (§1213) without storing
process addresses.  Both tables are explicit arguments, so there is no
thread-local or process-wide serializer mode.  Incompatible layout changes
bump `dump::VERSION`; older snapshots are rejected.

## Adding a primitive

1. Port the handler from the cited WEB section into its owner module.  For an
   assignment, make it `fn(&mut Vm, a: i32, global: bool)`; for an expandable
   command, `fn(&mut Vm)`.
2. Register the command handler with `r.assign_handler(...)` or
   `r.expand_handler(...)` in that module's `register`.
3. Add the primitive itself with `r.primitive(name, command, value)` (or
   `r.frozen(...)` for reserved ids).
4. Give it a typed payload through `Payload::for_command` (macro handle,
   register index, code table, font id, ...).  Never invent an untyped index.
5. If it is not implemented, do neither: it stays undefined, so `\ifdefined`
   tells the truth.
6. Add or extend a trace test; regenerate the oracle with
   `scripts/vm-oracle.sh`; add the test to `tests/trace/PASSING`.
