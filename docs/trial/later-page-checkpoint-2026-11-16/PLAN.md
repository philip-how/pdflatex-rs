# Plan — one later-page checkpoint

Predeclared 2026-11-16 (actual UTC ~16:11Z) after reading the manager notes,
updated root implementation plan and the prior edited-suffix assessment.

## Question

Does one complete checkpoint later in the retained 27-page 02010 document
remove the dominant remaining page work while preserving every current edited-
reuse invariant?

## Rows

1. 02010 warm aux, test-only `AfterShipout(1)`.
2. 02010 warm aux, `AfterShipout(10)`.
3. 02010 warm aux, `AfterShipout(20)` — also carries the changed-prefix and
   changed-cached-dependency refusal controls.
4. 02010 warm aux, `AfterShipout(25)`.
5. Genuine hyperref pass-2 page-1 control with PNG/JPEG/imported PDF.

Each row uses the unmodified original source at capture and writes the existing
actual end-suffix insertion after capture. Exactly one complete snapshot is
retained per row. No marker or edit is moved, no cursor is reset and no guard is
weakened to obtain acceptance.

## Method

- Test-only boundary variant at the existing safe top-of-`main_control` pause;
  no production boundary extension. Complete typed deep-copy snapshot,
  admission, derivation, guard, continuation and commit paths unchanged.
- One persistent tracked Session and one immutable snapshot per row, same cwd.
- Branch and clean start from identical immutable aux/out/image/import bytes,
  lengths, mtimes and inodes; reset in place between samples; automated guard
  before every admission.
- `2` warmups + `n=7`, CPU3, release, canonical target, serial,
  `CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`, fixed clock, captured terminal,
  closed stdin, `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC
  LC_ALL=C`.
- Primary phase/e2e timing in the uninstrumented build. Taps are a separate
  instrumented build for attribution only.
- Clean comparison is the edited in-memory artifact map captured before commit.
  Full PDF/log/aux/out and terminal equality; prefix proof; second distinct edit
  from the same snapshot; uncommitted and committed durable inventories.
- Persistent untracked Session clean baseline (new attempt each sample) plus a
  separately reported fresh-Session clean cost and one-time setup/capture.
- Negative controls: changed consumed prefix and changed cached dependency.
- Retain source cursor, raw prefix length/hash, edit byte offset, ledger entries
  and overflow flag for every row; record honest refusal if unavailable.
- No COW/fork/daemon/preview/public API/automatic selection/multi-checkpoint
  retention; no full suite/corpus/reference/format campaign.

## Stop

90–120 min target, 150 min cap, well before 2026-11-17T00:55Z paid buffer.
Canonical target only; stop before 1.5 GiB free. No root cleanup or concurrent
timing expected.
