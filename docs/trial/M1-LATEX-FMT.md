# M1 format-build acceptance loop (`pdflatex.ini` → `.lfmt`)

Branch `t3/5327de79`, based on candidate `t3/30cdac9d` (`c4bd351`).  Driver:
`scripts/vm-latex-fmt.sh` runs both engines with the fmtutil command line

    ENGINE -ini -jobname=pdflatex -progname=pdflatex \
           -translate-file=cp227.tcx '*wrap.ini'

where `wrap.ini` is `\tracingcommands=3`, `\tracingonline=0`,
`\input pdflatex.ini` (identical for both engines).  pdfTeX builds the real
format and dumps `pdflatex.fmt`; `lrs-vm` dumps the schema-4 `.lfmt`.
`scripts/vm-first-diff.py` streams both logs, normalizes them with the
rules of `scripts/vm-normalize.py`, and prints at most 15 context lines.
Each engine is capped by `ENGINE_TIMEOUT` (default 45 s) and `ulimit -f`
(1.2 GB); a killed/truncated log is a diagnostic prefix, never a pass.

## Status (2026-11-08 09:45 UTC)

Furthest reached: normalized line **344237** of the traced real format
build, first difference at **344238** in `expl3-code.tex:31088`:

    \cs_new_eq:NN \hbox_unpack:N \tex_unhcopy:D      % 31086
    \cs_new_eq:NN \hbox_unpack_drop:N \tex_unhbox:D  % 31087
    \cs_generate_variant:Nn \hbox_unpack:N { c }     % 31088

Raw context (both logs have the same physical lines up to 344237):

    {\expandafter}
    {\noexpand}
    {\ifx}
    ours 344238: {false}          pdfTeX: {true}
    ours:   {\expandafter}{\meaning}{\let}...
    pdfTeX: {\let}{\else}...

`\hbox_unpack:N` is an alias of `\unhcopy` in pdfTeX, a non-expandable
primitive (`cmd <= max_command`), so `\noexpand \hbox_unpack:N` is backed
up and `\ifx` compares equal.  lrs-vm has no `\unhcopy`/`\unhbox` yet
(`docs/trial/PRIMITIVES.md`: missing), so the alias is `undefined_cs` and
the comparison is false.  Defining a fake meaning would violate PLAN
("no silent stubs"); this is an **M2a box dependency**, not an M1-only
fix.  Do not pop conditions, fake `\relax`, or special-case expl3 names.

Not yet reached: end of `latex.ltx`, expl3 completion, `\dump`, reload of
the real format, `article` smoke (also needs M2a/M2b packing/paragraphs).

## Reproducer for the fixed conditional loop

The infinite `{\else}` stream (first difference at normalized line 10109,
`expl3-code.tex:3274`, `\cs_generate_variant:Nn \cs_replacement_spec:N { c }`)
reduces to this standalone case, committed as
`crates/lrs-vm/tests/trace/25-if-limit-nested-expandafter.tex`:

    \catcode`\{=1 \catcode`\}=2
    \tracingcommands=3 \tracingifs=1
    \if x\expandafter x\iftrue\else\fi\else\fi
    \end

pdfTeX prints `{true} {true} {\else: \iftrue (level 2)} {\fi: ...}
{\else: \if (level 1)} {\fi: \if}` and ends.  Before the fix lrs-vm printed
`{\else}` forever.  Compare with:

    scripts/vm-diff.sh crates/lrs-vm/tests/trace/25-if-limit-nested-expandafter.tex

The root cause is in `change_if_limit` (`tex.web` §510): when the target
conditional was not on top of the stack, `levels[p-1]` was updated instead
of `levels[p]`.  The outer `\if` finished its operand scan while the
`\iftrue` opened by `\expandafter` was still live; the corrupted saved
limit made the outer level return at `if_code`, so its `\else` re-entered
`insert_relax` forever (it was no longer being evaluated).

Real-format log context, normalized lines 10109-10112, pdfTeX vs old ours:

    pdfTeX: {\else} {\fi} {\else} {\fi}
    old:    {\else} {\else} {\else} {\else}   (insert_relax loop)

## Fixes landed by this track (first divergences in order)

| # | first diff | root cause | source | test / evidence |
|---|---|---|---|---|
| 1 | 124 | `\year/\month/\day/\time` used UTC; TeX uses `localtime` unless `FORCE_SOURCE_DATE=1` | tex.web §134, `texmfmp.c:get_date_and_time` | `host::utc_breakdown_matches_get_date_and_time`; SDE/`FORCE_SOURCE_DATE=1` trace alignment |
| 2 | 271 | `\countdef`/`\dimendef`/`\skipdef`/`\toksdef` meanings printed the bare register index, aliasing `\month` etc. | tex.web §227, §1225 | `24-register-command-print` |
| 3 | 720 | `\tracingstacklevels` (pdfTeX integer parameter) was missing | pdftex NEWS/manual 1.40.22 | `24-pdftex-tracing-params` |
| 4 | 1031 | `\detokenize`/`\unexpanded` shared `THE` but printed `\the` | etex.ch §18.266 | `24-tracingcommands-three` |
| 5 | 3131 | `\partokencontext`, `\partokenname`, `\showstream` missing (pdfTeX 1.40.24) | pdftex manual §partokencontext/§partokenname/§showstream | `24-pdftex-tracing-params` |
| 6 | — | `\tracingcommands=3` had no `show_cur_cmd_chr` in `main_control`, `expand`, or after prefixes | tex.web §1030, §366; etex.ch §49.1211 | `24-tracingcommands-three` |
| 7 | — | driver WIP: `-progname`/`-jobname`/`-translate-file`, tcx `xord`/`xprn`, `*`-INITEX eTeX mode, log opened when job name is known | texmfmp.c, tex.web §1308-1309, etex.ch §53a | real wrapper reaches expl3 |
| 8 | — | canned PDF statistics in termination summary removed; memory/termination stats stay a documented difference (PLAN: memory statistics) | pdftex.web §1735 | not compared before real divergence |
| 9 | 10109 | `change_if_limit` updated `levels[p-1]` instead of `levels[p]`; outer `\if` finished while a nested conditional opened by `\expandafter` was live, so its saved limit stayed `if_code` and its `\else` looped in `insert_relax` | tex.web §510 (`change_if_limit`, push/pop, `type(q)`); etex.ch §28 | `25-if-limit-nested-expandafter` (standalone above) |
| 10 | 194362 | `\pdffilesize{/dev/null}` returned empty: the kpathsea wrapper required a regular file, but `find_input_file` (texmfmp.c) accepts any readable non-directory; expl3 then chose platform `windows` instead of `unix` | texmfmp.c `find_input_file`/`getfilesize`, kpathsea file tests | `25-pdffilesize-dev-null` (`/dev/null`=0, missing file empty) |
| 11 | 305716 | hex digits `A`-`F` with catcode 12 (expl3 `\tl_to_str` output) were rejected by `\numexpr "AB`; A-F must be accepted as `letter_token` or `other_token`, lowercase a-f must not | tex.web §404 (`A_token`, `other_A_token`) | `25-numexpr-hex-other-catcode` (`c__str_byte_` csname construction) |
| 12 | 344237 | `\ifx` compared macro payload pointers; TeX compares macro texts token by token.  Keep pointer identity for `eq_define`'s "reassigning" shortcut | tex.web §510 `<Test if two macro texts match>` vs etex.ch §19.277 | `25-ifx-macro-text`; `16-assign-reassign-levels` unchanged |

`\partokencontext=2` (set at the end of `latex.ltx`) becomes observable only
with boxes/paragraphs; its par-token insertion contexts are an M2a/M2b
dependency, reported rather than faked.  `\showstream` redirection is wired
into `begin_diagnostic`.  `.lfmt` schema is 4 because the integer-parameter
table grew; all older `.lfmt` files must be rebuilt (the test suite builds
fresh formats).

Regression suite: `cargo test -p lrs-vm -p lrs-kpse`, PASSING=162
(`25-if-limit-nested-expandafter`, `25-pdffilesize-dev-null`,
`25-numexpr-hex-other-catcode`, `25-ifx-macro-text` are the new live
pdfTeX checks).
