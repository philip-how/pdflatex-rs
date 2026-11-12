# Corpus expansion, stage 1 (2026-11-13)

Status: **preparation + small pilot, not milestone-4 acceptance.**  This work
catalogues a broader candidate inventory, pins and reference-tests a first
batch, and runs a small native-vs-pdfLaTeX pilot.  It does not claim the
100-document corpus, TRIP/e-TRIP, gate changes, or engine fixes.

## Scope and provenance

- Branch head: pilot ran at `52493a0` (`t3/expand-real-document-corpus`);
  the final branch head merges the latest docs-only `origin/tex-engine-trial`
  checkpoint.  Engine runtime source is unchanged from `f1be957`/`170eddf`
  (`git diff f1be957..HEAD -- crates Cargo.toml Cargo.lock vendor scripts` is
  empty).  No engine, harness, Cargo, vendor, normalizer, golden or PLAN edits.
- Reference: pinned `pdflatex` 3.141592653-2.6-1.40.29 (TeX Live 2026),
  `-no-shell-escape`, harness pass/external-tool policy unchanged.
- Candidate: existing release binary
  `/home/philip/.t3/worktrees/latex-rs/t3-01834334/target/release/lrs-vm`.
  Manager verified SHA-256
  `1be3215aa5cc47af5e6c15e9cc11c4362ad5d33b7e66c2b15b4f388269f657e6`,
  exactly matching the reviewed checkpoint. Its SHA-1 is
  `aca3f66c1f26c1669e36863dab4aadff69badeee`. The worker compared different
  hash algorithms and incorrectly reported the expected binary absent;
  there was no binary mismatch. No fresh build was made. Format SHA-256:
  `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
- Raw archives, extracted trees, logs and PDFs are under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage1-2026-11-13/`; only the
  small manifests/report/commands are versioned here.

## Inventory (actual counts)

- **100 arXiv metadata candidates** catalogued: 20 selected classic papers
  (downloaded/pinned/reference-tested) plus 80 recent samples across cs.LG,
  cs.CL, math.NT, stat.ME and eess.AS.  The 80 are metadata-only and are
  **not** reference-ready.
- **3 official CTAN examples** added: beamer (Darmstadt conference talk),
  KOMA-Script book remark-box, and Elsevier `elsarticle` numbered template.
- **23 sources pinned and tree-hashed** (20 arXiv archives + 3 CTAN files).
- **13 new documents are reference-ready** (pinned pdfLaTeX actually compiles
  through the harness, stable passes, external tools where needed):
  10 arXiv + 3 CTAN.  The other 10 arXiv candidates are
  **reference-unavailable** with recorded reasons below.
- Existing 8 pinned papers and 5 generated smoke fixtures are excluded from
  these new counts and were not rerun.

Selection was deliberately not "smallest successes": it covers article,
book, beamer, KOMA and Elsevier classes; math, tables, floats, figures,
references, BibTeX, color, overlays and images.  No generated variants,
duplicate versions, minimal edits or synthetic package probes were counted.

## Reference-ready new documents (13)

| id | class | features | pages |
|---|---|---|---|
| ctan-elsarticle-template-num | elsarticle | math, table, image, refs | 4 |
| ctan-koma-book-remarkbox | book/KOMA | floats, TOC/LOF | 10 |
| ctan-beamer-conference-talk | beamer | theme, overlays, color | 31 |
| dropout (1207.0580v1) | article | math, images, bib | 18 |
| dcgan (1511.06434v2) | article | images, math, bib | 16 |
| vae (1312.6114v11) | article | math, figures, tables | 14 |
| dqn (1312.5602v1) | article | math, figures, bib | 9 |
| mobilenets (1704.04861v1) | article | tables, figures, math | 9 |
| nmt-attention (1409.0473v7) | article | math, figures, bib | 15 |
| ppo (1707.06347v2) | article | math, tables, figures | 12 |
| ulmfit (1801.06146v5) | article | tables, figures, bib | 12 |
| ddpm (2006.11239v2) | article | math, images, tables | 25 |
| densenet (1608.06993v5) | article | tables, figures, math | 9 |

## Native pilot (13 cases, 184 pages, 32 reference passes)

Measured through the existing public `texbench.runner.run`; every candidate
ran exactly the reference pass count and received the same BibTeX/index bytes.

- **11/13 gate + normalized-stream target + every-pass aux pass**.
- **12/13 target pass**; **13/13 aux pass** (zero auxiliary differences).
- **2/13 differ**: beamer (gate + target) and DenseNet (gate only).
- Source trees and prepared trees were identical for both engines; a full
  replay of `elsarticle-template-num` reproduced the same source/prepared
  hashes and the same reference/candidate PDF SHA-256 values.

## First native blockers (minimal ordinary evidence)

1. **Beamer/PGF transparency resource allocation.**  The Darmstadt title page
   leaves an extra candidate `/ExtGState//pgfsmask1050` (SMask BBox
   318.142 x 88.4) absent from the reference, and the content stream names the
   same mask `/pgfsmask68` (reference) vs `/pgfsmask67` (candidate), first
   token difference at byte 539.  Minimal ordinary excerpt (official theme,
   title page only):

   ```tex
   \documentclass{beamer}
   \usetheme{Darmstadt}
   \title[Block Partitioning]{On the Complexity of SNP Block Partitioning}
   \author[Gramm, Hartman]{Jens~Gramm \and Tzvika~Hartman}
   \institute[T\"ubingen]{Universit\"at T\"ubingen, Germany}
   \date[WABI 2006]{Workshop on Algorithms in Bioinformatics, 2006}
   \begin{document}\begin{frame}\titlepage\end{frame}\end{document}
   ```

   Result: gate false, target false; extra `/pgfsmask19`, first token
   `/pgfsmask20` vs `/pgfsmask19` (byte 537).  Likely one root cause: unused
   transparency resources and a counter offset in PGF mask naming.

2. **Included-PDF form `/PTEX.InfoDict` date mapping.**  DenseNet page 3/6
   fails the gate only, at
   `/render_resources/forms[0]/properties//PTEX.InfoDict//ModDate/string_hex`:
   reference `D:20160819212342-04'00'`, candidate
   `D:20160819212327-04'00'`.  The source figure `denseNet.pdf` has
   CreationDate 21:23:27 and ModDate 21:23:42; the reference copies the
   source ModDate, while the candidate reproduces the CreationDate in that
   field.  Minimal ordinary excerpt using the paper's own figure:

   ```tex
   \documentclass{article}
   \usepackage{graphicx}
   \begin{document}\includegraphics[width=4cm]{denseNet.pdf}\end{document}
   ```

   Result: gate false, target true, same form-InfoDict difference.  This is a
   metadata-copy bug, not a page-content difference.

## Reference-unavailable candidates (10, not native failures)

| id | reason |
|---|---|
| 1301.3781 word2vec | BibTeX database `strings.bib` absent from archive |
| 1502.03167 batch-norm | `\theHalgorithm` already defined (same class as GAN compile fix) |
| 1405.5397 GloVe | EPS needs `epstopdf`; `-no-shell-escape` leaves missing PDF |
| 1409.3215 seq2seq | same EPS/no-shell-escape issue (`Diagram1`) |
| 1406.1078 RNN enc-dec | local `etoolbox.sty` conflicts with installed package |
| 1607.06450 layer-norm | BibTeX database `ln_biblio.bib` absent |
| 1907.11692 RoBERTa | `acl2019.sty` patch failed against installed LaTeX |
| 1310.4546 word2vec-neg | missing `skip` image |
| 1507.06228 highway | missing `nth.sty` |
| 1505.04597 U-Net | missing `llncs.cls` |

No broad TinyTeX package installation was attempted.  Missing package/class
or Xe/Lua-only sources are recorded as reference-unavailable, not as native
failures; none was forced to pass.

## Reproducibility and retained evidence

- `sources.lock.json` pins every downloaded source; all 20 arXiv archive
  SHA-256 values and all 23 source-tree/file hashes were re-verified.
- `pilot.json` records per-case source/prepared tree hashes, pass counts,
  page counts, gate/target/aux status, and reference/candidate PDF SHA-256.
- `run_pilot.py` verifies source trees and replays selected cases only through
  the existing public runner; `commands.sh` shows the exact commands.
- Raw evidence: `.../pilot-run/`, `.../pilot-run-2/`, `.../pilot-run-3/`,
  `.../reference-work/` under the `/home` cache path above.

## Excluded / not claimed

- The 80 metadata-only arXiv entries are inventory, not compiled documents.
- Existing 8 papers + 5 smokes remain separate from these new counts; the 8
  real papers plus the 13 new ones give 21 reference-ready real documents, so
  milestone 4 still needs about 79 more non-duplicate documents and engine
  work.  This is not a 100-document exit claim.
- No timing/performance claim, no goldens/gate change, no source patches,
  stubs, calibration or forced passes.
- IEEE-like/LLNCS-style sources remain catalogued but reference-unavailable
  because the required classes are not installed.
