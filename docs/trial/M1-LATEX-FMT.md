# M1 format-build acceptance loop (`pdflatex.ini` → `.lfmt`)

Branch `t3/30cdac9d`.  Driver: `scripts/vm-latex-fmt.sh` runs both engines
with the fmtutil command line

    ENGINE -ini -jobname=pdflatex -progname=pdflatex \
           -translate-file=cp227.tcx '*wrap.ini'

where `wrap.ini` is `\tracingcommands=3`, `\tracingonline=0`,
`\input pdflatex.ini` (identical for both engines).  pdfTeX builds the real
format and dumps `pdflatex.fmt`; `lrs-vm` dumps the schema-4 `.lfmt`.
`scripts/vm-first-diff.py` streams both logs, normalizes them with the
rules of `scripts/vm-normalize.py`, and prints at most 15 context lines.

## Status (2026-11-08 09:00 UTC)

Furthest reached: normalized line **10109** of the traced real format build,
in `expl3-code.tex:3274` (`\cs_generate_variant:Nn \cs_replacement_spec:N { c }`).

Current blocker: our conditional stack enters an infinite `\else` loop while
expl3's variant generator expands its conditionals inside `\expanded`.
lrs-vm prints `{\else}` forever where pdfTeX continues with `{\fi}`.  The
loop is the `insert_relax` path (§510) repeatedly backing up the same
`\else`; the owning `\if:w` condition is never evaluated.  Vanilla small
cases (`\if\else`, `\if:w#1#2` with empty/non-empty arguments, the same
inside `\expanded`) match pdfTeX; the trigger is the real
`\__cs_generate_variant_loop...` body using parameter lists, `\noexpand`
and `\expandafter`.  Next repro: reduce that body (captured from the debug
dump) to a standalone macro and compare `\tracingcommands=3` logs.

Not yet reached: end of `latex.ltx`, expl3 completion, `\dump`, reload of
the real format, `article` smoke (needs M2a/M2b box/paragraph work).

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

`\partokencontext=2` (set at the end of `latex.ltx`) becomes observable only
with boxes/paragraphs; its par-token insertion contexts are an M2a/M2b
dependency, reported rather than faked.  `\showstream` redirection is wired
into `begin_diagnostic`.  `.lfmt` schema is 4 because the integer-parameter
table grew; all older `.lfmt` files must be rebuilt (the test suite builds
fresh formats).

Regression suite: `cargo test -p lrs-vm -p lrs-kpse`, PASSING=158.
