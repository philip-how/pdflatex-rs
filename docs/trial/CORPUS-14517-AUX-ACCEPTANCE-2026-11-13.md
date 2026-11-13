# arXiv 2611.14517 — current-main 3-pass auxiliary acceptance

Date: 2026-11-13. Branch: `t3/verify-arxiv-aux-snapshots` (own bounded docs/evidence feature).
Status: **PASS — 3/3 every-pass auxiliary match** for this single 80-page case.
This closes the specific missing pass-1/pass-2 auxiliary-snapshot evidence gap for
current main. It is not corpus-wide acceptance and makes no 100-document,
33-native-case, full-suite, or speed claim.

## Scope and provenance

- Case: `arxiv-2611.14517` ("The closure of the nonreal roots of bounded-height
  polynomials is connected exactly at pronic heights"), 80 pages, `amsart`.
- Engine: retained current-main binary
  `/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm`,
  SHA-256 `3b0d9e8183576930417ff5af09a2e948427b55b2943cbc5441c5d4d4a03fe95f`.
  `git diff e7960bc..HEAD -- crates Cargo.toml Cargo.lock vendor scripts` is
  empty: this is exactly the tested current engine source, not the held ligature
  branch.
- Format: `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  SHA-256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`
  (schema 32).
- Immutable source/reference: pristine prepared tree
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13/reference-work/arxiv-2611.14517/prepared`
  and locked intake `docs/trial/corpus-expansion-stage2-2026-11-13/{source-lock,reference-results}.json`.
- Locked source/prepared tree SHA-256:
  `fd7389372f8ca3c10a56b3f6cc7271776a8efc2be9e4c603f93449c649d051fe`
  (source, prepared, and lock all equal; `main.tex` SHA-256
  `c66bf0445b06e36ffcf41e395780a7c129374b96352fd6f0b6a456eb4acf97bb`).
- Locked reference schedule: 3 passes, no external tools, reference PDF SHA-256
  `00f4aa3909e86300ee64a297a2df5932cfe8157faa1d026fa40bc152899eaee9`.

## Method (actual execution, no inference from the final pass)

A fresh candidate workdir was created under
`/home/philip/.cache/latex-rs-build-tmp/corpus-14517-aux-acceptance-2026-11-13/raw/candidate-work`
by copying **only** the pristine prepared source tree. Before the first pass the
recorded seed was exactly `00README.json`, `main.tex`, and the eight figure PDFs;
**no `.aux`, `.out`, PDF, or other reference/candidate auxiliary was seeded**.
The public `texbench.build.build` API ran the retained engine for the forced
reference schedule of three passes with `passes=3`, `run_tools=False`,
`external={}`, 120 s timeout per pass. Environment:
`SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`,
`TMPDIR=/var/tmp`, engine argv `lrs-vm -fmt=<lfmt> -interaction=nonstopmode main.tex`
(no shell escape). Each pass's public-policy auxiliary set
`.aux/.toc/.lof/.lot/.out/.bbl/.idx/.ind/.bcf/.nav/.snm` was captured as bytes,
hashed, and written to a per-pass snapshot directory; each pass log was copied
alongside it.

## Per-pass result

Reference intake records provide per-pass SHA-256 for `main.aux` and `main.out`
(the only suffixes present in every pass); final reference bytes are retained.
Candidate bytes were captured for all passes. Equality below is exact SHA-256
equality against those locked reference snapshots, not inference.

| pass | candidate suffixes | main.aux bytes / SHA-256 | main.out bytes / SHA-256 | vs reference |
|---|---|---|---|---|
| 1 | `.aux`, `.out` | 77881 / `08823944afbc62f5c90c8ddab81685867c2f767eed6782969671261d07a68067` | 14790 / `6ee6581a6675f585b3ea1b6c0bbf29d1f4b97490f8c48850cb5276d19790d3df` | match |
| 2 | `.aux`, `.out` | 77881 / `d0e219bd778d827ad0a55bdd6584cfd78eedbad7c9e76a79b15bc753594d7da3` | 14785 / `ecbcd43f6463c543ec2e6242f0e5086cdbc7dbe95fe6fd0430c6b2d5f20d0665` | match |
| 3 | `.aux`, `.out` | 77881 / `d0e219bd778d827ad0a55bdd6584cfd78eedbad7c9e76a79b15bc753594d7da3` | 14785 / `ecbcd43f6463c543ec2e6242f0e5086cdbc7dbe95fe6fd0430c6b2d5f20d0665` | match |

For every pass: no missing reference suffix, no extra candidate suffix, no hash
mismatch. The reference's pass-1 `main.aux`/`main.out` hashes differ from its
final hashes and the candidate reproduces the pass-1 hashes exactly; this is
the evidence that the final-only comparison previously could not show.
`main.aux` and `main.out` are stable from pass 2 onward.

All three engine invocations exited 0. No TeX errors (`^!` / fatal) were found
in any pass log or `main.log`. Final PDF: 80 pages, 1,840,793 bytes, SHA-256
`c18f53c4396dcbd4313ea1f3640bf0db811bd73541a8a28de39e9a4ae97d2217`,
matching the reviewed current-main strict gate+target pair. `pdfinfo` reports
the PDF valid, unencrypted, 80 pages. Only the expected `aliascnt` obsolescence
warning is present. Final PDF hashes differ from the pdfTeX reference PDF, as
expected between engines; auxiliary acceptance is against the locked schedule,
not PDF identity.

## Immutable checks

Before and after the run, all equal: binary `3b0d9e…fe95f`, format `32e813…7744d`,
reference `prepared/main.tex`, reference final `main.aux`/`main.out`/`main.pdf`,
`source-lock.json`, and `reference-results.json`. The pristine source/reference
tree was not modified; candidate output stayed outside git.

## Evidence and reproduction

Raw evidence (outside git, under HOME cache):
`/home/philip/.cache/latex-rs-build-tmp/corpus-14517-aux-acceptance-2026-11-13/`

- `run.py` SHA-256 `c848a3f20fb24e3fab751e717225c6362dc81c6a30d37f0a332649a42ef9e4c6`
- `result.json` SHA-256 `641fcb02c92f9bcadee88486d640992b5134ea4255c22ea3b3f1347190968e01`
- `raw/SHA256SUMS` SHA-256 `41f68bbed57f1302d8bb040271d15314e923b65a5bb018f298dc98d8ec458ee7`
  (26 files, excluding the manifest itself: per-pass snapshots/logs, final PDF, candidate logs)

Commands (from this worktree, `TMPDIR=/var/tmp` set by the driver):

```sh
BIN=/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm
FMT=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
sha256sum "$BIN" "$FMT"
# expected 3b0d9e…fe95f and 32e813…7744d
cd /home/philip/.cache/latex-rs-build-tmp/corpus-14517-aux-acceptance-2026-11-13
python3 run.py
sha256sum raw/candidate-work/main.pdf
# expected c18f53c4396dcbd4313ea1f3640bf0db811bd73541a8a28de39e9a4ae97d2217
```

## Boundary

This is one actual current-main 3-pass run for one case. The held ligature
candidate `1acef17` remains HELD pending explicit USER decision; nothing here
approves or infers approval of it. No full-suite, other-case, reference-engine,
Rust-build, harness/format/source/golden change, or performance campaign was
run.

Manager verification: all 26 raw artifact hashes and the final PDF hash
checked. The original manifest included its own prior hash; that self-entry
was removed and the manifest hash above updated. Source, logs, snapshots
and PDF bytes are unchanged.
