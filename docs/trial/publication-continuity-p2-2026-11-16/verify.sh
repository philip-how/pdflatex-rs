#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
sha256sum -c MANIFEST.sha256 >/dev/null
for pair in p0:oracle0 e1:oracle1 e2:oracle2; do
  candidate=${pair%%:*}
  oracle=${pair##*:}
  diff -u <(cut -f2- "evidence/proof/$oracle/summary.txt") \
    <(cut -f2- "evidence/proof/$candidate/summary.txt") >/dev/null
  test -s "evidence/proof/$candidate/durable.tsv"
  test -s "evidence/proof/$candidate/prepass.tsv"
done
grep -qx 'PREFIX-SIDE' evidence/proof/p0/main.side
grep -q 'EDITION-0-SEED-INPUT' evidence/proof/p0/main.side
grep -q 'EDITION-1-SEED-INPUT' evidence/proof/e1/main.side
grep -q 'EDITION-2-SEED-INPUT' evidence/proof/e2/main.side
grep -q 'Second page text\.' evidence/proof/p0/pdf-text.txt
grep -q 'Second page edited text\.' evidence/proof/e1/pdf-text.txt
grep -q 'Second page alternate text\.' evidence/proof/e2/pdf-text.txt
test "$(grep -c 'session::continuity_tests::' evidence/test-list.txt)" -eq 31
test "$(grep -c ': test$' evidence/test-list.txt)" -eq 442
grep -q 'test result: ok. 31 passed; 0 failed' evidence/focused-stdout.txt
echo "P2 continuity proof packet verified"
