# Failed/development runs — retained honestly

All runs below executed the frozen debug libtest directly. Transcripts of all
executions are in `commands/test-execution.log`; the OUT trees, executed
helper binaries, their freeze hashes and `--list` outputs are retained under
`/var/tmp/lrs-edited-preview-diagnostic-2026-11-18-1012/failed-runs/`.

## 10:25:01Z — warm baseline pass 1 failed (both tests)

`warm baseline pass 1 failed`: the baseline warm directory contained only
`main.tex`; `loom.png` and `embedded.pdf` were not copied into it before the
declared warm passes, so the ordinary article run exited with failure. Honest
fixture-setup defect. Fixed by copying both assets into the baseline directory
before warming. No fixture semantics, guard, profile, renderer flag or
acceptance criterion was weakened.

Executed helper: sha256
`f01227ab588ec5cc288966659491fd469a5b2085a482576b5a7e56f838d39d18`
(109,556,504 bytes, frozen 10:24:54Z, 542 names).

## 10:28:01Z — pause edited owner: AlreadyFinished (both tests)

`instantiate_edited` returns a branch already Paused at EndPreamble; the
initial-run API `try_run_until` refuses it. Correct existing continuation API:
`try_continue_until(ShippedPageTarget)`. Test-side sequencing defect only; the
engine, guards and fixture were untouched.

Executed helper: sha256
`4f5d210e116988cf5afd67b4ab1e8b8ad1fc8b0d3b1c65d9289c0d94f48f8a87`
(109,526,640 bytes, frozen 10:28:13Z, 542 names).

## 10:32:01Z — PASS

Both tests green on the helper pinned in `SOURCE-PINS.txt`; see `REPORT.md`.

No silent skips: with `LRS_EDITED_PREVIEW_PROOF` set, a missing genuine format
or precondition panics loudly; the passing execution used the pinned genuine
format directly.
