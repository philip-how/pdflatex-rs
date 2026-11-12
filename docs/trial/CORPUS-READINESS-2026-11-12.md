# Existing-corpus readiness: lrs-vm (2026-11-12)

Bounded diagnostic campaign on the prepared worktree at branch
`t3/latex-corpus-readiness`. No engine, golden, normalizer, package-source,
Cargo, `PLAN.md` or `MANAGER-NOTES.md` changes were made. This report is
read-only evidence: it is **not** an acceptance of the 100-document milestone.

## Source and environment identity

| Item | Value |
| --- | --- |
| runtime source commit | `cc821dcc88c4649f55e9eb245502308a5b0f2240` (merge: verified Type1 expansion with persistent font parameters and spacing caches) |
| merged trial parent | `c68e411629d84e31a8e52f93312426670aeaeb3d` (`cc821dc^2`) |
| `origin/tex-engine-trial` | `cc821dcc88c4649f55e9eb245502308a5b0f2240` (ancestor of the report branch; no merge needed) |
| `lrs-vm` binary | `target/release/lrs-vm`, 4,003,432 bytes, SHA-256 `fab67bf10ded0b23f16d568d986b4dbae4f772fd5829747b9c6313b3e9e8c7f6` |
| format | `pdflatex.lfmt`, 11,325,970 bytes, SHA-256 `5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769` (supplied fresh schema-31 real format; not rebuilt) |
| reference | pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026), TinyTeX at `~/.TinyTeX` |
| harness | `bench/texbench`, unmodified mode, candidate `vm`, suite `all` |

Build command (one uninstrumented release build, `-j1`):

```sh
cargo build --release -p lrs-vm -j1
```

The runtime source tree is exactly `cc821dc` (first parent `fb38243`,
second parent `c68e411`). The worktree was clean before and after the
campaign.

### Frozen run settings

The harness freezes the run environment as follows; the same settings were
used for reference and candidate:

```text
SOURCE_DATE_EPOCH=946684800
FORCE_SOURCE_DATE=1
TZ=UTC
LC_ALL=C
openin_any=p
openout_any=p
```

Raster gate: 144 dpi. Per-process timeout: 120 s. Reference and candidate
receive identical external BibTeX/makeindex output and exactly the
reference's pass count. No `--prepared`, no `lmodern` injection.

Source variants: every case ran `unmodified`. `gan` and `higgs` therefore
carry the harness's distinct `unmodified+compile-fix` label: `gan` uses the
recorded `\newcommand` -> `\providecommand` fix in `adversarial.tex`;
`higgs` removes the redundant in-group `graphicx` load in
`preprintcover.sty` and stages the 15 EPS figures with the same `epstopdf`
output for both engines. These edits are in
`bench/texbench/corpus/compile-fixes.json`, are applied identically to the
reference and candidate, and are not source fixes made by this task. All
source trees matched their committed `sources.lock.json` hashes.

Tool availability: `biber` and `synctex` are not installed on this host, but
no selected case uses a `.bcf` or needs SyncTeX; all references compiled
with BibTeX only. `groff.enc` is also absent (`kpsewhich groff.enc` exits
1); the pinned reference does not need it for `adam`'s `pdfpages` import,
but the candidate does (see blocker 4).

## Campaign command and raw evidence

```sh
cd bench/texbench
PYTHONPATH=. python3 -m texbench run \
  --candidate vm --suite all \
  --format=/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt \
  --output=/home/philip/Developer/latex-rs-artifacts/corpus-readiness-2026-11-12/raw/all \
  --timeout=120
```

Raw artifacts (outside git):

- `/home/philip/Developer/latex-rs-artifacts/corpus-readiness-2026-11-12/raw/all/`
  - `report.json`, `report.html`, `junit.xml`
  - `<case>/reference/`, `<case>/candidate/`, `<case>/diff/`, `aux-diff/`
- `/home/philip/Developer/latex-rs-artifacts/corpus-readiness-2026-11-12/raw/all-run.log`
- `/home/philip/Developer/latex-rs-artifacts/corpus-readiness-2026-11-12/raw/build.log`
- `/home/philip/Developer/latex-rs-artifacts/corpus-readiness-2026-11-12/raw/artifact-hashes.txt`
- `raw/MANIFEST.sha256`: 129 paths, SHA-256
  `02efd202930b3229185865576245701ef48a77832030f3d79f1674fdde7b44d0`;
  it hashes the report, run log, build log and every per-pass engine log.
- `raw/repros.log` records the three-fixture helper run above.

All 13 cases finished; there is no `INCOMPLETE` marker. All 13 references
compiled successfully. There are **no reference-unavailable cases** in this
run, and no corpus sources or TinyTeX packages were downloaded or installed.
The documented `--candidate vm --format` adapter worked as written; no
harness workaround, prepared variant, or production subprocess fallback was
used.

## Actual result matrix

`pages` is reference/candidate. `—` means the candidate produced no PDF.
`aux` is the byte-exact per-pass auxiliary gate. `cand. exit` is shown only
where it matters.

| Case | Suite | Status | Passes | Pages | Gate | Target | Aux | First actual failure / note |
| --- | --- | --- | ---: | ---: | --- | --- | --- | --- |
| text | smoke | **passed** | 2 | 1/1 | pass | pass | pass | — |
| math | smoke | **passed** | 2 | 1/1 | pass | pass | pass | — |
| layout | smoke | different | 2 | 2/2 | fail | fail | pass | Page 1 only: `\today` is `January 1, 2000` vs `November 13, 2026`; 5,347/2,005,644 pixels differ. |
| graphics | smoke | **passed** | 2 | 1/1 | pass | pass | pass | — |
| bibliography | smoke | **passed** | 3 | 1/1 | pass | pass | pass | — |
| attention | papers | candidate_error | 2 | 15/— | — | — | — | Fatal `missing font face for font 41 (font ptmr8t is not in pdftex.map)`; earlier non-fatal `\leftmarginkern` missing-number errors. |
| resnet | papers | candidate_error | 3 | 12/— | — | — | — | Fatal `missing font face for font 46 (font ptmb7t is not in pdftex.map)`. |
| adam | papers | candidate_error | 2 | 15/— | — | — | — | Fatal `pdfTeX error (image): encoding file not found: groff.enc` while importing `0_adam_main.pdf`. |
| gan | papers | candidate_error | 2 | 9/— | — | — | — | Fatal `missing font face for font 44 (font ptmb7t is not in pdftex.map)`. |
| bert | papers | candidate_error | 3 | 16/— | — | — | — | Fatal `missing font face for font 45 (font ptmb7t is not in pdftex.map)`. |
| higgs | papers | candidate_error | 3 | 41/— | — | — | — | Fatal `missing font face for font 43 (font phvr8t is not in pdftex.map)`. |
| shor | papers | candidate_error | 3 | 28/28* | — | — | — | First `! You can't use \vrule in math mode.` at `main.tex:473`; candidate writes a 28-page PDF but exits 1, so the harness rejects it before comparison. |
| ricci | papers | different | 2 | 39/39 | fail | fail | pass | Page 1 only: same `\today` defect; 33,851/1,938,816 pixels differ; pages 2–39 are pixel-identical. |

`*` shor's PDF exists but is not accepted: a non-zero engine exit is a
candidate error under the harness contract.

Summary from `report.json`:

- gate: **4/13** (30.7692%), target: **4/13**, near: 6/13, aux: 6/13,
  byte-identical: 0/13;
- passing cases: `text`, `math`, `graphics`, `bibliography`;
- `layout` and `ricci` are *wrong-PDF-but-exit-0* cases: marked different,
  never accepted;
- the 7 paper failures are all current-engine failures, not missing
  references. Smoke coverage is small: this is not whole-corpus parity.

## Failure triage and ranked next work

### 1. Virtual-font/Type1 map resolution for `7t` text fonts (5 papers)

Affected: `attention` (`ptmr8t`), `resnet`, `gan`, `bert` (`ptmb7t`),
`higgs` (`phvr8t`). The engine looks up the TFM name directly in the map
and never expands the installed virtual font:

```text
kpsewhich ptmr7t.vf   -> ~/.TinyTeX/texmf-dist/fonts/vf/adobe/times/ptmr7t.vf
strings ptmr7t.vf     -> ptmr8r)
pdftex.map            -> ptmr8r NimbusRomNo9L-Regu " TeXBase1Encoding ReEncodeFont" <8r.enc <utmr8a.pfb
pdftex.map            -> 0 lines whose TFM key is ptmr7t
```

The same holds for `ptmb7t -> ptmb8r` and `phvr8t -> phvr8r`. The reference
PDFs embed `NimbusRomNo9L-*`/`NimbusSanL-*` faces and compile cleanly.
Minimal ordinary repro: `\usepackage{times}` plus one word. Candidate exits
1 at first shipout with `*** (lrs-vm: missing font face ... ptmr7t ...)`;
reference exits 0 and writes the page. Source pointers: map lookup
`crates/lrs-vm/src/pdf/font.rs` (`lookup_tfm`, `FontCache::face`), VF
expansion in `crates/lrs-vm/src/fonts.rs`. This is the highest-value
blocker: it accounts for 5 of the 9 failing cases and is a normal
Times/Helvetica document, not a corpus exotic.

### 2. Runtime date not reset after format load (2 cases)

Affected: `layout`, `ricci`. Both references print `January 1, 2000`;
both candidates print `November 13, 2026`. The only page difference is the
`\today` text (and the resulting line width); all auxiliary files match.
The 2026.11.13 value is the format's dump date, i.e. loading the `.lfmt`
restores `\year`/`\month`/`\day`/`\time` from the dump instead of
reinitializing them from the run environment. The host already reads
`SOURCE_DATE_EPOCH`/`FORCE_SOURCE_DATE` correctly during `Vm::new`; the
format-load path must apply the same runtime values. Minimal repro:
`\documentclass{article}\begin{document}\today\end{document}` under the
frozen environment above. Source pointers: `crates/lrs-vm/src/host.rs`
(`Host::new`), `crates/lrs-vm/src/lib.rs` (startup parameter setup) and
`crates/lrs-vm/src/dump.rs` (load path).

### 3. LaTeX array `\\*[.5ex]` / `\multicolumn` error (1 paper)

Affected: `shor`. The first error is at `main.tex:473`:

```tex
\begin{array}{c|cccc|l}
\multicolumn{1}{c}{} & \|00\> & \|01\> & \|10\>
& \multicolumn{1}{c}{\|11\>} & \\*[.5ex]
```

Candidate: `! You can't use \vrule in math mode.` then repeated
`Missing number`/`Illegal unit of measure (pt inserted)` and exit 1.
Reference: no errors, 28 pages. The extracted array is a complete ordinary
repro and the candidate still writes a 28-page PDF; the failure is the
error-level diagnostic, not missing output. Source pointers: array/align
handling `crates/lrs-vm/src/align.rs`, `\multicolumn`/`\\*` optional
spacing in the LaTeX kernel execution path.

### 4. Embedded-PDF font replacement requests `groff.enc` (1 paper)

Affected: `adam`. Exact passage:

```tex
\usepackage{pdfpages}
\includepdf[pages=1-last]{0_adam_main.pdf}
```

Reference imports all 15 pages without loading an encoding file. Candidate
fails at first shipout with
`! pdfTeX error (image): encoding file not found: groff.enc.` The TinyTeX
tree has map entries that mention `groff.enc` but `kpsewhich groff.enc`
returns nothing. The reference does not need that encoding for pdfpages;
the candidate's embedded-PDF font-replacement path selects a groff-encoded
map entry unnecessarily. This is a native blocker on the import path, not
a reference dependency failure. Source pointers:
`crates/lrs-vm/src/pdf/font.rs` (`replacement_face`,
`load_face`/encoding lookup) and `crates/lrs-vm/src/pdf/source_encoding.rs`.

### Secondary observation inside attention

Once the `ptmr8t` VF blocker is fixed, `attention` still reports
`Missing number, treated as zero` with `<to be read again> \leftmarginkern`
at `ms.tex:121/127`. This is a separate `\leftmarginkern`/microtype
interaction and should be re-measured after the VF fix rather than patched
blindly now. `\leftmarginkern`/`\rightmarginkern` are pdfTeX convert
primitives (`pdftex.web:10822-10823`, scanner at `11371`) and have no
implementation in `crates/lrs-vm/src`; microtype's PDFTeX driver uses them
in `microtype-pdftex.def:135,167`.

### Ranked priority for the next implementation slice

1. **VF expansion / map key resolution for `7t` fonts** — unblocks the
   largest set (attention, resnet, gan, bert, higgs) and is exercised by a
   one-word `\usepackage{times}` document.
2. **Reset `\year`/`\month`/`\day`/`\time` after format load** — small,
   deterministic, and turns two wrong-PDF cases (`layout`, `ricci`) into
   exact-PDF candidates; repro is one `\today`.
3. **LaTeX array `\\*[.5ex]` / `\multicolumn` error path** — one real
   paper (`shor`), ordinary extracted source, currently produces a PDF but
   a non-zero exit.
4. **Embedded-PDF font replacement encoding choice** — one paper (`adam`);
   keep `groff.enc` out of the import path or load the exact source
   encoding only when the source font actually requires it.

## Reproducible helpers

Tracked under `docs/trial/CORPUS-READINESS-2026-11-12/`:

- `run-repros.sh` — runs the three small blockers with both engines under
  the frozen environment. Pass `LRS_FMT` to the supplied format path.
- `01-times-vf/hello.tex` — `\usepackage{times}` one-word body.
- `02-source-date/date.tex` — `\today`.
- `03-shor-array/array.tex` — the exact `shor` array passage.

These are diagnostics, not harness replacements. The strict gate verdict
remains the full `bench/texbench` report.

## Limits

This campaign covers the existing 13-case harness corpus, not the PLAN
milestone-4 100-document corpus. The four gate passes are all smoke fixtures; no paper passed this run. This is not whole-corpus parity and must not be
reported as 100-document acceptance. No engine fix was made during this
task; the worktree is clean and the feature branch contains only this
report and its helper scripts.
