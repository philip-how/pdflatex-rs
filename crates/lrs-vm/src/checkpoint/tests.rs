//! Independent-process evidence and fail-closed controls for the
//! experimental checkpoint profile.  These tests are compiled only in the
//! test profile; the production CLI has no checkpoint path.

use super::edit_reuse;
use super::*;
use crate::pdfstate::PdfState;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SOURCE: &str = r#"\catcode`\{=1 \catcode`\}=2 \catcode`\#=6 \catcode`\$=3
\catcode`\&=4 \catcode`\^=7 \catcode`\_=8 \catcode`\~=13 \catcode`\^^I=10
\pdfoutput=1
\pdfpagewidth=200pt \pdfpageheight=100pt
\pdfhorigin=10pt \pdfvorigin=10pt
\hsize=180pt \vsize=80pt \parindent=0pt
\font\tenrm=cmr10
\def\later{PAGE-TWO-MACRO}
\count255=4242
\everyjob={\message{REPLAYED-EVERYJOB}}
\tenrm Text before checkpoint.
\par
\let\checkpointhere=\relax
\checkpointhere
\setbox0=\vbox{\hbox{\tenrm Before box content}}
\message{AFTER-CHECKPOINT: \later/\the\count255}
\openout1=\jobname.aux
\write1{AUX: \later/\the\count255}
\closeout1
\tenrm Text after checkpoint from \later/\the\count255.
\par
\vfill\penalty-10000
\shipout\vbox{\hbox{\tenrm \later\ \the\count255}}
\end
"#;

fn variant_source(before_boundary: &str) -> String {
    let marker = "\\tenrm Text before checkpoint.";
    SOURCE.replacen(marker, &format!("{before_boundary}\n{marker}"), 1)
}

/// Edit-reuse fixture: the prefix ends at the `\checkpointhere` line.  At the
/// hook the trigger token has been fetched and dispatched, the current line is
/// still buffered, and the first unread line is the next physical line.
const EDIT_PREFIX: &str = r#"\catcode`\{=1 \catcode`\}=2 \catcode`\#=6 \catcode`\$=3
\catcode`\&=4 \catcode`\^=7 \catcode`\_=8 \catcode`\~=13 \catcode`\^^I=10
\pdfoutput=1
\pdfpagewidth=200pt \pdfpageheight=100pt
\pdfhorigin=10pt \pdfvorigin=10pt
\hsize=180pt \vsize=80pt \parindent=0pt
\font\tenrm=cmr10
\def\later{PAGE-TWO-MACRO}
\count255=4242
\everyjob={\message{REPLAYED-EVERYJOB}}
\tenrm Text before checkpoint.
\par
\message{PREFIX-MARKER-ONCE}
\let\checkpointhere=\relax
\checkpointhere
"#;

const EDIT_SUFFIX_ORIGINAL: &str = r#"\setbox0=\vbox{\hbox{\tenrm Before box content}}
\message{AFTER-CHECKPOINT: \later/\the\count255}
\openout1=\jobname.aux
\write1{AUX: \later/\the\count255}
\closeout1
\tenrm Text after checkpoint from \later/\the\count255.
\par
\vfill\penalty-10000
\shipout\vbox{\hbox{\tenrm \later\ \the\count255}}
\end
"#;

const EDIT_SUFFIX_EDITED: &str = r#"\message{INSERTED-SUFFIX-LINE-ONE}
\message{INSERTED-SUFFIX-LINE-TWO}
\message{AFTER-CHECKPOINT-EDITED: \later/\the\count255}
\openout1=\jobname.aux
\write1{AUX-EDITED: \later/\the\count255}
\closeout1
\tenrm Edited text after checkpoint from \later/\the\count255.
\par
\vfill\penalty-10000
\shipout\vbox{\hbox{\tenrm EDITED-\later\ \the\count255}}
\end
"#;

fn edit_source(suffix: &str) -> String {
    format!("{EDIT_PREFIX}{suffix}")
}

fn test_root(name: &str) -> PathBuf {
    let root = match std::env::var_os("LRS_CHECKPOINT_EVIDENCE_ROOT") {
        Some(base) => PathBuf::from(base).join(name),
        None => std::env::temp_dir().join(format!(
            "lrs-checkpoint-foundation-{}-{name}",
            std::process::id()
        )),
    };
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create test root");
    root
}

fn write_source(root: &Path, source: &str) -> PathBuf {
    let src = root.join("src");
    fs::create_dir_all(&src).expect("create source dir");
    let path = src.join("spike.tex");
    fs::write(&path, source).expect("write source");
    path
}

fn make_job_dir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).expect("create job dir");
    dir
}

fn run_helper(role: &str, dir: &Path, source: &Path, capsule: Option<&Path>) -> Output {
    run_helper_with_log_policy(role, dir, source, capsule, None)
}

fn run_helper_with_log_policy(
    role: &str,
    dir: &Path,
    source: &Path,
    capsule: Option<&Path>,
    policy: Option<&str>,
) -> Output {
    run_helper_with_env(role, dir, source, capsule, policy, &[])
}

fn run_helper_with_env(
    role: &str,
    dir: &Path,
    source: &Path,
    capsule: Option<&Path>,
    policy: Option<&str>,
    extra_env: &[(&str, &str)],
) -> Output {
    let exe = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(exe);
    command
        .arg("--exact")
        .arg("checkpoint::tests::checkpoint_process_helper")
        .arg("--nocapture")
        .arg("--test-threads=1")
        .current_dir(dir)
        .env("LRS_CHECKPOINT_ROLE", role)
        .env("LRS_CHECKPOINT_SOURCE", source)
        .env_remove("SOURCE_DATE_EPOCH")
        .env_remove("FORCE_SOURCE_DATE")
        .env_remove("LRS_MAX_PRINT_LINE")
        .env_remove("LRS_LOG_OPENOUT");
    if let Some(capsule) = capsule {
        command.env("LRS_CHECKPOINT_CAPSULE", capsule);
    }
    if let Some(policy) = policy {
        command.env("LRS_LOG_OPENOUT", policy);
    }
    for (name, value) in extra_env {
        command.env(name, value);
    }
    command.output().expect("spawn checkpoint helper")
}

fn run_helper_edit(
    dir: &Path,
    source: &Path,
    capsule: &Path,
    original: &Path,
    policy: Option<&str>,
) -> Output {
    run_helper_with_env(
        "resume_edited",
        dir,
        source,
        Some(capsule),
        policy,
        &[(
            "LRS_CHECKPOINT_ORIGINAL",
            original.to_str().expect("utf-8 original path"),
        )],
    )
}

fn require_success(output: &Output, what: &str) {
    assert!(
        output.status.success(),
        "{what} failed with {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn diff(a: &[u8], b: &[u8]) -> String {
    if let Some(index) = a.iter().zip(b).position(|(x, y)| x != y) {
        format!(
            "first difference at byte {index} ({} vs {} bytes)",
            a.len(),
            b.len()
        )
    } else {
        format!("length differs ({} vs {} bytes)", a.len(), b.len())
    }
}

fn assert_artifacts_absent(dir: &Path, job: &str) {
    assert!(!dir.join(format!("{job}.pdf")).exists(), "unexpected PDF");
    assert!(!dir.join(format!("{job}.aux")).exists(), "unexpected aux");
}

/// Helper process body.  When the role environment variable is absent this
/// is an ordinary (passing) no-op, so the test harness can enumerate it.
#[test]
fn checkpoint_process_helper() {
    let Ok(role) = std::env::var("LRS_CHECKPOINT_ROLE") else {
        return;
    };
    let source = PathBuf::from(std::env::var("LRS_CHECKPOINT_SOURCE").expect("source env"));
    let capsule = std::env::var("LRS_CHECKPOINT_CAPSULE")
        .ok()
        .map(PathBuf::from);

    let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
    vm.ini = true;
    vm.state.pdf = PdfState::default();
    vm.job_name = "spike".to_string();

    match role.as_str() {
        "run" => {
            vm.run(source.to_str().expect("utf-8 source path"));
            if vm.exit_failure() {
                eprintln!(
                    "run failed: fatal={} history={} errors={}",
                    vm.fatal, vm.history, vm.error_count
                );
                std::process::exit(30);
            }
        }
        "capture" => {
            let capsule = capsule.expect("capture capsule path");
            let trigger = vm.id_lookup(b"checkpointhere");
            test_hook::arm_capture(trigger, source.clone(), capsule);
            vm.run(source.to_str().expect("utf-8 source path"));
            eprintln!("capture helper returned without reaching the trigger");
            std::process::exit(31);
        }
        "reject_continue" => {
            let trigger = vm.id_lookup(b"checkpointhere");
            test_hook::arm_reject_continue(trigger, source.clone());
            vm.run(source.to_str().expect("utf-8 source path"));
            let outcome = test_hook::outcome();
            if outcome.rejection.is_none() {
                eprintln!("reject_continue helper never rejected: {outcome:?}");
                std::process::exit(32);
            }
            if vm.exit_failure() {
                eprintln!("reject_continue continued run failed");
                std::process::exit(33);
            }
            println!("REJECT-CONTINUE: {:?}", outcome.rejection);
        }
        "resume" => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read capsule");
            let capsule = match decode(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("RESUME-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            match resume_and_finish(&mut vm, capsule, &source) {
                Ok(outcome) => {
                    if vm.exit_failure() {
                        eprintln!(
                            "resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    eprintln!("RESUME-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        "resume_edited" => {
            let capsule_path = capsule.expect("edited resume capsule path");
            let original_path =
                PathBuf::from(std::env::var("LRS_CHECKPOINT_ORIGINAL").expect("original env"));
            let bytes = fs::read(&capsule_path).expect("read capsule");
            let capsule = match decode(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("EDIT-PLAN-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            let original = fs::read(&original_path).expect("read original snapshot");
            let edited = fs::read(&source).expect("read edited source");
            let plan = match edit_reuse::EditPlan::new(&capsule, &original, &edited, &source) {
                Ok(plan) => plan,
                Err(error) => {
                    eprintln!("EDIT-PLAN-REJECT: {error:?}");
                    std::process::exit(42);
                }
            };
            eprintln!("EDIT-PLAN: {}", plan.describe());
            match edit_reuse::resume_edited_and_finish(&mut vm, capsule, &source, &plan) {
                Ok(outcome) => {
                    if vm.exit_failure() {
                        eprintln!(
                            "edited resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "EDIT-RESUME-OK: job={} boundary={} prefix={} line={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        plan.prefix_len(),
                        plan.next_line(),
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    eprintln!("EDIT-RESUME-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        other => panic!("unknown checkpoint helper role {other}"),
    }
}

#[test]
fn independent_process_checkpoint_resume_matches_uninterrupted() {
    let root = test_root("green");
    let source = write_source(&root, SOURCE);
    let baseline_dir = make_job_dir(&root, "baseline");
    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");

    let baseline = run_helper("run", &baseline_dir, &source, None);
    require_success(&baseline, "uninterrupted baseline");
    let baseline_log = read(&baseline_dir.join("spike.log"));
    let baseline_pdf = read(&baseline_dir.join("spike.pdf"));
    let baseline_aux = read(&baseline_dir.join("spike.aux"));
    assert!(!baseline_log.is_empty());
    assert!(!baseline_pdf.is_empty());
    assert!(!baseline_aux.is_empty());

    let capture = run_helper("capture", &capture_dir, &source, Some(&capsule_path));
    require_success(&capture, "capture process");
    assert!(capsule_path.exists(), "capture wrote no capsule");
    let captured_log = read(&capture_dir.join("spike.log"));
    assert!(
        baseline_log.starts_with(&captured_log),
        "capture log is not the baseline prefix: {}",
        diff(&baseline_log, &captured_log)
    );
    assert_artifacts_absent(&capture_dir, "spike");
    let capture_stderr = String::from_utf8_lossy(&capture.stderr);
    assert!(
        capture_stderr.contains("captured"),
        "capture helper did not report a capture: {capture_stderr}"
    );

    let resume = run_helper("resume", &capture_dir, &source, Some(&capsule_path));
    require_success(&resume, "fresh-VM resume process");
    let resumed_log = read(&capture_dir.join("spike.log"));
    let resumed_pdf = read(&capture_dir.join("spike.pdf"));
    let resumed_aux = read(&capture_dir.join("spike.aux"));
    assert_eq!(
        baseline_log,
        resumed_log,
        "resumed log differs: {}",
        diff(&baseline_log, &resumed_log)
    );
    assert_eq!(
        baseline_pdf,
        resumed_pdf,
        "resumed PDF differs: {}",
        diff(&baseline_pdf, &resumed_pdf)
    );
    assert_eq!(
        baseline_aux,
        resumed_aux,
        "resumed aux differs: {}",
        diff(&baseline_aux, &resumed_aux)
    );
    let log_text = String::from_utf8_lossy(&resumed_log);
    assert!(
        !log_text.contains("REPLAYED-EVERYJOB"),
        "resume replayed the everyjob token list"
    );
    let resumed_terminal = format!(
        "{}{}",
        String::from_utf8_lossy(&resume.stdout),
        String::from_utf8_lossy(&resume.stderr)
    );
    assert!(
        !resumed_terminal.contains("This is lrs-vm"),
        "resume replayed the startup banner on the terminal: {resumed_terminal}"
    );
    assert!(
        log_text.contains("AFTER-CHECKPOINT: PAGE-TWO-MACRO/4242"),
        "post-checkpoint macro/register continuation missing from log"
    );
    assert_eq!(
        String::from_utf8_lossy(&resumed_aux),
        "AUX: PAGE-TWO-MACRO/4242\n",
        "aux was not written only after the checkpoint"
    );
    println!(
        "independent checkpoint evidence: capsule={} B baseline={} B log={} B pdf={} B aux={} B; resume stdout: {}",
        fs::metadata(&capsule_path).map(|m| m.len()).unwrap_or(0),
        baseline_log.len(),
        baseline_log.len(),
        baseline_pdf.len(),
        baseline_aux.len(),
        String::from_utf8_lossy(&resume.stdout).trim()
    );
}

#[test]
fn changed_source_is_rejected_before_side_effects() {
    let root = test_root("source-change");
    let source = write_source(&root, SOURCE);
    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &capture_dir, &source, Some(&capsule_path)),
        "capture process",
    );
    let captured_log = read(&capture_dir.join("spike.log"));

    let mut edited = read(&source);
    edited.extend_from_slice(b"% edit after checkpoint\n");
    fs::write(&source, edited).expect("edit source");

    let resume = run_helper("resume", &capture_dir, &source, Some(&capsule_path));
    assert_eq!(resume.status.code(), Some(40), "resume was not rejected");
    let text = stderr(&resume);
    assert!(
        text.contains("SourceMismatch") || text.contains("source mismatch"),
        "wrong rejection: {text}"
    );
    println!("changed-source: rejected: {}", text.trim());
    assert_artifacts_absent(&capture_dir, "spike");
    assert_eq!(
        read(&capture_dir.join("spike.log")),
        captured_log,
        "rejected resume changed the committed log"
    );
}

#[test]
fn capsule_identity_corruption_and_output_controls_are_fail_closed() {
    let root = test_root("capsule-controls");
    let source = write_source(&root, SOURCE);
    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &capture_dir, &source, Some(&capsule_path)),
        "capture process",
    );
    let captured_log = read(&capture_dir.join("spike.log"));
    let good = decode(&read(&capsule_path)).expect("decode captured capsule");

    let cases: [(&str, Box<dyn Fn(&mut CheckpointCapsule)>, &str); 6] = [
        (
            "wrong-engine",
            Box::new(|capsule| capsule.engine = "other-engine/schema-33".to_string()),
            "IncompatibleEngine",
        ),
        (
            "wrong-profile",
            Box::new(|capsule| capsule.profile = "other-profile".to_string()),
            "IncompatibleProfile",
        ),
        (
            "wrong-version",
            Box::new(|capsule| capsule.version = CAPSULE_VERSION + 1),
            "UnsupportedVersion",
        ),
        (
            "changed-dependency",
            Box::new(|capsule| {
                let dependency = capsule
                    .dependencies
                    .iter_mut()
                    .find(|dependency| dependency.kind == DependencyKind::Tfm)
                    .expect("TFM dependency");
                dependency.sha256[0] ^= 0xff;
            }),
            "DependencyMismatch",
        ),
        (
            "changed-log-policy",
            Box::new(|capsule| capsule.host.log_openout_enabled = false),
            "EnvironmentMismatch",
        ),
        (
            "changed-log-prefix",
            Box::new(|capsule| capsule.log.prefix.push(b'X')),
            "LogMismatch",
        ),
    ];

    for (name, mutate, expected) in cases {
        let mut capsule = decode(&read(&capsule_path)).expect("decode good capsule");
        mutate(&mut capsule);
        let bytes = encode(&capsule).expect("encode mutated capsule");
        let bad = capture_dir.join(format!("{name}.cap"));
        fs::write(&bad, bytes).expect("write mutated capsule");
        let resume = run_helper("resume", &capture_dir, &source, Some(&bad));
        assert_eq!(
            resume.status.code(),
            Some(40),
            "{name} was not rejected: {}",
            stderr(&resume)
        );
        let text = stderr(&resume);
        assert!(
            text.contains(expected),
            "{name} produced the wrong rejection: {text}"
        );
        println!("{name}: rejected: {}", text.trim());
        assert_artifacts_absent(&capture_dir, "spike");
        assert_eq!(
            read(&capture_dir.join("spike.log")),
            captured_log,
            "{name} changed the committed log"
        );
    }

    for policy in ["0", "false"] {
        let resume = run_helper_with_log_policy(
            "resume",
            &capture_dir,
            &source,
            Some(&capsule_path),
            Some(policy),
        );
        assert_eq!(
            resume.status.code(),
            Some(40),
            "changed launch policy accepted"
        );
        assert!(stderr(&resume).contains("LRS_LOG_OPENOUT"));
        assert_artifacts_absent(&capture_dir, "spike");
        assert_eq!(read(&capture_dir.join("spike.log")), captured_log);
    }

    // Flip a register byte that remains valid bincode: framing must catch it
    // before restore, log append or any future output creation.
    let mut bytes = encode(&good).expect("encode good capsule");
    let register = 4242_i32.to_le_bytes();
    let index = bytes[FRAME_HEADER_LEN..]
        .windows(register.len())
        .position(|window| window == register)
        .expect("saved register bytes")
        + FRAME_HEADER_LEN;
    bytes[index] ^= 1;
    assert!(bincode::deserialize::<CheckpointCapsule>(&bytes[FRAME_HEADER_LEN..]).is_ok());
    let corrupt = capture_dir.join("one-bit.cap");
    fs::write(&corrupt, bytes).expect("write corrupt capsule");
    let resume = run_helper("resume", &capture_dir, &source, Some(&corrupt));
    assert_eq!(
        resume.status.code(),
        Some(40),
        "decodable corruption accepted"
    );
    assert!(stderr(&resume).contains("integrity check failed"));
    assert_artifacts_absent(&capture_dir, "spike");
    assert_eq!(read(&capture_dir.join("spike.log")), captured_log);

    let truncated = capture_dir.join("truncated.cap");
    let mut bytes = encode(&good).expect("encode good capsule");
    bytes.truncate(bytes.len() / 2);
    fs::write(&truncated, bytes).expect("write truncated capsule");
    let resume = run_helper("resume", &capture_dir, &source, Some(&truncated));
    assert_eq!(resume.status.code(), Some(40), "truncated capsule accepted");
    assert!(
        stderr(&resume).contains("InvalidCapsule")
            || stderr(&resume).contains("invalid checkpoint"),
        "wrong corruption rejection: {}",
        stderr(&resume)
    );

    let stale_pdf = capture_dir.join("spike.pdf");
    fs::write(&stale_pdf, b"stale output must not be touched").expect("write stale PDF");
    let resume = run_helper("resume", &capture_dir, &source, Some(&capsule_path));
    assert_eq!(resume.status.code(), Some(40), "existing PDF accepted");
    assert!(
        stderr(&resume).contains("OutputExists") || stderr(&resume).contains("already exists"),
        "wrong output-state rejection: {}",
        stderr(&resume)
    );
    assert_eq!(
        read(&stale_pdf),
        b"stale output must not be touched",
        "rejected resume touched the existing PDF"
    );
    assert_eq!(
        read(&capture_dir.join("spike.log")),
        captured_log,
        "output-state rejection changed the committed log"
    );
}

#[test]
fn boundary_rejects_live_group_conditional_macro_stream_and_font_runtime() {
    let cases: [(&str, &str, &str); 6] = [
        (
            "live-group",
            "{\\let\\checkpointhere=\\relax\\checkpointhere}",
            "eqtb save stack",
        ),
        (
            "conditional",
            "\\iftrue\\let\\checkpointhere=\\relax\\checkpointhere\\fi",
            "conditional nesting",
        ),
        (
            "macro-level",
            "\\def\\cpt{\\let\\checkpointhere=\\relax\\checkpointhere}\\cpt",
            "top input holds a live token list",
        ),
        (
            "open-input-stream",
            "\\openin1=../src/spike.tex",
            "input streams are open",
        ),
        (
            "prior-output-effect",
            "\\immediate\\openout1=\\jobname.tmp \\immediate\\closeout1",
            "output files were already created",
        ),
        (
            "font-runtime",
            "\\pdffontattr\\tenrm{/CHECK 1}\n\\let\\checkpointhere=\\relax\\checkpointhere",
            "pdf_font_attr runtime store is not empty",
        ),
    ];
    for (name, prelude, expected) in cases {
        let root = test_root(name);
        let source = write_source(&root, &variant_source(prelude));
        let capture_dir = make_job_dir(&root, "capture");
        let capsule_path = capture_dir.join("checkpoint.cap");
        let capture = run_helper("capture", &capture_dir, &source, Some(&capsule_path));
        assert_eq!(
            capture.status.code(),
            Some(20),
            "{name} boundary was accepted: {}",
            stderr(&capture)
        );
        assert!(
            stderr(&capture).contains(expected),
            "{name} produced the wrong boundary rejection: {}",
            stderr(&capture)
        );
        println!("{name}: rejected: {}", stderr(&capture).trim());
        assert!(
            !capsule_path.exists(),
            "{name} wrote a capsule on rejection"
        );
        assert_artifacts_absent(&capture_dir, "spike");
    }
}

#[test]
fn future_font_and_input_lookups_are_closed_by_the_contract() {
    // R1 reference control: a font first requested after capture.  The
    // capsule has no key for it, so inserting a local shadow TFM must not be
    // able to change the resumed PDF.  The refusal restores the log prefix.
    let root = test_root("future-font-r1");
    let source = write_source(
        &root,
        &SOURCE.replacen(
            "\\setbox0=",
            "\\font\\future=cmss10 \\future FUTURE FONT.\\par\n\\setbox0=",
            1,
        ),
    );
    let baseline_dir = make_job_dir(&root, "baseline");
    let baseline = run_helper("run", &baseline_dir, &source, None);
    require_success(&baseline, "future-font uninterrupted baseline");
    assert!(!read(&baseline_dir.join("spike.pdf")).is_empty());

    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &capture_dir, &source, Some(&capsule_path)),
        "future-font capture",
    );
    let captured_log = read(&capture_dir.join("spike.log"));
    let installed = Host::find_file("cmr10.tfm", lrs_kpse::Format::Tfm)
        .expect("installed cmr10.tfm")
        .0;
    fs::copy(installed, capture_dir.join("cmss10.tfm")).expect("shadow cmss10.tfm");

    let resume = run_helper("resume", &capture_dir, &source, Some(&capsule_path));
    assert_eq!(resume.status.code(), Some(40), "future font was accepted");
    let text = stderr(&resume);
    assert!(
        text.contains("ContinuationLookup") && text.contains("unrecorded continuation lookup"),
        "wrong future-font rejection: {text}"
    );
    assert_artifacts_absent(&capture_dir, "spike");
    assert_eq!(
        read(&capture_dir.join("spike.log")),
        captured_log,
        "future-font refusal changed the committed log"
    );
    println!("future-font-r1: rejected: {}", text.trim());

    // A future \input is outside the one-main-file profile.  Changing the
    // external file after capture must be rejected, not silently consumed.
    let root = test_root("future-input-r1");
    let source = write_source(
        &root,
        &SOURCE.replacen("\\setbox0=", "\\input extra.tex\n\\setbox0=", 1),
    );
    let baseline_dir = make_job_dir(&root, "baseline");
    fs::write(baseline_dir.join("extra.tex"), b"ORIGINAL EXTERNAL.\\par\n").expect("extra");
    require_success(
        &run_helper("run", &baseline_dir, &source, None),
        "future-input baseline",
    );
    let capture_dir = make_job_dir(&root, "capture");
    fs::write(capture_dir.join("extra.tex"), b"ORIGINAL EXTERNAL.\\par\n").expect("extra");
    let capsule_path = capture_dir.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &capture_dir, &source, Some(&capsule_path)),
        "future-input capture",
    );
    let captured_log = read(&capture_dir.join("spike.log"));
    fs::write(capture_dir.join("extra.tex"), b"CHANGED EXTERNAL.\\par\n").expect("extra edit");

    let resume = run_helper("resume", &capture_dir, &source, Some(&capsule_path));
    assert_eq!(resume.status.code(), Some(40), "future input was accepted");
    let text = stderr(&resume);
    assert!(
        text.contains("unrecorded continuation lookup") && text.contains("tex `extra.tex`"),
        "wrong future-input rejection: {text}"
    );
    assert_artifacts_absent(&capture_dir, "spike");
    assert_eq!(
        read(&capture_dir.join("spike.log")),
        captured_log,
        "future-input refusal changed the committed log"
    );
    println!("future-input-r1: rejected: {}", text.trim());

    // A future lookup that would merely miss is also outside the contract;
    // the baseline treats a missing \openin as non-fatal, so this exercises
    // rollback after the continuation has run to completion.
    let root = test_root("future-missing-r1");
    let source = write_source(
        &root,
        &SOURCE.replacen(
            "\\setbox0=",
            "\\openin1=missing-r1.tex \\closein1\n\\setbox0=",
            1,
        ),
    );
    let baseline_dir = make_job_dir(&root, "baseline");
    require_success(
        &run_helper("run", &baseline_dir, &source, None),
        "future-missing baseline",
    );
    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &capture_dir, &source, Some(&capsule_path)),
        "future-missing capture",
    );
    let captured_log = read(&capture_dir.join("spike.log"));
    let resume = run_helper("resume", &capture_dir, &source, Some(&capsule_path));
    assert_eq!(
        resume.status.code(),
        Some(40),
        "unrecorded missing lookup accepted"
    );
    let text = stderr(&resume);
    assert!(
        text.contains("unrecorded continuation lookup") && text.contains("missing-r1.tex"),
        "wrong unrecorded-missing rejection: {text}"
    );
    assert_artifacts_absent(&capture_dir, "spike");
    assert_eq!(read(&capture_dir.join("spike.log")), captured_log);
    println!("future-missing-r1: rejected: {}", text.trim());
}

#[test]
fn absent_vf_and_lookup_environment_are_revalidated_before_append() {
    // R1 reference control: cmr10.vf is a recorded absence.  Making a valid
    // VF appear after capture must reject before the committed log append.
    let root = test_root("valid-new-vf-r1");
    let source = write_source(&root, SOURCE);
    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &capture_dir, &source, Some(&capsule_path)),
        "valid-new-vf capture",
    );
    let captured_log = read(&capture_dir.join("spike.log"));
    fs::write(
        capture_dir.join("cmr10.vf"),
        [0xf7, 0xca, 0, 0, 0, 0, 0, 0, 0xa0, 0, 0, 0xf8],
    )
    .expect("valid VF bytes");

    let resume = run_helper("resume", &capture_dir, &source, Some(&capsule_path));
    assert_eq!(resume.status.code(), Some(40), "new valid VF was accepted");
    let text = stderr(&resume);
    assert!(
        text.contains("DependencyMismatch")
            && text.contains("VirtualFont")
            && text.contains("recorded absent"),
        "wrong VF-presence rejection: {text}"
    );
    assert_artifacts_absent(&capture_dir, "spike");
    assert_eq!(
        read(&capture_dir.join("spike.log")),
        captured_log,
        "VF-presence refusal changed the committed log"
    );
    println!("valid-new-vf-r1: rejected: {}", text.trim());

    // The recorded TFM key must resolve through the same lookup roots and
    // ordering on resume.  A shadow path is a mismatch even with identical
    // bytes, and is detected before append.
    let root = test_root("lookup-root-r1");
    let source = write_source(&root, SOURCE);
    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &capture_dir, &source, Some(&capsule_path)),
        "lookup-root capture",
    );
    let captured_log = read(&capture_dir.join("spike.log"));
    let shadow = root.join("shadow");
    fs::create_dir_all(&shadow).expect("shadow dir");
    let installed = Host::find_file("cmr10.tfm", lrs_kpse::Format::Tfm)
        .expect("installed cmr10.tfm")
        .0;
    fs::copy(installed, shadow.join("cmr10.tfm")).expect("shadow TFM");
    let shadow_value = shadow.display().to_string();
    let resume = run_helper_with_env(
        "resume",
        &capture_dir,
        &source,
        Some(&capsule_path),
        None,
        &[("TFMFONTS", &shadow_value)],
    );
    assert_eq!(
        resume.status.code(),
        Some(40),
        "shadow lookup root accepted"
    );
    let text = stderr(&resume);
    assert!(
        text.contains("DependencyMismatch") && text.contains("Tfm") && text.contains("cmr10.tfm"),
        "wrong lookup-root rejection: {text}"
    );
    assert_artifacts_absent(&capture_dir, "spike");
    assert_eq!(
        read(&capture_dir.join("spike.log")),
        captured_log,
        "lookup-root refusal changed the committed log"
    );
    println!("lookup-root-r1: rejected: {}", text.trim());
}

#[test]
fn shipped_page_boundary_is_rejected_as_the_spike_regression() {
    let root = test_root("shipped-page");
    let source = write_source(
        &root,
        &variant_source(
            "\\tenrm Page one text.\\par\n\\vfill\\penalty-10000\n\\let\\checkpointhere=\\relax\\checkpointhere",
        ),
    );
    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    let capture = run_helper("capture", &capture_dir, &source, Some(&capsule_path));
    assert_eq!(
        capture.status.code(),
        Some(20),
        "post-shipout boundary was accepted: {}",
        stderr(&capture)
    );
    let text = stderr(&capture);
    assert!(
        text.contains("pages already shipped")
            || text.contains("PDF document runtime already exists"),
        "post-shipout rejection lacks the concrete PDF/page reason: {text}"
    );
    println!("post-shipout: rejected: {}", text.trim());
    assert!(!capsule_path.exists());
    assert!(
        !capture_dir.join("spike.pdf").exists(),
        "a rejected post-shipout boundary must not leave a candidate PDF"
    );
    assert_artifacts_absent(&capture_dir, "spike");
}

#[test]
fn rejected_capture_leaves_vm_usable_and_matches_uninterrupted() {
    let root = test_root("reject-continue");
    let source = write_source(
        &root,
        &variant_source(
            "{\\let\\checkpointhere=\\relax\\checkpointhere}\n\\let\\checkpointhere=\\relax\n\\checkpointhere",
        ),
    );
    let baseline_dir = make_job_dir(&root, "baseline");
    let continue_dir = make_job_dir(&root, "continue");
    let baseline = run_helper("run", &baseline_dir, &source, None);
    require_success(&baseline, "uninterrupted baseline");
    let continued = run_helper("reject_continue", &continue_dir, &source, None);
    require_success(&continued, "reject-and-continue process");
    assert!(
        stderr(&continued).contains("eqtb save stack"),
        "reject-and-continue did not report the group invariant: {}",
        stderr(&continued)
    );
    assert_eq!(
        read(&baseline_dir.join("spike.log")),
        read(&continue_dir.join("spike.log")),
        "rejected capture damaged the continued run's log"
    );
    assert_eq!(
        read(&baseline_dir.join("spike.pdf")),
        read(&continue_dir.join("spike.pdf")),
        "rejected capture damaged the continued run's PDF"
    );
    assert_eq!(
        read(&baseline_dir.join("spike.aux")),
        read(&continue_dir.join("spike.aux")),
        "rejected capture damaged the continued run's aux"
    );
}

#[test]
fn repeated_attempt_owned_output_matches_and_rolls_back_on_late_refusal() {
    let statements = r"\immediate\openout2=repeat.txt
\immediate\write2{FIRST}\immediate\closeout2
\immediate\openout2=./repeat.txt
\immediate\write2{SECOND}\immediate\closeout2
";
    let marker = r"\setbox0=";
    let source_text = SOURCE.replacen(marker, &format!("{statements}\n{marker}"), 1);
    let root = test_root("repeat-output-r4");
    let source = write_source(&root, &source_text);
    let baseline_dir = make_job_dir(&root, "baseline");
    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    require_success(
        &run_helper("run", &baseline_dir, &source, None),
        "repeat baseline",
    );
    require_success(
        &run_helper("capture", &capture_dir, &source, Some(&capsule_path)),
        "repeat capture",
    );
    require_success(
        &run_helper("resume", &capture_dir, &source, Some(&capsule_path)),
        "repeat resume",
    );
    for name in ["spike.log", "spike.pdf", "spike.aux", "repeat.txt"] {
        assert_eq!(
            read(&baseline_dir.join(name)),
            read(&capture_dir.join(name)),
            "{name}"
        );
    }
    assert_eq!(read(&capture_dir.join("repeat.txt")), b"SECOND\n");

    // Refuse a lookup only after both opens, writes and closes. The attempt's
    // file can still be removed, while unrelated pre-existing bytes survive.
    let root = test_root("repeat-output-late-refusal-r4");
    let source = write_source(
        &root,
        &source_text.replacen(
            marker,
            &format!(r"\openin3=missing-r4.tex\closein3 {marker}"),
            1,
        ),
    );
    let dir = make_job_dir(&root, "capture");
    let capsule = dir.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &dir, &source, Some(&capsule)),
        "late capture",
    );
    let log = read(&dir.join("spike.log"));
    fs::write(dir.join("keep.txt"), b"PRESERVE").unwrap();
    let resume = run_helper("resume", &dir, &source, Some(&capsule));
    assert_eq!(resume.status.code(), Some(40));
    assert!(stderr(&resume).contains("missing-r4.tex"));
    assert_eq!(read(&dir.join("spike.log")), log);
    assert_eq!(read(&dir.join("keep.txt")), b"PRESERVE");
    assert!(!dir.join("repeat.txt").exists());
    assert_artifacts_absent(&dir, "spike");
}

fn rewrite_capsule(path: &Path, dest: &Path, mutate: impl FnOnce(&mut CheckpointCapsule)) {
    let mut capsule = decode(&read(path)).expect("decode capsule for mutation");
    mutate(&mut capsule);
    fs::write(dest, encode(&capsule).expect("encode mutated capsule"))
        .expect("write mutated capsule");
}

fn count_bytes(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

#[test]
fn edited_unread_suffix_reuses_consumed_prefix_in_fresh_process() {
    let root = test_root("edit-suffix-reuse");
    let original_text = edit_source(EDIT_SUFFIX_ORIGINAL);
    let edited_text = edit_source(EDIT_SUFFIX_EDITED);
    let source = write_source(&root, &original_text);
    let original_path = root.join("original.tex");
    fs::write(&original_path, &original_text).expect("original snapshot");

    let baseline_original_dir = make_job_dir(&root, "baseline-original");
    require_success(
        &run_helper("run", &baseline_original_dir, &source, None),
        "uninterrupted original baseline",
    );
    let baseline_original_log = read(&baseline_original_dir.join("spike.log"));
    let baseline_original_pdf = read(&baseline_original_dir.join("spike.pdf"));
    let baseline_original_aux = read(&baseline_original_dir.join("spike.aux"));

    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    let capture = run_helper("capture", &capture_dir, &source, Some(&capsule_path));
    require_success(&capture, "edit-reuse capture");
    assert!(capsule_path.exists(), "capture wrote no capsule");
    let captured_log = read(&capture_dir.join("spike.log"));
    let capsule_bytes = read(&capsule_path);
    assert!(
        baseline_original_log.starts_with(&captured_log),
        "capture log is not the original prefix: {}",
        diff(&baseline_original_log, &captured_log)
    );
    assert!(!capture_dir.join("spike.pdf").exists());
    assert!(!capture_dir.join("spike.aux").exists());

    // This is the actual on-disk suffix edit.  Everything through the
    // checkpoint trigger line stays byte-identical.
    let edited_bytes = edited_text.into_bytes();
    fs::write(&source, &edited_bytes).expect("edit source suffix");

    let baseline_edited_dir = make_job_dir(&root, "baseline-edited");
    require_success(
        &run_helper("run", &baseline_edited_dir, &source, None),
        "clean rebuild of edited source",
    );
    let baseline_edited_log = read(&baseline_edited_dir.join("spike.log"));
    let baseline_edited_pdf = read(&baseline_edited_dir.join("spike.pdf"));
    let baseline_edited_aux = read(&baseline_edited_dir.join("spike.aux"));
    assert!(
        baseline_edited_log.starts_with(&captured_log),
        "edited clean log does not share the captured prefix: {}",
        diff(&baseline_edited_log, &captured_log)
    );
    assert_ne!(
        baseline_original_log, baseline_edited_log,
        "suffix edit did not change the log"
    );
    assert_ne!(
        baseline_original_pdf, baseline_edited_pdf,
        "suffix edit did not change the PDF"
    );
    assert_ne!(
        baseline_original_aux, baseline_edited_aux,
        "suffix edit did not change the aux"
    );

    let original_bytes = read(&original_path);
    let capsule = decode(&capsule_bytes).expect("decode captured capsule");
    let plan = edit_reuse::EditPlan::new(&capsule, &original_bytes, &edited_bytes, &source)
        .expect("valid suffix edit plan");
    assert!(plan.prefix_len() > 0);
    assert!(plan.prefix_len() < edited_bytes.len());
    eprintln!(
        "edit-reuse plan: prefix={} bytes next_line={} original={} B edited={} B",
        plan.prefix_len(),
        plan.next_line(),
        original_bytes.len(),
        edited_bytes.len()
    );

    let resume = run_helper_edit(&capture_dir, &source, &capsule_path, &original_path, None);
    require_success(&resume, "fresh-Vm edited continuation");
    let resume_report = format!(
        "{}{}",
        String::from_utf8_lossy(&resume.stdout),
        String::from_utf8_lossy(&resume.stderr)
    );
    assert!(
        resume_report.contains("EDIT-RESUME-OK"),
        "edited continuation did not report success: {resume_report}"
    );
    let resumed_log = read(&capture_dir.join("spike.log"));
    let resumed_pdf = read(&capture_dir.join("spike.pdf"));
    let resumed_aux = read(&capture_dir.join("spike.aux"));
    assert_eq!(
        baseline_edited_log,
        resumed_log,
        "edited resumed log differs from the clean edited rebuild: {}",
        diff(&baseline_edited_log, &resumed_log)
    );
    assert_eq!(
        baseline_edited_pdf,
        resumed_pdf,
        "edited resumed PDF differs from the clean edited rebuild: {}",
        diff(&baseline_edited_pdf, &resumed_pdf)
    );
    assert_eq!(
        baseline_edited_aux,
        resumed_aux,
        "edited resumed aux differs from the clean edited rebuild: {}",
        diff(&baseline_edited_aux, &resumed_aux)
    );
    let log_text = String::from_utf8_lossy(&resumed_log);
    assert_eq!(
        count_bytes(&resumed_log, b"PREFIX-MARKER-ONCE"),
        1,
        "the saved prefix was replayed"
    );
    assert_eq!(
        count_bytes(&resumed_log, b"REPLAYED-EVERYJOB"),
        0,
        "\\everyjob was replayed"
    );
    assert!(
        log_text.contains("INSERTED-SUFFIX-LINE-ONE"),
        "inserted suffix line is missing from the final log"
    );
    assert!(
        log_text.contains("AFTER-CHECKPOINT-EDITED: PAGE-TWO-MACRO/4242"),
        "saved macro/register continuation is missing from the final log"
    );
    assert_eq!(
        String::from_utf8_lossy(&resumed_aux),
        "AUX-EDITED: PAGE-TWO-MACRO/4242\n"
    );
    let terminal = format!(
        "{}{}",
        String::from_utf8_lossy(&resume.stdout),
        String::from_utf8_lossy(&resume.stderr)
    );
    assert!(
        !terminal.contains("This is lrs-vm"),
        "resume replayed the startup banner: {terminal}"
    );
    assert!(
        !terminal.contains("PREFIX-MARKER-ONCE"),
        "resume replayed the prefix marker on the terminal: {terminal}"
    );

    eprintln!(
        "edit-reuse hashes: original log={} pdf={} aux={}",
        hex(&sha256(&baseline_original_log)),
        hex(&sha256(&baseline_original_pdf)),
        hex(&sha256(&baseline_original_aux))
    );
    eprintln!(
        "edit-reuse hashes: edited log={} pdf={} aux={}",
        hex(&sha256(&baseline_edited_log)),
        hex(&sha256(&baseline_edited_pdf)),
        hex(&sha256(&baseline_edited_aux))
    );
    eprintln!(
        "edit-reuse hashes: resumed log={} pdf={} aux={} capsule={}",
        hex(&sha256(&resumed_log)),
        hex(&sha256(&resumed_pdf)),
        hex(&sha256(&resumed_aux)),
        hex(&sha256(&capsule_bytes))
    );

    // Negative controls.  Every refusal must leave the committed log, the
    // capsule and the completed PDF/aux exactly as the successful resume left
    // them. Cursor validation below uses its own fresh capture instead.
    let assert_refused = |label: &str,
                          output: &Output,
                          expected_code: i32,
                          log_before: &[u8],
                          pdf_before: &[u8],
                          aux_before: &[u8],
                          capsule_before: &[u8]| {
        assert_eq!(
            output.status.code(),
            Some(expected_code),
            "{label} was not refused with {expected_code}: {}\n{}",
            stderr(output),
            String::from_utf8_lossy(&output.stdout)
        );
        assert_eq!(
            read(&capture_dir.join("spike.log")),
            log_before,
            "{label} changed the committed log"
        );
        assert_eq!(
            read(&capture_dir.join("spike.pdf")),
            pdf_before,
            "{label} changed the committed PDF"
        );
        assert_eq!(
            read(&capture_dir.join("spike.aux")),
            aux_before,
            "{label} changed the committed aux"
        );
        assert_eq!(
            read(&capsule_path),
            capsule_before,
            "{label} changed the captured capsule"
        );
    };

    // The newline at prefix_len-1 is the last consumed byte.  Editing it, or
    // any byte inside the buffered current line, intersects the prefix.
    let mut at_boundary = edited_bytes.clone();
    at_boundary[plan.prefix_len() - 1] = b'X';
    fs::write(&source, &at_boundary).expect("boundary edit");
    let refused = run_helper_edit(&capture_dir, &source, &capsule_path, &original_path, None);
    assert_refused(
        "edit at consumed boundary",
        &refused,
        42,
        &resumed_log,
        &resumed_pdf,
        &resumed_aux,
        &capsule_bytes,
    );

    let mut current_line = edited_bytes.clone();
    current_line[plan.prefix_len() - 2] ^= 0x01;
    fs::write(&source, &current_line).expect("current-line edit");
    let refused = run_helper_edit(&capture_dir, &source, &capsule_path, &original_path, None);
    assert_refused(
        "edit overlapping buffered current line",
        &refused,
        42,
        &resumed_log,
        &resumed_pdf,
        &resumed_aux,
        &capsule_bytes,
    );

    let mut before_boundary = edited_bytes.clone();
    before_boundary[0] = b'X';
    fs::write(&source, &before_boundary).expect("before-boundary edit");
    let refused = run_helper_edit(&capture_dir, &source, &capsule_path, &original_path, None);
    assert_refused(
        "edit before consumed prefix",
        &refused,
        42,
        &resumed_log,
        &resumed_pdf,
        &resumed_aux,
        &capsule_bytes,
    );
    fs::write(&source, &edited_bytes).expect("restore valid edited source");

    // Use a new capture with its exact unappended prefix and no PDF/aux, so
    // cursor validation cannot be masked by LogMismatch or OutputExists.
    let cursor_dir = make_job_dir(&root, "fresh-cursor-capture");
    let cursor_capsule = cursor_dir.join("checkpoint.cap");
    fs::write(&source, &original_bytes).expect("restore original for fresh capture");
    require_success(
        &run_helper("capture", &cursor_dir, &source, Some(&cursor_capsule)),
        "fresh cursor capture",
    );
    let cursor_log = read(&cursor_dir.join("spike.log"));
    let cursor_bytes = read(&cursor_capsule);
    fs::write(&source, &edited_bytes).expect("edit fresh cursor source");
    let bad_cursor = cursor_dir.join("bad-cursor.cap");
    rewrite_capsule(&cursor_capsule, &bad_cursor, |capsule| {
        let top = capsule
            .state
            .input_stack
            .last_mut()
            .expect("captured input level");
        top.loc = top.limit + 2;
    });
    let refused = run_helper_edit(&cursor_dir, &source, &bad_cursor, &original_path, None);
    assert_eq!(refused.status.code(), Some(40));
    assert!(
        stderr(&refused).contains("UnsupportedBoundary"),
        "{}",
        stderr(&refused)
    );
    assert!(
        stderr(&refused).contains("buffer cursor is inconsistent"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(read(&cursor_dir.join("spike.log")), cursor_log);
    assert_eq!(read(&cursor_capsule), cursor_bytes);
    assert_artifacts_absent(&cursor_dir, "spike");

    let bad_dependency = capture_dir.join("bad-dependency.cap");
    rewrite_capsule(&capsule_path, &bad_dependency, |capsule| {
        let dependency = capsule
            .dependencies
            .iter_mut()
            .find(|dependency| dependency.kind == DependencyKind::Tfm)
            .expect("TFM dependency");
        dependency.sha256[0] ^= 0xff;
    });
    let refused = run_helper_edit(&capture_dir, &source, &bad_dependency, &original_path, None);
    assert_refused(
        "changed TFM resource",
        &refused,
        40,
        &resumed_log,
        &resumed_pdf,
        &resumed_aux,
        &capsule_bytes,
    );

    let refused = run_helper_edit(
        &capture_dir,
        &source,
        &capsule_path,
        &original_path,
        Some("0"),
    );
    assert_refused(
        "changed log environment",
        &refused,
        40,
        &resumed_log,
        &resumed_pdf,
        &resumed_aux,
        &capsule_bytes,
    );

    let other_source = root.join("src/spike-other.tex");
    fs::write(&other_source, &edited_bytes).expect("alternate source path");
    let refused = run_helper_edit(
        &capture_dir,
        &other_source,
        &capsule_path,
        &original_path,
        None,
    );
    assert_refused(
        "changed source path",
        &refused,
        42,
        &resumed_log,
        &resumed_pdf,
        &resumed_aux,
        &capsule_bytes,
    );

    // The ordinary production resume still rejects the same on-disk edit
    // with full source equality; edit reuse is a separate test-only path.
    let production = run_helper("resume", &capture_dir, &source, Some(&capsule_path));
    assert_eq!(production.status.code(), Some(40));
    assert!(stderr(&production).contains("SourceMismatch"));
    assert_eq!(read(&capture_dir.join("spike.log")), resumed_log);
    assert_eq!(read(&capture_dir.join("spike.pdf")), resumed_pdf);
    assert_eq!(read(&capture_dir.join("spike.aux")), resumed_aux);
    assert_eq!(read(&capsule_path), capsule_bytes);

    eprintln!(
        "edit-reuse controls: prefix/current-line/before-boundary/malformed-cursor/\
         changed-resource/changed-env/changed-path/production-resume all refused"
    );
}

#[test]
fn edit_plan_rejects_a_different_capsule_with_equal_normalized_source() {
    let root = test_root("edit-plan-cross-capsule");
    let original = edit_source(EDIT_SUFFIX_ORIGINAL).into_bytes();
    let edited = edit_source(EDIT_SUFFIX_EDITED).into_bytes();
    let source = write_source(&root, std::str::from_utf8(&original).unwrap());
    let dir_a = make_job_dir(&root, "capture-a");
    let cap_a = dir_a.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &dir_a, &source, Some(&cap_a)),
        "capture A",
    );
    let a = decode(&read(&cap_a)).unwrap();
    let plan = edit_reuse::EditPlan::new(&a, &original, &edited, &source).unwrap();

    // Actual second capture at the same source path. Host trims the extra
    // raw spaces, so normalized input lines and the current cursor coincide.
    let original_b = std::str::from_utf8(&original).unwrap().replacen(
        "\\count255=4242\n",
        "\\count255=4242  \n",
        1,
    );
    assert_ne!(original_b.as_bytes(), original.as_slice());
    fs::write(&source, original_b.as_bytes()).unwrap();
    let dir_b = make_job_dir(&root, "capture-b");
    let cap_b = dir_b.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &dir_b, &source, Some(&cap_b)),
        "capture B",
    );
    let b = decode(&read(&cap_b)).unwrap();
    assert_eq!(a.state.files[0].lines, b.state.files[0].lines);
    assert_eq!(a.state.files[0].next, b.state.files[0].next);
    assert_ne!(a.source.sha256, b.source.sha256);
    let log_b = read(&dir_b.join("spike.log"));
    let bytes_b = read(&cap_b);
    fs::write(&source, &edited).unwrap();
    let mut vm = Vm::new(BATCH_MODE, true).unwrap();
    vm.ini = true;
    let result = edit_reuse::resume_edited_and_finish(&mut vm, b, &source, &plan);
    assert!(
        matches!(result, Err(CheckpointError::SourceMismatch { ref detail })
        if detail.contains("edit plan belongs to a different capsule")),
        "{result:?}"
    );
    assert_eq!(read(&dir_b.join("spike.log")), log_b);
    assert_eq!(read(&cap_b), bytes_b);
    assert_artifacts_absent(&dir_b, "spike");
}
