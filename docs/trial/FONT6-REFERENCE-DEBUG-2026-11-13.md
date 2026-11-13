# Font-ID-6 reference debug — measured adjacent word (2026-11-13)

Status: **bounded reference research complete. Candidate
`1eb86436ea5efa9ad2239081829e0cc6e323cfad` remains HOLD/P2; this is not a
production fix, a scope exception or an allocator redesign.**

## Result

A matching pdfTeX was built and proved against the installed oracle, then
instrumented in `char_pw` / `cal_margin_kern_var`.  On the exact
`font6-min/ref/main.tex` source, the reentry word is **measured, not
inferred**:

- ligature node at word `995`: word 995 = `(type=6, subtype=0)`, word 996 =
  `(font=6, character=14)`; `char_pw(995)` unwraps 995→996, records
  `last_rightmost_char=996`, and returns its base `right_pw=196608`.
- `cal_margin_kern_var(rp=996)` calls `left_pw(996)`.  On reentry
  `type(996)=font=6=ligature_node`, so `char_pw` advances **996→997** and
  reads word 997 as `(font=6, character=0)`.
- Word 997 is a **live adjacent ligature node**, not a free header, boundary
  or old boundary: `is_empty(997)=false`, `997 < lo_mem_max=1020`, raw
  `lh=393216` (`6<<16`, type/subtype) and `rh=995` (its list link).  Its
  interior word 998 is `(font=6, character=14)`.
- Therefore `get_lp_code(6,0)` is `\lpcode\f0=1000`, `quad(6)=655361`, and
  `left_pw(997)=655361`.  The scratch `cp` at expanded font 7 has
  `left_pw=131072`; the measured margin variation is
  `stretch=524289`, `shrink=-524289`.
- This is an ordinary valid INITEX paragraph: both engines exit 0, no error.
  The measured nonzero term is the source-path explanation for the retained
  first-pass difference (reference `b=3323`; candidate `b=10000` in the
  review's trace).
- The following ligature in the same list shows a second possible adjacency:
  interior 998 reads word 999, the first word of a live glue node
  (`type=10`, `link=997`), so `font=10, character=0`, `code=0`,
  `left_pw=0`, variation `-131072`.  Thus the adjacent word's *class* is a
  real allocator-dependent value, not a fixed alias.

One harmless allocation perturbation (box allocate/free before the
paragraph, no font added) shifted low-memory addresses from 995→955 but kept
the same class: interior 956 read adjacent live ligature node 957
`(type=6, subtype=0)`, `code=1000`, same `±524289` variation, and the PDF
remained byte-identical (`3e67c9aa…`).  This establishes stability for that
perturbation only; it is not a claim about every allocator history.

No free header, `lo_mem_max` sentinel or old boundary was observed in either
run.  No guessed constant and no claim that font ID 6 is invalid.

## Matching proof (before instrumentation)

Source acquisition was bounded and practical: downloaded the official
TeX Live 2026 source tarball (`texlive-20260301-source.tar.xz`, 94.7 MB),
then replaced its `pdftex.web` with the repository's pinned canonical file.
The release file (`38537f10…`) differs from the pinned
`a40dcca5…` only in `pdf_write_obj` (four lines); `tex.web` is byte-identical
(`c62ab513…`).  This preserves the exact paragraph source semantics under
test.

| item | SHA-256 / result |
|---|---|
| source tarball | `32ea827edd3fb80a682ffbdf95d7ba6139ff074516e660c8923260fc82f5e0f0` |
| canonical `pdftex.web` | `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6` |
| `tex.web` | `c62ab513ef167e93f71a23bd34f311e243210afd7c7a0f9b779614b71e398324` |
| pristine built `pdftex` | `cc5563287a4715ac4fcf82a47be547d016da98ceab31474555922f64507c82cf` |
| installed oracle `pdftex` | `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b` |
| instrumented `pdftex` | `4e02216f2df68b347236567623814e7e4282059861c154f4355193797563aae3` |

The pristine build identifies as pdfTeX 3.141592653-2.6-1.40.29 (TeX Live
2026), kpathsea 6.4.2, same as the installed oracle.  On the exact source
and the four review controls it produced **byte-identical PDFs** and
identical normalized paragraph traces:

| case | PDF SHA-256 | trace lines | trace SHA-256 |
|---|---|---|---|
| exact `font6-min` | `3e67c9aa3be4ceaea9472dde824afaffa9eec7db72f2cde1b77ab1b430a2de92` | 48 | `a9c95dcc…1204c5e` |
| `font7right` | `dadee0b8624536791aa6c6fafb2ea7cefc9fac11824f4595963b083f39b9c052` | 103 | `c0c0104e…5622f5f` |
| `font6zero` | `2197302aa6e72bcc52288602d055e54d8f34de352c52ddb120a6ba644ead74c9` | 103 | `c0c0104e…5622f5f` |
| `font6plain` | `c159b1a4af991bab47d54256efe48926b2221142f39dbbd52f6c008d667deb4f` | 34 | `4a9d3ea8…af120f` |
| `font6level1` | `f17a0f8f0d0c210c1e91e0ded8e259976cabe84e47ac87550393a6bf47f99b48` | 101 | `c109bf94…d51df42` |

The only trace difference found was a missing final newline in the stored
reference extracts; after `rstrip('\n')` they are byte-identical.  `pdfinfo` and `pdffonts` are identical (one page, same media box; one
embedded subset `NHNULT+CMR10`); 144-dpi rasters are pixel-identical for all
five cases.  The built engine and the installed
oracle were never mixed: all matching runs used one binary and one format
configuration.

Build/run commands are in `font6-reference-debug-2026-11-13/run.sh`; the
instrumentation patch is `pdftex-trace.patch` (133 lines, SHA-256
`71738609…a4208`).  The trace is compile-time TeX-level `print` output to the terminal/log (both
streams captured); it prints only, makes no extra `left_pw` calls, and the
instrumented build's exact-minimal PDF is still `3e67c9aa…`.

## Instrumented evidence

Minimal source (`font6-min/ref/main.tex`, SHA-256
`d143ca7ba169eba0ffafbdc91471965048f13d1df7e125d38b43c03829d99cb1`):

```tex
\pdfoutput=1
\font\a=cmr10 at5pt \font\b=cmr10 at6pt \font\c=cmr10 at7pt
\font\d=cmr10 at8pt \font\e=cmr10 at9pt \font\f=cmr10 at10pt
\f \pdffontexpand\f 20 20 5 autoexpand
\lpcode\f14=200 \rpcode\f14=300 \lpcode\f0=1000
\hsize=109pt \vsize=600pt \parindent=0pt
\pretolerance=10000 \tolerance=10000
\pdfadjustspacing=2 \pdfprotrudechars=2
\tracingparagraphs=1 \tracingonline=1
alpha ffi\relax ffi beta ffi\relax ffi gamma ffi\relax ffi
 delta ffi\relax ffi omega ffi\relax ffi\par\end
```

Decisive trace (log line wraps removed; `w0,w1,w2` are the three physical
words from the incoming pointer):

```text
PW-IN p=995 w0=6,0 w1=6,14 w2=6,0 lo=1020 hi=4999930 rov=20
PW-RE p=996 ... LOW type=6,14 ... PW-READ f=6 cch=14 quad=655361 code=300
PW-RET 196608

MKV-IN lp=4999983 rp=996
PW-IN p=996 w0=6,14 w1=6,0 w2=6,14 lo=1020 hi=4999930 rov=20
PW-RE p=997 ... LOW type=6,0 ... lh=393216 rh=995
  ... PW-READ f=6 cch=0 quad=655361 code=1000
PW-RET 655361

MKV-CALL cp=4999982 arg=996 fin=6,14 fplus=7 cplus=14 fminus=8 cminus=14
MKV-OUT stretch=524289 shrink=-524289
```

`lh`/`rh` are the raw memory halves.  `lh=393216 = 6<<16` is the packed
type/subtype of a live ligature node; `rh=995` is its list link.  The same
address 997 appears later as `PW-IN p=997` with interior 998 `(6,14)`, which
confirms the owner: the next ffi ligature in the paragraph list.  For the
second adjacency, `PW-RE p=999` shows `LOW type=10,0`, `lh=655360` and
`rh=997`, i.e. the live glue node after that ligature, and `code=0`.
`rover=20`, `lo_mem_max=1020`, `hi_mem_min=4999930` in both runs.

The trace proves the physical read; allocator history is still not
reconstructible from typed list links alone, and the observed word class is
history-dependent.  What is certain here is that the class in this exact
valid run is an adjacent **live node**, not free memory or a sentinel, and
that the raw bytes are consumed as font/character.

## Allocator perturbation

The perturbation added only `\catcode123=1 \catcode125=2` (INITEX has no
plain-format braces) and, before the paragraph:

```tex
\setbox0=\hbox{perturb}\setbox0=\hbox{}\setbox0=\hbox{z}\setbox0=\hbox{}
```

No `\font` or `\lpcode`/`\rpcode` change; **font IDs are preserved**,
including `\f=6`.  Low-memory addresses moved 995→955, but interior 956
again read adjacent live ligature node 957 with `(6,0)`, `code=1000` and
`±524289` variation.  PDF SHA-256 was unchanged (`3e67c9aa…`).  This is
evidence for one perturbed allocation history, not a proof of invariance
under all splits/frees/format layouts.

## Isolating controls

Run with the same instrumented binary; all PDFs matched the installed
oracle byte-for-byte.

| control | observation | conclusion |
|---|---|---|
| `font7right` (distinct 11pt font before `\f`) | no outside reentry read; all `PW-RE` are the real interior `(7,14)` | font ID 7 avoids the type-6 alias |
| `font6plain` (`\char14` instead of ffi) | zero `PW-IN`/`PW-RE`; all margin variations 0 | no ligature interior exists |
| `font6level1` (`\pdfprotrudechars=1`) | 5 real ligature calls, zero `MKV-CALL` | no margin-kern variation path |
| `font6zero` (`\lpcode\f0=0`) | outside read still occurs `(6,0)`, but `code=0` | read is real yet produces no variation when the raw-font code is zero |

These four controls are the review's controls, not new corpus work.

## Smallest safe typed-state requirement

To honor this source path without a character-specific exception, a typed
engine needs the **raw word physically following each ligature interior**
(or an equivalent allocation-order/adjacency model for low memory).  When
that word's first byte is font number 6, `char_pw` must treat it as a
ligature again, read the raw `(font, character)` bytes, and consult that raw
font's lp/rp code and quad.  The logical two-word ligature identity alone is
not sufficient; the candidate's `EdgeChar::LigatureInterior => 0` discards a
reachable live-adjacent case.

This is safely representable in Rust with indices/typed words and explicit
allocation metadata; no global arena replacement, unsafe code or guessed
constant is required.  But the state extent is real: a correct general model
must preserve physical allocation/free history (or a safe abstraction that
answers "what raw word is at p+2, and is it live/free/boundary?").  This run
measured one live-adjacent class plus one perturbation; it does not establish
all possible classes, so the exact minimal representation and whether the
project accepts this scope remain decisions for the parent.  Do not encode
`6`, `1000` or a copied word as a constant.

## Limits

- No project Rust, schema, format, vendor, Cargo, PDF writer, harness,
  golden, normalizer, package or paper edit.
- No full Rust suite, corpus, benchmark, fresh format or real-paper rerun.
- Source build is a test oracle only, never a production engine fallback.
- One exact minimal run, one allocation perturbation and the existing four
  controls; no forced free-header/boundary case and no broad allocator
  enumeration.
- Candidate remains unmerged and HOLD; no PR was created or pushed.

## Reproduce

Build prerequisites and commands are in
`font6-reference-debug-2026-11-13/run.sh`.  The source tarball is the official
[`texlive-20260301-source.tar.xz`](https://mirrors.ctan.org/systems/texlive/Source/texlive-20260301-source.tar.xz).  Raw build tree, source tarball,
binaries, logs and rasters remain outside git under
`/home/philip/.cache/latex-rs-font6-ref/` (source tarball
`/home/philip/.cache/texlive-20260301-source.tar.xz`).  Key hashes are in
`font6-reference-debug-2026-11-13/manifest.sha256`.
