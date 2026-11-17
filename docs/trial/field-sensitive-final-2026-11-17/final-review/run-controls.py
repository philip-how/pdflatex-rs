import os,subprocess,pathlib,json
r=pathlib.Path('/var/tmp/review-field-sensitive-final-123b10a5')
h='/var/tmp/lrs-field-sensitive-final-2026-11-17/helpers/lrs_vm-field-sensitive-final'
e=os.environ.copy(); e.update(TMPDIR=str(r/'tmp'),LRS_SESSION_FORMAT='/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt',LRS_REQUIRE_REAL_ARTICLE='1',LRS_SNAPSHOT_PROOF='1',LRS_CONTINUITY_P2_EVIDENCE=str(r/'controls-evidence'))
names=['session::observation_tests::enabled_size_and_date_seams_keep_full_stat_unchanged','session::observation_tests::disabled_size_and_date_seams_record_no_probe_maintenance','session::tests::raw_utilities_cover_missing_zero_length_source_and_ranges','session::tests::imported_pdf_stat_and_reread_between_attempts','session::edit_admission_tests::edit_review_late_font_lookup_revalidates_request_and_alias_identity']
controls=['continuity_actual_commit_partial_marks_owner_unknown','continuity_actual_commit_unexpected_entry_marks_unknown','continuity_disabled_default_constructs_nothing_and_commits_ordinarily','continuity_hardlink_output_to_main_refused','continuity_main_source_output_alias_refused','continuity_normal_aux_old_c_refuses_and_fresh_c2_captures','continuity_output_hardlink_refuses_before_write','continuity_post_admission_owned_tamper_refuses_before_write','continuity_pre_admission_owned_tamper_refuses','continuity_receipt_apply_is_exact_and_replay_is_unknown','continuity_replaced_output_parent_refuses_before_write','continuity_root_replacement_preserving_children_refuses_at_every_stage','continuity_same_byte_memory_request_revokes_admitted_ticket','continuity_second_start_same_memory_bytes_revokes_first_ticket','continuity_stale_head_after_admission_refuses_without_writes','continuity_stat_mtime_only_change_refuses_old_c','continuity_uncovered_outputs_refuse_before_any_publication']
names+=['session::continuity_tests::'+x for x in controls]
results=[]
with (r/'controls.log').open('w') as f:
 for name in names:
  f.write('\nCOMMAND: '+name+' --exact --nocapture --test-threads=1\n');f.flush()
  p=subprocess.run([h,name,'--exact','--nocapture','--test-threads=1'],env=e,stdout=f,stderr=subprocess.STDOUT)
  results.append({'test':name,'exit':p.returncode})
  if p.returncode: break
(r/'controls-result.json').write_text(json.dumps(results,indent=2))
e.update(SOURCE_DATE_EPOCH='1600000000',FORCE_SOURCE_DATE='1',LRS_CONTINUITY_P2_EVIDENCE=str(r/'date-policy-evidence'))
with (r/'date-policy.log').open('w') as f:
 p=subprocess.run([h,'continuity_field_sensitive_moddate','--nocapture','--test-threads=1'],env=e,stdout=f,stderr=subprocess.STDOUT)
(r/'date-policy-result.json').write_text(json.dumps({'exit':p.returncode}))
print('controls',len(results),'failures',sum(x['exit']!=0 for x in results),'date-policy exit',p.returncode)
