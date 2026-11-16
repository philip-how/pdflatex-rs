# Root acceptance of the private edited-suffix feature

Accepted source/tests: `cf3a3f7220e1be47e7f366e1c921f4e714d978a0`.
Final independent focused GO: candidate `a3dbf368b58580bfab5eb686b87c40d5e8fd9364`; identical crates tree `bd63056cc2dc0829352682e3c4704ca39bcae5ae`.

The original coherent feature review at c3fd5968 found two P1 lookup/commit defects. Root repair 1c1e5845 added per-request late identities and complete fresh search. The next independent recheck confirmed both P1 cases closed, but found a stable non-UTF-8 suffix-selection regression. Root repair cf3a3f72 now shares the actual byte lookup policy and selected result between validators. Final independent recheck b21df0f2 approves that exact repair within the existing private fixed-clock profile, with no material findings: 35 edit tests, 13 observation tests, ordinary lookup/decoy controls, 21 semantic executions (9 successful exact publications and 12 intended refusals with unchanged durable files).

Root accepts the complete feature with these closures and the unchanged original scope. Supplied final full suite is 687/0/66, including the seven actual snapshot proofs under LRS_SNAPSHOT_PROOF=1 and format-reload/trace checks. No source changed after that run. No additional suite is needed for a documentation-only merge.

What is now private compiled support: opt-in observation before reads, exact unread-main-prefix admission bound to one immutable snapshot, independent edited branch instantiation, fresh resolver view, runtime dependency guard, and typed commit refusal before publication. Actual edited continuation covers plain disk/memory, hyperref with images/imports and second-pass aux/out, and 02010 warm aux. Root paused-status metadata fix is included.

This is not a public editor or automatic fallback. Fixed clock/captured terminal/closed stdin/session baseline and source/lookup limits remain; main raw observations and second opens can refuse; new outside-root packages can refuse. No global filesystem freeze, race-free or crash-atomic publication claim. No new timing, corpus, reference or format build was run. Schema 33, 106 verified corpus passes plus accepted 14505/08149, and font-six-only deferral are unchanged.

Next step is a bounded release measurement of the reviewed real path: admission, complete branch instantiation, continuation and commit, versus a clean edited compile from identical pass inputs. Measure current dependency-validation and local-root costs before changing copying/sharing or building a daemon/preview.
