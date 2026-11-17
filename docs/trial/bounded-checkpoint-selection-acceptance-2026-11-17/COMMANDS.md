# Independent final review execution

Candidate read via git -C /home/philip/.t3/worktrees/latex-rs/t3-000b4c9e-387786b4eb5ea748 and direct files. No checkout or build.

Executable: /var/tmp/lrs-bounded-selection-final-2026-11-17/helpers/lrs_vm-bounded-selection-final-18e58220

Environment on every focused invocation:
- RUST_MIN_STACK removed from environment
- LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
- LRS_CHECKPOINT_FORMAT=same path
- LRS_SNAPSHOT_PROOF=1
- LRS_REQUIRE_REAL_ARTICLE=1
- LRS_CONTINUITY_P2_EVIDENCE=/var/tmp/review-bounded-selection-final-510b0cd9/evidence-independent
- TMPDIR=/var/tmp

Each invocation: executable FILTER --test-threads=1 --nocapture (plus --exact for named controls).
Filters, executed serially by subprocess.run:
1. session::retention_tests::
2. session::continuity_tests::retention
3. session::snapshot_tests::
4. session::progressive_pause_tests::
5. field_sensitive
6. session::continuity_tests::continuity_actual_commit_partial_marks_owner_unknown --exact
7. session::continuity_tests::continuity_disabled_default_constructs_nothing_and_commits_ordinarily --exact
8. session::continuity_tests::continuity_one_checkpoint_p0_p1_p2_smoke --exact
9. session::continuity_tests::continuity_root_replacement_preserving_children_refuses_at_every_stage --exact
10. session::continuity_tests::continuity_main_source_output_alias_refused --exact

stdout/stderr saved in logs/*.log. Frozen executable --list inspected first and saved in logs/test-list.txt.
Manifests verified by reading two scoped packet directories from fresh git archive HEAD into memory, hashing all manifest members; no extraction/worktree.
Actual candidate/oracle artifact bytes and terminal compared directly; inventory lengths and SHA256 compared without normalizing bytes or timestamps. Inodes checked within each independent production pass, never compared numerically across separate runs. See logs/artifact-verification.txt.
