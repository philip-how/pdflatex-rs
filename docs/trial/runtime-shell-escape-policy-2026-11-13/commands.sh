#!/bin/sh
# Runtime shell-escape repair: exact commands used for the 2026-11-13 proof.
# Run from the repository root.  Raw output stays outside git.
set -eu
export TMPDIR=/var/tmp
CARGO="$HOME/.cargo/bin/cargo"

# 1. Build the candidate from the repair head (debug, jobs=1).
"$CARGO" build -j1 -p lrs-vm

# 2. Process CLI / format-lifetime / hardwrap tests (also part of the full run).
"$CARGO" test -j1 -p lrs-vm --test shell_escape

# 3. Full native suite, once, on final source.
"$CARGO" test -j1 -p lrs-vm -p lrs-kpse

# 4. Python harness checks after the public vm adapter change.
(cd bench/texbench && python3 -m unittest discover -s tests)

# 5. Corrected two-case Tufte replay (locked reference intake reused; no
#    reference rerun).  Candidate and REFERENCE both pass -no-shell-escape.
python3 docs/trial/runtime-shell-escape-policy-2026-11-13/run_tufte_corrected.py

# Expected proof points:
# - CLI: default \pdfshellescape=2; -no-shell-escape/--no-shell-escape/
#   -disable-write18/--disable-write18 -> 0; explicit -shell-restricted -> 2;
#   enable/disable follows option order; -shell-restricted is sticky.
#   A final unrestricted mode fails explicitly (no execution support).
# - A format dumped with either policy loads under the launch policy.
# - Minimal hardwrap-style \ifnum\pdfshellescape>0 probe skips the pipe with
#   -no-shell-escape, while a real pipe under the restricted default fails
#   explicitly instead of being reported as a missing file.
# - Tufte pass 1 now honours the disabled profile; the next error is the
#   independent microtype \letterspacefont/\tagcode gap.  No gate/target/aux
#   result is claimed for either Tufte case.
