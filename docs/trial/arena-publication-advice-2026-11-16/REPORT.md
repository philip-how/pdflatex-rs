# Repeated published edits: separate input meaning from publication ownership

**Strategic Arena advisory #1 of the three additional sessions; two remain. Advice, not source approval.** Targeted source/docs inspection only. The supplied reference is source `35b1c2c0`, parent `10304b1d`, 699/0/66, schema 33; these were not independently rebuilt or hashed.

## 1. Decision

Choose **one document/job publication owner, verified publication receipts, and immutable semantic readsets**. Keep the real filesystem as the input authority for exact passes. Do **not** start with a general immutable virtual filesystem, an aux-specific exemption, or a new checkpoint profile/index hierarchy.

A successful publication proves **who changed the durable world**, not that an old prefix means the same thing in the new world. Reconcile our own physical writes; separately validate everything the captured prefix actually observed. Changed aux input can legitimately require replay from before its read—usually a fresh pass/recheckpoint. No version identifier can repair already-executed TeX state.

The first useful slice is **one retained original checkpoint surviving multiple genuine publications**, not a selector. Stable-input text edits should reuse it repeatedly; input-advancing edits should fall back honestly. This closes the present editor-loop gap without promising that every late edit retains the measured page-25 advantage.

### Source-backed reasons

- [`edit.rs:1052`](/home/philip/.t3/worktrees/latex-rs/t3-2f6c169e-768aa7beacca02b0/crates/lrs-vm/src/session/edit.rs:1052) compares every local entry except main source. That baseline currently serves both conservative future-read coverage and durable freshness; those questions now need separation.
- Event-time ownership already exists in [`observation.rs:127`](/home/philip/.t3/worktrees/latex-rs/t3-2f6c169e-768aa7beacca02b0/crates/lrs-vm/src/session/observation.rs:127) and [`io.rs:639`](/home/philip/.t3/worktrees/latex-rs/t3-2f6c169e-768aa7beacca02b0/crates/lrs-vm/src/session/io.rs:639). Preserve it. Pre-openout reads do not become internal merely because the same pathname is subsequently written.
- **A second blocker exists beyond local validation:** retained output entries contain old target inode/type/absence preconditions, checked by [`io.rs:1736`](/home/philip/.t3/worktrees/latex-rs/t3-2f6c169e-768aa7beacca02b0/crates/lrs-vm/src/session/io.rs:1736). An output absent at capture but created by our first commit can make the next commit fail even after baseline reconciliation.
- [`io.rs:1890`](/home/philip/.t3/worktrees/latex-rs/t3-2f6c169e-768aa7beacca02b0/crates/lrs-vm/src/session/io.rs:1890) is the real publication seam. `Committed` currently reports paths/lengths, not a sufficient ownership receipt. The observation called `Published` for PDF is recorded while staging PDF bytes, before durable commit; it is not such a receipt.

## 2. Minimal ownership contract

Use two bindings, not a tower: **the checkpoint's immutable observed history** and **the document's current authorized publication head**. Scope the owner to the Session, canonical source/origin, actual job and output namespace. Keep existing capture-token binding. A run token can help diagnostics but should not replace semantic validation or forbid otherwise-valid reuse across publications.

**A. One expected durable world.** The document owner maintains the expected local baseline and a monotonic publication serial—not an attempt's per-output write generation. Keep today's bounded root validation initially. At admission and before publication, verify this world; check main source separately against the requested edit. After successful writes, advance expectations only by the verified delta: identities, bytes, metadata, entry creation and affected directories. Bind canonical targets and entry spellings, not extensions. Uncovered outputs require explicit binding or refusal.

Do not rescan and adopt whatever happens to be on disk as the next trusted baseline. Unexpected changes remain external changes—even to our log/PDF. Preserve ordinary publication order and link behavior. A partial commit or inability to establish the post-state makes continuity unknown: invalidate the head/checkpoints and require explicit rescan/fresh compilation, not rollback or invented ownership.

**B. Validate meaning independently.** Keep existing main-suffix admission; revalidate all other captured external reads/stats/open-inputs and lookups against the current pass-input world. Preserve raw bytes/ranges/digests, lookup origin/precedence, absences and identity/alias checks. Self-publication never permits skipping these observations.

Consequences:

- Aux read as `A`, then published as `B`: the checkpoint is invalid for a fresh pass reading `B` if the captured observations differ.
- A negative lookup now satisfied by our own new output is still a semantic change. This includes local shadows of distribution files, not just aux/out.
- Identical aux bytes with a changed mtime may remain compatible when no external stat observed that mtime; an actual metadata observation still invalidates. Do not reset timestamps or rewrite the receipt to claim equality.
- Post-openout reads retain the captured attempt's buffered/truncated/flushed overlay generation. Never compare those internal bytes to the latest durable file or substitute latest aux bytes into loaded VM state.

**C. Derive a current future-read baseline, not a new history.** Once receipt reconciliation and prefix validation succeed, the branch's conservative late-read guard can use the verified current local baseline. A file first read in the suffix must come from the current input view, unless this attempt already owns its output overlay. Otherwise the guard would incorrectly require an old, unobserved log/PDF version. Keep the original snapshot and observations immutable; do not wholesale bless arbitrary changes. Leave current unsupported late-read and main-source raw-utility refusals intact initially.

**D. Separate physical publication permission from interpreter state.** Rebind captured output publication preconditions only through verified receipts. In particular, known absent→created transitions need new physical conditions and the correct existing-file write strategy. Do not indiscriminately rewrite overlay mtime, buffering, generation, alias relationships, or earlier events. Start with single-link regular outputs; refuse unsupported symlink/hardlink reconciliation rather than silently flattening aliases. Ordinary compilation support need not be reduced.

Every attempt gets a ticket binding **expected publication head + requested source revision**. Check both immediately before publication, in addition to readset/guard/preflight validation. A successful commit invalidates outstanding tickets, not automatically all retained snapshots. A new memory-source revision must cancel old publication permission even though the old branch's private overlay remains unchanged.

## 3. Aux advancement and background settling

Use a serial/cooperative coordinator first; the current `Rc`-containing snapshots do not require concurrent VM execution.

1. A complete pass publishes normally. The next exact pass sees those actual durable generated files as external inputs before its own openout. Do not pin old aux invisibly, restore it, or relabel it as owned output in the next attempt.
2. Revalidate retained checkpoints against that new input view. Keep compatible ones; discard/rebuild incompatible ones. Advancing a feedback file does not inherently invalidate a checkpoint *before* its first relevant observation, but current useful page checkpoints commonly already consumed aux at startup. Fresh pass/recheckpoint is the practical first fallback; loading new aux into an old VM is not.
3. Background settling runs only for the latest source revision and current publication head. New edits revoke its ticket. A completed old-source pass must not overwrite a newer edit, even if its aux happens to match. Initially discard stale work rather than implement cross-head result merging.
4. Feed back **actual generated dependencies**, including absence→presence and included auxiliary files; do not hard-code only `<job>.aux`/`.out`. Respect rerun/tool requirements. Byte-stable main aux alone is not a settlement proof: lookup results and observed metadata can matter too. External tools are explicit input-advancement boundaries requiring validation/recheckpointing, not another implicitly trusted publisher.
5. During bring-up, require a fresh ordinary final pass over the latest inputs before declaring settled. If it advances relevant inputs again, continue within an explicit pass cap. Detect cycles/cap exhaustion and report “not settled”; do not normalize aux or suppress effects to manufacture convergence. TeX programs need not converge.

For responsiveness, emit provisional page artifacts labelled with source revision and pass-input provenance **without making that preview channel an aux writer**. The first proof still uses today's complete commits. Do not require a reference fixed point before displaying useful pages.

A genuinely frozen older-input preview lane is optional later, if measured aux churn warrants it. It would need retained bytes, existence/negative-lookup and metadata/alias semantics—not merely an epoch hash or cached translated lines. It must be visibly provisional and cannot authorize an exact-current-input final commit. I would not build that general VFS now.

## 4. Ranked next slices and decisive proof

### 1 — Necessary: publication continuity with one checkpoint

Use a small deterministic multi-page fixture, one Session/job and one initialized live directory. Stable aux/out are inputs; late edits change visible PDF text but not those feedback bytes. Include an output absent at capture, already opened in the captured prefix, and not observed as an input beforehand: this catches stale output preflight as well as baseline invalidation.

**Red→green sequence:**

1. Capture original checkpoint `C`; finish and genuinely publish the original owner (`P0`).
2. Make late suffix edit `E1`; admit/derive from `C`, finish and publish `P1`.
3. Make a distinct suffix edit `E2`; reuse the same immutable `C`, finish and publish `P2`.
4. No restoring/removing outputs, timestamp manipulation, template reset, or hidden full prefix rerun between publications. Verify both actual edited PDFs and the complete named-output/log/terminal result against independent fresh-pass oracles seeded with each pass's real pre-pass inputs. Never restore the candidate directory to run an oracle.
5. Admit `E3`, then externally alter an owned output in place—preferably same length, preserving inode. Its commit must refuse before its first durable write, leaving the externally modified world otherwise untouched. Separately show pre-admission tampering refuses reuse too.

Today `P1` should fail; the new contract must make `P0→P1→P2` succeed while tampering still fails. Publication count alone is insufficient: prove the retained checkpoint was used and no resets occurred. No selector, chained edited checkpoints, public API, or timing campaign is needed.

### 2 — Necessary: semantic advancement and stale-work refusal

Add one fixture that reads aux `A` before openout and publishes different `B`. Old `A` checkpoints must refuse; a fresh pass reading `B` must recheckpoint and permit subsequent stable published edits. Include one missing→present lookup, a metadata utility, and an alias mutation negative. Demonstrate post-openout reads still see this attempt's overlay, not `B` from another pass. Finally, interleave a pending settling result with a newer source request/publication and prove the old result cannot publish. Keep a fresh settled-final differential gate.

### 3 — Then: the smallest actual editor loop

Add cancellation, page-preview delivery and a small manually bounded checkpoint set, refreshed by successful exact passes. Only then measure end-to-end edit latency including validation/capture/retention/settling costs. Selectors, COW, validation caching and snapshot cadence should answer that evidence—not precede the repeated-publication proof.

**Optional generality:** replacing whole-root scanning with complete operation receipts; arbitrary late packages; cross-job publication sharing; durable manifests/crash recovery; frozen-preview VFS; edited-descendant checkpoint chains. Keep these out of slices 1–2. Whole-root conservatism will still reject unrelated editor temp-file churn; acknowledge that limitation rather than adding ignore globs now.

## 5. Explicit invalidations / stop rules

- Unreceipted durable delta, changed dependency/absence/metadata/alias, changed consumed prefix, exhausted suffix, coverage overflow or guard poison: refuse reuse; fresh pass/recheckpoint as appropriate. Refusal never authorizes restoring files.
- Session/environment/resolver/format incompatibility: rebuild the relevant Session baseline. Existing private clock/terminal/stdin and compatibility restrictions remain; no new semantic waiver.
- Stale source/head ticket: discard attempt without publication. Partial publication: mark continuity unknown; stop reuse until explicit recovery.
- Stop and redesign if success requires altering historical reads, treating generated paths as universally owned, copying latest aux into VM state, or bypassing admission/commit validation. Any oracle mismatch blocks widening support.
- Keep the existing no-concurrent-filesystem-mutation and non-crash-atomic publication limits. Logical ownership is not an OS lock; exact byte/metadata reversion is not detectable mutation history.

**Provenance:** Read the requested root assessment, checkpoint-selection decision/§5 and surrounding contract, initial roadmap assessment, and targeted session/mod.rs, io.rs, edit.rs, snapshot.rs and observation.rs. No repository/code changes, builds, tests, benchmarks, hashing helpers, filesystem sweeps, children or other model calls. Only this requested report was written. Underlying routed model and spend were not exposed; neither is inferred.
