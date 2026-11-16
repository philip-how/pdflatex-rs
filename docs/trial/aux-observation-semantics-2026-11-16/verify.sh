#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
sha256sum -c MANIFEST.sha256 >/dev/null
grep -q 'generic metadata' REPORT.md
grep -q 'FieldSensitive' SOURCE-MAP.md
grep -q 'no `\\nofiles`' PROOF-PLAN.md
echo "aux-observation-semantics packet verified"
