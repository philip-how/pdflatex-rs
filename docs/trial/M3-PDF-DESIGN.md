# M3 PDF backend: design and `lrs-pdf` reuse audit

Status: **WIP outline**, no implementation. This document is the design
input for the manager's Sol-high review before any M3 backend code is
assigned. It does not modify `PLAN.md`, engine source, tests, or the active
M2e pagebuilder branch.

Branch: `t3/2cc3058c`, based on the reviewed `dd6597e` tree
(`PASSING=265`, format schema 10). Only this document is intended to be
committed.

## 1. Scope and non-goals

- Native Rust shipout/PDF writer for `lrs-vm`; no `pdftex` subprocess in
  production.
- Lossless consumption of TeX boxes and whatsits, with explicit ownership.
- Audit what in `crates/lrs-pdf` can be reused, what needs isolation, and
  what is tied to the old `lrs-layout` document model/calibration/float
  positioning.
- First reviewable slice: rules, basic Type1 glyphs, h/vboxes, and
  line-broken text with genuine PDF output. Everything else gets an
  explicit later layer.

## 2. Verified findings (source + live probes)

TBD.

## 3. Reuse matrix for `crates/lrs-pdf`

TBD.

## 4. Proposed module/API contract

TBD.

## 5. Coordinate and rounding boundary

TBD.

## 6. Traversal, ownership, and error paths

TBD.

## 7. Pagebuilder/output/dead-cycle boundary

TBD.

## 8. Fonts, encodings, and ToUnicode

TBD.

## 9. Resources, output mode, metadata, reproducibility, later features

TBD.

## 10. First implementation milestone and ordering

TBD.

## 11. Smoke sources and oracle commands

TBD.

## 12. Open questions for M2e/manager

TBD.

## 13. Evidence and available tools

TBD.
