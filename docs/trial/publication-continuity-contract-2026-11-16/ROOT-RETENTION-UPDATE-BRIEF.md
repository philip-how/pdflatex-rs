# Next design slice: bounded selection on accepted repeated publication

Accepted executable source c8a03d16+comment381, crates4dd5a417,770/0/66/schema33.
Publication continuity+FieldSensitive now supports tested repeated realaux edits
without output resets. Earlier checkpoint-selection-design-2026-11-16 is a
PROPOSAL on older699 source: its one-publication limitation is stale after these
accepted changes. Do not import old source or treat old assumptions as current.

Root defers speculative duplicate batching now. Attribution3c94 corrected report
shows fresh readset replay and branch destruction, not own writes, dominate
commit. Proposed2.2ms reduction is an average-cost apportionment estimate, NOT
an observed win/strict ceiling. A small fixed-cost experiment can be revisited
later; near-term product progress is choosing an already-proven nearby snapshot
rather than asking callers to choose page25 manually. No validation is waived.

Docs/source-reading ONLY, NO builds/timing/source edits. Update the smallest
coherent private bounded-count retention+selection contract against actual
770 source. Existing original owner may progressively pause/capture requested
pages; pool holds a caller-supplied positive COUNT, no RSS/byte budget or
automatic cadence. Bind same Session/job/main source version/original run;
exclude edited descendants. Identify exact existing fields and missing types
for RunToken/lineage; don't assume capture_id is a run id. Runtime guards,
semantic readsets and mutable verified publication world remain their owners.

Index only orders/rejects candidates by consumed/buffered raw prefix and other
immutable identity hints. Every returned selection MUST pass unchanged full
admit_main_suffix_edit; no index/hash/path/history shortcut is admission.
After our own publication, captures are immutable but admission uses latest
verified owner/request/head/current world; never compare captured publication
head for equality merely because it is older. Semantic aux/input changes still
invalidate old captures and require fresh pass/C2. No adopting arbitrary disk.

Map deterministic ranking/ties/eviction and count cap; no redundant whole-VM
clone during selection, no unbounded failed-validator loops. Explain lease
lifetime if pool is cleared/evicted between admission and instantiate/commit;
stale head/request and late changes remain guarded. Typed NeedsClean versus
NeedsNewSession/unsupported/wrong-run distinctions, no automatic clean compile,
external tool or output-directory reset. Same-byte wrong job/source/session,
edited descendant/new-run, raw-main utility, read-ahead, all-prefix mismatch,
stale lease/id, overflow, capacity/eviction/clear, source/aux/lookup/tamper/root
and post-selection commit-poison cases need explicit ownership and tests.

First future proof: one original owner captures a bounded manual set (e.g.
page1/10/20/25), original publication, several edits at differing unread suffix
positions, latest admissible snapshot selected through unchanged validator,
per-pass actual-preinput independent clean oracle exact output/terminal/status/
publication with no resets. Include changed semantic aux invalidation/fresh
pass, prefix-screened failure and older valid fallback. Separate selector
correctness/benefit from memory/RSS claims. Capacity2–4 is a hypothesis, not
measured product policy; direct copying accepted baseline, no COW/poolallocator.

Return concise current contract+exact seam map+smallest coherent implementation
and proof plan, blocker/unknowns explicitly. No source GO or implementation yet,
no public API/daemon/editor preview/auto-cadence/schema/performance claim. No
Arena/children/models. Root decides the next engineering brief after reading.

Storage floor was breached by preceding measurement despite pre-build checks.
Root stopped builds/reclaimed only inactive rlib/rmeta2051065097B,311 executable/
format pins unchanged; record fifteenth.json. Free~3.45GB after cleanup. This
slice needs NO build. Future builds require at least3GiB headroom AND realistic
peak+artifact allowance, checks before each build/run/evidence stage, and hard
STOPBEFORE1.5GiB; don't infer pre-build-only compliance. Preserve all source,
history/proofs/frozen helpers/formats. Same pricing guard verified before launch.
