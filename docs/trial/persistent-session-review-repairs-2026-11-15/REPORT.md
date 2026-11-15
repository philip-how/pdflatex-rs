# Persistent-session review repairs

The independent final review of `4eefd91f` returned HOLD on five findings. This manager-owned repair is on `t3/manager-session-r1-r5`; the reviewed trial ref has not advanced. Source/test head: `7d7b60f88b978cd1ae6bcbb697de578bd2c0306c`, after `21171105`. Final independent recheck remains pending; this report is not a GO.

The original review and scratch reproductions remain at `/var/tmp/review-session-4eefd91f/REVIEW.md`. Historical feature evidence under `persistent-session-foundation-2026-11-15/` is unchanged.

## Repairs and executable checks

| Finding | Change | New regression |
| --- | --- | --- |
| R1 source overwrite | Check read-only source ownership before replacement by every output role and again before publication; compare canonical and hardlink identities, including current source resolution. | `review_source_overlay_rejects_all_output_role_aliases`: exact/symlink/hardlink × ordinary output/log/PDF. `review_memory_pdf_alias_failure_preserves_source_and_next_compile`: actual memory-source compile refuses PDF alias, source stays intact, subsequent healthy compilation matches a clean session. |
| R2 changed symlink chain | Bind resolved target and publication-parent inode; reject retargeting before any writes, including absent targets and replaced same-spelling directories. Dangling final links resolve with a bounded chain walk. | `review_absent_target_parent_retarget_refuses_before_publication`: ordinary parent and one/two final links. `review_replaced_parent_directory_refuses_before_publication`: replaced directory refused; fresh healthy layer publishes correctly. |
| R3 suffix precedence | UTF-8 byte names delegate to string lookup before byte-only local suffix probing. Non-UTF-8 local fallback remains. | `review_utf8_byte_lookup_preserves_search_suffix_precedence`: competing search/local suffix, exact local name, and non-UTF-8 filename. |
| R4 explicit casefold | Explicit paths consult overlay casefold after native disk casefold; normalize parent identity while retaining requested display spelling. Empty overlay keeps the native fast return. | `review_explicit_casefold_finds_unpublished_overlay`: relative `./`, `../` and absolute paths read an unpublished mixed-case output. |
| R5 environment panic | Capture `vars_os` first; invalid raw epoch uses typed startup error, other unrepresentable entries use typed unsupported errors. Explicit overrides/removals supersede old values. Validate effective last-wins TZ override. | `review_non_utf8_environment_returns_typed_errors`: isolated OS child environments cover invalid epoch/name/value, valid replacement/removal, and conflicting duplicate TZ overrides. No unsafe process environment mutation. |

Only five source/test files differ from the held feature. `source-diff.patch` preserves the entire delta. No schema, dependency, unsafe, format, checkpoint profile, public API or CLI extension.

## Validation

Final required native suite at the exact source: **628 passed / 0 failed / 66 ignored** (`cargo test -j1 -p lrs-vm -p lrs-kpse`). The held feature supplied 621/0/66; seven new tests explain the difference. There are 25 result sections including zero-test doc sections. Trace comparison and format-reload equivalence pass.

The frozen final helper separately passes **40/0** session tests at `7d7b60f8`, including the supplemental effective-TZ/removal cases (44.77 s). One opt-in six-document campaign test reports success without running its campaign unless explicitly enabled: no new six-case campaign is claimed here.

Frozen actual libtest: `/var/tmp/lrs-session-r1-r5-2026-11-15/helpers/lrs_vm-libtest-session-r1-r5`, SHA-256 `58be5a95a29ad46ba34ab85a56436e30dc3cb2102d1b6c196b37c1d053d16662`. Its `--list` inventory is **334 tests**, including all seven new names. Normal test-thread stack; no custom stack setting.

Representative ordinary CLI gates pass: hello, gx passes 1 and 2, long55, real 14493 and real 02010 have exact PDF/log/full auxiliary-name union against the frozen reviewed ordinary engine. `ordinary-gates.tsv` retains the hashes; this is not a fresh pdfTeX campaign.

Frozen release CLI: `/var/tmp/lrs-session-r1-r5-2026-11-15/helpers/lrs-vm-release`, 4,278,192 B, SHA-256 `ba99a5d5c7581066ca336389a387e3edd6430087b647f8abcaa4af4f42866d8a`. No timing, full-108, reference, format-build, snapshot, edit-reuse or speed claim. Existing deterministic-profile and commit/crash-atomicity limitations remain.

## Historical documentation corrections

The old REPORT has an extra `da` in the frozen ordinary baseline hash. Correct SHA-256 is `04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a` (also correctly pinned in its commands script). Its original bytes and manifest are retained.

The old ROUTE-AUDIT overstates interactive-mode rejection. Session creation rejects unsupported requested interaction, but ordinary format restore makes the dumped interaction authoritative; interactive dumped formats remain outside the supported closed-stdin deterministic profile. This repair does not change that contract.

## Storage

User-authorized maintenance removed only inactive rebuildable `.rlib`/`.rmeta` files, reclaiming 1,204,460,254 B. All 195 checked executable/format hashes were unchanged; record `/var/tmp/latex-rs-cache-maintenance-2026-11-15-fifth.json`. Source, history, frozen helpers, formats and raw proof were preserved. One canonical target was reused serially. No old artifacts were overwritten.
