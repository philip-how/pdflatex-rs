#!/usr/bin/env bash
# Read-only reproduction of the facts in this bundle.  No build, no timing.
set -euo pipefail

root=$(git rev-parse --show-toplevel)
cd "$root"

PROFILE=${PROFILE:-$HOME/.cache/latex-rs-perf-reviewed-current-2026-11-15/bin/lrs-vm-profile}
ORDINARY=${ORDINARY:-$HOME/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate}
FORMAT=${FORMAT:-$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt}
BUNDLE=docs/trial/macro-runtime-cost-research-2026-11-15

echo "== actual UTC"
date -u

echo "== pins"
sha256sum "$ORDINARY" "$FORMAT" "$PROFILE"
stat -c '%s %n' "$ORDINARY" "$FORMAT" "$PROFILE"

echo "== source identity 55508c37..8efa96c0 (empty means byte-identical)"
git diff --exit-code 55508c37..8efa96c0 -- \
  crates/lrs-vm/src/input.rs \
  crates/lrs-vm/src/cond.rs \
  crates/lrs-vm/src/eqtb.rs \
  crates/lrs-vm/src/token.rs \
  crates/lrs-vm/src/expand.rs && echo "identical"

echo "== ifx counter row"
python3 - <<'PY'
import json
p='docs/trial/performance-reviewed-current-2026-11-15/raw/getnext-counters.json'
d=json.load(open(p))
for case in ('macro-ifx','macro-csname','arxiv-2611.14493','arxiv-2401.02010'):
    print(case, d['runs'][case]['counts'])
PY

echo "== macro-call/argument counters"
for case in arxiv-2611.14493 arxiv-2401.02010 long macro-ifx macro-csname; do
  f=docs/trial/performance-macro-argument-copy-2026-11-15/evidence/counters/after-$case.counters.txt
  echo "-- $case"
  grep -E 'MACRO_CALLS|MACRO_ARGS|PARAM_TOKENS|PSTACK_PUSHES' "$f" || true
done

echo "== token-list totals"
python3 - <<'PY'
import json
p='docs/trial/performance-reviewed-current-2026-11-15/raw/token-list-counters.json'
d=json.load(open(p))
for case in ('long','macro-csname','macro-ifx','arxiv-2611.14493','arxiv-2401.02010'):
    c=d['runs'][case]['counts']
    print(case, c)
PY

echo "== back_list site histogram rows"
grep -P '^2\t' docs/trial/token-list-ownership-research-2026-11-15/raw/tl-site-summary-arxiv-2611.14493.tsv
grep -P '^2\t' docs/trial/token-list-ownership-research-2026-11-15/raw/tl-site-summary-arxiv-2401.02010.tsv

echo "== coarse macro_call-context profile check (nm only; not the DWARF leaf table)"
python3 "$BUNDLE/inspect_profile.py" "$PROFILE" \
  docs/trial/performance-reviewed-current-2026-11-15/profile/raw/arxiv-2611.14493 \
  docs/trial/performance-reviewed-current-2026-11-15/profile/raw/arxiv-2401.02010 \
  docs/trial/performance-reviewed-current-2026-11-15/profile/raw/macro-ifx

echo "== production/test/source tail unchanged"
git status --porcelain -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo docs/trial/MANAGER-NOTES.md docs/trial/PLAN.md
