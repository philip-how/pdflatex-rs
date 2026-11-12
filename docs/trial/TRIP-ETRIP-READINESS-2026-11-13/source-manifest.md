# Locked source/protocol manifest — TRIP/e-TRIP readiness, 2026-11-13

No upstream test sources or master logs are committed here. Small text
sources and preflight logs are retained outside git at:
`~/.cache/latex-rs-build-tmp/trip-etrip-readiness-2026-11-13/`

## Canonical TRIP (present in reviewed spec checkout)

Directory: `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/triptrap/`
Authority: public-domain TeX Live `triptrap/README`, `tripman.tex`,
`trip.diffs`.

| file | bytes | SHA-256 |
|---|---:|---|
| trip.tex | 22677 | 15f15c2ca1470085299056ec89dea5f51e9fe9303ef25581b2f2eaf7809ae97b |
| trip.pl | 16990 | 93b38cc794f0c4a462667e25ef34a83552cbcdd62a42b10f739a431166525a79 |
| tripin.log | 12900 | ba01328756a8901d7c38162c9012014e9540322bf0963e105286f2a6ccb494cc |
| trip.log | 184018 | 61a653523bdccab9fd3f9aa61d170d0198c322c951938327b7daef9b70f26d8b |
| trip.typ | 18060 | 64efc62b962c592c2973f8c45a78e9e5d473f8b9da53ee53bc275a98041675cc |
| trip.fot | 2445 | 89e275ac12d025c06022e8dd6eb556b765954af2654b39ac2fbd451cf631b370 |
| tripos.tex | 59 | ea7447c7a8f2de278d2f84474f22c48c9d8a0059d7e16edd578d0bbe7077b47f |
| trip.diffs | 7641 | a9ddd6488f3ca73f0a1c6dfd028173b3530fe0b4e374dfd61ad9321c325f0916 |
| README | 4902 | c692aeebbcc9d87b945d4c3e0d919399d55b4db636c9a2b34afe0b75343b79bc |

Web sources in `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/`:
`pdftex.web` a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6
(matches required pin), `tex.web`
c62ab513ef167e93f71a23bd34f311e243210afd7c7a0f9b779614b71e398324, `etex.ch`
b102df60c3c2535711e384be7aafe1f6b4e3bd0558864bb5b67c88e17120e02e.

## Official e-TRIP primary source (CTAN obsolete e-TeX V2 site)

Base URL: `https://mirrors.ctan.org/obsolete/systems/e-tex/v2/etrip/`
Local copies: `~/.cache/latex-rs-build-tmp/trip-etrip-readiness-2026-11-13/etrip-src/`

| file | bytes | SHA-256 |
|---|---:|---|
| etrip.tex | 45986 | d26a8f6ebe0da761a30f6b9fdd14dcf879e7505731bb3c4c895cedb60082ae2f |
| etrip.pl | 17823 | a11fb449acaab682cc1492b3767f7dc2ec52def135d0babc4752e3a65d94113f |
| etripin.log | 1417 | 4da194f5574a37eadf0fcfac4ec1b477474406076db570a302f4abcdafc22363 |
| etrip.log | 114623 | 0e484529c85e21352a38cda3520f8e9b74454770952bb00d79ccd54cbae12f00 |
| etrip.typ | 586 | 0c8fce1dd4c9b867cc5534f06497ec8ba9e9e4effa80790de5a62d79e7a2351f |
| etrip.fot | 1181 | 91d7c869f3d50d4e1cd82d7da47c605617149abc4f0f6cc4d03986e8b8b08504 |
| etrip.out | 41 | 4e35f0380c9eb0c2b61e3398ad6e508632654a94c14ba760792a9ab994413aca |
| etripman.tex | 19015 | 040a4f339a83441317381b5a896e400e5fb3d5b3ca98d452d90d9b1830a2b102 |

These are e-TeX 2.0 masters (1998); the pinned engine reports e-TeX
revision 2.6.

## Pinned engines

| engine | version | SHA-256 |
|---|---|---|
| TinyTeX pdftex | 3.141592653-2.6-1.40.29 (TeX Live 2026) | 1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b |
| reviewed lrs-vm release | checkpoint f1be957/52493a0 | 1be3215aa5cc47af5e6c15e9cc11c4362ad5d33b7e66c2b15b4f388269f657e6 |

`lrs-vm` binary path:
`/home/philip/.t3/worktrees/latex-rs/t3-01834334/target/release/lrs-vm`.

## Preflight status (not acceptance)

- `pdftex -output-format=dvi` supports DVI (`pdftex --help`).
- TRIP INITEX pass: source executes, but `trip.tfm` is absent; TFM lookups
  fail, kpathsea attempts `mktextfm`, dump has 0 preloaded fonts. Invalid
  configuration. Logs: `preflight/trip-preflight/`.
- e-TRIP INITEX pass: unmodified source detects e-TeX 2.6 and prints
  “Emergency stop: I have expected e-TeX v3.14159-2.0…”; exits 0 via
  `\end`, no pages. Logs: `preflight/etrip-preflight/`.
- `pltotf`, `tftopl`, `dvitype` and `trip.tfm`/`etrip.tfm` are absent from
  the pinned TinyTeX profile.
- Native `lrs-vm` has no DVI output path; shipout rejects `\pdfoutput<=0`
  (`crates/lrs-vm/src/pdf/shipout.rs:116-118`).
