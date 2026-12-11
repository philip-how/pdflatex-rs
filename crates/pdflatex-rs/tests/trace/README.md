# pdflatex-rs trace corpus

Each `NN-topic-detail.tex` is a self-contained primitive-level test.  `NN` is
the topic group (01 lexer/catcodes ... 15 page builder); every file begins with
`\input prelude`, exercises one topic, makes behaviour visible with
`\show`/`\showthe`/`\showbox`/`\tracing*`/`\message`, and ends with `\end`.
`prelude.tex` only sets the catcodes INITEX leaves unset.

`NAME.log` is the normalized pdfTeX log next to each test.  A first line
`%!format=latex` runs that test with pdflatex instead; the Rust test runner
skips those until the LaTeX format exists.

Regenerate every log with `scripts/vm-oracle.sh`; compare one engine against
the oracle with `scripts/vm-diff.sh tests/.../NAME.tex`.  Files under `aux/`
are inputs for the file-I/O tests and are copied next to the test by both scripts.
