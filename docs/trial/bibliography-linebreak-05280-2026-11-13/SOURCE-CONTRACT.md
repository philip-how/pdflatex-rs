# Source contract: glue breakpoint after a normal kern

Canonical source: `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`
SHA-256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
(pdfTeX 3.141592653-2.6-1.40.29 source).

## WEB contract

`pdftex.web:25602-25609`:

```
@<If node |cur_p| is a legal breakpoint, call...@>=
if auto_breaking then
  begin if is_char_node(prev_p) then try_break(0,unhyphenated)
  else if precedes_break(prev_p) then try_break(0,unhyphenated)
  else if (type(prev_p)=kern_node)and(subtype(prev_p)<>explicit) then
    try_break(0,unhyphenated);
  end;
```

`pdftex.web:3639` defines:

```
@d precedes_break(#)==(type(#)<math_node)
```

Node types in this source are `ligature_node=6`, `disc_node=7`,
`math_node=9`, `glue_node=10`, `kern_node=11`, `penalty_node=12`
(`pdftex.web:3526-3822`). Therefore `precedes_break` accepts hlist, vlist,
rule, ins, whatsit, mark, adjust, ligature and discretionary nodes, but it
does **not** accept `kern_node`. The separate third clause above is the only
place that makes a glue node after a non-explicit kern a legal breakpoint.

## Native mapping

Before the fix, `LineBreaker::try_break`'s glue arm in
`crates/lrs-vm/src/paragraph.rs` had only the first two clauses:

```rust
let legal = match prev {
    Some(Node::Char { .. }) => true,
    Some(node) => Self::precedes_break(node),
    None => false,
};
```

This dropped the WEB normal-kern clause. The fix is a generic predicate:

```rust
fn glue_break_legal(prev: Option<&Node>) -> bool {
    match prev {
        Some(Node::Char { .. }) => true,
        Some(node) => {
            Self::precedes_break(node)
                || matches!(
                    node,
                    Node::Kern { subtype, .. } if *subtype != crate::nodes::EXPLICIT
                )
        }
        None => false,
    }
}
```

The clause applies only to a glue node whose predecessor is a
`kern_node` with `subtype <> explicit`. Explicit kerns keep their own WEB
`kern_break` path (`pdftex.web:25551-25558`), where the break is offered at
the explicit kern when the following node is glue. No width, badness,
tolerance, hyphenation, font-metric or writer rule is changed.

## Why this is the 2301.05280 root (not a heuristic)

The measured reduced paragraph list contains:

```
NodeId(147) char  T1 font 45 "s"             (italic)
NodeId(148) char  T1 font 42 "."
NodeId(151) lig   T1 font 42 ch=17           (the `''` ligature)
NodeId(152) kern  width=64155sp subtype=0    (normal kern)
NodeId(153) glue  width=256620sp stretch=128310sp shrink=85539sp
```

Instrumentation at `NodeId(153)` on the pre-fix binary showed
`prevkind=kern legal=false`; `try_break` was never called in either pass.
With the predicate fixed, the same glue records `legal=true` and evaluates
against active node 1 with `line_width=28488056sp`,
`cur_active_width[0]=28533049sp`, `cur_active_width[5]=609989sp`,
`shortfall=-44993sp`, `b=0`, `threshold=100`. That reproduces the oracle's
`@ via @@0 b=0 p=0 d=100` first-pass acceptance.

The `64155sp` kern is a real node in the paragraph list, not a trace artifact;
the full instrumented node dump is retained in the raw evidence. This is the
first wrong scalar/source branch; the chosen-line space width and the
`immer-` hyphenation are consequences of the missing legal breakpoint.
