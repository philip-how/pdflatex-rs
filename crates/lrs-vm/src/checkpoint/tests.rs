//! Independent-process evidence and fail-closed controls for the
//! experimental checkpoint profile.  These tests are compiled only in the
//! test profile; the production CLI has no checkpoint path.

use super::edit_aware;
use super::loaded;
use super::loaded_aux;
use super::loaded_edit;
use super::loaded_para;
use super::loaded_two_output;
use super::loaded_two_output_edit;
use super::*;
use crate::{nodes::Node, ids::TokenList, token::Token};
use crate::host::split_lines;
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

fn run_helper_edit(dir: &Path, source: &Path, capsule: &Path) -> Output {
    run_helper_with_env("resume_edit", dir, source, Some(capsule), None, &[])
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
    if let Ok(tcx) = std::env::var("LRS_CHECKPOINT_TCX") {
        vm.host.set_translate_file(&tcx);
    }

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
        "capture_edit" => {
            let capsule = capsule.expect("edit capture capsule path");
            let trigger = vm.id_lookup(b"checkpointhere");
            test_hook::arm_capture_edit(trigger, source.clone(), capsule);
            vm.run(source.to_str().expect("utf-8 source path"));
            eprintln!("capture_edit helper returned without reaching the trigger");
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
        "resume_edit" => {
            let capsule_path = capsule.expect("edit resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read edit capsule");
            let capsule = match edit_aware::decode(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("EDIT-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            match edit_aware::resume_edit_aware_and_finish(&mut vm, capsule, &source) {
                Ok(outcome) => {
                    if vm.exit_failure() {
                        eprintln!(
                            "edited resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "EDIT-RESUME-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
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

fn run_capture_edit(dir: &Path, source: &Path, capsule: &Path) -> Output {
    run_helper("capture_edit", dir, source, Some(capsule))
}

fn assert_edit_refused(
    label: &str,
    output: &Output,
    expected: &str,
    dir: &Path,
    capsule_path: &Path,
    log_before: &[u8],
    capsule_before: &[u8],
) {
    assert_eq!(
        output.status.code(),
        Some(40),
        "{label} was not refused: {}\n{}",
        stderr(output),
        String::from_utf8_lossy(&output.stdout)
    );
    let text = stderr(output);
    assert!(
        text.contains(expected),
        "{label} produced the wrong refusal ({expected}): {text}"
    );
    assert_eq!(
        read(&dir.join("spike.log")),
        log_before,
        "{label} changed the committed log"
    );
    assert_eq!(
        sha256(&read(capsule_path)),
        sha256(capsule_before),
        "{label} changed the captured capsule"
    );
    assert_artifacts_absent(dir, "spike");
    println!("{label}: refused: {}", text.trim());
}

fn fresh_edit_capture(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let root = test_root(name);
    let source = write_source(&root, &edit_source(EDIT_SUFFIX_ORIGINAL));
    let dir = make_job_dir(&root, "capture");
    let capsule = dir.join("checkpoint.cap");
    require_success(
        &run_capture_edit(&dir, &source, &capsule),
        &format!("{name} edit capture"),
    );
    (root, source, dir, capsule)
}

fn rewrite_edit_capsule(
    path: &Path,
    dest: &Path,
    mutate: impl FnOnce(&mut edit_aware::EditAwareCapsule),
) {
    let mut capsule = edit_aware::decode(&read(path)).expect("decode edit capsule");
    mutate(&mut capsule);
    fs::write(dest, edit_aware::encode(&capsule).expect("encode edit capsule"))
        .expect("write mutated edit capsule");
}

#[test]
fn edit_aware_prefix_reuse_matches_clean_edited_rebuild() {
    let root = test_root("edit-prefix-reuse");
    let original_text = edit_source(EDIT_SUFFIX_ORIGINAL);
    let edited_text = edit_source(EDIT_SUFFIX_EDITED);
    let original_bytes = original_text.clone().into_bytes();
    let edited_bytes = edited_text.clone().into_bytes();
    let source = write_source(&root, &original_text);
    let backup = root.join("original-source.tex");
    fs::write(&backup, &original_bytes).expect("original backup evidence");

    let baseline_original_dir = make_job_dir(&root, "baseline-original");
    require_success(
        &run_helper("run", &baseline_original_dir, &source, None),
        "uninterrupted original baseline",
    );
    let baseline_original_log = read(&baseline_original_dir.join("spike.log"));
    let baseline_original_pdf = read(&baseline_original_dir.join("spike.pdf"));
    let baseline_original_aux = read(&baseline_original_dir.join("spike.aux"));

    // The unchanged-source V2 profile is captured before the edit and must
    // keep its complete-source contract afterwards.
    let ordinary_dir = make_job_dir(&root, "ordinary-v2-capture");
    let ordinary_capsule = ordinary_dir.join("checkpoint.cap");
    require_success(
        &run_helper("capture", &ordinary_dir, &source, Some(&ordinary_capsule)),
        "ordinary V2 capture",
    );
    let ordinary_log = read(&ordinary_dir.join("spike.log"));
    let ordinary_bytes = read(&ordinary_capsule);

    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("checkpoint.cap");
    let capture = run_capture_edit(&capture_dir, &source, &capsule_path);
    require_success(&capture, "edit-aware V3 capture");
    let captured_log = read(&capture_dir.join("spike.log"));
    let capsule_bytes = read(&capsule_path);
    assert!(
        baseline_original_log.starts_with(&captured_log),
        "capture log is not the original prefix: {}",
        diff(&baseline_original_log, &captured_log)
    );
    assert_artifacts_absent(&capture_dir, "spike");

    let capsule = edit_aware::decode(&capsule_bytes).expect("decode V3 capsule");
    assert_eq!(capsule.magic, EDIT_CAPSULE_MAGIC);
    assert_eq!(capsule.version, EDIT_CAPSULE_VERSION);
    assert_eq!(capsule.profile, EDIT_PROFILE_NAME);
    assert_eq!(capsule.profile_version, EDIT_PROFILE_VERSION);
    assert_eq!(capsule.engine, EDIT_ENGINE_IDENTITY);
    assert_eq!(capsule.source.sha256, sha256(&original_bytes));
    assert_eq!(capsule.source.len, original_bytes.len() as u64);
    assert_eq!(capsule.state.files.len(), 1);
    assert_eq!(capsule.state.in_open, 1);
    assert_eq!(
        capsule.prefix.next_line as usize, capsule.state.files[0].next,
        "captured first unread line"
    );
    assert_eq!(
        capsule.prefix.line_count as usize,
        capsule.state.files[0].lines.len()
    );
    assert!(capsule.prefix.next_line >= 1);
    assert!(capsule.prefix.next_line < capsule.prefix.line_count);
    assert!(capsule.prefix.len > 0);
    assert!(capsule.prefix.len < original_bytes.len() as u64);
    assert_eq!(
        capsule.prefix.sha256,
        sha256(&original_bytes[..capsule.prefix.len as usize])
    );
    assert_eq!(
        capsule.prefix.end_line_char,
        capsule.state.eqtb.int_par(crate::END_LINE_CHAR_CODE)
    );
    assert!(capsule.prefix.end_line_char >= 0 && capsule.prefix.end_line_char <= 255);
    assert!(capsule.host.translate_display.is_none());
    assert_eq!(
        capsule.host.xord,
        (0..=255u8).collect::<Vec<u8>>(),
        "V3 profile requires identity xord"
    );
    assert_eq!(
        capsule.prefix.sha256,
        sha256(&original_bytes[..capsule.prefix.len as usize])
    );
    eprintln!(
        "edit-aware V3 capsule: prefix={} B next_line={} lines={} source={} B",
        capsule.prefix.len,
        capsule.prefix.next_line,
        capsule.prefix.line_count,
        capsule.source.len
    );

    // Actual on-disk suffix edit after capture.
    fs::write(&source, &edited_bytes).expect("edit source suffix");

    let baseline_edited_dir = make_job_dir(&root, "baseline-edited");
    require_success(
        &run_helper("run", &baseline_edited_dir, &source, None),
        "clean rebuild of edited source",
    );
    let baseline_edited_log = read(&baseline_edited_dir.join("spike.log"));
    let baseline_edited_pdf = read(&baseline_edited_dir.join("spike.pdf"));
    let baseline_edited_aux = read(&baseline_edited_dir.join("spike.aux"));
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

    // Resume needs only the capsule and current source.  The original-source
    // backup is removed while the fresh process runs, then restored only as
    // evidence.
    fs::remove_file(&backup).expect("remove original backup before resume");
    assert!(!backup.exists());
    let resume = run_helper_edit(&capture_dir, &source, &capsule_path);
    require_success(&resume, "fresh-Vm V3 edit resume");
    fs::write(&backup, &original_bytes).expect("restore original backup evidence");
    let report = format!(
        "{}{}",
        String::from_utf8_lossy(&resume.stdout),
        String::from_utf8_lossy(&resume.stderr)
    );
    assert!(
        report.contains("EDIT-RESUME-OK"),
        "edit resume did not report success: {report}"
    );
    let resumed_log = read(&capture_dir.join("spike.log"));
    let resumed_pdf = read(&capture_dir.join("spike.pdf"));
    let resumed_aux = read(&capture_dir.join("spike.aux"));
    assert_eq!(
        baseline_edited_log, resumed_log,
        "resumed log differs from the clean edited rebuild: {}",
        diff(&baseline_edited_log, &resumed_log)
    );
    assert_eq!(
        baseline_edited_pdf, resumed_pdf,
        "resumed PDF differs from the clean edited rebuild: {}",
        diff(&baseline_edited_pdf, &resumed_pdf)
    );
    assert_eq!(
        baseline_edited_aux, resumed_aux,
        "resumed aux differs from the clean edited rebuild: {}",
        diff(&baseline_edited_aux, &resumed_aux)
    );
    assert_ne!(
        baseline_original_log, resumed_log,
        "resumed output did not reflect the edit"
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
    assert!(log_text.contains("INSERTED-SUFFIX-LINE-ONE"));
    assert!(log_text.contains("INSERTED-SUFFIX-LINE-TWO"));
    assert!(
        log_text.contains("AFTER-CHECKPOINT-EDITED: PAGE-TWO-MACRO/4242"),
        "saved macro/register continuation missing"
    );
    assert!(
        String::from_utf8_lossy(&baseline_original_log).contains("in paragraph at lines 21--22"),
        "original warning position changed"
    );
    assert!(
        String::from_utf8_lossy(&baseline_edited_log).contains("in paragraph at lines 22--23"),
        "edited warning position did not shift"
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
    assert!(!terminal.contains("This is lrs-vm"));
    assert!(!terminal.contains("PREFIX-MARKER-ONCE"));

    // Ordinary V2 resume still requires complete source equality.
    let ordinary_resume = run_helper("resume", &ordinary_dir, &source, Some(&ordinary_capsule));
    assert_eq!(ordinary_resume.status.code(), Some(40));
    assert!(stderr(&ordinary_resume).contains("SourceMismatch"));
    assert_eq!(read(&ordinary_dir.join("spike.log")), ordinary_log);
    assert_eq!(read(&ordinary_capsule), ordinary_bytes);
    assert_artifacts_absent(&ordinary_dir, "spike");

    // The two capsule families are not decodable by each other.
    assert!(edit_aware::decode(&ordinary_bytes).is_err());
    assert!(decode(&capsule_bytes).is_err());

    eprintln!(
        "edit-aware hashes: original log={} pdf={} aux={}",
        hex(&sha256(&baseline_original_log)),
        hex(&sha256(&baseline_original_pdf)),
        hex(&sha256(&baseline_original_aux))
    );
    eprintln!(
        "edit-aware hashes: edited log={} pdf={} aux={}",
        hex(&sha256(&baseline_edited_log)),
        hex(&sha256(&baseline_edited_pdf)),
        hex(&sha256(&baseline_edited_aux))
    );
    eprintln!(
        "edit-aware hashes: resumed log={} pdf={} aux={} capsule={}",
        hex(&sha256(&resumed_log)),
        hex(&sha256(&resumed_pdf)),
        hex(&sha256(&resumed_aux)),
        hex(&sha256(&capsule_bytes))
    );
}

#[test]
fn edit_aware_crosscases_crlf_trailing_spaces_and_no_final_newline() {
    fn run_case(name: &str, prefix: &str, suffix_original: &str, suffix_edited: &str) {
        let root = test_root(name);
        let source = write_source(&root, &format!("{prefix}{suffix_original}"));
        let original_bytes = read(&source);
        let baseline_original_dir = make_job_dir(&root, "baseline-original");
        require_success(
            &run_helper("run", &baseline_original_dir, &source, None),
            &format!("{name} original baseline"),
        );
        let original_log = read(&baseline_original_dir.join("spike.log"));
        let original_pdf = read(&baseline_original_dir.join("spike.pdf"));
        let original_aux = read(&baseline_original_dir.join("spike.aux"));

        let capture_dir = make_job_dir(&root, "capture");
        let capsule_path = capture_dir.join("checkpoint.cap");
        require_success(
            &run_capture_edit(&capture_dir, &source, &capsule_path),
            &format!("{name} capture"),
        );
        let captured_log = read(&capture_dir.join("spike.log"));
        assert!(
            original_log.starts_with(&captured_log),
            "{name}: capture log is not the original prefix"
        );
        let capsule = edit_aware::decode(&read(&capsule_path)).expect("decode crosscase capsule");
        assert_eq!(
            capsule.prefix.sha256,
            sha256(&original_bytes[..capsule.prefix.len as usize]),
            "{name}: prefix digest"
        );

        fs::write(&source, format!("{prefix}{suffix_edited}")).expect("crosscase edit");
        let baseline_edited_dir = make_job_dir(&root, "baseline-edited");
        require_success(
            &run_helper("run", &baseline_edited_dir, &source, None),
            &format!("{name} edited baseline"),
        );
        let edited_log = read(&baseline_edited_dir.join("spike.log"));
        let edited_pdf = read(&baseline_edited_dir.join("spike.pdf"));
        let edited_aux = read(&baseline_edited_dir.join("spike.aux"));
        assert_ne!(original_log, edited_log, "{name}: edit did not change log");
        assert_ne!(original_pdf, edited_pdf, "{name}: edit did not change PDF");
        assert_ne!(original_aux, edited_aux, "{name}: edit did not change aux");

        let resume = run_helper_edit(&capture_dir, &source, &capsule_path);
        require_success(&resume, &format!("{name} resume"));
        let resumed_log = read(&capture_dir.join("spike.log"));
        let resumed_pdf = read(&capture_dir.join("spike.pdf"));
        let resumed_aux = read(&capture_dir.join("spike.aux"));
        assert_eq!(edited_log, resumed_log, "{name}: log differs");
        assert_eq!(edited_pdf, resumed_pdf, "{name}: PDF differs");
        assert_eq!(edited_aux, resumed_aux, "{name}: aux differs");
        assert!(String::from_utf8_lossy(&resumed_log).contains("AFTER-CHECKPOINT"));
        println!(
            "{name}: prefix={} B next_line={} original={} B edited={} B",
            capsule.prefix.len,
            capsule.prefix.next_line,
            original_bytes.len(),
            fs::metadata(&source).map(|m| m.len()).unwrap_or(0)
        );
    }

    let crlf_prefix = EDIT_PREFIX.replace('\n', "\r\n");
    let crlf_original = EDIT_SUFFIX_ORIGINAL.replace('\n', "\r\n");
    let crlf_edited = EDIT_SUFFIX_EDITED.replace('\n', "\r\n");
    run_case(
        "edit-cross-crlf",
        &crlf_prefix,
        &crlf_original,
        &crlf_edited,
    );

    let spaced_prefix = EDIT_PREFIX
        .replacen("\\count255=4242\n", "\\count255=4242   \n", 1)
        .replacen("\\checkpointhere\n", "\\checkpointhere   \n", 1);
    run_case(
        "edit-cross-trailing-spaces",
        &spaced_prefix,
        EDIT_SUFFIX_ORIGINAL,
        EDIT_SUFFIX_EDITED,
    );

    run_case(
        "edit-cross-no-final-newline",
        EDIT_PREFIX,
        EDIT_SUFFIX_ORIGINAL.trim_end_matches('\n'),
        EDIT_SUFFIX_EDITED.trim_end_matches('\n'),
    );

    // The reverse direction (edited source captured, original suffix restored)
    // covers net suffix deletion as well as insertion.
    run_case(
        "edit-cross-reverse-delete",
        EDIT_PREFIX,
        EDIT_SUFFIX_EDITED,
        EDIT_SUFFIX_ORIGINAL,
    );
}

fn mutation_case(
    name: &str,
    expected: &str,
    mutate: impl FnOnce(&mut edit_aware::EditAwareCapsule),
) {
    let (_, source, dir, capsule_path) = fresh_edit_capture(name);
    let log_before = read(&dir.join("spike.log"));
    fs::write(&source, edit_source(EDIT_SUFFIX_EDITED)).expect("edit suffix");
    let bad = dir.join("bad.cap");
    rewrite_edit_capsule(&capsule_path, &bad, mutate);
    let capsule_before = read(&bad);
    let resume = run_helper_edit(&dir, &source, &bad);
    assert_edit_refused(
        name,
        &resume,
        expected,
        &dir,
        &bad,
        &log_before,
        &capsule_before,
    );
}

fn raw_prefix_case(name: &str, edited_text: &str) {
    let (_, source, dir, capsule_path) = fresh_edit_capture(name);
    let log_before = read(&dir.join("spike.log"));
    let capsule_before = read(&capsule_path);
    fs::write(&source, edited_text).expect("write edited source");
    let resume = run_helper_edit(&dir, &source, &capsule_path);
    assert_edit_refused(
        name,
        &resume,
        "raw consumed/buffered source prefix changed",
        &dir,
        &capsule_path,
        &log_before,
        &capsule_before,
    );
}

#[test]
fn edit_aware_rejects_raw_prefix_cursor_and_capsule_association_changes() {
    let original = edit_source(EDIT_SUFFIX_ORIGINAL);
    raw_prefix_case(
        "edit-neg-consumed-whitespace",
        &original.replacen("\\count255=4242\n", "\\count255=4242  \n", 1),
    );
    raw_prefix_case(
        "edit-neg-current-buffer",
        &original.replacen("\\checkpointhere\n", "\\checkpointhere \n", 1),
    );

    mutation_case(
        "edit-neg-bad-cursor",
        "buffer cursor is inconsistent",
        |capsule| {
            let top = capsule
                .state
                .input_stack
                .last_mut()
                .expect("captured input level");
            top.loc = top.limit + 2;
        },
    );
    mutation_case(
        "edit-neg-prefix-digest",
        "raw consumed/buffered source prefix changed",
        |capsule| capsule.prefix.sha256[0] ^= 0xff,
    );
    mutation_case(
        "edit-neg-next-line",
        "prefix cursor/line count does not match",
        |capsule| capsule.prefix.next_line += 1,
    );
    mutation_case(
        "edit-neg-source-length",
        "prefix length exceeds the captured source length",
        |capsule| capsule.source.len = capsule.prefix.len - 1,
    );
    mutation_case(
        "edit-neg-profile",
        "IncompatibleProfile",
        |capsule| capsule.profile = "other-edit-profile".to_string(),
    );
    mutation_case(
        "edit-neg-version",
        "UnsupportedVersion",
        |capsule| capsule.version = EDIT_CAPSULE_VERSION + 1,
    );
    mutation_case(
        "edit-neg-engine",
        "IncompatibleEngine",
        |capsule| capsule.engine = "other-engine/schema-33".to_string(),
    );
    mutation_case(
        "edit-neg-tcx",
        "IncompatibleProfile",
        |capsule| capsule.host.translate_display = Some("/tmp/other.tcx".to_string()),
    );

    // A path change is refused before the current bytes are interpreted.
    let (root, source, dir, capsule_path) = fresh_edit_capture("edit-neg-source-path");
    let log_before = read(&dir.join("spike.log"));
    let capsule_before = read(&capsule_path);
    let edited = edit_source(EDIT_SUFFIX_EDITED);
    fs::write(&source, &edited).expect("edit suffix");
    let other = root.join("src/spike-other.tex");
    fs::write(&other, &edited).expect("alternate path");
    let resume = run_helper_edit(&dir, &other, &capsule_path);
    assert_edit_refused(
        "edit-neg-source-path",
        &resume,
        "does not match captured",
        &dir,
        &capsule_path,
        &log_before,
        &capsule_before,
    );

    // Wrong frame/checksum is refused at decode, before any state work.
    let (_, source, dir, capsule_path) = fresh_edit_capture("edit-neg-frame-corruption");
    let log_before = read(&dir.join("spike.log"));
    fs::write(&source, edit_source(EDIT_SUFFIX_EDITED)).expect("edit suffix");
    let corrupt = dir.join("corrupt.cap");
    let mut bytes = read(&capsule_path);
    bytes[48] ^= 1;
    fs::write(&corrupt, &bytes).expect("corrupt frame");
    let resume = run_helper_edit(&dir, &source, &corrupt);
    assert_edit_refused(
        "edit-neg-frame-corruption",
        &resume,
        "integrity check failed",
        &dir,
        &corrupt,
        &log_before,
        &read(&corrupt),
    );

    let truncated = dir.join("truncated.cap");
    let mut bytes = read(&capsule_path);
    bytes.truncate(bytes.len() / 2);
    fs::write(&truncated, &bytes).expect("truncated capsule");
    let resume = run_helper_edit(&dir, &source, &truncated);
    assert_edit_refused(
        "edit-neg-truncated",
        &resume,
        "InvalidCapsule",
        &dir,
        &truncated,
        &log_before,
        &read(&truncated),
    );
}

#[test]
fn edit_aware_preserves_closed_resources_and_output_ownership() {
    // Changed log policy.
    let (_, source, dir, capsule_path) = fresh_edit_capture("edit-neg-env");
    let log_before = read(&dir.join("spike.log"));
    let capsule_before = read(&capsule_path);
    fs::write(&source, edit_source(EDIT_SUFFIX_EDITED)).expect("edit suffix");
    let resume = run_helper_with_env(
        "resume_edit",
        &dir,
        &source,
        Some(&capsule_path),
        Some("0"),
        &[],
    );
    assert_edit_refused(
        "edit-neg-env",
        &resume,
        "EnvironmentMismatch",
        &dir,
        &capsule_path,
        &log_before,
        &capsule_before,
    );

    // Changed TFM dependency hash.
    let (_, source, dir, capsule_path) = fresh_edit_capture("edit-neg-resource");
    let log_before = read(&dir.join("spike.log"));
    fs::write(&source, edit_source(EDIT_SUFFIX_EDITED)).expect("edit suffix");
    let bad = dir.join("bad-resource.cap");
    rewrite_edit_capsule(&capsule_path, &bad, |capsule| {
        let dependency = capsule
            .dependencies
            .iter_mut()
            .find(|dependency| dependency.kind == DependencyKind::Tfm)
            .expect("TFM dependency");
        dependency.sha256[0] ^= 0xff;
    });
    let capsule_before = read(&bad);
    let resume = run_helper_edit(&dir, &source, &bad);
    assert_edit_refused(
        "edit-neg-resource",
        &resume,
        "DependencyMismatch",
        &dir,
        &bad,
        &log_before,
        &capsule_before,
    );

    // Recorded-absent VF becomes present.
    let (_, source, dir, capsule_path) = fresh_edit_capture("edit-neg-absent-vf");
    let log_before = read(&dir.join("spike.log"));
    let capsule_before = read(&capsule_path);
    fs::write(&source, edit_source(EDIT_SUFFIX_EDITED)).expect("edit suffix");
    fs::write(
        dir.join("cmr10.vf"),
        [0xf7, 0xca, 0, 0, 0, 0, 0, 0, 0xa0, 0, 0, 0xf8],
    )
    .expect("valid VF bytes");
    let resume = run_helper_edit(&dir, &source, &capsule_path);
    assert_edit_refused(
        "edit-neg-absent-vf",
        &resume,
        "recorded absent",
        &dir,
        &capsule_path,
        &log_before,
        &capsule_before,
    );

    // Existing outputs are preserved byte-for-byte.
    let (_, source, dir, capsule_path) = fresh_edit_capture("edit-neg-existing-output");
    let log_before = read(&dir.join("spike.log"));
    let capsule_before = read(&capsule_path);
    fs::write(&source, edit_source(EDIT_SUFFIX_EDITED)).expect("edit suffix");
    let stale_pdf = dir.join("spike.pdf");
    let stale_aux = dir.join("spike.aux");
    fs::write(&stale_pdf, b"stale PDF must survive").unwrap();
    fs::write(&stale_aux, b"stale aux must survive").unwrap();
    let resume = run_helper_edit(&dir, &source, &capsule_path);
    assert_eq!(resume.status.code(), Some(40));
    assert!(stderr(&resume).contains("OutputExists") || stderr(&resume).contains("already exists"));
    assert_eq!(read(&stale_pdf), b"stale PDF must survive");
    assert_eq!(read(&stale_aux), b"stale aux must survive");
    assert_eq!(read(&dir.join("spike.log")), log_before);
    assert_eq!(read(&capsule_path), capsule_before);
    println!("edit-neg-existing-output: refused: {}", stderr(&resume).trim());

    // Unknown late lookup after aux/PDF activity is rolled back.
    let late_suffix = EDIT_SUFFIX_EDITED.replacen(
        "\\end\n",
        "\\openin3=missing-edit.tex \\closein3\n\\end\n",
        1,
    );
    let (_, source, dir, capsule_path) = fresh_edit_capture("edit-neg-late-lookup");
    let log_before = read(&dir.join("spike.log"));
    let capsule_before = read(&capsule_path);
    fs::write(&source, edit_source(&late_suffix)).expect("late lookup edit");
    let resume = run_helper_edit(&dir, &source, &capsule_path);
    assert_edit_refused(
        "edit-neg-late-lookup",
        &resume,
        "missing-edit.tex",
        &dir,
        &capsule_path,
        &log_before,
        &capsule_before,
    );

    // Reopening an attempt-owned output is allowed and matches a clean run.
    let owned_suffix = EDIT_SUFFIX_EDITED.replacen(
        "\\end\n",
        "\\immediate\\openout2=repeat.txt\n\
         \\immediate\\write2{FIRST}\\immediate\\closeout2\n\
         \\immediate\\openout2=./repeat.txt\n\
         \\immediate\\write2{SECOND}\\immediate\\closeout2\n\
         \\end\n",
        1,
    );
    let (_, source, dir, capsule_path) = fresh_edit_capture("edit-owned-output");
    fs::write(&source, edit_source(&owned_suffix)).expect("owned output edit");
    let clean_dir = make_job_dir(
        source.parent().unwrap().parent().unwrap(),
        "owned-output-clean",
    );
    require_success(
        &run_helper("run", &clean_dir, &source, None),
        "clean owned-output rebuild",
    );
    let resume = run_helper_edit(&dir, &source, &capsule_path);
    require_success(&resume, "owned-output edit resume");
    for name in ["spike.log", "spike.pdf", "spike.aux", "repeat.txt"] {
        assert_eq!(
            read(&clean_dir.join(name)),
            read(&dir.join(name)),
            "owned-output {name} differs"
        );
    }
    assert_eq!(read(&dir.join("repeat.txt")), b"SECOND\n");
    println!("edit-owned-output: second open accepted and matched");
}

#[test]
fn edit_aware_capture_rejects_unsupported_profile_inputs() {
    // No unread physical line at capture.
    let root = test_root("edit-capture-no-unread");
    let source = write_source(&root, EDIT_PREFIX);
    let dir = make_job_dir(&root, "capture");
    let capsule = dir.join("checkpoint.cap");
    let capture = run_capture_edit(&dir, &source, &capsule);
    assert_eq!(capture.status.code(), Some(20));
    assert!(stderr(&capture).contains("no unread physical line"));
    assert!(!capsule.exists());
    assert_artifacts_absent(&dir, "spike");

    // Inactive \endlinechar at the live boundary.
    let inactive = EDIT_PREFIX
        .replacen(
            "\\let\\checkpointhere=\\relax\n\\checkpointhere\n",
            "\\let\\checkpointhere=\\relax\n\\endlinechar=-1 \n\\checkpointhere \n\\relax\n",
            1,
        );
    let root = test_root("edit-capture-inactive-endline");
    let source = write_source(&root, &inactive);
    let dir = make_job_dir(&root, "capture");
    let capsule = dir.join("checkpoint.cap");
    let capture = run_capture_edit(&dir, &source, &capsule);
    assert_eq!(capture.status.code(), Some(20));
    assert!(stderr(&capture).contains("inactive \\endlinechar"));
    assert!(!capsule.exists());
    assert_artifacts_absent(&dir, "spike");

    // Any TCX profile is outside this profile, even when its mapping is
    // identity on the fixture's ASCII bytes.
    let tcx = Host::find_file("natural.tcx", lrs_kpse::Format::Web2c)
        .expect("installed natural.tcx")
        .0;
    let root = test_root("edit-capture-tcx");
    let source = write_source(&root, &edit_source(EDIT_SUFFIX_ORIGINAL));
    let dir = make_job_dir(&root, "capture");
    let capsule = dir.join("checkpoint.cap");
    let capture = run_helper_with_env(
        "capture_edit",
        &dir,
        &source,
        Some(&capsule),
        None,
        &[("LRS_CHECKPOINT_TCX", tcx.to_str().expect("utf-8 tcx path"))],
    );
    assert_eq!(capture.status.code(), Some(20));
    assert!(stderr(&capture).contains("TCX character translation"));
    assert!(!capsule.exists());
    assert_artifacts_absent(&dir, "spike");
}

// ---------------------------------------------------------------------------
// Loaded-format, one-auxiliary-output profile (V4).
// ---------------------------------------------------------------------------

/// Minimal genuine article fixture.  The first paragraph is typeset before
/// the capture marker; the label and reference are after the boundary.  The
/// marker is the declared test site; the profile rejects a live token-list
/// level at the boundary.
pub(crate) const LATEX_LOADED_ARTICLE: &str = r#"\documentclass{article}
\begin{document}
\def\savedmacro{SAVED-MACRO}
\newcount\savedcount
\savedcount=42
First paragraph uses \savedmacro{} and register \the\savedcount; \textbf{bold text} loads the bold face before capture.

\catcode`\|=13 \let|=\relax
|
Second paragraph writes a label\label{sec:first} and references \ref{sec:first}.

\end{document}
"#;

/// New valid-action generic PDF-shell fixture.  The startup OpenAction is a
/// real action dictionary (not the historical annotation-style payload), the
/// link uses the appropriate inline annotation fields, and the active
/// character marker is the natural pre-first-shipout boundary.
pub(crate) const LATEX_LOADED_PDF_SHELL: &str = r#"\documentclass{article}
\begin{document}
\pdfcatalog{/PageMode/UseNone} openaction user{<</S/URI/URI(https://example.invalid/)>>}
\def\savedmacro{SAVED-MACRO}
\newcount\savedcount
\savedcount=4242
Prefix \savedmacro{} register \the\savedcount.
\pdfstartlink attr{/Border[0 0 0]} user{/Subtype/Link/A<</S/URI/URI(https://example.invalid/)>>}link text\pdfendlink{} and the smallest pdf-shell checkpoint sentence.

\typeout{PDF-SHELL-PREFIX-ONCE}
\catcode`\|=13 \let|=\relax
|
Second paragraph for the ordinary main auxiliary.
\end{document}
"#;

fn loaded_source_with(suffix: &str) -> String {
    let marker = "\n|\n";
    let index = LATEX_LOADED_ARTICLE.find(marker).expect("marker") + marker.len();
    format!(
        "{}{suffix}\n{}",
        &LATEX_LOADED_ARTICLE[..index],
        &LATEX_LOADED_ARTICLE[index..]
    )
}

fn loaded_source_pre_marker(prelude: &str) -> String {
    let block = "\\catcode`\\|=13 \\let|=\\relax\n|\n";
    LATEX_LOADED_ARTICLE.replacen(block, &format!("{prelude}\n"), 1)
}

/// Insert an ordinary pre-capture expansion immediately before the live
/// marker, keeping the marker in place.
fn loaded_source_with_prelude(prelude: &str) -> String {
    let block = "\\catcode`\\|=13 \\let|=\\relax\n|\n";
    LATEX_LOADED_ARTICLE.replacen(block, &format!("{prelude}\n{block}"), 1)
}

fn loaded_command(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Command {
    let exe = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(exe);
    command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .arg("--exact")
        .arg("checkpoint::tests::loaded_checkpoint_process_helper")
        .arg("--nocapture")
        .arg("--test-threads=1")
        .current_dir(dir)
        .env("LRS_LOADED_ROLE", role)
        .env("LRS_LOADED_SOURCE", source)
        .env("LRS_LOADED_FORMAT", format)
        .env("SOURCE_DATE_EPOCH", "1763000000")
        .env("FORCE_SOURCE_DATE", "1")
        .env_remove("LRS_MAX_PRINT_LINE")
        .env_remove("LRS_LOG_OPENOUT");
    if let Some(capsule) = capsule {
        command.env("LRS_LOADED_CAPSULE", capsule);
    }
    command
}

fn loaded_helper(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Output {
    loaded_command(role, dir, source, format, capsule)
        .output()
        .expect("spawn loaded-format checkpoint helper")
}

/// Helper process body for the loaded-format profile.  It is a no-op when
/// the role environment is absent.
#[test]
fn loaded_checkpoint_process_helper() {
    let Ok(role) = std::env::var("LRS_LOADED_ROLE") else {
        return;
    };
    let source = PathBuf::from(std::env::var("LRS_LOADED_SOURCE").expect("source env"));
    let format = PathBuf::from(std::env::var("LRS_LOADED_FORMAT").expect("format env"));
    let capsule = std::env::var("LRS_LOADED_CAPSULE").ok().map(PathBuf::from);

    // Ordinary-baseline and ordinary-negative roles must not pay checkpoint
    // instrumentation.  Capture/resume/probe are the explicit tracked opt-in
    // and select it here, before the format load.
    let two_output = matches!(
        role.as_str(),
        "capture-two-output-loaded"
            | "capture-two-output-loaded-geometry"
            | "resume-two-output-loaded"
            | "resume-two-output-loaded-fresh"
            | "resume-two-output-loaded-fresh-retry"
            | "resume-two-output-loaded-fresh-auxfail"
            | "resume-two-output-loaded-fresh-outfail"
            | "resume-two-output-loaded-fresh-logfail"
            | "capture-two-output-edit-loaded"
            | "capture-two-output-edit-loaded-reject-continue"
            | "resume-two-output-edit-loaded"
            | "resume-two-output-edit-loaded-fresh"
            | "resume-two-output-edit-loaded-fresh-retry"
            | "resume-two-output-edit-loaded-fresh-auxfail"
            | "resume-two-output-edit-loaded-fresh-outfail"
            | "resume-two-output-edit-loaded-fresh-logfail"
    );
    let tracked = two_output
        || matches!(
        role.as_str(),
        "capture"
            | "probe"
            | "resume"
            | "capture-edit-loaded"
            | "resume-edit-loaded"
            | "resume-edit-loaded-fresh"
            | "resume-edit-loaded-fresh-retry"
            | "resume-edit-loaded-fresh-auxfail"
            | "resume-edit-loaded-fresh-reuse"
            | "capture-aux-loaded"
            | "resume-aux-loaded"
            | "resume-aux-loaded-fresh"
            | "resume-aux-loaded-fresh-retry"
            | "resume-aux-loaded-fresh-auxfail"
            | "capture-para-loaded"
            | "resume-para-loaded"
            | "resume-para-loaded-fresh"
            | "resume-para-loaded-fresh-retry"
            | "resume-para-loaded-fresh-auxfail"
            | "capture-pdf-loaded"
            | "capture-pdf-loaded-geometry"
            | "resume-pdf-loaded"
            | "resume-pdf-loaded-fresh"
            | "resume-pdf-loaded-fresh-retry"
            | "resume-pdf-loaded-fresh-auxfail"
            | "resume-two-output-loaded-fresh"
            | "resume-two-output-loaded-fresh-retry"
            | "resume-two-output-loaded-fresh-auxfail"
            | "resume-two-output-loaded-fresh-outfail"
            | "resume-two-output-loaded-fresh-logfail"
    );
    let mut vm = if two_output {
        Vm::new_loaded_two_output_checkpoint_tracking(BATCH_MODE, false)
    } else if tracked {
        Vm::new_loaded_checkpoint_tracking(BATCH_MODE, false)
    } else {
        Vm::new(BATCH_MODE, false)
    }
    .expect("test startup environment");
    if let Ok(tcx) = std::env::var("LRS_CHECKPOINT_TCX") {
        vm.host.set_translate_file(&tcx);
    }
    let fresh_format_role = matches!(
        role.as_str(),
        "resume-edit-loaded-fresh"
            | "resume-edit-loaded-fresh-ordinary"
            | "resume-edit-loaded-fresh-retry"
            | "resume-edit-loaded-fresh-auxfail"
            | "resume-edit-loaded-fresh-reuse"
            | "resume-aux-loaded-fresh"
            | "resume-aux-loaded-fresh-retry"
            | "resume-aux-loaded-fresh-auxfail"
            | "resume-para-loaded-fresh"
            | "resume-para-loaded-fresh-retry"
            | "resume-para-loaded-fresh-auxfail"
            | "resume-pdf-loaded-fresh"
            | "resume-pdf-loaded-fresh-retry"
            | "resume-pdf-loaded-fresh-auxfail"
            | "resume-two-output-loaded-fresh"
            | "resume-two-output-loaded-fresh-retry"
            | "resume-two-output-loaded-fresh-auxfail"
            | "resume-two-output-loaded-fresh-outfail"
            | "resume-two-output-loaded-fresh-logfail"
            | "resume-two-output-edit-loaded-fresh"
            | "resume-two-output-edit-loaded-fresh-retry"
            | "resume-two-output-edit-loaded-fresh-auxfail"
            | "resume-two-output-edit-loaded-fresh-outfail"
            | "resume-two-output-edit-loaded-fresh-logfail"
    );
    if !fresh_format_role {
        vm.load_format(format.to_str().expect("utf-8 format path"))
            .expect("load retained genuine schema-33 format");
    }

    match role.as_str() {
        "run" => {
            vm.run(source.to_str().expect("utf-8 source path"));
            if vm.exit_failure() {
                eprintln!(
                    "loaded run failed: fatal={} history={} errors={}",
                    vm.fatal, vm.history, vm.error_count
                );
                std::process::exit(30);
            }
        }
        "capture" | "capture-ordinary" => {
            let capsule = capsule.expect("capture capsule path");
            // The marker is the active character `|`, bound to \relax just
            // before the boundary.  Its CsId exists in the format's
            // permanent active-character region, so it cannot collide with
            // a stale or newly interned control sequence.
            let trigger =
                crate::ids::CsId((crate::eqtb::ACTIVE_BASE + b'|' as usize) as u32);
            // The loaded format can leave a transient cur_cs pointing at the
            // active-character slot; clear it so only a real marker read can
            // match.
            vm.state.cur_cs = crate::ids::CsId::NONE;
            test_hook::arm_capture_loaded(trigger, source.clone(), capsule);
            vm.run(source.to_str().expect("utf-8 source path"));
            eprintln!("loaded capture helper returned without reaching the marker");
            std::process::exit(31);
        }
        "capture-edit-loaded" | "capture-edit-loaded-ordinary" => {
            let capsule = capsule.expect("capture capsule path");
            let trigger =
                crate::ids::CsId((crate::eqtb::ACTIVE_BASE + b'|' as usize) as u32);
            vm.state.cur_cs = crate::ids::CsId::NONE;
            test_hook::arm_capture_loaded_edit(trigger, source.clone(), capsule);
            vm.run(source.to_str().expect("utf-8 source path"));
            eprintln!("loaded-edit capture helper returned without reaching the marker");
            std::process::exit(31);
        }
        "capture-aux-loaded" | "capture-aux-loaded-ordinary" => {
            let capsule = capsule.expect("capture capsule path");
            let trigger =
                crate::ids::CsId((crate::eqtb::ACTIVE_BASE + b'|' as usize) as u32);
            vm.state.cur_cs = crate::ids::CsId::NONE;
            if role == "capture-aux-loaded-ordinary" {
                match loaded_aux::capture_loaded_aux(&mut vm, &source) {
                    Err(CheckpointError::TrackingDisabled) => {
                        eprintln!("TRACKING-DISABLED: ordinary loaded-aux capture refused");
                        std::process::exit(43)
                    }
                    Ok(_) => {
                        eprintln!("ordinary loaded-aux capture unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    Err(error) => {
                        eprintln!("ordinary loaded-aux capture wrong refusal: {error:?}");
                        std::process::exit(45);
                    }
                }
            }
            test_hook::arm_capture_loaded_aux(trigger, source.clone(), capsule);
            vm.run(source.to_str().expect("utf-8 source path"));
            eprintln!("loaded-aux capture helper returned without reaching the marker");
            std::process::exit(31);
        }
        "capture-para-loaded" => {
            let capsule = capsule.expect("capture capsule path");
            let trigger =
                crate::ids::CsId((crate::eqtb::ACTIVE_BASE + b'|' as usize) as u32);
            vm.state.cur_cs = crate::ids::CsId::NONE;
            test_hook::arm_capture_loaded_para(trigger, source.clone(), capsule);
            vm.run(source.to_str().expect("utf-8 source path"));
            eprintln!("loaded-para capture helper returned without reaching the marker");
            std::process::exit(31);
        }
        "capture-pdf-loaded" | "capture-pdf-loaded-geometry" => {
            let capsule = capsule.expect("capture capsule path");
            let trigger =
                crate::ids::CsId((crate::eqtb::ACTIVE_BASE + b'|' as usize) as u32);
            vm.state.cur_cs = crate::ids::CsId::NONE;
            test_hook::arm_capture_loaded_pdf(
                trigger,
                source.clone(),
                capsule,
                role == "capture-pdf-loaded-geometry",
            );
            vm.run(source.to_str().expect("utf-8 source path"));
            eprintln!("loaded-pdf capture helper returned without reaching the marker");
            std::process::exit(31);
        }
        "probe" => {
            let trigger =
                crate::ids::CsId((crate::eqtb::ACTIVE_BASE + b'|' as usize) as u32);
            vm.state.cur_cs = crate::ids::CsId::NONE;
            test_hook::arm_probe_loaded(trigger, source.clone());
            vm.run(source.to_str().expect("utf-8 source path"));
            let outcome = test_hook::outcome();
            match outcome.rejection {
                Some(reason) => eprintln!("PROBE-LOADED-REJECT: {reason}"),
                None => {
                    eprintln!("probe-loaded did not reject the raw observation");
                    std::process::exit(31);
                }
            }
            if vm.exit_failure() {
                eprintln!(
                    "probe-loaded continuation failed: fatal={} history={} errors={}",
                    vm.fatal, vm.history, vm.error_count
                );
                std::process::exit(32);
            }
        }
        "resume" | "resume-ordinary" => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read loaded capsule");
            let capsule = match loaded::decode_loaded(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("LOADED-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            let result = loaded::resume_loaded_and_finish(&mut vm, capsule, &source);
            if role == "resume-ordinary" {
                match result {
                    Err(CheckpointError::TrackingDisabled) => {
                        eprintln!("TRACKING-DISABLED: ordinary resume refused");
                        std::process::exit(43)
                    }
                    Ok(_) => {
                        eprintln!("ordinary resume unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    Err(error) => {
                        eprintln!("ordinary resume did not report TrackingDisabled: {error:?}");
                        std::process::exit(45);
                    }
                }
            }
            match result {
                Ok(outcome) => {
                    if vm.exit_failure() {
                        eprintln!(
                            "loaded resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-LOADED-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    eprintln!("RESUME-LOADED-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        role if role.starts_with("resume-edit-loaded-fresh") => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read loaded-edit capsule");
            let capsule = match loaded_edit::decode_loaded_edit(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("LOADED-EDIT-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            if role == "resume-edit-loaded-fresh-ordinary" {
                match loaded_edit::resume_loaded_edit_from_fresh_format(
                    &mut vm, capsule, &source,
                ) {
                    Err(CheckpointError::TrackingDisabled) => {
                        eprintln!("TRACKING-DISABLED: ordinary fresh resume refused");
                        std::process::exit(43)
                    }
                    Ok(_) => {
                        eprintln!("ordinary fresh resume unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    Err(error) => {
                        eprintln!("ordinary fresh resume wrong refusal: {error:?}");
                        std::process::exit(45);
                    }
                }
            }
            if role == "resume-edit-loaded-fresh-reuse" {
                if let Err(error) = vm.load_format_resume_identity(
                    &capsule.format,
                    capsule.state.etex,
                ) {
                    eprintln!("first fresh format preparation failed: {error}");
                    std::process::exit(41);
                }
                match loaded_edit::resume_loaded_edit_from_fresh_format(
                    &mut vm, capsule, &source,
                ) {
                    Err(CheckpointError::FormatMismatch { detail })
                        if detail.contains("has not loaded a format") =>
                    {
                        eprintln!("SAME-VM-REUSE-REFUSED: {detail}");
                        std::process::exit(46)
                    }
                    Ok(_) => {
                        eprintln!("same-VM reuse unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    Err(error) => {
                        eprintln!("same-VM reuse wrong refusal: {error:?}");
                        std::process::exit(45);
                    }
                }
            }
            if role == "resume-edit-loaded-fresh-retry" {
                let before_state = vm.state.eqtb.meanings.clone();
                let before_buffer = vm.state.buffer.clone();
                let before_identity = (vm.state.format_ident.clone(), vm.state.interaction, vm.state.etex);
                let before_printable = vm.host.xprn;
                let before_handlers: Vec<_> = (0..128).map(|cmd| (
                    vm.handlers.assign(cmd).map(|f| f as usize),
                    vm.handlers.expand(cmd).map(|f| f as usize),
                )).collect();
                let before_raw = vm.raw_file_observations.clone();
                let before_log = read(&std::env::current_dir().unwrap().join("article.log"));
                let before_aux = read(&std::env::current_dir().unwrap().join("article.aux"));
                loaded::arm_loaded_aux_append_failure();
                let first = loaded_edit::resume_loaded_edit_from_fresh_format(
                    &mut vm,
                    loaded_edit::decode_loaded_edit(&bytes).expect("decode retry capsule"),
                    &source,
                );
                assert!(matches!(first, Err(CheckpointError::Io { .. })), "{first:?}");
                assert!(vm.state.files.is_empty());
                assert_eq!(vm.state.input_stack.len(), 1);
                assert!(!vm.state.startup_done && !vm.state.done && !vm.state.fatal);
                assert!(!vm.state.log_opened);
                assert!(!vm.loaded_format_loaded, "failed acquisition published format flag");
                assert!(vm.loaded_format.is_none(), "failed acquisition published identity");
                assert_eq!(vm.host.xprn, before_printable);
                assert_eq!(vm.state.eqtb.meanings, before_state);
                assert_eq!(vm.state.buffer, before_buffer);
                assert_eq!((vm.state.format_ident.clone(), vm.state.interaction, vm.state.etex), before_identity);
                let after_handlers: Vec<_> = (0..128).map(|cmd| (
                    vm.handlers.assign(cmd).map(|f| f as usize),
                    vm.handlers.expand(cmd).map(|f| f as usize),
                )).collect();
                assert_eq!(after_handlers, before_handlers);
                assert_eq!(vm.raw_file_observations, before_raw);
                assert!(vm.host.log_file.is_none());
                assert!(vm.host.open_out.is_empty());
                assert!(vm.host.open_in.is_empty());
                assert!(vm.host.created_out_files.is_empty());
                LOOKUP_GUARD.with(|guard| assert!(guard.borrow().is_none()));
                assert_eq!(read(&std::env::current_dir().unwrap().join("article.log")), before_log);
                assert_eq!(read(&std::env::current_dir().unwrap().join("article.aux")), before_aux);
                assert!(!std::env::current_dir().unwrap().join("article.pdf").exists());
                eprintln!("FRESH-APPEND-FAILURE-UNCHANGED: retrying same VM");
            }
            if role == "resume-edit-loaded-fresh-auxfail" {
                loaded::arm_loaded_aux_append_failure();
            }
            match loaded_edit::resume_loaded_edit_from_fresh_format(
                &mut vm, capsule, &source,
            ) {
                Ok(outcome) => {
                    if role == "resume-edit-loaded-fresh-auxfail" {
                        eprintln!("injected fresh aux failure unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    if vm.exit_failure() {
                        eprintln!(
                            "fresh resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-LOADED-EDIT-FRESH-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    if role == "resume-edit-loaded-fresh-auxfail" {
                        match error {
                            CheckpointError::Io { .. } => {
                                eprintln!("FRESH-AUX-FAILURE-OK: {error:?}");
                                std::process::exit(47)
                            }
                            other => {
                                eprintln!("fresh aux failure wrong refusal: {other:?}");
                                std::process::exit(45);
                            }
                        }
                    }
                    eprintln!("RESUME-LOADED-EDIT-FRESH-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        "resume-edit-loaded" | "resume-edit-loaded-ordinary" => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read loaded-edit capsule");
            let capsule = match loaded_edit::decode_loaded_edit(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("LOADED-EDIT-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            let result =
                loaded_edit::resume_loaded_edit_and_finish(&mut vm, capsule, &source);
            if role == "resume-edit-loaded-ordinary" {
                match result {
                    Err(CheckpointError::TrackingDisabled) => {
                        eprintln!("TRACKING-DISABLED: ordinary loaded-edit resume refused");
                        std::process::exit(43)
                    }
                    Ok(_) => {
                        eprintln!("ordinary loaded-edit resume unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    Err(error) => {
                        eprintln!(
                            "ordinary loaded-edit resume did not report TrackingDisabled: {error:?}"
                        );
                        std::process::exit(45);
                    }
                }
            }
            match result {
                Ok(outcome) => {
                    if vm.exit_failure() {
                        eprintln!(
                            "loaded-edit resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-LOADED-EDIT-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    eprintln!("RESUME-LOADED-EDIT-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        "resume-para-loaded" | "resume-para-loaded-ordinary" => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read loaded-para capsule");
            let capsule = match loaded_para::decode_loaded_para(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("LOADED-PARA-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            let result = loaded_para::resume_loaded_para_and_finish(&mut vm, capsule, &source);
            if role == "resume-para-loaded-ordinary" {
                match result {
                    Err(CheckpointError::TrackingDisabled) => {
                        eprintln!("TRACKING-DISABLED: ordinary loaded-para resume refused");
                        std::process::exit(43)
                    }
                    Ok(_) => {
                        eprintln!("ordinary loaded-para resume unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    Err(error) => {
                        eprintln!("ordinary loaded-para resume wrong refusal: {error:?}");
                        std::process::exit(45);
                    }
                }
            }
            match result {
                Ok(outcome) => {
                    if vm.exit_failure() {
                        eprintln!(
                            "loaded-para resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-LOADED-PARA-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    eprintln!("RESUME-LOADED-PARA-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        role if role.starts_with("resume-para-loaded-fresh") => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read loaded-para capsule");
            let capsule = match loaded_para::decode_loaded_para(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("LOADED-PARA-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            if role == "resume-para-loaded-fresh-retry" {
                let before_state = vm.state.eqtb.meanings.clone();
                let before_buffer = vm.state.buffer.clone();
                let before_identity =
                    (vm.state.format_ident.clone(), vm.state.interaction, vm.state.etex);
                let before_printable = vm.host.xprn;
                let before_handlers: Vec<_> = (0..128)
                    .map(|cmd| {
                        (
                            vm.handlers.assign(cmd).map(|f| f as usize),
                            vm.handlers.expand(cmd).map(|f| f as usize),
                        )
                    })
                    .collect();
                let before_raw = vm.raw_file_observations.clone();
                let cwd = std::env::current_dir().unwrap();
                let before_log = read(&cwd.join("trims-example.log"));
                let before_aux = read(&cwd.join("trims-example.aux"));
                loaded::arm_loaded_aux_append_failure();
                let first = loaded_para::resume_loaded_para_from_fresh_format(
                    &mut vm,
                    loaded_para::decode_loaded_para(&bytes).expect("decode retry capsule"),
                    &source,
                );
                assert!(matches!(first, Err(CheckpointError::Io { .. })), "{first:?}");
                assert!(vm.state.files.is_empty());
                assert_eq!(vm.state.input_stack.len(), 1);
                assert!(!vm.state.startup_done && !vm.state.done && !vm.state.fatal);
                assert!(!vm.state.log_opened);
                assert!(!vm.loaded_format_loaded, "failed acquisition published format flag");
                assert!(vm.loaded_format.is_none(), "failed acquisition published identity");
                assert_eq!(vm.host.xprn, before_printable);
                assert_eq!(vm.state.eqtb.meanings, before_state);
                assert_eq!(vm.state.buffer, before_buffer);
                assert_eq!(
                    (vm.state.format_ident.clone(), vm.state.interaction, vm.state.etex),
                    before_identity
                );
                let after_handlers: Vec<_> = (0..128)
                    .map(|cmd| {
                        (
                            vm.handlers.assign(cmd).map(|f| f as usize),
                            vm.handlers.expand(cmd).map(|f| f as usize),
                        )
                    })
                    .collect();
                assert_eq!(after_handlers, before_handlers);
                assert_eq!(vm.raw_file_observations, before_raw);
                assert!(vm.host.log_file.is_none());
                assert!(vm.host.open_out.is_empty());
                assert!(vm.host.open_in.is_empty());
                assert!(vm.host.created_out_files.is_empty());
                LOOKUP_GUARD.with(|guard| assert!(guard.borrow().is_none()));
                assert_eq!(read(&cwd.join("trims-example.log")), before_log);
                assert_eq!(read(&cwd.join("trims-example.aux")), before_aux);
                assert!(!cwd.join("trims-example.pdf").exists());
                eprintln!("PARA-FRESH-APPEND-FAILURE-UNCHANGED: retrying same VM");
            }
            if role == "resume-para-loaded-fresh-auxfail" {
                loaded::arm_loaded_aux_append_failure();
            }
            match loaded_para::resume_loaded_para_from_fresh_format(&mut vm, capsule, &source) {
                Ok(outcome) => {
                    if role == "resume-para-loaded-fresh-auxfail" {
                        eprintln!("injected fresh aux failure unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    if vm.exit_failure() {
                        eprintln!(
                            "fresh para-resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-LOADED-PARA-FRESH-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    if role == "resume-para-loaded-fresh-auxfail" {
                        match error {
                            CheckpointError::Io { .. } => {
                                eprintln!("FRESH-AUX-FAILURE-OK: {error:?}");
                                std::process::exit(47)
                            }
                            other => {
                                eprintln!("fresh aux failure wrong refusal: {other:?}");
                                std::process::exit(45);
                            }
                        }
                    }
                    eprintln!("RESUME-LOADED-PARA-FRESH-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        role if role.starts_with("resume-pdf-loaded-fresh") => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read loaded-pdf capsule");
            let capsule = match loaded_pdf::decode_loaded_pdf(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("LOADED-PDF-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            if role == "resume-pdf-loaded-fresh-retry" {
                let before_state = vm.state.eqtb.meanings.clone();
                let before_buffer = vm.state.buffer.clone();
                let before_identity =
                    (vm.state.format_ident.clone(), vm.state.interaction, vm.state.etex);
                let before_printable = vm.host.xprn;
                let before_handlers: Vec<_> = (0..128)
                    .map(|cmd| {
                        (
                            vm.handlers.assign(cmd).map(|f| f as usize),
                            vm.handlers.expand(cmd).map(|f| f as usize),
                        )
                    })
                    .collect();
                let before_raw = vm.raw_file_observations.clone();
                let cwd = std::env::current_dir().unwrap();
                let before_log = read(&cwd.join("article.log"));
                let before_aux = read(&cwd.join("article.aux"));
                loaded::arm_loaded_aux_append_failure();
                let first = loaded_pdf::resume_loaded_pdf_from_fresh_format(
                    &mut vm,
                    loaded_pdf::decode_loaded_pdf(&bytes).expect("decode retry capsule"),
                    &source,
                );
                assert!(matches!(first, Err(CheckpointError::Io { .. })), "{first:?}");
                assert!(vm.state.files.is_empty());
                assert_eq!(vm.state.input_stack.len(), 1);
                assert!(!vm.state.startup_done && !vm.state.done && !vm.state.fatal);
                assert!(!vm.state.log_opened);
                assert!(!vm.loaded_format_loaded, "failed acquisition published format flag");
                assert!(vm.loaded_format.is_none(), "failed acquisition published identity");
                assert_eq!(vm.host.xprn, before_printable);
                assert_eq!(vm.state.eqtb.meanings, before_state);
                assert_eq!(vm.state.buffer, before_buffer);
                assert_eq!(
                    (vm.state.format_ident.clone(), vm.state.interaction, vm.state.etex),
                    before_identity
                );
                let after_handlers: Vec<_> = (0..128)
                    .map(|cmd| {
                        (
                            vm.handlers.assign(cmd).map(|f| f as usize),
                            vm.handlers.expand(cmd).map(|f| f as usize),
                        )
                    })
                    .collect();
                assert_eq!(after_handlers, before_handlers);
                assert_eq!(vm.raw_file_observations, before_raw);
                assert!(vm.host.log_file.is_none());
                assert!(vm.host.open_out.is_empty());
                assert!(vm.host.open_in.is_empty());
                assert!(vm.host.created_out_files.is_empty());
                assert!(vm.pdf_doc.is_none());
                assert!(vm.pdf_meta.is_pristine());
                assert_eq!(vm.pdf_last_link, 0);
                assert!(vm.pdf_image_config.is_none());
                LOOKUP_GUARD.with(|guard| assert!(guard.borrow().is_none()));
                assert_eq!(read(&cwd.join("article.log")), before_log);
                assert_eq!(read(&cwd.join("article.aux")), before_aux);
                assert!(!cwd.join("article.pdf").exists());
                eprintln!("PDF-FRESH-APPEND-FAILURE-UNCHANGED: retrying same VM");
            }
            if role == "resume-pdf-loaded-fresh-auxfail" {
                loaded::arm_loaded_aux_append_failure();
            }
            match loaded_pdf::resume_loaded_pdf_from_fresh_format(&mut vm, capsule, &source) {
                Ok(outcome) => {
                    if role == "resume-pdf-loaded-fresh-auxfail" {
                        eprintln!("injected fresh PDF-shell aux failure unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    if vm.exit_failure() {
                        eprintln!(
                            "fresh PDF-shell resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-LOADED-PDF-FRESH-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    if role == "resume-pdf-loaded-fresh-auxfail" {
                        match error {
                            CheckpointError::Io { .. } => {
                                eprintln!("PDF-FRESH-AUX-FAILURE-OK: {error:?}");
                                std::process::exit(47)
                            }
                            other => {
                                eprintln!("fresh PDF-shell aux failure wrong refusal: {other:?}");
                                std::process::exit(45);
                            }
                        }
                    }
                    eprintln!("RESUME-LOADED-PDF-FRESH-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        "resume-pdf-loaded" => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read loaded-pdf capsule");
            let capsule = match loaded_pdf::decode_loaded_pdf(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("LOADED-PDF-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            match loaded_pdf::resume_loaded_pdf_and_finish(&mut vm, capsule, &source) {
                Ok(outcome) => {
                    if vm.exit_failure() {
                        eprintln!(
                            "PDF-shell resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-LOADED-PDF-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    eprintln!("RESUME-LOADED-PDF-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        role if role.starts_with("resume-aux-loaded-fresh") => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read loaded-aux capsule");
            let capsule = match loaded_aux::decode_loaded_aux(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("LOADED-AUX-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            if role == "resume-aux-loaded-fresh-retry" {
                let before_state = vm.state.eqtb.meanings.clone();
                let before_buffer = vm.state.buffer.clone();
                let before_identity =
                    (vm.state.format_ident.clone(), vm.state.interaction, vm.state.etex);
                let before_printable = vm.host.xprn;
                let before_handlers: Vec<_> = (0..128)
                    .map(|cmd| {
                        (
                            vm.handlers.assign(cmd).map(|f| f as usize),
                            vm.handlers.expand(cmd).map(|f| f as usize),
                        )
                    })
                    .collect();
                let before_raw = vm.raw_file_observations.clone();
                let cwd = std::env::current_dir().unwrap();
                let before_log = read(&cwd.join("article.log"));
                let before_aux = read(&cwd.join("article.aux"));
                loaded::arm_loaded_aux_append_failure();
                let first = loaded_aux::resume_loaded_aux_from_fresh_format(
                    &mut vm,
                    loaded_aux::decode_loaded_aux(&bytes).expect("decode retry capsule"),
                    &source,
                );
                assert!(matches!(first, Err(CheckpointError::Io { .. })), "{first:?}");
                assert!(vm.state.files.is_empty());
                assert_eq!(vm.state.input_stack.len(), 1);
                assert!(!vm.state.startup_done && !vm.state.done && !vm.state.fatal);
                assert!(!vm.state.log_opened);
                assert!(!vm.loaded_format_loaded, "failed acquisition published format flag");
                assert!(vm.loaded_format.is_none(), "failed acquisition published identity");
                assert_eq!(vm.host.xprn, before_printable);
                assert_eq!(vm.state.eqtb.meanings, before_state);
                assert_eq!(vm.state.buffer, before_buffer);
                assert_eq!(
                    (vm.state.format_ident.clone(), vm.state.interaction, vm.state.etex),
                    before_identity
                );
                let after_handlers: Vec<_> = (0..128)
                    .map(|cmd| {
                        (
                            vm.handlers.assign(cmd).map(|f| f as usize),
                            vm.handlers.expand(cmd).map(|f| f as usize),
                        )
                    })
                    .collect();
                assert_eq!(after_handlers, before_handlers);
                assert_eq!(vm.raw_file_observations, before_raw);
                assert!(vm.host.log_file.is_none());
                assert!(vm.host.open_out.is_empty());
                assert!(vm.host.open_in.is_empty());
                assert!(vm.host.created_out_files.is_empty());
                LOOKUP_GUARD.with(|guard| assert!(guard.borrow().is_none()));
                assert_eq!(read(&cwd.join("article.log")), before_log);
                assert_eq!(read(&cwd.join("article.aux")), before_aux);
                assert!(!cwd.join("article.pdf").exists());
                eprintln!("AUX-FRESH-APPEND-FAILURE-UNCHANGED: retrying same VM");
            }
            if role == "resume-aux-loaded-fresh-auxfail" {
                loaded::arm_loaded_aux_append_failure();
            }
            match loaded_aux::resume_loaded_aux_from_fresh_format(&mut vm, capsule, &source) {
                Ok(outcome) => {
                    if role == "resume-aux-loaded-fresh-auxfail" {
                        eprintln!("injected fresh aux failure unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    if vm.exit_failure() {
                        eprintln!(
                            "fresh aux-resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-LOADED-AUX-FRESH-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    if role == "resume-aux-loaded-fresh-auxfail" {
                        match error {
                            CheckpointError::Io { .. } => {
                                eprintln!("FRESH-AUX-FAILURE-OK: {error:?}");
                                std::process::exit(47)
                            }
                            other => {
                                eprintln!("fresh aux failure wrong refusal: {other:?}");
                                std::process::exit(45);
                            }
                        }
                    }
                    eprintln!("RESUME-LOADED-AUX-FRESH-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        "resume-aux-loaded" | "resume-aux-loaded-ordinary" => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read loaded-aux capsule");
            let capsule = match loaded_aux::decode_loaded_aux(&bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("LOADED-AUX-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            let result = loaded_aux::resume_loaded_aux_and_finish(&mut vm, capsule, &source);
            if role == "resume-aux-loaded-ordinary" {
                match result {
                    Err(CheckpointError::TrackingDisabled) => {
                        eprintln!("TRACKING-DISABLED: ordinary loaded-aux resume refused");
                        std::process::exit(43)
                    }
                    Ok(_) => {
                        eprintln!("ordinary loaded-aux resume unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    Err(error) => {
                        eprintln!("ordinary loaded-aux resume wrong refusal: {error:?}");
                        std::process::exit(45);
                    }
                }
            }
            match result {
                Ok(outcome) => {
                    if vm.exit_failure() {
                        eprintln!(
                            "loaded-aux resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-LOADED-AUX-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    eprintln!("RESUME-LOADED-AUX-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        "capture-two-output-loaded" | "capture-two-output-loaded-geometry"
        | "capture-two-output-loaded-ordinary" => {
            let capsule = capsule.expect("capture capsule path");
            let trigger =
                crate::ids::CsId((crate::eqtb::ACTIVE_BASE + b'|' as usize) as u32);
            vm.state.cur_cs = crate::ids::CsId::NONE;
            test_hook::arm_capture_loaded_two_output(
                trigger,
                source.clone(),
                capsule,
                role == "capture-two-output-loaded-geometry",
            );
            vm.run(source.to_str().expect("utf-8 source path"));
            eprintln!("two-output capture helper returned without reaching the marker");
            std::process::exit(31);
        }
        "capture-two-output-edit-loaded" | "capture-two-output-edit-loaded-reject-continue" => {
            let capsule = capsule.expect("capture capsule path");
            let trigger =
                crate::ids::CsId((crate::eqtb::ACTIVE_BASE + b'|' as usize) as u32);
            vm.state.cur_cs = crate::ids::CsId::NONE;
            let reject_continue = role == "capture-two-output-edit-loaded-reject-continue";
            let armed_source = if reject_continue {
                let mut missing = source.clone();
                missing.set_file_name("missing-v12-source.tex");
                missing
            } else {
                source.clone()
            };
            test_hook::arm_capture_loaded_two_output_edit(
                trigger,
                armed_source,
                capsule,
                reject_continue,
            );
            vm.run(source.to_str().expect("utf-8 source path"));
            let outcome = test_hook::outcome();
            if reject_continue {
                assert!(outcome.fired, "V12 reject-continue capture never ran");
                assert!(
                    outcome.rejection.is_some(),
                    "V12 reject-continue capture unexpectedly succeeded"
                );
                if vm.exit_failure() {
                    eprintln!(
                        "V12 reject-continue run failed: fatal={} history={} errors={}",
                        vm.fatal, vm.history, vm.error_count
                    );
                    std::process::exit(41);
                }
                println!("V12-CAPTURE-REJECT-CONTINUE-OK");
                return;
            }
            eprintln!("two-output-edit capture helper returned without reaching the marker");
            std::process::exit(31);
        }
        "resume-two-output-edit-loaded" | "resume-two-output-edit-loaded-fresh"
        | "resume-two-output-edit-loaded-fresh-retry"
        | "resume-two-output-edit-loaded-fresh-auxfail"
        | "resume-two-output-edit-loaded-fresh-outfail"
        | "resume-two-output-edit-loaded-fresh-logfail" => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read two-output-edit capsule");
            let decode =
                |bytes: &[u8]| match loaded_two_output_edit::decode_loaded_two_output_edit(bytes) {
                    Ok(capsule) => capsule,
                    Err(error) => {
                        eprintln!("TWO-OUTPUT-EDIT-DECODE-REJECT: {error:?}");
                        std::process::exit(40);
                    }
                };
            if role.ends_with("-auxfail") {
                loaded::arm_loaded_aux_append_failure();
            } else if role.ends_with("-outfail") {
                loaded::arm_loaded_second_append_failure();
            } else if role.ends_with("-logfail") {
                loaded::arm_loaded_log_append_failure();
            }
            let result = if role == "resume-two-output-edit-loaded-fresh-retry" {
                let cwd = std::env::current_dir().unwrap();
                let before_aux = read(&cwd.join("article.aux"));
                let before_out = read(&cwd.join("article.out"));
                for which in ["log", "aux", "out"] {
                    match which {
                        "log" => loaded::arm_loaded_log_append_failure(),
                        "aux" => loaded::arm_loaded_aux_append_failure(),
                        "out" => loaded::arm_loaded_second_append_failure(),
                        _ => unreachable!(),
                    }
                    let first =
                        loaded_two_output_edit::resume_loaded_two_output_edit_from_fresh_format(
                            &mut vm,
                            decode(&bytes),
                            &source,
                        );
                    assert!(
                        matches!(first, Err(CheckpointError::Io { .. })),
                        "V12 retry {which} acquisition did not fail with Io: {first:?}"
                    );
                    assert!(vm.state.files.is_empty());
                    assert_eq!(vm.state.input_stack.len(), 1);
                    assert!(!vm.state.startup_done && !vm.state.done && !vm.state.fatal);
                    assert!(!vm.state.log_opened);
                    assert!(!vm.loaded_format_loaded, "failed acquisition published format flag");
                    assert!(vm.loaded_format.is_none(), "failed acquisition published identity");
                    assert!(vm.host.log_file.is_none());
                    assert!(vm.host.open_out.is_empty());
                    assert!(vm.host.open_in.is_empty());
                    assert!(vm.host.created_out_files.is_empty());
                    LOOKUP_GUARD.with(|guard| assert!(guard.borrow().is_none()));
                    assert_eq!(read(&cwd.join("article.aux")), before_aux);
                    assert_eq!(read(&cwd.join("article.out")), before_out);
                    assert!(!cwd.join("article.pdf").exists());
                    eprintln!(
                        "TWO-OUTPUT-EDIT-FRESH-APPEND-FAILURE-UNCHANGED: {which} retrying same VM"
                    );
                }
                loaded_two_output_edit::resume_loaded_two_output_edit_from_fresh_format(
                    &mut vm,
                    decode(&bytes),
                    &source,
                )
            } else if role == "resume-two-output-edit-loaded" {
                loaded_two_output_edit::resume_loaded_two_output_edit_and_finish(
                    &mut vm,
                    decode(&bytes),
                    &source,
                )
            } else {
                loaded_two_output_edit::resume_loaded_two_output_edit_from_fresh_format(
                    &mut vm,
                    decode(&bytes),
                    &source,
                )
            };
            match result {
                Ok(outcome) => {
                    if role.ends_with("-auxfail")
                        || role.ends_with("-outfail")
                        || role.ends_with("-logfail")
                    {
                        eprintln!("injected V12 acquisition failure unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    if vm.exit_failure() {
                        eprintln!(
                            "V12 resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-TWO-OUTPUT-EDIT-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    if role.ends_with("-auxfail")
                        || role.ends_with("-outfail")
                        || role.ends_with("-logfail")
                    {
                        match error {
                            CheckpointError::Io { .. } => {
                                eprintln!("TWO-OUTPUT-EDIT-APPEND-FAILURE-OK: {error:?}");
                                std::process::exit(47)
                            }
                            other => {
                                eprintln!("V12 failure wrong refusal: {other:?}");
                                std::process::exit(45);
                            }
                        }
                    }
                    eprintln!("RESUME-TWO-OUTPUT-EDIT-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        "resume-two-output-loaded" | "resume-two-output-loaded-fresh"
        | "resume-two-output-loaded-fresh-retry"
        | "resume-two-output-loaded-fresh-auxfail"
        | "resume-two-output-loaded-fresh-outfail"
        | "resume-two-output-loaded-fresh-logfail" => {
            let capsule_path = capsule.expect("resume capsule path");
            let bytes = fs::read(&capsule_path).expect("read two-output capsule");
            let decode = |bytes: &[u8]| match loaded_two_output::decode_loaded_two_output(bytes) {
                Ok(capsule) => capsule,
                Err(error) => {
                    eprintln!("TWO-OUTPUT-DECODE-REJECT: {error:?}");
                    std::process::exit(40);
                }
            };
            if role.ends_with("-auxfail") {
                loaded::arm_loaded_aux_append_failure();
            } else if role.ends_with("-outfail") {
                loaded::arm_loaded_second_append_failure();
            } else if role.ends_with("-logfail") {
                loaded::arm_loaded_log_append_failure();
            }
            let result = if role == "resume-two-output-loaded-fresh-retry" {
                let before_aux = read(&std::env::current_dir().unwrap().join("article.aux"));
                let before_out = read(&std::env::current_dir().unwrap().join("article.out"));
                for which in ["log", "aux", "out"] {
                    match which {
                        "log" => loaded::arm_loaded_log_append_failure(),
                        "aux" => loaded::arm_loaded_aux_append_failure(),
                        "out" => loaded::arm_loaded_second_append_failure(),
                        _ => unreachable!(),
                    }
                    let first = loaded_two_output::resume_loaded_two_output_from_fresh_format(
                        &mut vm,
                        decode(&bytes),
                        &source,
                    );
                    assert!(
                        matches!(first, Err(CheckpointError::Io { .. })),
                        "retry {which} acquisition did not fail with Io: {first:?}"
                    );
                    assert!(vm.state.files.is_empty());
                    assert_eq!(vm.state.input_stack.len(), 1);
                    assert!(!vm.state.startup_done && !vm.state.done && !vm.state.fatal);
                    assert!(!vm.state.log_opened);
                    assert!(!vm.loaded_format_loaded, "failed acquisition published format flag");
                    assert!(vm.loaded_format.is_none(), "failed acquisition published identity");
                    assert!(vm.host.log_file.is_none());
                    assert!(vm.host.open_out.is_empty());
                    assert!(vm.host.open_in.is_empty());
                    assert!(vm.host.created_out_files.is_empty());
                    LOOKUP_GUARD.with(|guard| assert!(guard.borrow().is_none()));
                    assert_eq!(
                        read(&std::env::current_dir().unwrap().join("article.aux")),
                        before_aux
                    );
                    assert_eq!(
                        read(&std::env::current_dir().unwrap().join("article.out")),
                        before_out
                    );
                    assert!(!std::env::current_dir().unwrap().join("article.pdf").exists());
                    eprintln!("TWO-OUTPUT-FRESH-APPEND-FAILURE-UNCHANGED: {which} retrying same VM");
                }
                loaded_two_output::resume_loaded_two_output_from_fresh_format(
                    &mut vm,
                    decode(&bytes),
                    &source,
                )
            } else if role == "resume-two-output-loaded" {
                loaded_two_output::resume_loaded_two_output_and_finish(
                    &mut vm,
                    decode(&bytes),
                    &source,
                )
            } else {
                loaded_two_output::resume_loaded_two_output_from_fresh_format(
                    &mut vm,
                    decode(&bytes),
                    &source,
                )
            };
            match result {
                Ok(outcome) => {
                    if role.ends_with("-auxfail")
                        || role.ends_with("-outfail")
                        || role.ends_with("-logfail")
                    {
                        eprintln!("injected two-output acquisition failure unexpectedly succeeded");
                        std::process::exit(44);
                    }
                    if vm.exit_failure() {
                        eprintln!(
                            "two-output resumed run failed: fatal={} history={} errors={}",
                            vm.fatal, vm.history, vm.error_count
                        );
                        std::process::exit(41);
                    }
                    println!(
                        "RESUME-TWO-OUTPUT-OK: job={} boundary={} log={} pdf={} aux={}",
                        outcome.job_name,
                        outcome.boundary,
                        outcome.log_path.display(),
                        outcome.pdf_path.display(),
                        outcome.aux_path.display()
                    );
                }
                Err(error) => {
                    if role.ends_with("-auxfail")
                        || role.ends_with("-outfail")
                        || role.ends_with("-logfail")
                    {
                        match error {
                            CheckpointError::Io { .. } => {
                                eprintln!("TWO-OUTPUT-APPEND-FAILURE-OK: {error:?}");
                                std::process::exit(47)
                            }
                            other => {
                                eprintln!("two-output failure wrong refusal: {other:?}");
                                std::process::exit(45);
                            }
                        }
                    }
                    eprintln!("RESUME-TWO-OUTPUT-REJECT: {error:?}");
                    std::process::exit(40);
                }
            }
        }
        other => panic!("unknown loaded checkpoint helper role {other}"),
    }
}

fn retained_loaded_format() -> Option<PathBuf> {
    std::env::var_os("LRS_CHECKPOINT_FORMAT")
        .map(PathBuf::from)
        .or_else(|| {
            let path = PathBuf::from(
                "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt",
            );
            path.is_file().then_some(path)
        })
}

fn rewrite_loaded_capsule(
    path: &Path,
    dest: &Path,
    mutate: impl FnOnce(&mut loaded::LoadedCheckpointCapsule),
) {
    let bytes = fs::read(path).expect("read capsule");
    let mut capsule = loaded::decode_loaded(&bytes).expect("decode capsule");
    mutate(&mut capsule);
    let encoded = loaded::encode_loaded(&capsule).expect("encode capsule");
    fs::write(dest, encoded).expect("write capsule");
}

fn capture_loaded_case(
    name: &str,
    source_text: &str,
    format: &Path,
) -> (PathBuf, PathBuf, PathBuf, Output) {
    let root = test_root(name);
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, source_text).expect("write article source");
    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy fixture");
    let capsule = capture_dir.join("loaded.cap");
    let capture = loaded_helper("capture", &capture_dir, &source, format, Some(&capsule));
    (root, source, capture_dir, capture)
}

/// Focused independent-process acceptance for the loaded-format profile.
/// Requires the retained genuine schema-33 format; not run by the ordinary
/// full suite.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_format_article_independent_process_resume() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-article-green");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, LATEX_LOADED_ARTICLE).expect("write article fixture");

    let baseline_dir = make_job_dir(&root, "baseline");
    fs::copy(&source, baseline_dir.join("article.tex")).expect("copy baseline fixture");
    let baseline = loaded_helper("run", &baseline_dir, &source, &format, None);
    require_success(&baseline, "loaded uninterrupted baseline");
    let baseline_log = read(&baseline_dir.join("article.log"));
    let baseline_pdf = read(&baseline_dir.join("article.pdf"));
    let baseline_aux = read(&baseline_dir.join("article.aux"));
    assert!(!baseline_log.is_empty());
    assert!(!baseline_pdf.is_empty());
    assert!(!baseline_aux.is_empty());

    // Capture in its own process, then exit at the boundary.  The capture
    // process never finalises and never resumes in its own Vm/Host.
    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy capture fixture");
    let capsule_path = capture_dir.join("loaded.cap");
    let capture = loaded_helper("capture", &capture_dir, &source, &format, Some(&capsule_path));
    require_success(&capture, "loaded capture process");
    assert!(capsule_path.exists(), "capture wrote no loaded capsule");
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));
    assert!(
        captured_aux.starts_with(b"\\relax"),
        "captured auxiliary prefix is not the LaTeX \\relax prefix: {:?}",
        String::from_utf8_lossy(&captured_aux)
    );
    assert!(
        baseline_log.starts_with(&captured_log),
        "captured log is not a prefix of the uninterrupted log"
    );
    assert!(
        baseline_aux.starts_with(&captured_aux),
        "captured auxiliary is not a prefix of the final auxiliary"
    );

    // Fresh process, fresh Vm/Host, same genuine format loaded by path.  The
    // resume path validates the loader's actual bytes, the complete source,
    // the retained file history, all font dependencies, log/aux prefixes and
    // the empty PDF runtime before opening any append handle.
    let resume = loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule_path));
    require_success(&resume, "loaded fresh-process resume");
    let final_log = read(&capture_dir.join("article.log"));
    let final_pdf = read(&capture_dir.join("article.pdf"));
    let final_aux = read(&capture_dir.join("article.aux"));
    assert_eq!(
        final_log,
        baseline_log,
        "resumed log differs from uninterrupted native: {}",
        diff(&final_log, &baseline_log)
    );
    assert_eq!(
        final_pdf,
        baseline_pdf,
        "resumed PDF differs from uninterrupted native: {}",
        diff(&final_pdf, &baseline_pdf)
    );
    assert_eq!(
        final_aux,
        baseline_aux,
        "resumed auxiliary differs from uninterrupted native: {}",
        diff(&final_aux, &baseline_aux)
    );
    assert!(
        baseline_aux.starts_with(&captured_aux),
        "the captured auxiliary prefix was not preserved"
    );

    let mut results = String::new();
    results.push_str("loaded-format LaTeX unchanged-source fresh-process checkpoint\n");
    results.push_str("independent_processes=true\n");
    results.push_str("same_vm_reuse=false\n");
    results.push_str(&format!(
        "format={} bytes={} sha256={}\n",
        format.display(),
        read(&format).len(),
        hex(&sha256(&read(&format)))
    ));
    results.push_str(&format!(
        "source={} bytes={} sha256={}\n",
        source.display(),
        read(&source).len(),
        hex(&sha256(&read(&source)))
    ));
    let capsule_bytes = read(&capsule_path);
    let captured_boundary = loaded::decode_loaded(&capsule_bytes)
        .expect("decode captured loaded capsule")
        .boundary;
    results.push_str(&format!("boundary={captured_boundary}\n"));
    results.push_str(&format!(
        "captured_log bytes={} sha256={}\n",
        captured_log.len(),
        hex(&sha256(&captured_log))
    ));
    results.push_str(&format!(
        "captured_aux_prefix bytes={} sha256={} hex={}\n",
        captured_aux.len(),
        hex(&sha256(&captured_aux)),
        hex(&captured_aux)
    ));
    results.push_str(&format!(
        "final_log bytes={} sha256={}\n",
        final_log.len(),
        hex(&sha256(&final_log))
    ));
    results.push_str(&format!(
        "final_pdf bytes={} sha256={}\n",
        final_pdf.len(),
        hex(&sha256(&final_pdf))
    ));
    results.push_str(&format!(
        "final_aux bytes={} sha256={}\n",
        final_aux.len(),
        hex(&sha256(&final_aux))
    ));
    results.push_str(&format!("evidence_root={}\n", root.display()));
    fs::write(root.join("RESULTS.txt"), &results).expect("write loaded RESULTS.txt");
    println!("{results}");
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_capsule_identity_corruption_and_format_binding_are_fail_closed() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let (root, source, capture_dir, capture) =
        capture_loaded_case("loaded-corruption", LATEX_LOADED_ARTICLE, &format);
    require_success(&capture, "loaded corruption capture");
    let capsule = capture_dir.join("loaded.cap");
    assert!(capsule.exists());
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));

    // Frame magic: neither V2 nor V3 framing may decode a V4 capsule.
    let mut bytes = read(&capsule);
    bytes[0] ^= 0xff;
    let bad_frame = root.join("bad-frame.cap");
    fs::write(&bad_frame, &bytes).expect("write bad frame");
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&bad_frame));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("invalid V6 loaded-format capsule framing"),
        "{}",
        stderr(&rejected)
    );

    // An old V5 frame is rejected by the frame identity before any bincode
    // payload decoding.  A new serialized receipt list must never be read
    // through the previous layout.
    let mut old_frame = read(&capsule);
    old_frame[..8].copy_from_slice(b"LRSCKFR5");
    let old_v5_frame = root.join("old-v5-frame.cap");
    fs::write(&old_v5_frame, &old_frame).expect("write V5 frame");
    let rejected = loaded_helper(
        "resume",
        &capture_dir,
        &source,
        &format,
        Some(&old_v5_frame),
    );
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("invalid V6 loaded-format capsule framing"),
        "{}",
        stderr(&rejected)
    );

    // Payload integrity.
    let mut bytes = read(&capsule);
    let last = bytes.len() - 1;
    bytes[last] ^= 0x01;
    let bad_payload = root.join("bad-payload.cap");
    fs::write(&bad_payload, &bytes).expect("write bad payload");
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&bad_payload));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("integrity check failed"),
        "{}",
        stderr(&rejected)
    );

    // Envelope version.
    let bad_version = root.join("bad-version.cap");
    rewrite_loaded_capsule(&capsule, &bad_version, |capsule| {
        capsule.version = 3;
    });
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&bad_version));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("UnsupportedVersion"),
        "{}",
        stderr(&rejected)
    );

    // The r3 compatibility identity explicitly rejects capsules captured
    // before raw-file utility observations were revalidated.  No silent
    // decode into the current profile contract.
    let old_engine = root.join("old-engine.cap");
    rewrite_loaded_capsule(&capsule, &old_engine, |capsule| {
        capsule.engine =
            "lrs-vm/0.1.0/schema-33/checkpoint-v6-loaded-format-oneaux-r3".to_string();
    });
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&old_engine));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("IncompatibleEngine"),
        "{}",
        stderr(&rejected)
    );

    let old_profile = root.join("old-profile.cap");
    rewrite_loaded_capsule(&capsule, &old_profile, |capsule| {
        capsule.profile_version = 2;
    });
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&old_profile));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("IncompatibleProfile"),
        "{}",
        stderr(&rejected)
    );

    // Format path/hash binding: a capsule cannot name a different format.
    let bad_format = root.join("bad-format.cap");
    rewrite_loaded_capsule(&capsule, &bad_format, |capsule| {
        capsule.format.sha256[0] ^= 0xff;
    });
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&bad_format));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("FormatMismatch")
            || stderr(&rejected).contains("format mismatch"),
        "{}",
        stderr(&rejected)
    );

    // The new capsule must not decode through the V2 decoder.
    assert!(decode(&read(&capsule)).is_err());

    assert!(!capture_dir.join("article.pdf").exists(), "unexpected PDF");
    assert_eq!(read(&capture_dir.join("article.log")), captured_log);
    assert_eq!(read(&capture_dir.join("article.aux")), captured_aux);
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_raw_file_utility_observations_are_bound_and_string_md5_is_ordinary() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let utility_cases: [(&str, &str, &str); 5] = [
        (
            "loaded-raw-md5-file",
            "\\edef\\rawprobe{\\pdfmdfivesum file {article.tex}}",
            "pdfmdfivesum file",
        ),
        (
            "loaded-raw-filedump",
            "\\edef\\rawprobe{\\pdffiledump offset 0 length 1 {article.tex}}",
            "pdffiledump",
        ),
        (
            "loaded-raw-filesize",
            "\\edef\\rawprobe{\\pdffilesize{article.tex}}",
            "pdffilesize",
        ),
        (
            "loaded-raw-filemoddate",
            "\\edef\\rawprobe{\\pdffilemoddate{article.tex}}",
            "pdffilemoddate",
        ),
        (
            "loaded-raw-missing-size",
            "\\edef\\rawprobe{\\pdffilesize{no-such-raw-probe.tex}}",
            "pdffilesize",
        ),
    ];
    for (name, prelude, utility) in utility_cases {
        let source_text = loaded_source_with_prelude(prelude);
        let (_root, source, capture_dir, capture) =
            capture_loaded_case(name, &source_text, &format);
        require_success(&capture, &format!("{name} capture"));
        let capsule = capture_dir.join("loaded.cap");
        assert!(capsule.exists(), "{name} capture wrote no capsule");
        let resume = loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule));
        require_success(&resume, &format!("{name} fresh-process resume"));
        assert!(
            capture_dir.join("article.pdf").exists(),
            "{name} resume wrote no PDF"
        );
        // The observation itself is retained in the private runtime ledger;
        // the positive case proves an unchanged disk result is representable
        // and does not make ordinary capture impossible.
        assert!(
            !stderr(&capture).contains("raw-file:"),
            "{name} retained observation leaked into the wrong case: {}",
            stderr(&capture)
        );
        let _ = utility;
    }

    // String MD5 is an ordinary expansion over the token string, not a raw
    // file observation, and must not poison the private checkpoint profile.
    let source_text =
        loaded_source_with_prelude("\\edef\\rawprobe{\\pdfmdfivesum{ordinary-string}}");
    let (_root, source, capture_dir, capture) =
        capture_loaded_case("loaded-string-md5", &source_text, &format);
    require_success(&capture, "string-md5 capture");
    let capsule = capture_dir.join("loaded.cap");
    assert!(capsule.exists(), "string-md5 capture wrote no capsule");
    let resume = loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule));
    require_success(&resume, "string-md5 fresh-process resume");
    assert!(
        capture_dir.join("article.pdf").exists(),
        "string-md5 resume wrote no PDF"
    );
}

/// The positive utilities above are revalidated at capture.  Change the raw
/// file after the utility observed it but before capture; the retained digest
/// (or size/date/dumped range) must no longer match the current disk.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_raw_file_observation_revalidation_detects_post_observation_change() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    struct CwdGuard(PathBuf);
    impl Drop for CwdGuard {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.0);
        }
    }

    let root = test_root("loaded-raw-revalidate");
    let probe = root.join("probe.dat");
    fs::write(&probe, b"OLD-RAW-BYTES\n").expect("write raw probe");
    let source_text = loaded_source_with_prelude(&format!(
        "\\edef\\rawprobe{{\\pdfmdfivesum file {{{}}}}}",
        probe.display()
    ));
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, &source_text).expect("write source");
    let job_dir = make_job_dir(&root, "job");
    fs::copy(&source, job_dir.join("article.tex")).expect("copy fixture");

    let previous = std::env::current_dir().expect("current dir");
    std::env::set_current_dir(&job_dir).expect("enter job dir");
    let _guard = CwdGuard(previous);
    let mut vm =
        Vm::new_loaded_checkpoint_tracking(BATCH_MODE, false).expect("fresh tracked VM");
    vm.load_format(format.to_str().expect("utf-8 format path"))
        .expect("load retained format");
    vm.run(source.to_str().expect("utf-8 source path"));
    assert!(!vm.exit_failure(), "observation run failed");
    assert!(
        vm.raw_file_observations
            .iter()
            .any(|observation| observation.utility == crate::RawFileUtility::Md5File),
        "the actual primitive did not record its file observation"
    );
    assert!(
        loaded::check_raw_file_observations(&vm).is_empty(),
        "unchanged raw probe was rejected"
    );

    // Same normalized lines, different raw bytes.
    fs::write(&probe, b"OLD-RAW-BYTES   \r\n").expect("change raw probe");
    let failures = loaded::check_raw_file_observations(&vm);
    assert!(
        failures.iter().any(|failure| matches!(
            failure,
            BoundaryViolation::RawFile(detail)
                if detail.contains("pre-capture pdfmdfivesum file")
                    && detail.contains("no longer matches")
        )),
        "missing raw-file revalidation refusal: {failures:?}"
    );
}

/// A rejected raw-file observation happens in the validator before State is
/// consumed.  Change the observed package's raw trailing spaces/CRLF at a
/// closed FIFO boundary, probe the same live boundary in-process, continue
/// the ordinary run, and compare its final log/PDF/aux with an uninterrupted
/// native run over the current bytes.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_raw_file_refusal_leaves_the_same_vm_usable() {
    use std::io::Write as _;
    use std::os::unix::ffi::OsStrExt as _;

    let Some(format) = retained_loaded_format() else {
        return;
    };
    let root = test_root("loaded-raw-probe");
    let source_text = loaded_source_with_prelude(
        "\\input{reviewpkg.sty}\n\
         \\edef\\rawprobe{\\pdfmdfivesum file {reviewpkg.sty}}\n\
         \\openin2=sync.pipe \\closein2",
    );
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, &source_text).expect("write probe source");

    let probe_dir = make_job_dir(&root, "probe");
    fs::copy(&source, probe_dir.join("article.tex")).expect("copy probe fixture");
    let package = probe_dir.join("reviewpkg.sty");
    let old = b"\\def\\reviewword{OLDWORD}\n";
    let new = b"\\def\\reviewword{OLDWORD}   \r\n";
    fs::write(&package, old).expect("write old package");
    let fifo = probe_dir.join("sync.pipe");
    let fifo_c = std::ffi::CString::new(fifo.as_os_str().as_bytes()).expect("fifo path");
    // SAFETY: the pointer names a NUL-terminated path in this test directory.
    assert_eq!(unsafe { libc::mkfifo(fifo_c.as_ptr(), 0o600) }, 0);

    let writer = {
        let fifo = fifo.clone();
        let package = package.clone();
        std::thread::spawn(move || {
            let mut handle = std::fs::OpenOptions::new()
                .write(true)
                .open(&fifo)
                .expect("open probe fifo");
            fs::write(&package, new).expect("replace package after observation");
            handle.write_all(b"go\n").expect("release probe fifo");
        })
    };
    let probe = loaded_command("probe", &probe_dir, &source, &format, None)
        .output()
        .expect("spawn loaded raw-observation probe");
    writer.join().expect("probe fifo writer");
    require_success(&probe, "loaded raw-observation probe");
    let rejection = stderr(&probe);
    assert!(
        rejection.contains("PROBE-LOADED-REJECT")
            && rejection.contains("raw-file:")
            && rejection.contains("pdfmdfivesum file")
            && rejection.contains("no longer matches"),
        "probe did not report the intended rejection: {rejection}"
    );

    let native_dir = make_job_dir(&root, "native");
    fs::copy(&source, native_dir.join("article.tex")).expect("copy native fixture");
    fs::write(native_dir.join("reviewpkg.sty"), new).expect("write native package");
    fs::write(native_dir.join("sync.pipe"), b"go\n").expect("write native sync file");
    let native = loaded_helper("run", &native_dir, &source, &format, None);
    require_success(&native, "probe native baseline");
    assert_eq!(
        read(&probe_dir.join("article.log")),
        read(&native_dir.join("article.log")),
        "continuation after refusal changed the log"
    );
    assert_eq!(
        read(&probe_dir.join("article.pdf")),
        read(&native_dir.join("article.pdf")),
        "continuation after refusal changed the PDF"
    );
    assert_eq!(
        read(&probe_dir.join("article.aux")),
        read(&native_dir.join("article.aux")),
        "continuation after refusal changed the auxiliary"
    );
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_raw_observation_ledger_is_runtime_local_and_reset_by_format_load() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let mut vm =
        Vm::new_loaded_checkpoint_tracking(BATCH_MODE, false).expect("fresh tracked VM");
    assert!(vm.raw_file_observations.is_empty());
    vm.note_raw_file_observation(crate::RawFileObservation::new(
        crate::RawFileUtility::FileSize,
        "probe.tex",
        crate::RawFileTarget::Missing,
        crate::RawFileRole::External,
        0,
        0,
        b"12",
    ));
    assert_eq!(vm.raw_file_observations.len(), 1);
    assert_eq!(
        vm.raw_file_observations[0].utility,
        crate::RawFileUtility::FileSize
    );
    assert_eq!(vm.raw_file_observations[0].result_len, 2);
    let failed = vm
        .load_format("/nonexistent/refused-format.lfmt")
        .expect_err("missing format must fail");
    assert!(failed.contains("can't find the format file"));
    assert!(
        vm.tracks_loaded_checkpoints() && vm.raw_file_observations.len() == 1,
        "a failed load must not clear the previous runtime ledger"
    );
    vm.load_format(format.to_str().expect("utf-8 format path"))
        .expect("load format");
    assert!(
        vm.tracks_loaded_checkpoints(),
        "format load must preserve the explicit tracking policy"
    );
    assert!(
        vm.raw_file_observations.is_empty(),
        "format load did not reset the runtime observation ledger"
    );
    let other = Vm::new(BATCH_MODE, false).expect("other VM");
    assert!(!other.tracks_loaded_checkpoints());
    assert!(
        other.raw_file_observations.is_empty(),
        "an unrelated VM inherited a raw-file observation"
    );
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_source_environment_aux_and_open_stream_negatives_are_fail_closed() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let (root, source, capture_dir, capture) =
        capture_loaded_case("loaded-negatives", LATEX_LOADED_ARTICLE, &format);
    require_success(&capture, "loaded negatives capture");
    let capsule = capture_dir.join("loaded.cap");
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));

    let assert_preserved = |dir: &Path| {
        assert!(!dir.join("article.pdf").exists(), "unexpected PDF");
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
    };

    // Changed source.
    let changed_source = root.join("src").join("changed.tex");
    fs::write(
        &changed_source,
        LATEX_LOADED_ARTICLE.replace("First paragraph", "Changed first paragraph"),
    )
    .expect("write changed source");
    let rejected = loaded_helper("resume", &capture_dir, &changed_source, &format, Some(&capsule));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("SourceMismatch"),
        "{}",
        stderr(&rejected)
    );
    assert_preserved(&capture_dir);

    // Environment mismatch (SOURCE_DATE_EPOCH changed for the resume process).
    let exe = std::env::current_exe().expect("current exe");
    let rejected = Command::new(exe)
        .arg("--exact")
        .arg("checkpoint::tests::loaded_checkpoint_process_helper")
        .arg("--nocapture")
        .arg("--test-threads=1")
        .current_dir(&capture_dir)
        .env("LRS_LOADED_ROLE", "resume")
        .env("LRS_LOADED_SOURCE", &source)
        .env("LRS_LOADED_FORMAT", &format)
        .env("LRS_LOADED_CAPSULE", &capsule)
        .env("SOURCE_DATE_EPOCH", "1763000001")
        .env("FORCE_SOURCE_DATE", "1")
        .output()
        .expect("spawn environment mismatch helper");
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("EnvironmentMismatch"),
        "{}",
        stderr(&rejected)
    );
    assert_preserved(&capture_dir);

    // Altered auxiliary prefix bytes.
    fs::write(capture_dir.join("article.aux"), b"\\relax X\n").expect("alter aux");
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("AuxMismatch"),
        "{}",
        stderr(&rejected)
    );
    assert!(capture_dir.join("article.aux").exists());
    fs::write(capture_dir.join("article.aux"), &captured_aux).expect("restore aux");

    // Dangling symlink at the captured auxiliary path.
    fs::remove_file(capture_dir.join("article.aux")).expect("remove aux");
    std::os::unix::fs::symlink("dangling-target", capture_dir.join("article.aux"))
        .expect("dangling aux symlink");
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("AuxMismatch"),
        "{}",
        stderr(&rejected)
    );
    assert!(
        fs::symlink_metadata(capture_dir.join("article.aux"))
            .expect("symlink still present")
            .file_type()
            .is_symlink()
    );
    fs::remove_file(capture_dir.join("article.aux")).expect("remove dangling symlink");
    fs::write(capture_dir.join("article.aux"), &captured_aux).expect("restore aux");

    // Altered stream id; the bound LaTeX \@mainaux register still says 1.
    let bad_id = root.join("bad-id.cap");
    rewrite_loaded_capsule(&capsule, &bad_id, |capsule| {
        capsule.aux.id = 2;
        capsule.aux.register_value = 2;
    });
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&bad_id));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("AuxMismatch") && stderr(&rejected).contains("register"),
        "{}",
        stderr(&rejected)
    );
    assert_preserved(&capture_dir);

    // Altered flushed position (no buffered tail contract).
    let bad_position = root.join("bad-position.cap");
    rewrite_loaded_capsule(&capsule, &bad_position, |capsule| {
        capsule.aux.position -= 1;
    });
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&bad_position));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("AuxMismatch") && stderr(&rejected).contains("position"),
        "{}",
        stderr(&rejected)
    );
    assert_preserved(&capture_dir);

    // Altered auxiliary path (a different existing file).
    let other = capture_dir.join("other.aux");
    fs::write(&other, &captured_aux).expect("other aux");
    let bad_path = root.join("bad-path.cap");
    rewrite_loaded_capsule(&capsule, &bad_path, |capsule| {
        capsule.aux.path = other.display().to_string();
    });
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&bad_path));
    assert_eq!(rejected.status.code(), Some(40));
    assert!(
        stderr(&rejected).contains("AuxMismatch")
            && stderr(&rejected).contains("opened spelling"),
        "{}",
        stderr(&rejected)
    );
    assert_eq!(read(&other), captured_aux);
    assert_preserved(&capture_dir);

    // Capture negatives: a missing auxiliary stream and a second open stream.
    let closed_aux = loaded_source_pre_marker(
        "\\makeatletter\\immediate\\closeout\\@mainaux\\makeatother\\catcode`\\|=13 \\let|=\\relax |",
    );
    let (_root, _source, _dir, capture) =
        capture_loaded_case("loaded-no-aux-stream", &closed_aux, &format);
    assert_eq!(capture.status.code(), Some(20));
    assert!(
        stderr(&capture).contains("output streams are open"),
        "{}",
        stderr(&capture)
    );

    let extra_stream = loaded_source_pre_marker(
        "\\immediate\\openout2=\\jobname.extra\\catcode`\\|=13 \\let|=\\relax |",
    );
    let (_root, _source, _dir, capture) =
        capture_loaded_case("loaded-extra-stream", &extra_stream, &format);
    assert_eq!(capture.status.code(), Some(20));
    assert!(
        stderr(&capture).contains("output streams are open"),
        "{}",
        stderr(&capture)
    );
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_boundary_rejects_groups_conditionals_pdf_font_and_shipped_pages() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let cases: [(&str, &str, &str); 5] = [
        (
            "loaded-live-group",
            "{\\catcode`\\|=13 \\let|=\\relax |}",
            "eqtb save stack",
        ),
        (
            "loaded-conditional",
            "\\iftrue\\catcode`\\|=13 \\let|=\\relax |\\fi",
            "conditional nesting",
        ),
        (
            "loaded-pdf-object",
            "\\pdfobj{<< /Type /Catalog >>}\\catcode`\\|=13 \\let|=\\relax |",
            "PDF object runtime is not empty",
        ),
        (
            "loaded-font-attr",
            "\\font\\testfont=cmr10 \\pdffontattr\\testfont{/CHECK 1}\\catcode`\\|=13 \\let|=\\relax |",
            "pdf_font_attr runtime store is not empty",
        ),
        (
            "loaded-shipped-page",
            "\\shipout\\vbox{}\\catcode`\\|=13 \\let|=\\relax |",
            "pages already shipped",
        ),
    ];
    for (name, prelude, expected) in cases {
        let source_text = loaded_source_pre_marker(prelude);
        let (root, _source, capture_dir, capture) =
            capture_loaded_case(name, &source_text, &format);
        let capsule = capture_dir.join("loaded.cap");
        assert_eq!(
            capture.status.code(),
            Some(20),
            "{name} boundary was accepted: {}",
            stderr(&capture)
        );
        assert!(
            stderr(&capture).contains(expected),
            "{name} produced the wrong rejection: {}",
            stderr(&capture)
        );
        assert!(!capsule.exists(), "{name} wrote a capsule on rejection");
        assert!(
            !capture_dir.join("article.pdf").exists(),
            "{name} wrote a PDF on rejection"
        );
        let _ = root;
    }
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_late_lookup_rolls_back_to_captured_aux_prefix_and_keeps_existing_files() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let keep = b"UNRELATED-KEEP-FILE\n";
    let suffix = r#"\makeatletter
\immediate\write\@mainaux{ATTEMPT-AUX-LINE}
\makeatother
\immediate\openout2=\jobname.extra
\immediate\write2{EXTRA-OWNED-FIRST}
\immediate\closeout2
\immediate\openout2=\jobname.extra
\immediate\write2{EXTRA-OWNED-SECOND}
\immediate\closeout2
\openin1=late-unknown-lookup.tex \closein1"#;
    let source_text = loaded_source_with(suffix);
    let (root, source, capture_dir, capture) =
        capture_loaded_case("loaded-late-rollback", &source_text, &format);
    require_success(&capture, "loaded late-rollback capture");
    let capsule = capture_dir.join("loaded.cap");
    assert!(capsule.exists());
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));
    fs::write(capture_dir.join("keep.txt"), keep).expect("write unrelated keep file");

    let resume = loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule));
    assert_eq!(resume.status.code(), Some(40), "late lookup accepted");
    let text = stderr(&resume);
    assert!(
        text.contains("unrecorded continuation lookup") && text.contains("late-unknown-lookup.tex"),
        "wrong late-lookup rejection: {text}"
    );
    assert!(!capture_dir.join("article.pdf").exists(), "partial PDF survived");
    assert!(
        !capture_dir.join("article.extra").exists(),
        "attempt-created output survived rollback"
    );
    assert_eq!(
        read(&capture_dir.join("article.aux")),
        captured_aux,
        "captured auxiliary prefix was not restored"
    );
    assert_eq!(
        read(&capture_dir.join("article.log")),
        captured_log,
        "committed log prefix was not restored"
    );
    assert_eq!(
        read(&capture_dir.join("keep.txt")),
        keep,
        "unrelated existing file changed"
    );
    let _ = root;
}

#[cfg(unix)]
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_format_non_utf8_target_is_valid_for_ordinary_execution() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::os::unix::fs::symlink;
    let format = retained_loaded_format().expect("retained format");
    let root = test_root("loaded-format-nonutf8-target");
    let target = root.join(OsString::from_vec(b"format-\xff.lfmt".to_vec()));
    assert!(target.to_str().is_none());
    fs::copy(format, &target).expect("copy genuine format to byte pathname");
    let link = root.join("format-link.lfmt");
    symlink(&target, &link).unwrap();
    let mut vm = Vm::new(BATCH_MODE, true).unwrap();
    vm.load_format(link.to_str().unwrap())
        .expect("ordinary load via ASCII symlink");
    assert!(
        vm.loaded_format.is_none(),
        "non-representable checkpoint identity must not be lossy"
    );
    assert!(
        vm.loaded_format_loaded,
        "the ordinary load still completed even without a checkpoint identity"
    );
    assert!(!vm.tracks_loaded_checkpoints());
    assert!(matches!(
        loaded::validate_loaded_capture(&vm),
        Err(CheckpointError::TrackingDisabled)
    ));

    // Explicit tracking still accepts the same non-UTF ordinary load; only
    // the checkpoint identity (and therefore capture) is unavailable.
    let mut tracked = Vm::new_loaded_checkpoint_tracking(BATCH_MODE, true).unwrap();
    tracked
        .load_format(link.to_str().unwrap())
        .expect("tracked ordinary load via ASCII symlink");
    assert!(tracked.loaded_format.is_none());
    assert!(tracked.loaded_format_loaded);
    assert!(tracked.tracks_loaded_checkpoints());
    let error = loaded::validate_loaded_capture(&tracked)
        .expect_err("non-UTF format must have no capturable identity");
    assert!(
        matches!(
            &error,
            CheckpointError::UnsupportedBoundary(reasons)
                if reasons.iter().any(|reason| matches!(
                    reason,
                    BoundaryViolation::Environment(detail)
                        if detail.contains("canonical identity")
                ))
        ),
        "unexpected non-UTF capture reason: {error:?}"
    );

    let source = write_source(
        &root,
        "\\documentclass{article}\n\\begin{document}Normal load.\\end{document}\n",
    );
    let dir = make_job_dir(&root, "ordinary");
    require_success(
        &loaded_helper("run", &dir, &source, &link, None),
        "ordinary byte-path format",
    );
    assert!(dir.join("spike.pdf").is_file());
}

/// Ordinary compilation must not record loaded-format provenance or raw-file
/// receipts, while the explicit crate-private tracking constructor records
/// both and still produces byte-identical outputs.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn ordinary_mode_is_untracked_while_tracked_mode_records_receipts() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    struct Restore {
        cwd: PathBuf,
        source_date_epoch: Option<std::ffi::OsString>,
        force_source_date: Option<std::ffi::OsString>,
    }
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.cwd);
            // SAFETY: focused loaded tests run single-threaded.
            unsafe {
                match &self.source_date_epoch {
                    Some(value) => std::env::set_var("SOURCE_DATE_EPOCH", value),
                    None => std::env::remove_var("SOURCE_DATE_EPOCH"),
                }
                match &self.force_source_date {
                    Some(value) => std::env::set_var("FORCE_SOURCE_DATE", value),
                    None => std::env::remove_var("FORCE_SOURCE_DATE"),
                }
            }
        }
    }

    let root = test_root("loaded-tracking-optin");
    let prelude = "\\edef\\rawa{\\pdfmdfivesum file {probe.dat}}\n\
                   \\edef\\rawb{\\pdffilesize {probe.dat}}\n\
                   \\edef\\rawc{\\pdffiledump offset 0 length 4 {probe.dat}}\n\
                   \\edef\\rawd{\\pdffilemoddate {probe.dat}}";
    let source_text = loaded_source_with_prelude(prelude);
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, &source_text).expect("write article source");

    let ordinary_dir = make_job_dir(&root, "ordinary");
    let tracked_dir = make_job_dir(&root, "tracked");
    for dir in [&ordinary_dir, &tracked_dir] {
        fs::copy(&source, dir.join("article.tex")).expect("copy fixture");
        fs::write(dir.join("probe.dat"), b"STABLE-RAW-BYTES\n").expect("write probe");
    }

    let restore = Restore {
        cwd: std::env::current_dir().expect("current dir"),
        source_date_epoch: std::env::var_os("SOURCE_DATE_EPOCH"),
        force_source_date: std::env::var_os("FORCE_SOURCE_DATE"),
    };
    // SAFETY: focused loaded tests run single-threaded.
    unsafe {
        std::env::set_var("SOURCE_DATE_EPOCH", "1763000000");
        std::env::set_var("FORCE_SOURCE_DATE", "1");
    }

    let run = |dir: &Path, tracked: bool| {
        std::env::set_current_dir(dir).expect("enter job dir");
        let mut vm = if tracked {
            Vm::new_loaded_checkpoint_tracking(BATCH_MODE, false)
        } else {
            Vm::new(BATCH_MODE, false)
        }
        .expect("startup");
        assert_eq!(vm.tracks_loaded_checkpoints(), tracked);
        vm.load_format(format.to_str().expect("utf-8 format path"))
            .expect("load format");
        assert_eq!(vm.tracks_loaded_checkpoints(), tracked);
        assert_eq!(
            vm.loaded_format.is_some(),
            tracked,
            "ordinary mode must not compute a checkpoint format identity"
        );
        assert!(vm.loaded_format_loaded);
        assert!(vm.raw_file_observations.is_empty());
        vm.run(source.to_str().expect("utf-8 source path"));
        assert!(!vm.exit_failure(), "loaded run failed");
        vm
    };

    let ordinary = run(&ordinary_dir, false);
    assert!(
        ordinary.raw_file_observations.is_empty(),
        "ordinary compilation recorded checkpoint receipts"
    );
    let tracked = run(&tracked_dir, true);
    assert!(
        tracked.raw_file_observations.len() >= 4,
        "tracked run recorded too few utility observations: {}",
        tracked.raw_file_observations.len()
    );
    for utility in [
        crate::RawFileUtility::FileModDate,
        crate::RawFileUtility::FileSize,
        crate::RawFileUtility::Md5File,
        crate::RawFileUtility::FileDump,
    ] {
        assert!(
            tracked
                .raw_file_observations
                .iter()
                .any(|observation| observation.utility == utility),
            "tracked run missed {utility:?}"
        );
    }
    for suffix in ["log", "pdf", "aux"] {
        assert_eq!(
            read(&ordinary_dir.join(format!("article.{suffix}"))),
            read(&tracked_dir.join(format!("article.{suffix}"))),
            "tracking policy changed article.{suffix}"
        );
    }
    drop(restore);
}

/// Capture and resume are fail-closed on an ordinary VM; the policy can only
/// be selected before any format load/job/observation.  A tracked non-UTF
/// format load remains valid for ordinary execution but has no capturable
/// identity, which must not be confused with the ordinary-mode refusal.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_capture_and_resume_require_explicit_tracking() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let root = test_root("loaded-tracking-refusal");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, LATEX_LOADED_ARTICLE).expect("write fixture");

    // The check is before any source read or State mutation.
    let mut fresh = Vm::new(BATCH_MODE, false).expect("ordinary VM");
    match loaded::capture_loaded(&mut fresh, &source) {
        Err(CheckpointError::TrackingDisabled) => {}
        Ok(_) => panic!("ordinary capture unexpectedly succeeded"),
        Err(error) => panic!("ordinary capture wrong error: {error:?}"),
    }
    assert!(fresh.state.files.is_empty());
    assert!(fresh.state.job_name.is_empty());
    let mut loaded_ordinary = Vm::new(BATCH_MODE, false).expect("ordinary VM");
    loaded_ordinary
        .load_format(format.to_str().expect("utf-8 format path"))
        .expect("ordinary format load");
    match loaded::capture_loaded(&mut loaded_ordinary, &source) {
        Err(CheckpointError::TrackingDisabled) => {}
        Ok(_) => panic!("ordinary loaded capture unexpectedly succeeded"),
        Err(error) => panic!("ordinary loaded capture wrong error: {error:?}"),
    }
    assert!(loaded_ordinary.raw_file_observations.is_empty());

    // Ordinary capture at the real marker refuses with the tracking reason,
    // not a stale log/output reason, and creates no capsule or PDF.
    let ordinary_dir = make_job_dir(&root, "capture-ordinary");
    fs::copy(&source, ordinary_dir.join("article.tex")).expect("copy fixture");
    let ordinary_capsule = ordinary_dir.join("loaded.cap");
    let rejected = loaded_helper(
        "capture-ordinary",
        &ordinary_dir,
        &source,
        &format,
        Some(&ordinary_capsule),
    );
    assert_eq!(rejected.status.code(), Some(20), "{}", stderr(&rejected));
    let text = stderr(&rejected);
    assert!(
        text.contains("checkpoint tracking is not enabled"),
        "ordinary capture did not report tracking: {text}"
    );
    assert!(
        !text.contains("LogMismatch") && !text.contains("OutputExists"),
        "ordinary capture was masked by a stale output reason: {text}"
    );
    assert!(!ordinary_capsule.exists(), "ordinary capture wrote a capsule");
    assert!(
        !ordinary_dir.join("article.pdf").exists(),
        "ordinary capture wrote a PDF"
    );
    assert!(ordinary_dir.join("article.log").is_file());
    assert!(ordinary_dir.join("article.aux").is_file());

    // A tracked capture produces a capsule; ordinary resume refuses it before
    // touching the captured log/aux prefixes or creating a PDF.
    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy fixture");
    let capsule = capture_dir.join("loaded.cap");
    require_success(
        &loaded_helper("capture", &capture_dir, &source, &format, Some(&capsule)),
        "tracked capture",
    );
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));
    let rejected = loaded_helper(
        "resume-ordinary",
        &capture_dir,
        &source,
        &format,
        Some(&capsule),
    );
    assert_eq!(rejected.status.code(), Some(43), "{}", stderr(&rejected));
    let text = stderr(&rejected);
    assert!(
        text.contains("TRACKING-DISABLED"),
        "ordinary resume did not report tracking: {text}"
    );
    assert!(
        !text.contains("LogMismatch") && !text.contains("OutputExists"),
        "ordinary resume was masked by a stale output reason: {text}"
    );
    assert_eq!(read(&capture_dir.join("article.log")), captured_log);
    assert_eq!(read(&capture_dir.join("article.aux")), captured_aux);
    assert!(
        !capture_dir.join("article.pdf").exists(),
        "ordinary resume created a PDF"
    );
}

fn loaded_alias_source() -> String {    LATEX_LOADED_ARTICLE.replacen(
        "\\begin{document}",
        "\\let\\realjobname\\jobname\n\\def\\jobname{link/article}\n\\begin{document}\n\\let\\jobname\\realjobname",
        1,
    )
}

/// F1: the exact auxiliary spelling was validated through its canonical
/// identity at capture, so a pre-resume alias retarget must refuse before any
/// append handle is opened.  The unchanged-alias positive proves the same
/// path is still accepted.
#[cfg(unix)]
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_aux_opened_spelling_is_bound_to_validated_target() {
    use std::os::unix::fs::symlink;

    let Some(format) = retained_loaded_format() else {
        return;
    };
    let source_text = loaded_alias_source();

    // Negative: retarget the captured alias after OS exit.
    let root = test_root("loaded-aux-alias-retarget");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, &source_text).expect("write alias source");
    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy alias fixture");
    symlink(".", capture_dir.join("link")).expect("link -> .");
    let capsule = capture_dir.join("loaded.cap");
    let capture = loaded_helper("capture", &capture_dir, &source, &format, Some(&capsule));
    require_success(&capture, "alias capture");
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));
    assert!(captured_aux.starts_with(b"\\relax"));

    let unrelated = root.join("unrelated");
    fs::create_dir_all(&unrelated).expect("unrelated dir");
    fs::write(unrelated.join("article.aux"), b"UNRELATED-EXISTING\n")
        .expect("unrelated aux");
    fs::remove_file(capture_dir.join("link")).expect("remove alias");
    symlink(&unrelated, capture_dir.join("link")).expect("retarget alias");
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule));
    assert_eq!(rejected.status.code(), Some(40), "{}", stderr(&rejected));
    assert!(
        stderr(&rejected).contains("AuxMismatch")
            && stderr(&rejected).contains("opened spelling"),
        "wrong alias rejection: {}",
        stderr(&rejected)
    );
    assert!(!capture_dir.join("article.pdf").exists(), "unexpected PDF");
    assert_eq!(read(&capture_dir.join("article.log")), captured_log);
    assert_eq!(read(&capture_dir.join("article.aux")), captured_aux);
    assert_eq!(
        read(&unrelated.join("article.aux")),
        b"UNRELATED-EXISTING\n",
        "unrelated file was appended"
    );

    // A re-framed capsule that keeps `aux.path` but changes only the opened
    // spelling must also refuse and leave that unrelated file untouched.
    let keep = b"UNRELATED-KEEP\n";
    fs::write(capture_dir.join("keep.txt"), keep).expect("unrelated keep file");
    let resealed = root.join("resealed-aux-name.cap");
    rewrite_loaded_capsule(&capsule, &resealed, |capsule| {
        capsule.aux.name = "keep.txt".to_string();
    });
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&resealed));
    assert_eq!(rejected.status.code(), Some(40), "{}", stderr(&rejected));
    assert!(
        stderr(&rejected).contains("AuxMismatch")
            && stderr(&rejected).contains("opened spelling"),
        "wrong re-framed aux-name rejection: {}",
        stderr(&rejected)
    );
    assert_eq!(read(&capture_dir.join("keep.txt")), keep);
    assert_eq!(read(&capture_dir.join("article.aux")), captured_aux);

    // Positive: an unchanged alias resolves to the same canonical target.
    let ok_root = test_root("loaded-aux-alias-ok");
    let ok_source = ok_root.join("src").join("article.tex");
    fs::create_dir_all(ok_source.parent().unwrap()).expect("source dir");
    fs::write(&ok_source, &source_text).expect("write alias source");
    let ok_capture = make_job_dir(&ok_root, "capture");
    fs::copy(&ok_source, ok_capture.join("article.tex")).expect("copy alias fixture");
    symlink(".", ok_capture.join("link")).expect("link -> .");
    let ok_capsule = ok_capture.join("loaded.cap");
    require_success(
        &loaded_helper("capture", &ok_capture, &ok_source, &format, Some(&ok_capsule)),
        "unchanged alias capture",
    );
    let baseline = make_job_dir(&ok_root, "baseline");
    fs::copy(&ok_source, baseline.join("article.tex")).expect("copy baseline fixture");
    symlink(".", baseline.join("link")).expect("baseline link -> .");
    let native = loaded_helper("run", &baseline, &ok_source, &format, None);
    require_success(&native, "alias native run");
    let resume = loaded_helper("resume", &ok_capture, &ok_source, &format, Some(&ok_capsule));
    require_success(&resume, "unchanged alias resume");
    assert_eq!(
        read(&ok_capture.join("article.log")),
        read(&baseline.join("article.log")),
        "alias resume log differs from native"
    );
    assert_eq!(
        read(&ok_capture.join("article.pdf")),
        read(&baseline.join("article.pdf")),
        "alias resume PDF differs from native"
    );
    assert_eq!(
        read(&ok_capture.join("article.aux")),
        read(&baseline.join("article.aux")),
        "alias resume aux differs from native"
    );
}

/// F2: a package changed after `\input` but before the capture point must be
/// rejected by comparing the retained translated lines, not by certifying the
/// current disk hash.  The FIFO is deterministic test coordination only.
#[cfg(unix)]
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_capture_rejects_package_changed_after_input() {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    let Some(format) = retained_loaded_format() else {
        return;
    };
    let source_text = LATEX_LOADED_ARTICLE
        .replacen(
            "\\begin{document}",
            "\\input{reviewpkg.sty}\n\\begin{document}\n\\openin2=sync.pipe \\closein2",
            1,
        )
        .replacen("First paragraph", "\\reviewword{} First paragraph", 1);
    let root = test_root("loaded-history-change");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, &source_text).expect("write history source");
    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy history fixture");
    let package = capture_dir.join("reviewpkg.sty");
    fs::write(&package, b"\\def\\reviewword{OLDWORD}\n").expect("write old package");
    let fifo = capture_dir.join("sync.pipe");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("run mkfifo")
            .success(),
        "mkfifo failed"
    );

    let capsule = capture_dir.join("loaded.cap");
    let child = loaded_command("capture", &capture_dir, &source, &format, Some(&capsule))
        .spawn()
        .expect("spawn capture helper");
    let stop = Arc::new(AtomicBool::new(false));
    let stop_writer = Arc::clone(&stop);
    let package_writer = package.clone();
    let fifo_writer = fifo.clone();
    let writer = thread::spawn(move || {
        let mut stage = 0;
        while !stop_writer.load(Ordering::Relaxed) {
            match std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(&fifo_writer)
            {
                Ok(mut stream) => {
                    if stage == 0 {
                        // A reader is blocked in `\openin`: the old package
                        // bytes have already been consumed.  Change the file
                        // before releasing the reader.
                        fs::write(&package_writer, b"\\def\\reviewword{NEWWORD}\n")
                            .expect("replace package");
                        let _ = stream.write_all(b"release\n");
                        stage = 1;
                    } else {
                        let _ = stream.write_all(b"go\n");
                        break;
                    }
                }
                Err(error) if error.raw_os_error() == Some(libc::ENXIO) => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    let output = child.wait_with_output().expect("capture helper output");
    stop.store(true, Ordering::Relaxed);
    writer.join().expect("writer thread");

    assert_eq!(output.status.code(), Some(20), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("file history record")
            && stderr(&output).contains("no longer translates to the lines actually read"),
        "wrong inconsistent-history rejection: {}",
        stderr(&output)
    );
    assert!(!capsule.exists(), "inconsistent history wrote a capsule");
    assert!(!capture_dir.join("article.pdf").exists(), "unexpected PDF");
    assert_eq!(
        read(&package),
        b"\\def\\reviewword{NEWWORD}\n",
        "the test package change was not preserved"
    );
    assert_eq!(read(&source), source_text.as_bytes());
}

/// F3: restored FileData text and the current input buffer must belong to the
/// validated source/history contract before any append effect.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_restored_source_and_buffer_association_are_checked() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let (root, source, capture_dir, capture) =
        capture_loaded_case("loaded-restored-association", LATEX_LOADED_ARTICLE, &format);
    require_success(&capture, "association capture");
    let capsule = capture_dir.join("loaded.cap");
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));
    let assert_preserved = |dir: &Path| {
        assert!(!dir.join("article.pdf").exists(), "unexpected PDF");
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
    };

    let forged = root.join("forged-stored-source.cap");
    rewrite_loaded_capsule(&capsule, &forged, |capsule| {
        let old = b"Second paragraph writes a label";
        let new = b"FORGED paragraph writes a label";
        assert_eq!(old.len(), new.len());
        let mut hits = 0;
        for line in &mut capsule.state.files[0].lines {
            if let Some(position) = line.windows(old.len()).position(|part| part == old) {
                line[position..position + new.len()].copy_from_slice(new);
                hits += 1;
            }
        }
        assert_eq!(hits, 1, "expected one stored source occurrence");
    });
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&forged));
    assert_eq!(rejected.status.code(), Some(40), "{}", stderr(&rejected));
    assert!(
        stderr(&rejected).contains("SourceMismatch")
            && stderr(&rejected).contains("restored file history record 0 lines"),
        "wrong restored-source rejection: {}",
        stderr(&rejected)
    );
    assert_preserved(&capture_dir);

    let forged_buffer = root.join("forged-buffer.cap");
    rewrite_loaded_capsule(&capsule, &forged_buffer, |capsule| {
        let start = capsule.boundary.input_start;
        assert_eq!(capsule.state.buffer[start], b'|');
        capsule.state.buffer[start] = b'!';
    });
    let rejected = loaded_helper(
        "resume",
        &capture_dir,
        &source,
        &format,
        Some(&forged_buffer),
    );
    assert_eq!(rejected.status.code(), Some(40), "{}", stderr(&rejected));
    assert!(
        stderr(&rejected).contains("current buffer line")
            && stderr(&rejected).contains("does not match the retained FileData line"),
        "wrong restored-buffer rejection: {}",
        stderr(&rejected)
    );
    assert_preserved(&capture_dir);
}

/// F5: a recoverable failure to acquire the second append handle must not
/// publish state, the log handle or the lookup guard.  The same thread can do
/// an ordinary lookup and load a new format, and the same Vm can retry.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT; run with --test-threads=1"]
fn loaded_append_acquisition_failure_keeps_vm_and_thread_reusable() {
    struct CwdGuard(PathBuf);
    impl Drop for CwdGuard {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.0);
        }
    }
    struct EnvGuard {
        source_date_epoch: Option<std::ffi::OsString>,
        force_source_date: Option<std::ffi::OsString>,
    }
    impl Drop for EnvGuard {
        fn drop(&mut self) {
            // SAFETY: this ignored test runs with --test-threads=1 and is the
            // only test that touches these process-wide variables.
            unsafe {
                match self.source_date_epoch.take() {
                    Some(value) => std::env::set_var("SOURCE_DATE_EPOCH", value),
                    None => std::env::remove_var("SOURCE_DATE_EPOCH"),
                }
                match self.force_source_date.take() {
                    Some(value) => std::env::set_var("FORCE_SOURCE_DATE", value),
                    None => std::env::remove_var("FORCE_SOURCE_DATE"),
                }
            }
        }
    }

    let Some(format) = retained_loaded_format() else {
        return;
    };
    let (root, source, capture_dir, capture) =
        capture_loaded_case("loaded-append-failure", LATEX_LOADED_ARTICLE, &format);
    require_success(&capture, "append-failure capture");
    let capsule_path = capture_dir.join("loaded.cap");
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));

    let baseline_dir = make_job_dir(&root, "baseline");
    fs::copy(&source, baseline_dir.join("article.tex")).expect("copy baseline fixture");
    let baseline = loaded_helper("run", &baseline_dir, &source, &format, None);
    require_success(&baseline, "append-failure native baseline");
    let baseline_log = read(&baseline_dir.join("article.log"));
    let baseline_pdf = read(&baseline_dir.join("article.pdf"));
    let baseline_aux = read(&baseline_dir.join("article.aux"));

    let previous = std::env::current_dir().expect("current dir");
    std::env::set_current_dir(&capture_dir).expect("enter capture dir");
    let _guard = CwdGuard(previous);
    let _env_guard = EnvGuard {
        source_date_epoch: std::env::var_os("SOURCE_DATE_EPOCH"),
        force_source_date: std::env::var_os("FORCE_SOURCE_DATE"),
    };
    // SAFETY: focused run is single-threaded; the guard restores the values.
    unsafe {
        std::env::set_var("SOURCE_DATE_EPOCH", "1763000000");
        std::env::set_var("FORCE_SOURCE_DATE", "1");
    }
    let mut vm =
        Vm::new_loaded_checkpoint_tracking(BATCH_MODE, false).expect("fresh tracked resume VM");
    vm.load_format(format.to_str().expect("utf-8 format path"))
        .expect("load format before failure");
    let bytes = read(&capsule_path);
    let first = loaded::decode_loaded(&bytes).expect("decode capsule");
    loaded::arm_loaded_aux_append_failure();
    let failure = loaded::resume_loaded_and_finish(&mut vm, first, &source)
        .expect_err("injected append failure must be returned");
    match &failure {
        CheckpointError::Io { message, .. } => {
            assert!(
                message.contains("injected loaded auxiliary append-acquisition failure"),
                "wrong acquisition failure: {message}"
            );
        }
        other => panic!("wrong acquisition error: {other:?}"),
    }
    assert_eq!(read(&capture_dir.join("article.log")), captured_log);
    assert_eq!(read(&capture_dir.join("article.aux")), captured_aux);
    assert!(!capture_dir.join("article.pdf").exists(), "unexpected PDF");

    // No guard is installed, so an ordinary resolver lookup on this thread is
    // not restricted to the abandoned capsule.
    assert!(lookup_violation().is_none(), "lookup violation leaked");
    assert!(
        Host::find_file("article.cls", lrs_kpse::Format::Tex).is_some(),
        "ordinary lookup was restricted after the failed resume"
    );
    assert!(vm.state.files.is_empty(), "state was published on failure");
    assert!(!vm.log_opened, "log flag was published on failure");
    assert!(vm.host.log_file.is_none(), "log handle was published");
    assert!(vm.host.open_out.is_empty(), "aux handle was published");

    // Ordinary new format load on the same thread.
    let mut new_vm = Vm::new(BATCH_MODE, false).expect("new VM");
    new_vm
        .load_format(format.to_str().expect("utf-8 format path"))
        .expect("ordinary format load after failed resume");

    // Same-Vm retry: the failed attempt left this VM fresh.
    let second = loaded::decode_loaded(&bytes).expect("decode capsule again");
    let retry = loaded::resume_loaded_and_finish(&mut vm, second, &source);
    retry.expect("same-Vm retry after acquisition failure");
    assert_eq!(read(&capture_dir.join("article.log")), baseline_log);
    assert_eq!(read(&capture_dir.join("article.pdf")), baseline_pdf);
    assert_eq!(read(&capture_dir.join("article.aux")), baseline_aux);
}

// ---------------------------------------------------------------------------
// Persisted raw-file receipts and original-observation aux ownership (V6).
// ---------------------------------------------------------------------------

#[cfg(unix)]
fn make_fifo(path: &Path) {
    use std::os::unix::ffi::OsStrExt as _;
    let fifo = std::ffi::CString::new(path.as_os_str().as_bytes()).expect("fifo path");
    // SAFETY: the pointer names a NUL-terminated path in this test directory.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
}

#[cfg(unix)]
fn capture_with_post_observation_edit(
    name: &str,
    prelude: &str,
    format: &Path,
    prepare: impl FnOnce(&Path),
    mutate: impl FnOnce(&Path) + Send + 'static,
) -> (PathBuf, PathBuf, PathBuf, Output) {
    use std::io::Write as _;

    let root = test_root(name);
    let source_text = loaded_source_with_prelude(&format!(
        "{prelude}\n\\openin2=sync.pipe \\closein2"
    ));
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, source_text).expect("write source");
    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy fixture");
    prepare(&capture_dir);
    let fifo = capture_dir.join("sync.pipe");
    make_fifo(&fifo);
    let writer_dir = capture_dir.clone();
    let writer = std::thread::spawn(move || {
        let mut handle = std::fs::OpenOptions::new()
            .write(true)
            .open(&fifo)
            .expect("open capture fifo");
        mutate(&writer_dir);
        handle.write_all(b"go\n").expect("release capture fifo");
    });
    let capsule = capture_dir.join("loaded.cap");
    let capture = loaded_helper("capture", &capture_dir, &source, format, Some(&capsule));
    writer.join().expect("capture fifo writer");
    (root, source, capture_dir, capture)
}

/// R1: an aux exemption belongs to the original observation's target and
/// ownership.  An originally missing arbitrary alias that later redirects to
/// the aux, and an existing external alias retargeted to the aux, must both
/// refuse capture before a capsule or PDF exists.  The disk change is complete
/// before capture; the FIFO only schedules it after the observation.
#[cfg(unix)]
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_aux_exemption_is_bound_to_original_observation_identity() {
    use std::os::unix::fs::symlink;

    let Some(format) = retained_loaded_format() else {
        return;
    };
    let prelude = "\\edef\\rawprobe{\\pdfmdfivesum file {alias.dat}}";

    for (name, external) in [
        ("loaded-aux-original-missing-alias", false),
        ("loaded-aux-original-external-alias", true),
    ] {
        let (root, _source, capture_dir, capture) = capture_with_post_observation_edit(
            name,
            prelude,
            &format,
            |dir| {
                let keep = b"UNRELATED-KEEP\n";
                fs::write(dir.join("keep.txt"), keep).expect("write keep file");
                if external {
                    fs::write(dir.join("probe.dat"), b"ORIGINAL-EXTERNAL\n")
                        .expect("write external probe");
                    symlink("probe.dat", dir.join("alias.dat")).expect("external alias");
                }
            },
            move |dir| {
                if dir.join("alias.dat").is_symlink() {
                    fs::remove_file(dir.join("alias.dat")).expect("remove original alias");
                }
                symlink("article.aux", dir.join("alias.dat")).expect("retarget alias to aux");
            },
        );
        let rejection = stderr(&capture);
        assert_eq!(capture.status.code(), Some(20), "{name}: {rejection}");
        assert!(
            rejection.contains("raw-file:"),
            "{name}: capture did not refuse for the intended raw-file reason: {rejection}"
        );
        assert!(
            !capture_dir.join("loaded.cap").exists(),
            "{name}: refusal wrote a capsule"
        );
        assert!(
            !capture_dir.join("article.pdf").exists(),
            "{name}: refusal wrote a PDF"
        );
        assert!(
            capture_dir.join("article.log").is_file() && capture_dir.join("article.aux").is_file(),
            "{name}: refusal removed the live log/aux prefix"
        );
        assert_eq!(
            read(&capture_dir.join("keep.txt")),
            b"UNRELATED-KEEP\n",
            "{name}: unrelated file changed"
        );
        let _ = root;
    }
}

/// A genuine early probe of the run-owned main auxiliary followed by normal
/// auxiliary growth remains within the narrow owned-output exemption: capture
/// and fresh resume are exact against an uninterrupted native run.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_aux_early_probe_growth_remains_native_exact() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let root = test_root("loaded-aux-early-probe");
    let source_text =
        loaded_source_with_prelude("\\edef\\rawprobe{\\pdffilesize{article.aux}}");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, &source_text).expect("write source");

    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy capture fixture");
    let capsule = capture_dir.join("loaded.cap");
    require_success(
        &loaded_helper("capture", &capture_dir, &source, &format, Some(&capsule)),
        "aux early-probe capture",
    );
    let captured_aux = read(&capture_dir.join("article.aux"));

    let baseline = make_job_dir(&root, "baseline");
    fs::copy(&source, baseline.join("article.tex")).expect("copy baseline fixture");
    require_success(
        &loaded_helper("run", &baseline, &source, &format, None),
        "aux early-probe native",
    );
    require_success(
        &loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule)),
        "aux early-probe fresh resume",
    );
    assert!(read(&capture_dir.join("article.aux")).starts_with(&captured_aux));
    assert_eq!(
        read(&capture_dir.join("article.log")),
        read(&baseline.join("article.log")),
        "aux early-probe resume log differs from native"
    );
    assert_eq!(
        read(&capture_dir.join("article.pdf")),
        read(&baseline.join("article.pdf")),
        "aux early-probe resume PDF differs from native"
    );
    assert_eq!(
        read(&capture_dir.join("article.aux")),
        read(&baseline.join("article.aux")),
        "aux early-probe resume aux differs from native"
    );
}

/// A genuinely missing standard aux probe is recognized from the job's own
/// logical aux name/parent at observation time, then remains exempt while the
/// run creates and grows that output.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_missing_own_aux_probe_growth_remains_native_exact() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let root = test_root("loaded-missing-aux-probe");
    let source_text = LATEX_LOADED_ARTICLE.replacen(
        "\\begin{document}",
        "\\edef\\rawprobe{\\pdffilesize{article.aux}}\n\\begin{document}",
        1,
    );
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, &source_text).expect("write source");

    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy capture fixture");
    let capsule = capture_dir.join("loaded.cap");
    require_success(
        &loaded_helper("capture", &capture_dir, &source, &format, Some(&capsule)),
        "missing aux probe capture",
    );
    let baseline = make_job_dir(&root, "baseline");
    fs::copy(&source, baseline.join("article.tex")).expect("copy baseline fixture");
    require_success(
        &loaded_helper("run", &baseline, &source, &format, None),
        "missing aux probe native",
    );
    require_success(
        &loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule)),
        "missing aux probe fresh resume",
    );
    assert_eq!(
        read(&capture_dir.join("article.log")),
        read(&baseline.join("article.log")),
        "missing aux probe resume log differs from native"
    );
    assert_eq!(
        read(&capture_dir.join("article.pdf")),
        read(&baseline.join("article.pdf")),
        "missing aux probe resume PDF differs from native"
    );
    assert_eq!(
        read(&capture_dir.join("article.aux")),
        read(&baseline.join("article.aux")),
        "missing aux probe resume aux differs from native"
    );
}

/// An originally owned aux alias must not transfer its exemption after the
/// alias is retargeted to a new external file.
#[cfg(unix)]
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_retargeted_owned_aux_alias_refuses_before_append() {
    use std::os::unix::fs::symlink;

    let Some(format) = retained_loaded_format() else {
        return;
    };
    let root = test_root("loaded-owned-aux-alias-retarget");
    let source_text =
        loaded_source_with_prelude("\\edef\\rawprobe{\\pdffilesize{alias.aux}}");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, &source_text).expect("write source");
    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy fixture");
    symlink("article.aux", capture_dir.join("alias.aux")).expect("owned aux alias");
    let capsule = capture_dir.join("loaded.cap");
    require_success(
        &loaded_helper("capture", &capture_dir, &source, &format, Some(&capsule)),
        "owned aux alias capture",
    );
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));
    let external = capture_dir.join("external.dat");
    fs::write(&external, b"EXTERNAL-UNRELATED\n").expect("external");
    fs::remove_file(capture_dir.join("alias.aux")).expect("remove alias");
    symlink("external.dat", capture_dir.join("alias.aux")).expect("retarget alias");
    let rejected = loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule));
    let text = stderr(&rejected);
    assert_eq!(rejected.status.code(), Some(40), "{text}");
    assert!(text.contains("RawFile"), "wrong refusal: {text}");
    assert!(!capture_dir.join("article.pdf").exists(), "unexpected PDF");
    assert_eq!(read(&capture_dir.join("article.log")), captured_log);
    assert_eq!(read(&capture_dir.join("article.aux")), captured_aux);
    assert_eq!(read(&external), b"EXTERNAL-UNRELATED\n");
}

fn capture_raw_receipt_case(
    name: &str,
    prelude: &str,
    format: &Path,
    prepare: impl FnOnce(&Path),
) -> (PathBuf, PathBuf, PathBuf) {
    let root = test_root(name);
    let source_text = loaded_source_with_prelude(prelude);
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, source_text).expect("write source");
    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy fixture");
    prepare(&capture_dir);
    let capsule = capture_dir.join("loaded.cap");
    require_success(
        &loaded_helper("capture", &capture_dir, &source, format, Some(&capsule)),
        name,
    );
    (source, capture_dir, capsule)
}

fn assert_raw_resume_refusal(
    name: &str,
    source: &Path,
    dir: &Path,
    capsule: &Path,
    format: &Path,
    captured_log: &[u8],
    captured_aux: &[u8],
    capsule_bytes: &[u8],
) {
    let rejected = loaded_helper("resume", dir, source, format, Some(capsule));
    let text = stderr(&rejected);
    assert_eq!(rejected.status.code(), Some(40), "{name}: {text}");
    assert!(
        text.contains("RawFile"),
        "{name}: wrong refusal reason: {text}"
    );
    assert!(!dir.join("article.pdf").exists(), "{name}: wrote a PDF");
    assert_eq!(
        read(&dir.join("article.log")),
        captured_log,
        "{name}: refusal appended to the log"
    );
    assert_eq!(
        read(&dir.join("article.aux")),
        captured_aux,
        "{name}: refusal appended to the aux"
    );
    assert_eq!(read(capsule), capsule_bytes, "{name}: capsule changed");
    assert_eq!(
        read(&dir.join("keep.txt")),
        b"UNRELATED-KEEP\n",
        "{name}: unrelated file changed"
    );
}

/// F2-R at the dependency level: utility-only observations are persisted and
/// revalidated by a fresh resume before any append.  The four utilities cover
/// bytes/digest, size, observed dump range and modification date; missing to
/// present is covered separately.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_utility_receipts_refuse_post_capture_changes_before_append() {
    use std::time::{Duration, SystemTime};

    let Some(format) = retained_loaded_format() else {
        return;
    };
    struct Case {
        name: &'static str,
        prelude: &'static str,
        prepare: fn(&Path),
        mutate: fn(&Path),
    }
    fn probe(dir: &Path) {
        fs::write(dir.join("probe.dat"), b"OLD-RAW-BYTES\n").expect("probe");
    }
    fn keep(dir: &Path) {
        fs::write(dir.join("keep.txt"), b"UNRELATED-KEEP\n").expect("keep");
    }
    let cases = [
        Case {
            name: "loaded-receipt-md5-change",
            prelude: "\\edef\\rawprobe{\\pdfmdfivesum file {probe.dat}}",
            prepare: |dir| {
                keep(dir);
                probe(dir);
            },
            mutate: |dir| fs::write(dir.join("probe.dat"), b"NEW-RAW-BYTES\n").unwrap(),
        },
        Case {
            name: "loaded-receipt-md5-remove",
            prelude: "\\edef\\rawprobe{\\pdfmdfivesum file {probe.dat}}",
            prepare: |dir| {
                keep(dir);
                probe(dir);
            },
            mutate: |dir| fs::remove_file(dir.join("probe.dat")).unwrap(),
        },
        Case {
            name: "loaded-receipt-missing-appears",
            prelude: "\\edef\\rawprobe{\\pdfmdfivesum file {missing-probe.dat}}",
            prepare: keep,
            mutate: |dir| fs::write(dir.join("missing-probe.dat"), b"LATE\n").unwrap(),
        },
        Case {
            name: "loaded-receipt-size-change",
            prelude: "\\edef\\rawprobe{\\pdffilesize{probe.dat}}",
            prepare: |dir| {
                keep(dir);
                probe(dir);
            },
            mutate: |dir| {
                let mut bytes = fs::read(dir.join("probe.dat")).unwrap();
                bytes.extend_from_slice(b"X");
                fs::write(dir.join("probe.dat"), bytes).unwrap();
            },
        },
        Case {
            name: "loaded-receipt-dump-range-change",
            prelude: "\\edef\\rawprobe{\\pdffiledump offset 0 length 3 {probe.dat}}",
            prepare: |dir| {
                keep(dir);
                probe(dir);
            },
            mutate: |dir| fs::write(dir.join("probe.dat"), b"NEW-RAW-BYTES\n").unwrap(),
        },
        Case {
            name: "loaded-receipt-path-retarget",
            prelude: "\\edef\\rawprobe{\\pdfmdfivesum file {probe.dat}}",
            prepare: |dir| {
                keep(dir);
                fs::write(dir.join("original.dat"), b"SAME-RAW-BYTES\n").expect("original");
                fs::write(dir.join("other.dat"), b"SAME-RAW-BYTES\n").expect("other");
                std::os::unix::fs::symlink("original.dat", dir.join("probe.dat"))
                    .expect("probe symlink");
            },
            mutate: |dir| {
                fs::remove_file(dir.join("probe.dat")).unwrap();
                std::os::unix::fs::symlink("other.dat", dir.join("probe.dat")).unwrap();
            },
        },
        Case {
            name: "loaded-receipt-moddate-change",
            prelude: "\\edef\\rawprobe{\\pdffilemoddate{probe.dat}}",
            prepare: |dir| {
                keep(dir);
                probe(dir);
            },
            mutate: |dir| {
                let path = dir.join("probe.dat");
                let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
                let modified = fs::metadata(&path).unwrap().modified().unwrap()
                    + Duration::from_secs(120);
                file.set_times(
                    std::fs::FileTimes::new()
                        .set_modified(SystemTime::from(modified)),
                )
                .unwrap();
            },
        },
    ];
    for case in cases {
        let (source, dir, capsule) =
            capture_raw_receipt_case(case.name, case.prelude, &format, case.prepare);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        let capsule_bytes = read(&capsule);
        (case.mutate)(&dir);
        assert_raw_resume_refusal(
            case.name,
            &source,
            &dir,
            &capsule,
            &format,
            &captured_log,
            &captured_aux,
            &capsule_bytes,
        );
    }
}

/// Unchanged external receipts remain a normal positive after a fresh restart,
/// and an untouched capsule whose stored receipt digest is mutated reaches the
/// raw-file guard rather than a log transaction mismatch.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_unchanged_receipt_resume_is_native_exact_and_mutation_hits_raw_guard() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let prelude = "\\edef\\rawprobe{\\pdfmdfivesum file {probe.dat}}";
    let (source, capture_dir, capsule) = capture_raw_receipt_case(
        "loaded-receipt-unchanged",
        prelude,
        &format,
        |dir| {
            fs::write(dir.join("probe.dat"), b"STABLE-RAW-BYTES\n").expect("probe");
            fs::write(dir.join("keep.txt"), b"UNRELATED-KEEP\n").expect("keep");
        },
    );
    let root = capture_dir.parent().unwrap().join("native");
    fs::create_dir_all(&root).expect("native dir");
    fs::copy(&source, root.join("article.tex")).expect("native source");
    fs::write(root.join("probe.dat"), b"STABLE-RAW-BYTES\n").expect("native probe");
    require_success(
        &loaded_helper("run", &root, &source, &format, None),
        "unchanged receipt native",
    );
    require_success(
        &loaded_helper("resume", &capture_dir, &source, &format, Some(&capsule)),
        "unchanged receipt fresh resume",
    );
    assert_eq!(
        read(&capture_dir.join("article.log")),
        read(&root.join("article.log")),
        "unchanged receipt log differs from native"
    );
    assert_eq!(
        read(&capture_dir.join("article.pdf")),
        read(&root.join("article.pdf")),
        "unchanged receipt PDF differs from native"
    );
    assert_eq!(
        read(&capture_dir.join("article.aux")),
        read(&root.join("article.aux")),
        "unchanged receipt aux differs from native"
    );

    // Fresh capture, then a correctly re-framed capsule mutation.  The stored
    // observation no longer matches the unchanged disk.
    let (source, dir, capsule) = capture_raw_receipt_case(
        "loaded-receipt-mutation",
        prelude,
        &format,
        |dir| {
            fs::write(dir.join("probe.dat"), b"STABLE-RAW-BYTES\n").expect("probe");
            fs::write(dir.join("keep.txt"), b"UNRELATED-KEEP\n").expect("keep");
        },
    );
    let captured_log = read(&dir.join("article.log"));
    let captured_aux = read(&dir.join("article.aux"));
    let mutated = dir.parent().unwrap().join("mutated.cap");
    rewrite_loaded_capsule(&capsule, &mutated, |capsule| {
        capsule.raw_files[0].result_sha256[0] ^= 0xff;
    });
    let mutated_bytes = read(&mutated);
    let rejected = loaded_helper("resume", &dir, &source, &format, Some(&mutated));
    let text = stderr(&rejected);
    assert_eq!(rejected.status.code(), Some(40), "{text}");
    assert!(
        text.contains("RawFile") && !text.contains("LogMismatch"),
        "re-framed receipt did not reach the raw-file guard: {text}"
    );
    assert_eq!(read(&dir.join("article.log")), captured_log);
    assert_eq!(read(&dir.join("article.aux")), captured_aux);
    assert!(!dir.join("article.pdf").exists());
    assert_eq!(read(&mutated), mutated_bytes);
}

/// The receipt ledger stays bounded.  A distinct-request overflow is sticky
/// and refuses at the same live boundary before any capsule/State work; a
/// successful format load is the only reset covered by the existing test.
#[test]
fn loaded_raw_observation_overflow_is_sticky_and_refuses() {
    let mut vm =
        Vm::new_loaded_checkpoint_tracking(BATCH_MODE, false).expect("fresh tracked VM");
    for index in 0..1024 {
        vm.note_raw_file_observation(crate::RawFileObservation::new(
            crate::RawFileUtility::FileSize,
            &format!("missing-{index}.dat"),
            crate::RawFileTarget::Missing,
            crate::RawFileRole::External,
            0,
            0,
            b"",
        ));
    }
    assert_eq!(vm.raw_file_observations.len(), 1024);
    assert!(!vm.raw_file_observation_overflow);
    vm.note_raw_file_observation(crate::RawFileObservation::new(
        crate::RawFileUtility::FileSize,
        "one-too-many.dat",
        crate::RawFileTarget::Missing,
        crate::RawFileRole::External,
        0,
        0,
        b"",
    ));
    assert!(vm.raw_file_observation_overflow);
    assert_eq!(vm.raw_file_observations.len(), 1024);
    // Duplicate suppression does not clear a sticky overflow.
    vm.note_raw_file_observation(crate::RawFileObservation::new(
        crate::RawFileUtility::FileSize,
        "missing-0.dat",
        crate::RawFileTarget::Missing,
        crate::RawFileRole::External,
        0,
        0,
        b"",
    ));
    assert!(vm.raw_file_observation_overflow);
    let failures = loaded::check_raw_file_observations(&vm);
    assert!(
        failures.iter().any(|failure| matches!(
            failure,
            BoundaryViolation::RawFile(detail) if detail.contains("more than 1024")
        )),
        "overflow did not refuse for the raw-file reason: {failures:?}"
    );
}

// ---------------------------------------------------------------------------
// V7 loaded-format main-file suffix-edit profile
// ---------------------------------------------------------------------------

const LOADED_EDIT_MARKER_BLOCK: &str = "\\catcode`\\|=13 \\let|=\\relax\n|\n";

fn loaded_edit_source_with(suffix: &str, prelude: &str) -> String {
    let prefix_block = format!(
        "{prelude}\\typeout{{PREFIX-MARKER-ONCE}}\n\\everyjob{{\\typeout{{REPLAYED-EVERYJOB}}}}\n{LOADED_EDIT_MARKER_BLOCK}"
    );
    let base = LATEX_LOADED_ARTICLE.replacen(LOADED_EDIT_MARKER_BLOCK, &prefix_block, 1);
    let marker = "\n|\n";
    let index = base.find(marker).expect("loaded edit marker") + marker.len();
    format!("{}{suffix}\n{}", &base[..index], &base[index..])
}

fn loaded_edit_source(suffix: &str) -> String {
    loaded_edit_source_with(suffix, "")
}

const LOADED_EDIT_SUFFIX_ORIGINAL: &str = concat!(
    "Second paragraph writes a label\\label{sec:first} and references \\ref{sec:first}.\n",
    "\\typeout{AFTER-CHECKPOINT: \\savedmacro/\\the\\savedcount/\\thepage}\n",
    "\\noindent ",
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    "\n",
);

const LOADED_EDIT_SUFFIX_EDITED: &str = concat!(
    "\\typeout{INSERTED-EDITED-LINE}\n",
    "Second paragraph with EDITED text writes a label\\label{sec:edited} and references \\ref{sec:edited}.\n",
    "\\typeout{AFTER-CHECKPOINT-EDITED: \\savedmacro/\\the\\savedcount/\\thepage}\n",
    "\\noindent ",
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    "\n",
);

fn loaded_edit_command(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Command {
    let exe = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(exe);
    command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .arg("--exact")
        .arg("checkpoint::tests::loaded_checkpoint_process_helper")
        .arg("--nocapture")
        .arg("--test-threads=1")
        .current_dir(dir)
        .env("LRS_LOADED_ROLE", role)
        .env("LRS_LOADED_SOURCE", source)
        .env("LRS_LOADED_FORMAT", format)
        .env("SOURCE_DATE_EPOCH", "1763000000")
        .env("FORCE_SOURCE_DATE", "1")
        .env_remove("LRS_MAX_PRINT_LINE")
        .env_remove("LRS_LOG_OPENOUT");
    if let Some(capsule) = capsule {
        command.env("LRS_LOADED_CAPSULE", capsule);
    }
    command
}

fn loaded_edit_helper(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Output {
    loaded_edit_command(role, dir, source, format, capsule)
        .output()
        .expect("spawn loaded-edit checkpoint helper")
}

fn loaded_edit_capture_case(
    name: &str,
    source_text: &str,
    format: &Path,
) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let root = test_root(name);
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, source_text).expect("write article source");
    let dir = make_job_dir(&root, "capture");
    let capsule = dir.join("loaded-edit.cap");
    let capture = loaded_edit_helper(
        "capture-edit-loaded",
        &dir,
        &source,
        format,
        Some(&capsule),
    );
    require_success(&capture, &format!("{name} capture"));
    (root, source, dir, capsule)
}

fn rewrite_loaded_edit_capsule(
    path: &Path,
    dest: &Path,
    mutate: impl FnOnce(&mut loaded_edit::LoadedEditCapsule),
) {
    let bytes = fs::read(path).expect("read loaded-edit capsule");
    let mut capsule = loaded_edit::decode_loaded_edit(&bytes).expect("decode loaded-edit capsule");
    mutate(&mut capsule);
    let encoded = loaded_edit::encode_loaded_edit(&capsule).expect("encode loaded-edit capsule");
    fs::write(dest, encoded).expect("write loaded-edit capsule");
}

fn bind_loaded_edit_format(
    capsule: &mut loaded_edit::LoadedEditCapsule,
    path: &Path,
    bytes: &[u8],
) {
    let canonical = fs::canonicalize(path).expect("canonical format path");
    capsule.format.path = canonical
        .to_str()
        .expect("utf-8 canonical format path")
        .to_string();
    capsule.format.len = bytes.len() as u64;
    capsule.format.sha256 = sha256(bytes);
}

fn warning_line_fragment(log: &[u8]) -> String {
    let text = String::from_utf8_lossy(log);
    let start = text
        .find("Overfull \\hbox")
        .or_else(|| text.find("Underfull \\hbox"))
        .expect("expected a box warning in the loaded-edit fixture");
    let rest = &text[start..];
    let line = rest.split('\n').next().unwrap_or(rest);
    line.split("in paragraph at lines ")
        .nth(1)
        .unwrap_or(line)
        .to_string()
}

fn assert_loaded_edit_failure(
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: &Path,
    needle: &str,
    captured_log: &[u8],
    captured_aux: &[u8],
) {
    assert_loaded_edit_role_failure(
        "resume-edit-loaded",
        dir,
        source,
        format,
        capsule,
        needle,
        captured_log,
        captured_aux,
    );
}

fn assert_loaded_edit_role_failure(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: &Path,
    needle: &str,
    captured_log: &[u8],
    captured_aux: &[u8],
) {
    let rejected = loaded_edit_helper(role, dir, source, format, Some(capsule));
    assert_eq!(
        rejected.status.code(),
        Some(40),
        "expected refusal `{needle}`, got stdout={} stderr={}",
        String::from_utf8_lossy(&rejected.stdout),
        stderr(&rejected)
    );
    assert!(
        stderr(&rejected).contains(needle),
        "expected refusal `{needle}`, got: {}",
        stderr(&rejected)
    );
    assert!(
        !dir.join("article.pdf").exists(),
        "refusal happened after PDF creation"
    );
    assert_eq!(read(&dir.join("article.log")), captured_log, "log changed");
    assert_eq!(read(&dir.join("article.aux")), captured_aux, "aux changed");
    eprintln!("REFUSAL-OK: {needle}");
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_edit_suffix_reuse_matches_clean_edited_rebuild() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-edit-green");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    let original_text = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
    let edited_text = loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED);
    let original_bytes = original_text.clone().into_bytes();
    let edited_bytes = edited_text.clone().into_bytes();
    fs::write(&source, &original_bytes).expect("write original source");
    let backup = root.join("original-source.tex");
    fs::write(&backup, &original_bytes).expect("write original backup evidence");

    let baseline_original_dir = make_job_dir(&root, "baseline-original");
    let baseline_original = loaded_edit_helper(
        "run",
        &baseline_original_dir,
        &source,
        &format,
        None,
    );
    require_success(&baseline_original, "uninterrupted original baseline");
    let baseline_original_log = read(&baseline_original_dir.join("article.log"));
    let baseline_original_pdf = read(&baseline_original_dir.join("article.pdf"));
    let baseline_original_aux = read(&baseline_original_dir.join("article.aux"));

    // Unchanged-source V6 capture must retain its complete-source contract
    // after the same on-disk suffix edit.
    let v6_dir = make_job_dir(&root, "v6-unchanged");
    let v6_capsule = v6_dir.join("loaded.cap");
    let v6_capture = loaded_helper("capture", &v6_dir, &source, &format, Some(&v6_capsule));
    require_success(&v6_capture, "V6 unchanged capture");
    let v6_log = read(&v6_dir.join("article.log"));

    let capture_dir = make_job_dir(&root, "capture");
    let capsule_path = capture_dir.join("loaded-edit.cap");
    let capture = loaded_edit_helper(
        "capture-edit-loaded",
        &capture_dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&capture, "loaded-edit V7 capture");
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));
    assert!(baseline_original_log.starts_with(&captured_log));
    assert!(baseline_original_aux.starts_with(&captured_aux));
    assert!(!capture_dir.join("article.pdf").exists(), "capture wrote a PDF");

    let capsule_bytes = read(&capsule_path);
    let capsule = loaded_edit::decode_loaded_edit(&capsule_bytes).expect("decode V7 capsule");
    assert_eq!(capsule.magic, loaded_edit::LOADED_EDIT_CAPSULE_MAGIC);
    assert_eq!(capsule.version, loaded_edit::LOADED_EDIT_CAPSULE_VERSION);
    assert_eq!(capsule.profile, loaded_edit::LOADED_EDIT_PROFILE_NAME);
    assert_eq!(capsule.profile_version, loaded_edit::LOADED_EDIT_PROFILE_VERSION);
    assert_eq!(capsule.engine, loaded_edit::LOADED_EDIT_ENGINE_IDENTITY);
    assert_eq!(capsule.source.sha256, sha256(&original_bytes));
    assert_eq!(capsule.source.len, original_bytes.len() as u64);
    assert_eq!(capsule.state.files[0].next, capsule.prefix.next_line as usize);
    assert_eq!(
        capsule.state.files[0].lines.len() as u64,
        capsule.prefix.line_count
    );
    assert!(capsule.prefix.next_line >= 1);
    assert!(capsule.prefix.next_line < capsule.prefix.line_count);
    assert_eq!(
        capsule.prefix.sha256,
        sha256(&original_bytes[..capsule.prefix.len as usize])
    );
    assert_eq!(
        capsule.prefix.end_line_char,
        capsule.state.eqtb.int_par(crate::END_LINE_CHAR_CODE)
    );
    assert!(capsule.host.translate_display.is_none());
    assert_eq!(
        capsule.host.xord,
        (0..=255u8).collect::<Vec<u8>>(),
        "V7 profile requires identity xord"
    );
    eprintln!(
        "loaded-edit V7 capsule: prefix={} B next_line={} lines={} source={} B",
        capsule.prefix.len,
        capsule.prefix.next_line,
        capsule.prefix.line_count,
        capsule.source.len
    );

    // Actual on-disk suffix edit after capture.  Only bytes after the current
    // buffered line change: text replacement, label change and an inserted
    // line (line-number shift).
    fs::write(&source, &edited_bytes).expect("edit source suffix");
    let baseline_edited_dir = make_job_dir(&root, "baseline-edited");
    let baseline_edited = loaded_edit_helper(
        "run",
        &baseline_edited_dir,
        &source,
        &format,
        None,
    );
    require_success(&baseline_edited, "clean rebuild of edited source");
    let baseline_edited_log = read(&baseline_edited_dir.join("article.log"));
    let baseline_edited_pdf = read(&baseline_edited_dir.join("article.pdf"));
    let baseline_edited_aux = read(&baseline_edited_dir.join("article.aux"));
    assert_ne!(baseline_original_log, baseline_edited_log);
    assert_ne!(baseline_original_pdf, baseline_edited_pdf);
    assert_ne!(baseline_original_aux, baseline_edited_aux);

    // Resume needs only the capsule and the current edited source: the
    // original bytes are removed from disk while the fresh process runs.
    fs::remove_file(&backup).expect("remove original backup before resume");
    assert!(!backup.exists());
    let resume = loaded_edit_helper(
        "resume-edit-loaded",
        &capture_dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&resume, "fresh tracked loaded-edit resume");
    fs::write(&backup, &original_bytes).expect("restore original backup evidence");
    assert!(String::from_utf8_lossy(&resume.stdout).contains("RESUME-LOADED-EDIT-OK"));
    let resumed_log = read(&capture_dir.join("article.log"));
    let resumed_pdf = read(&capture_dir.join("article.pdf"));
    let resumed_aux = read(&capture_dir.join("article.aux"));
    assert_eq!(
        resumed_log,
        baseline_edited_log,
        "resumed log differs from clean edited rebuild: {}",
        diff(&resumed_log, &baseline_edited_log)
    );
    assert_eq!(
        resumed_pdf,
        baseline_edited_pdf,
        "resumed PDF differs from clean edited rebuild: {}",
        diff(&resumed_pdf, &baseline_edited_pdf)
    );
    assert_eq!(
        resumed_aux,
        baseline_edited_aux,
        "resumed aux differs from clean edited rebuild: {}",
        diff(&resumed_aux, &baseline_edited_aux)
    );
    assert_ne!(baseline_original_log, resumed_log);
    assert_ne!(baseline_original_pdf, resumed_pdf);
    assert_ne!(baseline_original_aux, resumed_aux);
    assert!(
        resumed_aux.starts_with(&captured_aux),
        "captured auxiliary prefix was not preserved"
    );
    assert_eq!(
        &resumed_aux[captured_aux.len()..],
        &baseline_edited_aux[captured_aux.len()..],
        "auxiliary suffix bytes differ from clean edited rebuild"
    );
    for line in baseline_edited_aux.split_inclusive(|&byte| byte == b'\n') {
        assert!(
            resumed_aux
                .windows(line.len())
                .any(|window| window == line),
            "auxiliary line missing from resumed output: {:?}",
            String::from_utf8_lossy(line)
        );
    }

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
    assert_eq!(
        count_bytes(&resumed_log, b"This is lrs-vm"),
        1,
        "startup banner was replayed"
    );
    assert_eq!(
        count_bytes(&resumed_log, b"entering extended mode"),
        1,
        "startup sequence was replayed"
    );
    assert!(
        log_text.contains("AFTER-CHECKPOINT-EDITED: SAVED-MACRO/42/1"),
        "saved macro/register/page continuation missing: {log_text}"
    );
    let original_warning = warning_line_fragment(&baseline_original_log);
    let edited_warning = warning_line_fragment(&baseline_edited_log);
    assert_ne!(
        original_warning, edited_warning,
        "inserted line did not shift the warning line numbers"
    );
    assert_eq!(
        warning_line_fragment(&resumed_log),
        edited_warning,
        "resumed warning line numbers differ from the clean edited rebuild"
    );

    // Unchanged V6 profile: the same suffix edit must still be refused by the
    // complete-source contract, with captured files preserved.
    let v6_rejected = loaded_helper("resume", &v6_dir, &source, &format, Some(&v6_capsule));
    assert_eq!(v6_rejected.status.code(), Some(40));
    assert!(
        stderr(&v6_rejected).contains("SourceMismatch"),
        "V6 edited-source rejection: {}",
        stderr(&v6_rejected)
    );
    assert!(!v6_dir.join("article.pdf").exists());
    assert_eq!(read(&v6_dir.join("article.log")), v6_log);

    // Frames are family-exclusive in both directions.
    assert!(loaded::decode_loaded(&capsule_bytes).is_err());
    let v6_bytes = read(&v6_capsule);
    assert!(loaded_edit::decode_loaded_edit(&v6_bytes).is_err());

    let mut results = String::new();
    results.push_str("loaded-format LaTeX suffix-edit fresh-process checkpoint\n");
    results.push_str("independent_processes=true\n");
    results.push_str("same_vm_reuse=false\n");
    results.push_str("original_source_backup_absent_during_resume=true\n");
    results.push_str(&format!(
        "format={} bytes={} sha256={}\n",
        format.display(),
        read(&format).len(),
        hex(&sha256(&read(&format)))
    ));
    results.push_str(&format!(
        "capsule={} bytes={} sha256={}\n",
        capsule_path.display(),
        capsule_bytes.len(),
        hex(&sha256(&capsule_bytes))
    ));
    results.push_str(&format!(
        "prefix_bytes={} next_line={} line_count={} prefix_sha256={}\n",
        capsule.prefix.len,
        capsule.prefix.next_line,
        capsule.prefix.line_count,
        hex(&capsule.prefix.sha256)
    ));
    results.push_str(&format!(
        "original_source bytes={} sha256={}\n",
        original_bytes.len(),
        hex(&sha256(&original_bytes))
    ));
    results.push_str(&format!(
        "edited_source bytes={} sha256={}\n",
        edited_bytes.len(),
        hex(&sha256(&edited_bytes))
    ));
    results.push_str(&format!(
        "boundary={}\n",
        capsule.boundary
    ));
    for (label, bytes) in [
        ("captured_log", &captured_log),
        ("captured_aux_prefix", &captured_aux),
        ("original_log", &baseline_original_log),
        ("original_pdf", &baseline_original_pdf),
        ("original_aux", &baseline_original_aux),
        ("edited_log", &baseline_edited_log),
        ("edited_pdf", &baseline_edited_pdf),
        ("edited_aux", &baseline_edited_aux),
        ("resumed_log", &resumed_log),
        ("resumed_pdf", &resumed_pdf),
        ("resumed_aux", &resumed_aux),
    ] {
        results.push_str(&format!(
            "{label} bytes={} sha256={}\n",
            bytes.len(),
            hex(&sha256(bytes))
        ));
    }
    results.push_str(&format!(
        "warning_lines original={original_warning} edited={edited_warning}\n"
    ));
    results.push_str(&format!("evidence_root={}\n", root.display()));
    fs::write(root.join("RESULTS.txt"), &results).expect("write RESULTS.txt");
    println!("{results}");
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_edit_fresh_format_resume_matches_full_load_control() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-edit-fresh-format");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    let original_bytes = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL).into_bytes();
    let edited_bytes = loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED).into_bytes();
    fs::write(&source, &original_bytes).expect("write original source");

    let original_dir = make_job_dir(&root, "baseline-original");
    let original = loaded_edit_helper("run", &original_dir, &source, &format, None);
    require_success(&original, "original baseline");
    let original_log = read(&original_dir.join("article.log"));
    let original_pdf = read(&original_dir.join("article.pdf"));
    let original_aux = read(&original_dir.join("article.aux"));

    let mut captures = Vec::new();
    for (label, role) in [
        ("full", "resume-edit-loaded"),
        ("fresh", "resume-edit-loaded-fresh"),
        ("fresh-retry", "resume-edit-loaded-fresh-retry"),
    ] {
        let dir = make_job_dir(&root, &format!("capture-{label}"));
        let capsule = dir.join("loaded-edit.cap");
        let capture = loaded_edit_helper(
            "capture-edit-loaded",
            &dir,
            &source,
            &format,
            Some(&capsule),
        );
        require_success(&capture, &format!("{label} capture"));
        assert!(!dir.join("article.pdf").exists(), "capture wrote a PDF");
        captures.push((label, role, dir, capsule));
    }

    fs::write(&source, &edited_bytes).expect("edit source suffix");
    let edited_dir = make_job_dir(&root, "baseline-edited");
    let clean = loaded_edit_helper("run", &edited_dir, &source, &format, None);
    require_success(&clean, "clean edited rebuild");
    let clean_log = read(&edited_dir.join("article.log"));
    let clean_pdf = read(&edited_dir.join("article.pdf"));
    let clean_aux = read(&edited_dir.join("article.aux"));
    assert_ne!(clean_log, original_log);
    assert_ne!(clean_pdf, original_pdf);
    assert_ne!(clean_aux, original_aux);

    let mut outputs = Vec::new();
    for (label, role, dir, capsule) in &captures {
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        assert!(clean_log.starts_with(&captured_log));
        assert!(clean_aux.starts_with(&captured_aux));
        let resumed = loaded_edit_helper(role, dir, &source, &format, Some(capsule));
        require_success(&resumed, &format!("{label} resume"));
        let log = read(&dir.join("article.log"));
        let pdf = read(&dir.join("article.pdf"));
        let aux = read(&dir.join("article.aux"));
        assert_eq!(
            log,
            clean_log,
            "{label} resumed log differs from clean edited rebuild: {}",
            diff(&log, &clean_log)
        );
        assert_eq!(
            pdf,
            clean_pdf,
            "{label} resumed PDF differs from clean edited rebuild: {}",
            diff(&pdf, &clean_pdf)
        );
        assert_eq!(
            aux,
            clean_aux,
            "{label} resumed aux differs from clean edited rebuild: {}",
            diff(&aux, &clean_aux)
        );
        assert_ne!(log, original_log);
        assert_ne!(pdf, original_pdf);
        assert_ne!(aux, original_aux);
        assert!(aux.starts_with(&captured_aux), "captured aux prefix lost");
        assert_eq!(count_bytes(&log, b"PREFIX-MARKER-ONCE"), 1);
        assert_eq!(count_bytes(&log, b"REPLAYED-EVERYJOB"), 0);
        assert!(String::from_utf8_lossy(&log)
            .contains("AFTER-CHECKPOINT-EDITED: SAVED-MACRO/42/1"));
        assert_eq!(
            warning_line_fragment(&log),
            warning_line_fragment(&clean_log),
            "{label} warning line numbers differ from clean edited rebuild"
        );
        match *label {
            "fresh" | "fresh-retry" => assert!(String::from_utf8_lossy(&resumed.stdout)
                .contains("RESUME-LOADED-EDIT-FRESH-OK")),
            _ => assert!(String::from_utf8_lossy(&resumed.stdout)
                .contains("RESUME-LOADED-EDIT-OK")),
        };
        outputs.push((
            (*label).to_string(),
            log,
            pdf,
            aux,
            captured_log,
            captured_aux,
        ));
        eprintln!("FRESH-FORMAT-{label}-OK");
    }
    // The two independent routes must be byte-identical, not merely each
    // equal to the same clean rebuild.
    assert_eq!(outputs[0].1, outputs[1].1);
    assert_eq!(outputs[0].2, outputs[1].2);
    assert_eq!(outputs[0].3, outputs[1].3);

    let mut results = String::new();
    results.push_str("V7 fresh-format resume vs full-load control\n");
    results.push_str("independent_processes=true\n");
    results.push_str(&format!(
        "format={} bytes={} sha256={}\n",
        format.display(),
        read(&format).len(),
        hex(&sha256(&read(&format)))
    ));
    for (label, log, pdf, aux, captured_log, captured_aux) in &outputs {
        results.push_str(&format!(
            "{label} captured_log={} captured_aux={} log={} pdf={} aux={}\n",
            hex(&sha256(captured_log)),
            hex(&sha256(captured_aux)),
            hex(&sha256(log)),
            hex(&sha256(pdf)),
            hex(&sha256(aux))
        ));
    }
    results.push_str(&format!(
        "clean log={} pdf={} aux={}\n",
        hex(&sha256(&clean_log)),
        hex(&sha256(&clean_pdf)),
        hex(&sha256(&clean_aux))
    ));
    results.push_str(&format!("evidence_root={}\n", root.display()));
    fs::write(root.join("FRESH-FORMAT-RESULTS.txt"), &results)
        .expect("write fresh-format results");
    println!("{results}");
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_edit_fresh_format_negative_controls() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
    let edited = loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED);
    let fresh = "resume-edit-loaded-fresh";

    // A. Consumed prefix changed.
    {
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("fresh-neg-prefix", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        let changed = original.replacen("First paragraph", "First  paragraph", 1)
            .replace(LOADED_EDIT_SUFFIX_ORIGINAL, LOADED_EDIT_SUFFIX_EDITED);
        fs::write(&source, changed).expect("edit consumed prefix");
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format,
            &capsule,
            "raw consumed/buffered",
            &captured_log,
            &captured_aux,
        );
    }

    // B. Non-main FileData/history changed through a local package.
    {
        let root = test_root("fresh-neg-package");
        let source = root.join("src").join("article.tex");
        fs::create_dir_all(source.parent().unwrap()).expect("source dir");
        let text = original.replacen(
            "\\begin{document}",
            "\\usepackage{freshnegpkg}\n\\begin{document}",
            1,
        );
        fs::write(&source, &text).expect("write package fixture");
        let dir = make_job_dir(&root, "capture");
        fs::write(
            dir.join("freshnegpkg.sty"),
            "\\newcommand{\\pkgmarker}{FRESH-ORIGINAL}\n",
        )
        .expect("write local package");
        let capsule = dir.join("loaded-edit.cap");
        require_success(
            &loaded_edit_helper("capture-edit-loaded", &dir, &source, &format, Some(&capsule)),
            "package negative capture",
        );
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        let edited = edited.replacen(
            "\\begin{document}",
            "\\usepackage{freshnegpkg}\n\\begin{document}",
            1,
        );
        fs::write(&source, edited).expect("edit suffix");
        fs::write(
            dir.join("freshnegpkg.sty"),
            "\\newcommand{\\pkgmarker}{FRESH-CHANGED}\n",
        )
        .expect("change local package");
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format,
            &capsule,
            "DependencyMismatch",
            &captured_log,
            &captured_aux,
        );
    }

    // C. Persisted raw-file receipt changed by the edited source size.
    {
        let root = test_root("fresh-neg-raw-main");
        let source = root.join("src").join("article.tex");
        fs::create_dir_all(source.parent().unwrap()).expect("source dir");
        let prelude = format!("\\edef\\observedsize{{\\pdffilesize{{{}}}}}", source.display());
        let original = loaded_edit_source_with(LOADED_EDIT_SUFFIX_ORIGINAL, &prelude);
        fs::write(&source, &original).expect("write raw-observation source");
        let dir = make_job_dir(&root, "capture");
        let capsule = dir.join("loaded-edit.cap");
        require_success(
            &loaded_edit_helper("capture-edit-loaded", &dir, &source, &format, Some(&capsule)),
            "raw main observation capture",
        );
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(
            &source,
            loaded_edit_source_with(LOADED_EDIT_SUFFIX_EDITED, &prelude),
        )
        .expect("edit suffix changes size");
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format,
            &capsule,
            "RawFile",
            &captured_log,
            &captured_aux,
        );
    }

    // D. Auxiliary prefix and log prefix changes.
    {
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("fresh-neg-aux", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        fs::write(&source, &edited).expect("edit suffix");
        fs::write(dir.join("article.aux"), b"\\relax FRESH-ALTERED\n").expect("alter aux");
        let altered_aux = read(&dir.join("article.aux"));
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format,
            &capsule,
            "AuxMismatch",
            &captured_log,
            &altered_aux,
        );
    }
    {
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("fresh-neg-log", &original, &format);
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, &edited).expect("edit suffix");
        let mut altered_log = read(&dir.join("article.log"));
        altered_log.extend_from_slice(b"FRESH-ALTERED-LOG\n");
        fs::write(dir.join("article.log"), &altered_log).expect("alter log");
        let rejected = loaded_edit_helper(fresh, &dir, &source, &format, Some(&capsule));
        assert_eq!(rejected.status.code(), Some(40));
        assert!(stderr(&rejected).contains("LogMismatch"), "{}", stderr(&rejected));
        assert!(!dir.join("article.pdf").exists());
        assert_eq!(read(&dir.join("article.log")), altered_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        eprintln!("REFUSAL-OK: fresh LogMismatch");
    }

    // E. Environment and source-path identity.
    {
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("fresh-neg-env", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, &edited).expect("edit suffix");
        let rejected = loaded_edit_command(fresh, &dir, &source, &format, Some(&capsule))
            .env("SOURCE_DATE_EPOCH", "1763000001")
            .output()
            .expect("spawn env mismatch");
        assert_eq!(rejected.status.code(), Some(40));
        assert!(
            stderr(&rejected).contains("EnvironmentMismatch"),
            "{}",
            stderr(&rejected)
        );
        assert!(!dir.join("article.pdf").exists());
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        eprintln!("REFUSAL-OK: fresh EnvironmentMismatch");
    }
    {
        let (_, _, dir, capsule) = loaded_edit_capture_case(
            "fresh-neg-source-path",
            &original,
            &format,
        );
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        let other = dir.parent().unwrap().join("src").join("other.tex");
        fs::write(&other, &edited).expect("other source");
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &other,
            &format,
            &capsule,
            "does not match captured",
            &captured_log,
            &captured_aux,
        );
    }

    // F. Exact format bytes/path/length and identity.
    let format_root = test_root("fresh-neg-format");
    fs::create_dir_all(&format_root).expect("format root");
    let format_copy = format_root.join("copied.lfmt");
    let original_format_bytes = read(&format);
    fs::write(&format_copy, &original_format_bytes).expect("copy format");
    let (_, source, dir, capsule) =
        loaded_edit_capture_case("fresh-neg-format-capture", &original, &format_copy);
    let captured_log = read(&dir.join("article.log"));
    let captured_aux = read(&dir.join("article.aux"));
    fs::write(&source, &edited).expect("edit suffix");
    {
        let mut changed = original_format_bytes.clone();
        let middle = changed.len() / 2;
        changed[middle] ^= 0x01;
        fs::write(&format_copy, &changed).expect("change format bytes");
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format_copy,
            &capsule,
            "FormatMismatch",
            &captured_log,
            &captured_aux,
        );
    }
    {
        fs::remove_file(&format_copy).expect("remove copied format");
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format_copy,
            &capsule,
            "FormatMismatch",
            &captured_log,
            &captured_aux,
        );
        fs::write(&format_copy, &original_format_bytes).expect("restore copied format");
    }
    {
        let bad = dir.join("bad-format-sha.cap");
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            capsule.format.sha256[0] ^= 0x01;
        });
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format_copy,
            &bad,
            "FormatMismatch",
            &captured_log,
            &captured_aux,
        );
    }
    {
        let bad = dir.join("bad-format-path.cap");
        let retarget = format_root.join("retarget.lfmt");
        let _ = fs::remove_file(&retarget);
        std::os::unix::fs::symlink(&format_copy, &retarget).expect("retarget symlink");
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            capsule.format.path = retarget.display().to_string();
        });
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format_copy,
            &bad,
            "FormatMismatch",
            &captured_log,
            &captured_aux,
        );
    }
    for (label, mutate) in [
        (
            "magic",
            (|bytes: &mut Vec<u8>| bytes[0] ^= 0x01) as fn(&mut Vec<u8>),
        ),
        ("version", (|bytes: &mut Vec<u8>| bytes[8] = 34) as fn(&mut Vec<u8>)),
        (
            "footer",
            (|bytes: &mut Vec<u8>| {
                let index = bytes.len() - 40;
                bytes[index] ^= 0x01;
            }) as fn(&mut Vec<u8>),
        ),
    ] {
        let path = format_root.join(format!("frame-{label}.lfmt"));
        let mut bytes = original_format_bytes.clone();
        mutate(&mut bytes);
        fs::write(&path, &bytes).expect("write framing format");
        let bad = dir.join(format!("bad-{label}.cap"));
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            bind_loaded_edit_format(capsule, &path, &bytes);
        });
        let needle = match label {
            "magic" => "is not an lrs-vm format",
            "version" => "has format version 34",
            _ => "missing canonical trailing schema-33 printable table",
        };
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &path,
            &bad,
            needle,
            &captured_log,
            &captured_aux,
        );
    }

    // G. Capsule State association and persistent font tables.
    {
        let bad = dir.join("bad-state-ident.cap");
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            capsule.state.format_ident = " (preloaded format=forged 2026.1.1)".to_string();
        });
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format_copy,
            &bad,
            "capsule state and format identity disagree",
            &captured_log,
            &captured_aux,
        );
    }
    {
        let bad = dir.join("bad-interaction.cap");
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            capsule.format.interaction ^= 1;
        });
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format_copy,
            &bad,
            "interaction",
            &captured_log,
            &captured_aux,
        );
    }
    {
        let bad = dir.join("bad-font-tables.cap");
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            capsule.state.fonts[0].param_count = 6;
        });
        assert_loaded_edit_role_failure(
            fresh,
            &dir,
            &source,
            &format_copy,
            &bad,
            "persistent font tables",
            &captured_log,
            &captured_aux,
        );
    }

    // H. Disabled tracking, same-VM reuse, append-handle failure.
    {
        let (_, _source, dir, capsule) =
            loaded_edit_capture_case("fresh-neg-ordinary", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        let sentinel = b"FRESH-ORDINARY-SENTINEL-PDF";
        fs::write(dir.join("article.pdf"), sentinel).expect("sentinel PDF");
        let missing_source = dir.join("does-not-exist.tex");
        let rejected =
            loaded_edit_helper("resume-edit-loaded-fresh-ordinary", &dir, &missing_source, &format, Some(&capsule));
        assert_eq!(rejected.status.code(), Some(43), "{}", stderr(&rejected));
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        assert_eq!(read(&dir.join("article.pdf")), sentinel);
        eprintln!("REFUSAL-OK: fresh TrackingDisabled");
    }
    {
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("fresh-neg-reuse", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, &edited).expect("edit suffix");
        let rejected =
            loaded_edit_helper("resume-edit-loaded-fresh-reuse", &dir, &source, &format, Some(&capsule));
        assert_eq!(rejected.status.code(), Some(46), "{}", stderr(&rejected));
        assert!(stderr(&rejected).contains("SAME-VM-REUSE-REFUSED"));
        assert!(!dir.join("article.pdf").exists());
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        eprintln!("REFUSAL-OK: fresh same-VM reuse");
    }
    {
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("fresh-neg-auxfail", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, &edited).expect("edit suffix");
        let rejected =
            loaded_edit_helper("resume-edit-loaded-fresh-auxfail", &dir, &source, &format, Some(&capsule));
        assert_eq!(rejected.status.code(), Some(47), "{}", stderr(&rejected));
        assert!(stderr(&rejected).contains("FRESH-AUX-FAILURE-OK"));
        assert!(!dir.join("article.pdf").exists());
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        eprintln!("REFUSAL-OK: fresh append-handle failure");
    }

    // I. Late lookup rollback in the new route.
    {
        let late_suffix = concat!(
            "\\makeatletter\n",
            "\\immediate\\write\\@mainaux{FRESH-ATTEMPT-AUX-LINE}\n",
            "\\makeatother\n",
            "\\immediate\\openout2=\\jobname.extra\n",
            "\\immediate\\write2{FRESH-OWNED-OUTPUT}\n",
            "\\immediate\\closeout2\n",
            "\\openin1=fresh-late-unknown.tex \\closein1\n",
        );
        let (root, source, dir, capsule) =
            loaded_edit_capture_case("fresh-neg-late", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, loaded_edit_source(late_suffix)).expect("late lookup edit");
        fs::write(dir.join("keep.txt"), b"FRESH-KEEP\n").expect("keep file");
        let rejected = loaded_edit_helper(fresh, &dir, &source, &format, Some(&capsule));
        assert_eq!(rejected.status.code(), Some(40), "{}", stderr(&rejected));
        let text = stderr(&rejected);
        assert!(
            text.contains("unrecorded continuation lookup") && text.contains("fresh-late-unknown.tex"),
            "{text}"
        );
        assert!(!dir.join("article.pdf").exists());
        assert!(!dir.join("article.extra").exists());
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        assert_eq!(read(&dir.join("keep.txt")), b"FRESH-KEEP\n");
        let _ = root;
        eprintln!("REFUSAL-OK: fresh late lookup rollback");
    }
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_edit_crosscases_crlf_trailing_spaces_and_no_final_newline() {
    fn run_case(
        format: &Path,
        name: &str,
        original_text: &str,
        edited_text: &str,
    ) {
        let root = test_root(name);
        let source = root.join("src").join("article.tex");
        fs::create_dir_all(source.parent().unwrap()).expect("source dir");
        fs::write(&source, original_text).expect("write crosscase original");
        let original_bytes = original_text.as_bytes().to_vec();

        let baseline_original_dir = make_job_dir(&root, "baseline-original");
        require_success(
            &loaded_edit_helper("run", &baseline_original_dir, &source, format, None),
            &format!("{name} original baseline"),
        );
        let original_log = read(&baseline_original_dir.join("article.log"));
        let original_pdf = read(&baseline_original_dir.join("article.pdf"));
        let original_aux = read(&baseline_original_dir.join("article.aux"));

        let (_, _, capture_dir, capsule_path) =
            loaded_edit_capture_case(name, original_text, format);
        let captured_log = read(&capture_dir.join("article.log"));
        let captured_aux = read(&capture_dir.join("article.aux"));
        assert!(original_log.starts_with(&captured_log));
        let capsule =
            loaded_edit::decode_loaded_edit(&read(&capsule_path)).expect("decode crosscase capsule");
        assert_eq!(
            capsule.prefix.sha256,
            sha256(&original_bytes[..capsule.prefix.len as usize]),
            "{name}: prefix digest"
        );

        fs::write(&source, edited_text).expect("crosscase edit");
        let baseline_edited_dir = make_job_dir(&root, "baseline-edited");
        require_success(
            &loaded_edit_helper("run", &baseline_edited_dir, &source, format, None),
            &format!("{name} edited baseline"),
        );
        let edited_log = read(&baseline_edited_dir.join("article.log"));
        let edited_pdf = read(&baseline_edited_dir.join("article.pdf"));
        let edited_aux = read(&baseline_edited_dir.join("article.aux"));
        assert_ne!(original_log, edited_log, "{name}: edit did not change log");
        assert_ne!(original_pdf, edited_pdf, "{name}: edit did not change PDF");
        assert_ne!(original_aux, edited_aux, "{name}: edit did not change aux");

        let resume = loaded_edit_helper(
            "resume-edit-loaded",
            &capture_dir,
            &source,
            format,
            Some(&capsule_path),
        );
        require_success(&resume, &format!("{name} resume"));
        let resumed_log = read(&capture_dir.join("article.log"));
        let resumed_pdf = read(&capture_dir.join("article.pdf"));
        let resumed_aux = read(&capture_dir.join("article.aux"));
        assert_eq!(edited_log, resumed_log, "{name}: log differs");
        assert_eq!(edited_pdf, resumed_pdf, "{name}: PDF differs");
        assert_eq!(edited_aux, resumed_aux, "{name}: aux differs");
        assert!(
            resumed_aux.starts_with(&captured_aux),
            "{name}: captured aux prefix not preserved"
        );
        assert!(
            String::from_utf8_lossy(&resumed_log).contains("AFTER-CHECKPOINT"),
            "{name}: edited continuation missing"
        );
        println!(
            "{name}: prefix={} B next_line={} original={} B edited={} B",
            capsule.prefix.len,
            capsule.prefix.next_line,
            original_bytes.len(),
            edited_text.len()
        );
    }

    let Some(format) = retained_loaded_format() else {
        return;
    };

    let crlf_original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL).replace('\n', "\r\n");
    let crlf_edited = loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED).replace('\n', "\r\n");
    run_case(&format, "loaded-edit-cross-crlf", &crlf_original, &crlf_edited);

    let spaced_original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL)
        .replacen("\\savedcount=42\n", "\\savedcount=42   \n", 1)
        .replacen(
            "Second paragraph writes a label",
            "Second paragraph writes a label   ",
            1,
        );
    let spaced_edited = loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)
        .replacen("\\savedcount=42\n", "\\savedcount=42   \n", 1)
        .replacen(
            "Second paragraph with EDITED text writes a label",
            "Second paragraph with EDITED text writes a label   ",
            1,
        );
    run_case(
        &format,
        "loaded-edit-cross-trailing-spaces",
        &spaced_original,
        &spaced_edited,
    );

    let no_final_original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
    let no_final_edited = loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED);
    run_case(
        &format,
        "loaded-edit-cross-no-final-newline",
        no_final_original.trim_end_matches('\n'),
        no_final_edited.trim_end_matches('\n'),
    );

    // Reverse direction: the captured suffix is the edited one and the
    // on-disk edit restores the original.  This is a net suffix deletion.
    run_case(
        &format,
        "loaded-edit-cross-reverse-delete",
        &loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED),
        &loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL),
    );
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_edit_negatives_are_fail_closed_before_append() {
    let Some(format) = retained_loaded_format() else {
        return;
    };

    // A. Consumed/buffered raw-prefix bytes changed.  Fresh capture per case.
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-prefix", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        let mut changed = original.clone();
        changed = changed.replacen("First paragraph", "First  paragraph", 1);
        changed = changed.replace(LOADED_EDIT_SUFFIX_ORIGINAL, LOADED_EDIT_SUFFIX_EDITED);
        fs::write(&source, changed).expect("edit consumed prefix");
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &capsule,
            "raw consumed/buffered main source prefix changed",
            &captured_log,
            &captured_aux,
        );
    }
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-buffer", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        let changed = original.replacen("\n|\n", "\n| \n", 1);
        fs::write(&source, changed).expect("edit buffered marker line");
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &capsule,
            "raw consumed/buffered main source prefix changed",
            &captured_log,
            &captured_aux,
        );
    }

    // B. Prefix/cursor/state association mutated in the capsule.
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-cursor", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)).expect("edit suffix");
        let bad = dir.join("bad-cursor.cap");
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            capsule.prefix.next_line += 1;
        });
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &bad,
            "prefix cursor does not match",
            &captured_log,
            &captured_aux,
        );
    }
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-prefix-state", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)).expect("edit suffix");
        let bad = dir.join("bad-prefix.cap");
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            capsule.prefix.sha256[0] ^= 0x01;
        });
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &bad,
            "raw consumed/buffered main source prefix changed",
            &captured_log,
            &captured_aux,
        );
    }

    // C. Changed non-main package FileData record.
    {
        let root = test_root("loaded-edit-neg-package");
        let source = root.join("src").join("article.tex");
        fs::create_dir_all(source.parent().unwrap()).expect("source dir");
        let text = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL).replacen(
            "\\begin{document}",
            "\\usepackage{loadededitpkg}\n\\begin{document}",
            1,
        );
        fs::write(&source, &text).expect("write package fixture");
        let dir = make_job_dir(&root, "capture");
        fs::write(
            dir.join("loadededitpkg.sty"),
            "\\newcommand{\\pkgmarker}{PKG-ORIGINAL}\n",
        )
        .expect("write local package");
        let capsule = dir.join("loaded-edit.cap");
        require_success(
            &loaded_edit_helper(
                "capture-edit-loaded",
                &dir,
                &source,
                &format,
                Some(&capsule),
            ),
            "package negative capture",
        );
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        let edited = loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED).replacen(
            "\\begin{document}",
            "\\usepackage{loadededitpkg}\n\\begin{document}",
            1,
        );
        fs::write(&source, edited).expect("edit suffix");
        fs::write(
            dir.join("loadededitpkg.sty"),
            "\\newcommand{\\pkgmarker}{PKG-CHANGED}\n",
        )
        .expect("change local package");
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &capsule,
            "DependencyMismatch",
            &captured_log,
            &captured_aux,
        );
    }

    // D. Source path / environment / log / aux identity changes.
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (root, _, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-source-path", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        let other = root.join("src").join("other.tex");
        fs::write(&other, loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)).expect("other source");
        assert_loaded_edit_failure(
            &dir,
            &other,
            &format,
            &capsule,
            "does not match captured",
            &captured_log,
            &captured_aux,
        );
    }
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-env", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)).expect("edit suffix");
        let exe = std::env::current_exe().expect("current exe");
        let rejected = Command::new(exe)
            .arg("--exact")
            .arg("checkpoint::tests::loaded_checkpoint_process_helper")
            .arg("--nocapture")
            .arg("--test-threads=1")
            .current_dir(&dir)
            .env("LRS_LOADED_ROLE", "resume-edit-loaded")
            .env("LRS_LOADED_SOURCE", &source)
            .env("LRS_LOADED_FORMAT", &format)
            .env("LRS_LOADED_CAPSULE", &capsule)
            .env("SOURCE_DATE_EPOCH", "1763000001")
            .env("FORCE_SOURCE_DATE", "1")
            .output()
            .expect("spawn env mismatch");
        assert_eq!(rejected.status.code(), Some(40));
        assert!(stderr(&rejected).contains("EnvironmentMismatch"), "{}", stderr(&rejected));
        assert!(!dir.join("article.pdf").exists());
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        eprintln!("REFUSAL-OK: EnvironmentMismatch");
    }
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-log", &original, &format);
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)).expect("edit suffix");
        let mut altered_log = read(&dir.join("article.log"));
        altered_log.extend_from_slice(b"ALTERED-LOG\n");
        fs::write(dir.join("article.log"), &altered_log).expect("alter log");
        let rejected = loaded_edit_helper(
            "resume-edit-loaded",
            &dir,
            &source,
            &format,
            Some(&capsule),
        );
        assert_eq!(rejected.status.code(), Some(40));
        assert!(stderr(&rejected).contains("LogMismatch"), "{}", stderr(&rejected));
        assert!(!dir.join("article.pdf").exists());
        assert_eq!(read(&dir.join("article.log")), altered_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        eprintln!("REFUSAL-OK: LogMismatch");
    }
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-aux-prefix", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        fs::write(&source, loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)).expect("edit suffix");
        fs::write(dir.join("article.aux"), b"\\relax ALTERED\n").expect("alter aux");
        let altered_aux = read(&dir.join("article.aux"));
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &capsule,
            "AuxMismatch",
            &captured_log,
            &altered_aux,
        );
    }
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-aux-stream", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)).expect("edit suffix");
        let bad = dir.join("bad-stream.cap");
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            capsule.aux.id = 2;
        });
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &bad,
            "AuxMismatch",
            &captured_log,
            &captured_aux,
        );
    }

    // D2. Auxiliary canonical alias retarget: same bytes behind a new path
    // must not inherit the captured auxiliary identity.
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-aux-alias", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)).expect("edit suffix");
        let alias = dir.join("alias-retarget.dat");
        fs::write(&alias, &captured_aux).expect("write aux alias target");
        fs::remove_file(dir.join("article.aux")).expect("remove aux before alias");
        std::os::unix::fs::symlink(&alias, dir.join("article.aux")).expect("aux alias");
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &capsule,
            "AuxMismatch",
            &captured_log,
            &captured_aux,
        );
    }

    // E. Incompatible capsule identity/frame.
    {
        let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
        let (_, source, dir, capsule) =
            loaded_edit_capture_case("loaded-edit-neg-version", &original, &format);
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(&source, loaded_edit_source(LOADED_EDIT_SUFFIX_EDITED)).expect("edit suffix");
        let bad = dir.join("bad-version.cap");
        rewrite_loaded_edit_capsule(&capsule, &bad, |capsule| {
            capsule.version = 6;
        });
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &bad,
            "UnsupportedVersion",
            &captured_log,
            &captured_aux,
        );
        let bad_engine = dir.join("bad-engine.cap");
        rewrite_loaded_edit_capsule(&capsule, &bad_engine, |capsule| {
            capsule.engine = "lrs-vm/0.1.0/schema-33/checkpoint-v6-loaded-format-oneaux-r4"
                .to_string();
        });
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &bad_engine,
            "IncompatibleEngine",
            &captured_log,
            &captured_aux,
        );
    }

    // F. A saved raw-file observation of the main source becomes stale when
    // the suffix edit changes the observed size.  The main-file receipt is not
    // exempted to make the demo pass.
    {
        let root = test_root("loaded-edit-neg-raw-main");
        let source = root.join("src").join("article.tex");
        fs::create_dir_all(source.parent().unwrap()).expect("source dir");
        let prelude = format!("\\edef\\observedsize{{\\pdffilesize{{{}}}}}", source.display());
        let original = loaded_edit_source_with(LOADED_EDIT_SUFFIX_ORIGINAL, &prelude);
        fs::write(&source, &original).expect("write raw-observation source");
        let dir = make_job_dir(&root, "capture");
        let capsule = dir.join("loaded-edit.cap");
        require_success(
            &loaded_edit_helper(
                "capture-edit-loaded",
                &dir,
                &source,
                &format,
                Some(&capsule),
            ),
            "raw main observation capture",
        );
        let captured_log = read(&dir.join("article.log"));
        let captured_aux = read(&dir.join("article.aux"));
        fs::write(
            &source,
            loaded_edit_source_with(LOADED_EDIT_SUFFIX_EDITED, &prelude),
        )
        .expect("edit suffix");
        assert_loaded_edit_failure(
            &dir,
            &source,
            &format,
            &capsule,
            "RawFile",
            &captured_log,
            &captured_aux,
        );
    }
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_edit_late_lookup_rolls_back_and_ordinary_tracking_refuses() {
    let Some(format) = retained_loaded_format() else {
        return;
    };
    let keep = b"UNRELATED-KEEP-FILE\n";
    let late_suffix = concat!(
        "\\makeatletter\n",
        "\\immediate\\write\\@mainaux{ATTEMPT-AUX-LINE}\n",
        "\\makeatother\n",
        "\\immediate\\openout2=\\jobname.extra\n",
        "\\immediate\\write2{EXTRA-OWNED-FIRST}\n",
        "\\immediate\\closeout2\n",
        "\\immediate\\openout2=\\jobname.extra\n",
        "\\immediate\\write2{EXTRA-OWNED-SECOND}\n",
        "\\immediate\\closeout2\n",
        "\\openin1=late-unknown-lookup.tex \\closein1\n",
    );
    let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
    let edited = loaded_edit_source(late_suffix);
    let (root, source, dir, capsule) =
        loaded_edit_capture_case("loaded-edit-late-rollback", &original, &format);
    let captured_log = read(&dir.join("article.log"));
    let captured_aux = read(&dir.join("article.aux"));
    fs::write(&source, edited).expect("late lookup edit");
    fs::write(dir.join("keep.txt"), keep).expect("write keep file");
    let resume = loaded_edit_helper(
        "resume-edit-loaded",
        &dir,
        &source,
        &format,
        Some(&capsule),
    );
    assert_eq!(resume.status.code(), Some(40));
    let text = stderr(&resume);
    assert!(
        text.contains("unrecorded continuation lookup") && text.contains("late-unknown-lookup.tex"),
        "wrong late-lookup rejection: {text}"
    );
    assert!(!dir.join("article.pdf").exists(), "partial PDF survived");
    assert!(
        !dir.join("article.extra").exists(),
        "attempt-created output survived rollback"
    );
    assert_eq!(read(&dir.join("article.log")), captured_log);
    assert_eq!(read(&dir.join("article.aux")), captured_aux);
    assert_eq!(read(&dir.join("keep.txt")), keep);
    eprintln!("REFUSAL-OK: ContinuationLookup with log/aux rollback");

    // Ordinary Vm::new refuses both capture and resume before source/log/aux
    // inspection.  A sentinel PDF proves the tracking refusal comes first.
    let original = loaded_edit_source(LOADED_EDIT_SUFFIX_ORIGINAL);
    let (_, _, ord_dir, ord_capsule) =
        loaded_edit_capture_case("loaded-edit-ordinary", &original, &format);
    let captured_log = read(&ord_dir.join("article.log"));
    let captured_aux = read(&ord_dir.join("article.aux"));
    let sentinel = b"ORDINARY-SENTINEL-PDF";
    fs::write(ord_dir.join("article.pdf"), sentinel).expect("sentinel PDF");

    let missing_source = ord_dir.join("does-not-exist.tex");
    let ordinary_resume = loaded_edit_helper(
        "resume-edit-loaded-ordinary",
        &ord_dir,
        &missing_source,
        &format,
        Some(&ord_capsule),
    );
    assert_eq!(
        ordinary_resume.status.code(),
        Some(43),
        "ordinary resume did not refuse for tracking: {}",
        stderr(&ordinary_resume)
    );
    assert_eq!(read(&ord_dir.join("article.log")), captured_log);
    assert_eq!(read(&ord_dir.join("article.aux")), captured_aux);
    assert_eq!(read(&ord_dir.join("article.pdf")), sentinel);
    eprintln!("REFUSAL-OK: TrackingDisabled resume");

    let ordinary_source = ord_dir.join("ordinary.tex");
    fs::write(&ordinary_source, &original).expect("ordinary source");
    let ordinary_capture_dir = make_job_dir(&root, "ordinary-capture");
    let ordinary_capture = loaded_edit_helper(
        "capture-edit-loaded-ordinary",
        &ordinary_capture_dir,
        &ordinary_source,
        &format,
        Some(&ordinary_capture_dir.join("ordinary.cap")),
    );
    assert_eq!(
        ordinary_capture.status.code(),
        Some(20),
        "ordinary capture did not refuse for tracking: {}",
        stderr(&ordinary_capture)
    );
    assert!(
        stderr(&ordinary_capture).contains("checkpoint tracking is not enabled"),
        "ordinary capture wrong reason: {}",
        stderr(&ordinary_capture)
    );
    eprintln!("REFUSAL-OK: TrackingDisabled capture");
    assert_eq!(read(&ord_dir.join("article.log")), captured_log);
    assert_eq!(read(&ord_dir.join("article.aux")), captured_aux);
    assert_eq!(read(&ord_dir.join("article.pdf")), sentinel);
}

// ---------------------------------------------------------------------------
// V8: main-aux input baseline vs newly owned output prefix (genuine pass 2).
// ---------------------------------------------------------------------------

fn loaded_aux_command(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Command {
    let exe = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(exe);
    command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .arg("--exact")
        .arg("checkpoint::tests::loaded_checkpoint_process_helper")
        .arg("--nocapture")
        .arg("--test-threads=1")
        .current_dir(dir)
        .env("LRS_LOADED_ROLE", role)
        .env("LRS_LOADED_SOURCE", source)
        .env("LRS_LOADED_FORMAT", format)
        .env("SOURCE_DATE_EPOCH", "1763000000")
        .env("FORCE_SOURCE_DATE", "1")
        .env_remove("LRS_MAX_PRINT_LINE")
        .env_remove("LRS_LOG_OPENOUT");
    if let Some(capsule) = capsule {
        command.env("LRS_LOADED_CAPSULE", capsule);
    }
    command
}

fn loaded_aux_helper(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Output {
    loaded_aux_command(role, dir, source, format, capsule)
        .output()
        .expect("spawn loaded-aux checkpoint helper")
}

fn rewrite_loaded_aux_capsule(
    path: &Path,
    dest: &Path,
    mutate: impl FnOnce(&mut loaded_aux::LoadedAuxCapsule),
) {
    let bytes = fs::read(path).expect("read loaded-aux capsule");
    let mut capsule =
        loaded_aux::decode_loaded_aux(&bytes).expect("decode loaded-aux capsule");
    mutate(&mut capsule);
    let encoded =
        loaded_aux::encode_loaded_aux(&capsule).expect("encode loaded-aux capsule");
    fs::write(dest, encoded).expect("write loaded-aux capsule");
}

fn bind_loaded_aux_format(
    capsule: &mut loaded_aux::LoadedAuxCapsule,
    path: &Path,
    bytes: &[u8],
) {
    let canonical = fs::canonicalize(path).expect("canonical format path");
    capsule.format.path = canonical
        .to_str()
        .expect("utf-8 canonical format path")
        .to_string();
    capsule.format.len = bytes.len() as u64;
    capsule.format.sha256 = sha256(bytes);
}

/// Genuine second-pass fixture.  The first paragraph references a label that
/// only the pass-1 auxiliary contains, so a successful capture proves the
/// reference was resolved before the checkpoint.  The marker remains the only
/// capture site; the second paragraph is the editable unread suffix.
fn loaded_aux_original_source() -> String {
    let text = LATEX_LOADED_ARTICLE.replacen(
        "First paragraph uses \\savedmacro{} and register \\the\\savedcount; \\textbf{bold text} loads the bold face before capture.",
        "First paragraph uses \\savedmacro{} and register \\the\\savedcount, \\textbf{bold text} loads the bold face, and references \\ref{sec:first} from the pass-1 auxiliary before capture.\n\\makeatletter\\typeout{REF-BEFORE: \\@ifundefined{r@sec:first}{MISSING}{FOUND}}\\makeatother\n\\everyjob{\\typeout{REPLAYED-EVERYJOB}}\n\\typeout{PREFIX-MARKER-ONCE}",
        1,
    );
    text.replacen(
        "Second paragraph writes a label\\label{sec:first} and references \\ref{sec:first}.",
        "Second paragraph writes a label\\label{sec:first} and references \\ref{sec:first}.\n\\typeout{AFTER-CHECKPOINT: \\savedmacro/\\the\\savedcount/\\thepage}",
        1,
    )
}

fn edit_loaded_aux_text(text: &str) -> String {
    text.replacen(
        "Second paragraph writes a label",
        "\\typeout{INSERTED-EDITED-LINE}\nSecond paragraph with EDITED text writes a label\\label{sec:edited} and references",
        1,
    )
    .replacen(
        "\\label{sec:first} and references \\ref{sec:first}.",
        "\\label{sec:edited} and references \\ref{sec:edited}.",
        1,
    )
}

fn loaded_aux_edited_source() -> String {
    edit_loaded_aux_text(&loaded_aux_original_source())
}

fn assert_loaded_aux_failure(
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: &Path,
    needle: &str,
    captured_log: &[u8],
    captured_aux: &[u8],
) {
    let rejected = loaded_aux_helper(
        "resume-aux-loaded-fresh",
        dir,
        source,
        format,
        Some(capsule),
    );
    assert_eq!(
        rejected.status.code(),
        Some(40),
        "expected refusal `{needle}`, got stdout={} stderr={}",
        String::from_utf8_lossy(&rejected.stdout),
        stderr(&rejected)
    );
    assert!(
        stderr(&rejected).contains(needle),
        "expected refusal `{needle}`, got: {}",
        stderr(&rejected)
    );
    assert!(!dir.join("article.pdf").exists(), "refusal happened after PDF creation");
    assert_eq!(read(&dir.join("article.log")), captured_log, "log changed");
    assert_eq!(read(&dir.join("article.aux")), captured_aux, "aux changed");
    eprintln!("REFUSAL-OK: {needle}");
}

/// Independent-process acceptance for V8.  Native pass 1 creates the aux;
/// capture pass 2 reads it and records the exact input baseline before its own
/// `\openout` truncates the path.  A real unread-suffix edit then resumes in a
/// fresh process/capsule and must match a clean edited pass 2 built from the
/// SAME pass-1 auxiliary.  Old V7 still refuses the same case.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_aux_second_pass_matches_clean_edited_rebuild() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-aux-second-pass");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    let original_text = loaded_aux_original_source();
    let original_bytes = original_text.clone().into_bytes();
    let edited_text = loaded_aux_edited_source();
    let edited_bytes = edited_text.clone().into_bytes();
    fs::write(&source, &original_bytes).expect("write original source");

    // Native pass 1 in a clean directory.  Preserve its legitimate aux as the
    // shared input schedule for every pass-2 comparison.
    let pass1_dir = make_job_dir(&root, "pass1-native");
    fs::copy(&source, pass1_dir.join("article.tex")).expect("copy pass1 source");
    let pass1 = loaded_aux_helper("run", &pass1_dir, &pass1_dir.join("article.tex"), &format, None);
    require_success(&pass1, "native first pass");
    let pass1_aux = read(&pass1_dir.join("article.aux"));
    assert!(!pass1_aux.is_empty(), "native pass 1 produced an empty aux");

    // Original pass 2 control, uninterrupted, from the same pass-1 aux.
    let original2_dir = make_job_dir(&root, "pass2-original");
    fs::copy(&pass1_dir.join("article.aux"), original2_dir.join("article.aux"))
        .expect("seed original pass1 aux");
    let original2 = loaded_aux_helper("run", &original2_dir, &source, &format, None);
    require_success(&original2, "uninterrupted original second pass");
    let original2_log = read(&original2_dir.join("article.log"));
    let original2_pdf = read(&original2_dir.join("article.pdf"));
    let original2_aux = read(&original2_dir.join("article.aux"));
    assert!(
        String::from_utf8_lossy(&original2_log).contains("REF-BEFORE: FOUND"),
        "the pass-1 auxiliary did not resolve the reference before the boundary"
    );

    // V7 must still refuse this exact second-pass shape.
    let v7_dir = make_job_dir(&root, "v7-refusal");
    fs::copy(&pass1_dir.join("article.aux"), v7_dir.join("article.aux"))
        .expect("seed V7 pass1 aux");
    let v7_capsule = v7_dir.join("v7.cap");
    let v7 = loaded_edit_helper(
        "capture-edit-loaded",
        &v7_dir,
        &source,
        &format,
        Some(&v7_capsule),
    );
    assert_eq!(v7.status.code(), Some(20), "V7 unexpectedly accepted pass 2");
    assert!(
        stderr(&v7).contains("file history record"),
        "V7 refusal was not the retained main-aux history refusal: {}",
        stderr(&v7)
    );
    assert!(!v7_capsule.exists());
    eprintln!("V7-SECOND-PASS-REFUSED: {}", stderr(&v7).replace('\n', " | "));

    // Capture pass 2 at the natural pre-first-shipout marker.  The existing
    // pass-1 aux is the input baseline; `\openout` truncates the same path.
    let capture_dir = make_job_dir(&root, "pass2-capture");
    fs::copy(&pass1_dir.join("article.aux"), capture_dir.join("article.aux"))
        .expect("seed capture pass1 aux");
    let capsule_path = capture_dir.join("loaded-aux.cap");
    let capture = loaded_aux_helper(
        "capture-aux-loaded",
        &capture_dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&capture, "V8 second-pass capture");
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));
    assert!(!capture_dir.join("article.pdf").exists(), "capture wrote a PDF");
    assert!(
        captured_aux.len() < pass1_aux.len(),
        "capture did not truncate/replace the pass-1 auxiliary"
    );
    let capsule_bytes = read(&capsule_path);
    let capsule =
        loaded_aux::decode_loaded_aux(&capsule_bytes).expect("decode V8 capsule");
    assert_eq!(capsule.magic, loaded_aux::LOADED_AUX_CAPSULE_MAGIC);
    assert_eq!(capsule.version, loaded_aux::LOADED_AUX_CAPSULE_VERSION);
    assert_eq!(capsule.profile, loaded_aux::LOADED_AUX_PROFILE_NAME);
    assert_eq!(
        capsule.profile_version,
        loaded_aux::LOADED_AUX_PROFILE_VERSION
    );
    assert_eq!(capsule.engine, loaded_aux::LOADED_AUX_ENGINE_IDENTITY);
    assert_eq!(capsule.aux_input.bytes, pass1_aux, "input baseline is not pass1 aux");
    assert_eq!(capsule.aux_input.len, pass1_aux.len() as u64);
    assert_eq!(capsule.aux_input.sha256, sha256(&pass1_aux));
    assert_eq!(
        capsule.aux_input.lines_sha256,
        loaded::lines_sha256(&capsule.state.files[capsule.aux_input.file_index].lines)
    );
    assert!(capsule.aux_input.read_seq < capsule.aux_input.open_seq);
    assert_eq!(capsule.aux_input.open_stream, capsule.aux.id);
    assert_eq!(capsule.aux_input.path, capsule.aux.path);
    assert_eq!(
        capsule.file_history[capsule.aux_input.file_index].len,
        pass1_aux.len() as u64,
        "auxiliary history records the output instead of the input baseline"
    );
    assert_eq!(
        capsule.file_history[capsule.aux_input.file_index].sha256,
        sha256(&pass1_aux)
    );
    assert_eq!(capsule.aux.prefix, captured_aux, "captured output prefix mismatch");
    assert!(capsule
        .raw_phases
        .contains(&crate::RawFileObservationPhase::AuxInputBaseline));
    assert!(!capsule
        .raw_phases
        .contains(&crate::RawFileObservationPhase::AuxOwnedOutput));
    assert!(capsule
        .raw_files
        .iter()
        .filter(|receipt| matches!(receipt.role, crate::RawFileRole::OwnedAux { .. }))
        .all(|receipt| receipt.target
            == crate::RawFileTarget::Present(
                crate::observation_path_bytes(Path::new(&capsule.aux_input.path))
            )));
    eprintln!(
        "V8 capsule: input={} B/{} output_prefix={} B next_line={}",
        capsule.aux_input.len,
        hex(&capsule.aux_input.sha256),
        capsule.aux.len,
        capsule.prefix.next_line
    );

    // Actual disk suffix edit.  No original-source or aux backup is retained
    // for resume: only the capsule and the current edited source exist.
    fs::write(&source, &edited_bytes).expect("edit source suffix");

    // Clean edited pass 2 starts from the SAME pass-1 aux, not the edited
    // pass-1 source and not the captured output prefix.
    let clean_dir = make_job_dir(&root, "pass2-clean-edited");
    fs::copy(&pass1_dir.join("article.aux"), clean_dir.join("article.aux"))
        .expect("seed clean edited pass1 aux");
    let clean = loaded_aux_helper("run", &clean_dir, &source, &format, None);
    require_success(&clean, "clean edited second pass");
    let clean_log = read(&clean_dir.join("article.log"));
    let clean_pdf = read(&clean_dir.join("article.pdf"));
    let clean_aux = read(&clean_dir.join("article.aux"));
    assert_ne!(original2_log, clean_log, "edit did not change the log");
    assert_ne!(original2_pdf, clean_pdf, "edit did not change the PDF");
    assert_ne!(original2_aux, clean_aux, "edit did not change the aux");

    let resume = loaded_aux_helper(
        "resume-aux-loaded-fresh",
        &capture_dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&resume, "fresh V8 loaded-aux resume");
    assert!(String::from_utf8_lossy(&resume.stdout).contains("RESUME-LOADED-AUX-FRESH-OK"));
    let resumed_log = read(&capture_dir.join("article.log"));
    let resumed_pdf = read(&capture_dir.join("article.pdf"));
    let resumed_aux = read(&capture_dir.join("article.aux"));
    assert_eq!(
        resumed_log,
        clean_log,
        "resumed log differs from clean edited pass 2: {}",
        diff(&resumed_log, &clean_log)
    );
    assert_eq!(
        resumed_pdf,
        clean_pdf,
        "resumed PDF differs from clean edited pass 2: {}",
        diff(&resumed_pdf, &clean_pdf)
    );
    assert_eq!(
        resumed_aux,
        clean_aux,
        "resumed aux differs from clean edited pass 2: {}",
        diff(&resumed_aux, &clean_aux)
    );
    assert_ne!(original2_log, resumed_log);
    assert_ne!(original2_pdf, resumed_pdf);
    assert_ne!(original2_aux, resumed_aux);
    assert!(
        resumed_aux.starts_with(&captured_aux),
        "captured output prefix was not preserved"
    );
    let text = String::from_utf8_lossy(&resumed_log);
    assert_eq!(count_bytes(&resumed_log, b"PREFIX-MARKER-ONCE"), 1);
    assert_eq!(count_bytes(&resumed_log, b"REPLAYED-EVERYJOB"), 0);
    assert_eq!(count_bytes(&resumed_log, b"This is lrs-vm"), 1);
    assert_eq!(count_bytes(&resumed_log, b"REF-BEFORE: FOUND"), 1);
    assert!(
        text.contains("AFTER-CHECKPOINT: SAVED-MACRO/42/1"),
        "saved macro/register/page continuation missing: {text}"
    );
    // Family exclusion in both directions, plus the unchanged first-pass V7
    // positive control (no pre-existing auxiliary).
    assert!(loaded_edit::decode_loaded_edit(&capsule_bytes).is_err());
    let v7_ok_dir = make_job_dir(&root, "v7-first-pass-family");
    let v7_ok_capsule = v7_ok_dir.join("v7-first.cap");
    let v7_ok = loaded_edit_helper(
        "capture-edit-loaded",
        &v7_ok_dir,
        &source,
        &format,
        Some(&v7_ok_capsule),
    );
    require_success(&v7_ok, "V7 first-pass family control");
    assert!(loaded_aux::decode_loaded_aux(&read(&v7_ok_capsule)).is_err());

    let mut results = String::new();
    results.push_str("V8 genuine second-pass main-aux input baseline\n");
    results.push_str("native_pass1=true\ncapture_pass2=true\nfresh_process_resume=true\n");
    results.push_str("original_source_or_aux_backup_absent_during_resume=true\n");
    results.push_str(&format!(
        "format={} bytes={} sha256={}\n",
        format.display(),
        read(&format).len(),
        hex(&sha256(&read(&format)))
    ));
    results.push_str(&format!(
        "capsule={} bytes={} sha256={}\n",
        capsule_path.display(),
        capsule_bytes.len(),
        hex(&sha256(&capsule_bytes))
    ));
    results.push_str(&format!(
        "pass1_aux bytes={} sha256={} shown={}\n",
        pass1_aux.len(),
        hex(&sha256(&pass1_aux)),
        String::from_utf8_lossy(&pass1_aux).replace('\n', "\\n")
    ));
    results.push_str(&format!(
        "aux_input_baseline file_index={} bytes={} sha256={} read_seq={} open_seq={}\n",
        capsule.aux_input.file_index,
        capsule.aux_input.len,
        hex(&capsule.aux_input.sha256),
        capsule.aux_input.read_seq,
        capsule.aux_input.open_seq
    ));
    results.push_str(&format!(
        "aux_output_prefix bytes={} sha256={} position={} id={} register={}\n",
        capsule.aux.len,
        hex(&capsule.aux.sha256),
        capsule.aux.position,
        capsule.aux.id,
        capsule.aux.register_value
    ));
    results.push_str(&format!(
        "prefix next_line={} line_count={} bytes={} sha256={}\n",
        capsule.prefix.next_line,
        capsule.prefix.line_count,
        capsule.prefix.len,
        hex(&capsule.prefix.sha256)
    ));
    results.push_str(&format!(
        "original_source bytes={} sha256={}\nedited_source bytes={} sha256={}\n",
        original_bytes.len(),
        hex(&sha256(&original_bytes)),
        edited_bytes.len(),
        hex(&sha256(&edited_bytes))
    ));
    results.push_str(&format!("boundary={}\n", capsule.boundary));
    for (label, bytes) in [
        ("captured_log", &captured_log),
        ("captured_aux_prefix", &captured_aux),
        ("original2_log", &original2_log),
        ("original2_pdf", &original2_pdf),
        ("original2_aux", &original2_aux),
        ("clean_log", &clean_log),
        ("clean_pdf", &clean_pdf),
        ("clean_aux", &clean_aux),
        ("resumed_log", &resumed_log),
        ("resumed_pdf", &resumed_pdf),
        ("resumed_aux", &resumed_aux),
    ] {
        results.push_str(&format!(
            "{label} bytes={} sha256={}\n",
            bytes.len(),
            hex(&sha256(bytes))
        ));
    }
    results.push_str(&format!("V7_refusal={}\n", stderr(&v7).replace('\n', " | ")));
    results.push_str(&format!("evidence_root={}\n", root.display()));
    fs::write(root.join("RESULTS.txt"), &results).expect("write RESULTS.txt");
    println!("{results}");
}

/// V8 negative controls.  Every mutation is re-encoded with a valid frame
/// digest, so the intended semantic check (not accidental corruption) must
/// refuse.  All refusals are before effects: log/aux bytes stay at the
/// captured output prefix and no PDF exists.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_aux_negatives_are_fail_closed() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-aux-negatives");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    let original_text = loaded_aux_original_source();
    fs::write(&source, original_text.as_bytes()).expect("write original source");
    let edited_bytes = loaded_aux_edited_source().into_bytes();

    let pass1_dir = make_job_dir(&root, "pass1");
    fs::copy(&source, pass1_dir.join("article.tex")).expect("copy pass1 source");
    require_success(
        &loaded_aux_helper("run", &pass1_dir, &pass1_dir.join("article.tex"), &format, None),
        "V8 negative pass1",
    );
    let pass1_aux = read(&pass1_dir.join("article.aux"));
    let dir = make_job_dir(&root, "capture");
    fs::copy(&pass1_dir.join("article.aux"), dir.join("article.aux"))
        .expect("seed pass1 aux");
    let capsule = dir.join("loaded-aux.cap");
    let capture = loaded_aux_helper(
        "capture-aux-loaded",
        &dir,
        &source,
        &format,
        Some(&capsule),
    );
    require_success(&capture, "V8 negative capture");
    let captured_log = read(&dir.join("article.log"));
    let captured_aux = read(&dir.join("article.aux"));
    fs::write(&source, &edited_bytes).expect("edit suffix");

    let mut case = 0;
    let mut check = |label: &str,
                     needle: &str,
                     mutate: Box<dyn FnOnce(&mut loaded_aux::LoadedAuxCapsule)>| {
        case += 1;
        let bad = dir.join(format!("bad-{case}.cap"));
        rewrite_loaded_aux_capsule(&capsule, &bad, mutate);
        assert_loaded_aux_failure(
            &dir, &source, &format, &bad, needle, &captured_log, &captured_aux,
        );
        eprintln!("V8-NEGATIVE-OK {label}");
    };

    let aux_index = {
        let bytes = read(&capsule);
        let packet = loaded_aux::decode_loaded_aux(&bytes).expect("decode");
        packet.aux_input.file_index
    };
    check(
        "input bytes changed",
        "captured main auxiliary input",
        Box::new(|c| c.aux_input.bytes[0] ^= 0x01),
    );
    check(
        "input sha changed",
        "captured main auxiliary input",
        Box::new(|c| c.aux_input.sha256[0] ^= 0x01),
    );
    check(
        "input length changed",
        "captured main auxiliary input",
        Box::new(|c| c.aux_input.len += 1),
    );
    check(
        "input line digest changed",
        "captured main auxiliary input",
        Box::new(|c| c.aux_input.lines_sha256[0] ^= 0x01),
    );
    check(
        "input file index is main",
        "does not name a non-main",
        Box::new(|c| c.aux_input.file_index = 0),
    );
    check(
        "input path retarget",
        "input baseline",
        Box::new(|c| c.aux_input.path.push_str(".other")),
    );
    check(
        "input open stream changed",
        "opened stream",
        Box::new(|c| c.aux_input.open_stream = 2),
    );
    check(
        "input order reversed",
        "not ordered before",
        Box::new(|c| c.aux_input.read_seq = c.aux_input.open_seq),
    );
    check(
        "output prefix bytes changed",
        "AuxMismatch",
        Box::new(|c| {
            if let Some(byte) = c.aux.prefix.first_mut() {
                *byte ^= 0x01;
            }
        }),
    );
    check(
        "output position changed",
        "position",
        Box::new(|c| c.aux.position += 1),
    );
    check(
        "aux stream id changed",
        "stream id",
        Box::new(|c| {
            c.aux.id = 2;
            c.aux_input.open_stream = 2;
        }),
    );
    check(
        "aux history length changed",
        "file history record does not match",
        Box::new(move |c| c.file_history[aux_index].len += 1),
    );
    check(
        "aux history digest changed",
        "file history record does not match",
        Box::new(move |c| c.file_history[aux_index].sha256[0] ^= 0x01),
    );
    check(
        "input receipt result changed",
        "does not match the exact auxiliary input",
        Box::new(|c| {
            let receipt = c
                .raw_files
                .iter_mut()
                .find(|receipt| matches!(receipt.role, crate::RawFileRole::OwnedAux { .. }))
                .expect("owned aux receipt");
            receipt.result_sha256[0] ^= 0x01;
        }),
    );
    check(
        "input receipt target missing",
        "was Missing before",
        Box::new(|c| {
            let receipt = c
                .raw_files
                .iter_mut()
                .find(|receipt| matches!(receipt.role, crate::RawFileRole::OwnedAux { .. }))
                .expect("owned aux receipt");
            receipt.target = crate::RawFileTarget::Missing;
        }),
    );
    check(
        "post-openout receipt refused",
        "durable output prefix",
        Box::new(|c| {
            let phase = c
                .raw_phases
                .iter_mut()
                .find(|phase| **phase == crate::RawFileObservationPhase::AuxInputBaseline)
                .expect("input-phase receipt");
            *phase = crate::RawFileObservationPhase::AuxOwnedOutput;
        }),
    );
    check(
        "receipt phase count mismatch",
        "receipt/phase counts differ",
        Box::new(|c| {
            c.raw_phases.pop();
        }),
    );
    check(
        "non-main package history changed",
        "DependencyMismatch",
        Box::new(|c| {
            let index = (1..c.file_history.len())
                .find(|&index| index != c.aux_input.file_index)
                .expect("non-main package record");
            c.file_history[index].sha256[0] ^= 0x01;
        }),
    );
    check(
        "dependency changed",
        "DependencyMismatch",
        Box::new(|c| {
            let dependency = c
                .dependencies
                .iter_mut()
                .find(|dependency| {
                    dependency.kind != DependencyKind::Source && !dependency.path.is_empty()
                })
                .expect("non-source dependency");
            dependency.sha256[0] ^= 0x01;
        }),
    );
    check(
        "raw main prefix changed",
        "raw consumed/buffered main source prefix changed",
        Box::new(|c| c.prefix.sha256[0] ^= 0x01),
    );
    check(
        "restored current buffer changed",
        "captured main translated lines do not match",
        Box::new(|c| {
            let next = c.prefix.next_line as usize;
            c.state.files[0].lines[next - 1][0] ^= 0x01;
        }),
    );
    check(
        "restored aux lines changed",
        "captured main auxiliary input",
        Box::new(|c| c.state.files[c.aux_input.file_index].lines[0][0] ^= 0x01),
    );
    check(
        "format digest changed",
        "FormatMismatch",
        Box::new(|c| c.format.sha256[0] ^= 0x01),
    );
    check(
        "engine identity changed",
        "IncompatibleEngine",
        Box::new(|c| c.engine.push_str("-other")),
    );
    check(
        "profile version changed",
        "IncompatibleProfile",
        Box::new(|c| c.profile_version += 1),
    );
    check(
        "capsule version changed",
        "UnsupportedVersion",
        Box::new(|c| c.version += 1),
    );

    // Unrepaired frame corruption refuses at the integrity check.
    {
        let mut bytes = read(&capsule);
        let last = bytes.len() - 1;
        bytes[last] ^= 0x01;
        let bad = dir.join("bad-integrity.cap");
        fs::write(&bad, &bytes).expect("write corrupt capsule");
        let rejected = loaded_aux_helper(
            "resume-aux-loaded-fresh", &dir, &source, &format, Some(&bad),
        );
        assert_eq!(rejected.status.code(), Some(40));
        assert!(
            stderr(&rejected).contains("integrity"),
            "{}",
            stderr(&rejected)
        );
        assert!(!dir.join("article.pdf").exists());
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        eprintln!("V8-NEGATIVE-OK frame integrity");
    }

    // Current disk must be the captured output prefix, not the old input.
    {
        fs::write(dir.join("article.aux"), &pass1_aux).expect("restore input as disk");
        assert_loaded_aux_failure(
            &dir, &source, &format, &capsule, "AuxMismatch", &captured_log, &pass1_aux,
        );
        fs::write(dir.join("article.aux"), &captured_aux).expect("restore capture prefix");
        eprintln!("V8-NEGATIVE-OK input-as-current-output refused");
    }
    // Missing current output prefix refuses before any handle.
    {
        fs::remove_file(dir.join("article.aux")).expect("remove output prefix");
        let rejected = loaded_aux_helper(
            "resume-aux-loaded-fresh", &dir, &source, &format, Some(&capsule),
        );
        assert_eq!(rejected.status.code(), Some(40));
        assert!(stderr(&rejected).contains("AuxMismatch"), "{}", stderr(&rejected));
        assert!(!dir.join("article.pdf").exists());
        assert_eq!(read(&dir.join("article.log")), captured_log);
        fs::write(dir.join("article.aux"), &captured_aux).expect("restore capture prefix");
        eprintln!("V8-NEGATIVE-OK missing output prefix");
    }
    // Ordinary tracking-disabled VM refuses before any effect.
    {
        let rejected = loaded_aux_helper(
            "resume-aux-loaded-ordinary", &dir, &source, &format, Some(&capsule),
        );
        assert_eq!(rejected.status.code(), Some(43), "{}", stderr(&rejected));
        assert!(stderr(&rejected).contains("TRACKING-DISABLED"));
        assert!(!dir.join("article.pdf").exists());
        assert_eq!(read(&dir.join("article.log")), captured_log);
        assert_eq!(read(&dir.join("article.aux")), captured_aux);
        eprintln!("V8-NEGATIVE-OK tracking disabled");
    }
    // V7/V8 families exclude each other in both directions.
    {
        let v8_bytes = read(&capsule);
        assert!(loaded_edit::decode_loaded_edit(&v8_bytes).is_err());
        let v7_dir = make_job_dir(&root, "v7-capsule");
        fs::copy(&pass1_dir.join("article.aux"), v7_dir.join("article.aux"))
            .expect("seed v7 aux");
        let v7_capsule = v7_dir.join("v7.cap");
        let v7 = loaded_edit_helper(
            "capture-edit-loaded", &v7_dir, &source, &format, Some(&v7_capsule),
        );
        assert_eq!(v7.status.code(), Some(20));
        if v7_capsule.exists() {
            assert!(loaded_aux::decode_loaded_aux(&read(&v7_capsule)).is_err());
        }
        eprintln!("V8-NEGATIVE-OK family exclusion");
    }

    // Injected append-acquisition failure leaves the same VM fresh; the
    // helper retries successfully in that same process.
    {
        let retry = loaded_aux_helper(
            "resume-aux-loaded-fresh-retry", &dir, &source, &format, Some(&capsule),
        );
        require_success(&retry, "V8 fresh append-failure retry");
        assert!(
            stderr(&retry).contains("AUX-FRESH-APPEND-FAILURE-UNCHANGED"),
            "{}",
            stderr(&retry)
        );
        assert!(String::from_utf8_lossy(&retry.stdout).contains("RESUME-LOADED-AUX-FRESH-OK"));
        eprintln!("V8-NEGATIVE-OK fresh append failure retry");
    }

    // A late unrecorded lookup rolls back to the captured NEW output prefix
    // (not the pass-1 input) and removes only attempt-created outputs.
    {
        let late_dir = make_job_dir(&root, "late");
        fs::copy(&pass1_dir.join("article.aux"), late_dir.join("article.aux"))
            .expect("seed late aux");
        let late_capsule = late_dir.join("loaded-aux.cap");
        // The negative fixtures left an edited source on disk; capture the
        // original prefix for this independent rollback case.
        fs::write(&source, original_text.as_bytes()).expect("restore original for late capture");
        let capture = loaded_aux_helper(
            "capture-aux-loaded", &late_dir, &source, &format, Some(&late_capsule),
        );
        require_success(&capture, "late capture");
        let late_log = read(&late_dir.join("article.log"));
        let late_aux = read(&late_dir.join("article.aux"));
        let late_suffix = concat!(
            "\\makeatletter\n",
            "\\immediate\\write\\@mainaux{V8-ATTEMPT-AUX-LINE}\n",
            "\\makeatother\n",
            "\\immediate\\openout2=\\jobname.extra\n",
            "\\immediate\\write2{V8-OWNED-OUTPUT}\n",
            "\\immediate\\closeout2\n",
            "\\openin1=v8-late-unknown.tex \\closein1\n",
        );
        let mut late_source = original_text.clone();
        let marker = "\n|\n";
        let index = late_source.find(marker).expect("marker") + marker.len();
        late_source.insert_str(index, late_suffix);
        fs::write(&source, late_source.as_bytes()).expect("late source edit");
        fs::write(late_dir.join("keep.txt"), b"V8-KEEP\n").expect("keep file");
        fs::write(late_dir.join("unrelated.aux"), b"V8-UNRELATED-AUX\n")
            .expect("unrelated aux");
        let rejected = loaded_aux_helper(
            "resume-aux-loaded-fresh", &late_dir, &source, &format, Some(&late_capsule),
        );
        assert_eq!(rejected.status.code(), Some(40), "{}", stderr(&rejected));
        let text = stderr(&rejected);
        assert!(
            text.contains("unrecorded continuation lookup")
                && text.contains("v8-late-unknown.tex"),
            "{text}"
        );
        assert!(!late_dir.join("article.pdf").exists());
        assert!(!late_dir.join("article.extra").exists());
        assert_eq!(read(&late_dir.join("article.log")), late_log);
        assert_eq!(
            read(&late_dir.join("article.aux")),
            late_aux,
            "rollback did not restore the captured NEW output prefix"
        );
        assert_eq!(read(&late_dir.join("keep.txt")), b"V8-KEEP\n");
        assert_eq!(read(&late_dir.join("unrelated.aux")), b"V8-UNRELATED-AUX\n");
        eprintln!("V8-NEGATIVE-OK late lookup rollback");
    }

    fs::write(
        root.join("RESULTS.txt"),
        format!(
            "V8 negative controls: {case} semantic capsule mutations plus integrity,\n\
             disk-prefix, missing-prefix, tracking, family, append-retry and late-rollback cases\n"
        ),
    )
    .expect("write RESULTS");
    println!("V8 negatives complete: {case} semantic mutations");
}

fn loaded_aux_utility_source(post_open: bool) -> String {
    let text = loaded_aux_original_source();
    let pre = concat!(
        "\\typeout{PRE-SIZE: \\pdffilesize{\\jobname.aux}}\n",
        "\\typeout{PRE-MD5: \\pdfmdfivesum file {\\jobname.aux}}\n",
        "\\typeout{PRE-DUMP: \\pdffiledump offset 0 length 8 {\\jobname.aux}}\n",
        "\\typeout{PRE-DATE: \\pdffilemoddate{\\jobname.aux}}\n",
    );
    let text = text.replacen("\\begin{document}", &format!("{pre}\\begin{{document}}"), 1);
    if post_open {
        text.replacen(
            "\\begin{document}",
            "\\begin{document}\n\\typeout{POST-SIZE: \\pdffilesize{\\jobname.aux}}",
            1,
        )
    } else {
        text
    }
}

/// Pre-openout auxiliary utilities are validated against the exact input
/// baseline actually read; a utility executed after `\openout` is refused
/// because the durable output prefix cannot certify its event-time bytes.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_aux_preopen_utilities_validate_and_postopen_refuses() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-aux-utilities");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    let pre_text = loaded_aux_utility_source(false);
    fs::write(&source, pre_text.as_bytes()).expect("write pre-open source");
    let pass1_dir = make_job_dir(&root, "pass1");
    fs::copy(&source, pass1_dir.join("article.tex")).expect("copy pass1 source");
    require_success(
        &loaded_aux_helper("run", &pass1_dir, &pass1_dir.join("article.tex"), &format, None),
        "utility pass1",
    );
    let pass1_aux = read(&pass1_dir.join("article.aux"));

    let input_modified = fs::metadata(pass1_dir.join("article.aux")).unwrap().modified().unwrap();
    let preserve_input_mtime = |path: &Path| {
        fs::File::options().write(true).open(path).unwrap()
            .set_times(fs::FileTimes::new().set_modified(input_modified)).unwrap();
    };
    let dir = make_job_dir(&root, "capture");
    fs::copy(&pass1_dir.join("article.aux"), dir.join("article.aux"))
        .expect("seed utility pass1 aux");
    preserve_input_mtime(&dir.join("article.aux"));
    let capsule_path = dir.join("loaded-aux.cap");
    let capture = loaded_aux_helper(
        "capture-aux-loaded", &dir, &source, &format, Some(&capsule_path),
    );
    require_success(&capture, "pre-open utility capture");
    let capsule = loaded_aux::decode_loaded_aux(&read(&capsule_path)).expect("decode");
    for utility in [
        crate::RawFileUtility::FileSize,
        crate::RawFileUtility::Md5File,
        crate::RawFileUtility::FileDump,
        crate::RawFileUtility::FileModDate,
    ] {
        let index = capsule
            .raw_files
            .iter()
            .position(|receipt| {
                receipt.utility == utility
                    && matches!(receipt.role, crate::RawFileRole::OwnedAux { .. })
            })
            .unwrap_or_else(|| panic!("missing owned-aux {utility:?} receipt"));
        assert_eq!(
            capsule.raw_phases[index],
            crate::RawFileObservationPhase::AuxInputBaseline,
            "{utility:?} was not classified as input-baseline"
        );
        assert!(matches!(
            capsule.raw_files[index].role,
            crate::RawFileRole::OwnedAux { .. }
        ));
    }
    let smallest = capsule
        .raw_files
        .iter()
        .find(|receipt| {
            receipt.utility == crate::RawFileUtility::FileSize
                && matches!(receipt.role, crate::RawFileRole::OwnedAux { .. })
        })
        .expect("owned-aux size receipt");
    assert_eq!(
        smallest.result_len,
        pass1_aux.len().to_string().len(),
        "pre-open size receipt is not the pass-1 input size"
    );

    // The same fixture still resumes and matches a clean edited pass 2.
    let edited = edit_loaded_aux_text(&pre_text);
    fs::write(&source, edited.as_bytes()).expect("edit utility source");
    let clean_dir = make_job_dir(&root, "clean-edited");
    fs::copy(&pass1_dir.join("article.aux"), clean_dir.join("article.aux"))
        .expect("seed clean utility aux");
    preserve_input_mtime(&clean_dir.join("article.aux"));
    require_success(
        &loaded_aux_helper("run", &clean_dir, &source, &format, None),
        "clean utility edited pass2",
    );
    let clean_log = read(&clean_dir.join("article.log"));
    let clean_pdf = read(&clean_dir.join("article.pdf"));
    let clean_aux = read(&clean_dir.join("article.aux"));
    let resume = loaded_aux_helper(
        "resume-aux-loaded-fresh", &dir, &source, &format, Some(&capsule_path),
    );
    require_success(&resume, "pre-open utility resume");
    assert_eq!(read(&dir.join("article.log")), clean_log);
    assert_eq!(read(&dir.join("article.pdf")), clean_pdf);
    assert_eq!(read(&dir.join("article.aux")), clean_aux);
    eprintln!("V8-UTILITIES-OK: filesize/md5/dump/date input baseline validated");

    // A post-openout aux utility is refused at capture, before a capsule is
    // published.  The existing post-openout truncation limitation remains.
    let post_src_dir = root.join("post-src");
    fs::create_dir_all(&post_src_dir).expect("post source dir");
    let post_source = post_src_dir.join("article.tex");
    fs::write(&post_source, loaded_aux_utility_source(true).as_bytes())
        .expect("write post-open source");
    let post_dir = make_job_dir(&root, "post-open");
    fs::copy(&pass1_dir.join("article.aux"), post_dir.join("article.aux"))
        .expect("seed post-open pass1 aux");
    let post_capsule = post_dir.join("loaded-aux.cap");
    let rejected = loaded_aux_helper(
        "capture-aux-loaded", &post_dir, &post_source, &format, Some(&post_capsule),
    );
    assert_eq!(rejected.status.code(), Some(20), "{}", stderr(&rejected));
    assert!(
        stderr(&rejected).contains("durable output prefix cannot certify"),
        "{}",
        stderr(&rejected)
    );
    assert!(!post_capsule.exists());
    eprintln!("V8-POST-OPEN-REFUSED: {}", stderr(&rejected).replace('\n', " | "));
}


/// Equal results cannot erase the distinction between input and output phases.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_aux_receipt_review_cross_phase() {
    let Some(format) = retained_loaded_format() else { return; };
    let root = test_root("loaded-aux-review-phase");
    let source = root.join("article.tex");
    let original = loaded_aux_original_source();
    fs::write(&source, &original).unwrap();
    let pass1 = make_job_dir(&root, "pass1");
    require_success(&loaded_aux_helper("run", &pass1, &source, &format, None), "phase native pass1");
    for (label, offset, flush) in [("empty", 999, false), ("nonempty", 0, true)] {
        let pre = format!("\\typeout{{REVIEW-PRE: \\pdffiledump offset {offset} length 1 {{\\jobname.aux}}}}\n");
        let mut post = String::new();
        if flush {
            post.push_str(&format!("\\makeatletter\\immediate\\write\\@mainaux{{\\@percentchar {}}}\\makeatother\n", "A".repeat(9000)));
        }
        post.push_str(&format!("\\typeout{{REVIEW-POST: \\pdffiledump offset {offset} length 1 {{\\jobname.aux}}}}\n"));
        let text = original.replacen(r"\begin{document}", &format!("{pre}\\begin{{document}}\n{post}"), 1);
        fs::write(&source, text).unwrap();
        let dir = make_job_dir(&root, label);
        fs::copy(pass1.join("article.aux"), dir.join("article.aux")).unwrap();
        let capsule = dir.join("review.cap");
        let rejected = loaded_aux_helper("capture-aux-loaded", &dir, &source, &format, Some(&capsule));
        assert_eq!(rejected.status.code(), Some(20), "{label}: {}", stderr(&rejected));
        assert!(stderr(&rejected).contains("durable output prefix cannot certify"), "{}", stderr(&rejected));
        assert!(!capsule.exists());
        assert!(!dir.join("article.pdf").exists());
        eprintln!("REVIEW-CROSS-PHASE-REFUSED: {label}");
    }
}

/// Original request spelling remains bound to the owned aux on restart.
#[cfg(unix)]
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_aux_receipt_review_alias() {
    use std::os::unix::fs::symlink;
    let Some(format) = retained_loaded_format() else { return; };
    let root = test_root("loaded-aux-review-alias");
    let source = root.join("article.tex");
    let original = loaded_aux_original_source();
    fs::write(&source, &original).unwrap();
    let pass1 = make_job_dir(&root, "pass1");
    require_success(&loaded_aux_helper("run", &pass1, &source, &format, None), "alias native pass1");
    let text = original.replacen(r"\begin{document}", "\\typeout{REVIEW-ALIAS: \\pdfmdfivesum file {alias.dat}}\n\\begin{document}", 1);
    fs::write(&source, &text).unwrap();
    let mut cases = Vec::new();
    for label in ["unchanged", "retarget", "missing"] {
        let dir = make_job_dir(&root, label);
        fs::copy(pass1.join("article.aux"), dir.join("article.aux")).unwrap();
        symlink("article.aux", dir.join("alias.dat")).unwrap();
        let capsule = dir.join("review.cap");
        require_success(&loaded_aux_helper("capture-aux-loaded", &dir, &source, &format, Some(&capsule)), "alias capture");
        let log = read(&dir.join("article.log"));
        let aux = read(&dir.join("article.aux"));
        cases.push((label, dir, capsule, log, aux));
    }
    fs::write(&source, edit_loaded_aux_text(&text)).unwrap();
    let clean = make_job_dir(&root, "clean-edited");
    fs::copy(pass1.join("article.aux"), clean.join("article.aux")).unwrap();
    symlink("article.aux", clean.join("alias.dat")).unwrap();
    require_success(&loaded_aux_helper("run", &clean, &source, &format, None), "alias clean edited pass2");
    for (label, dir, capsule, log, aux) in cases {
        if label == "unchanged" {
            let old_engine = dir.join("old-r1.cap");
            rewrite_loaded_aux_capsule(&capsule, &old_engine, |saved| {
                saved.engine = saved.engine.replace("baseline-r2", "baseline-r1");
            });
            assert_loaded_aux_failure(&dir, &source, &format, &old_engine,
                "IncompatibleEngine", &log, &aux);
            require_success(&loaded_aux_helper("resume-aux-loaded-fresh", &dir, &source, &format, Some(&capsule)), "unchanged alias resume");
            for suffix in ["log", "pdf", "aux"] {
                assert_eq!(read(&dir.join(format!("article.{suffix}"))), read(&clean.join(format!("article.{suffix}"))));
            }
        } else {
            fs::remove_file(dir.join("alias.dat")).unwrap();
            let external = b"REVIEW UNRELATED EXTERNAL BYTES\n";
            if label == "retarget" {
                fs::write(dir.join("external.dat"), external).unwrap();
                symlink("external.dat", dir.join("alias.dat")).unwrap();
            }
            assert_loaded_aux_failure(&dir, &source, &format, &capsule,
                "request now resolves elsewhere or is missing", &log, &aux);
            if label == "retarget" { assert_eq!(read(&dir.join("external.dat")), external); }
        }
        eprintln!("REVIEW-ALIAS-OK: {label}");
    }
}

fn loaded_para_command(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Command {
    let exe = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(exe);
    command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .arg("--exact")
        .arg("checkpoint::tests::loaded_checkpoint_process_helper")
        .arg("--nocapture")
        .arg("--test-threads=1")
        .current_dir(dir)
        .env("LRS_LOADED_ROLE", role)
        .env("LRS_LOADED_SOURCE", source)
        .env("LRS_LOADED_FORMAT", format)
        .env("SOURCE_DATE_EPOCH", "1763000000")
        .env("FORCE_SOURCE_DATE", "1")
        .env_remove("LRS_MAX_PRINT_LINE")
        .env_remove("LRS_LOG_OPENOUT");
    if let Some(capsule) = capsule {
        command.env("LRS_LOADED_CAPSULE", capsule);
    }
    command
}

fn loaded_para_helper(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Output {
    loaded_para_command(role, dir, source, format, capsule)
        .output()
        .expect("spawn loaded-paragraph checkpoint helper")
}

fn rewrite_loaded_para_capsule(
    path: &Path,
    dest: &Path,
    mutate: impl FnOnce(&mut loaded_para::LoadedParaCapsule),
) {
    let bytes = fs::read(path).expect("read loaded-para capsule");
    let mut capsule =
        loaded_para::decode_loaded_para(&bytes).expect("decode loaded-para capsule");
    mutate(&mut capsule);
    let encoded =
        loaded_para::encode_loaded_para(&capsule).expect("encode loaded-para capsule");
    fs::write(dest, encoded).expect("write loaded-para capsule");
}

fn bind_loaded_para_format(
    capsule: &mut loaded_para::LoadedParaCapsule,
    path: &Path,
    bytes: &[u8],
) {
    let canonical = fs::canonicalize(path).expect("canonical format path");
    capsule.format.path = canonical
        .to_str()
        .expect("utf-8 canonical format path")
        .to_string();
    capsule.format.len = bytes.len() as u64;
    capsule.format.sha256 = sha256(bytes);
}

fn assert_loaded_para_failure(
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: &Path,
    needle: &str,
    captured_log: &[u8],
    captured_aux: &[u8],
) {
    let rejected = loaded_para_helper(
        "resume-para-loaded-fresh",
        dir,
        source,
        format,
        Some(capsule),
    );
    assert_eq!(
        rejected.status.code(),
        Some(40),
        "expected refusal `{needle}`, got stdout={} stderr={}",
        String::from_utf8_lossy(&rejected.stdout),
        stderr(&rejected)
    );
    assert!(
        stderr(&rejected).contains(needle),
        "expected refusal `{needle}`, got: {}",
        stderr(&rejected)
    );
    assert!(!dir.join("trims-example.pdf").exists(), "refusal happened after PDF creation");
    assert_eq!(read(&dir.join("trims-example.log")), captured_log, "log changed");
    assert_eq!(read(&dir.join("trims-example.aux")), captured_aux, "aux changed");
    eprintln!("PARA-REFUSAL-OK: {needle}");
}

fn loaded_pdf_command(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Command {
    let exe = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(exe);
    command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .arg("--exact")
        .arg("checkpoint::tests::loaded_checkpoint_process_helper")
        .arg("--nocapture")
        .arg("--test-threads=1")
        .current_dir(dir)
        .env("LRS_LOADED_ROLE", role)
        .env("LRS_LOADED_SOURCE", source)
        .env("LRS_LOADED_FORMAT", format)
        .env("SOURCE_DATE_EPOCH", "1763000000")
        .env("FORCE_SOURCE_DATE", "1")
        .env_remove("LRS_MAX_PRINT_LINE")
        .env_remove("LRS_LOG_OPENOUT");
    if let Some(capsule) = capsule {
        command.env("LRS_LOADED_CAPSULE", capsule);
    }
    command
}

fn loaded_pdf_helper(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
) -> Output {
    loaded_pdf_command(role, dir, source, format, capsule)
        .output()
        .expect("spawn loaded-format PDF-shell checkpoint helper")
}

fn loaded_pdf_helper_env(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: Option<&Path>,
    name: &str,
    value: &str,
) -> Output {
    let mut command = loaded_pdf_command(role, dir, source, format, capsule);
    command.env(name, value);
    command.output().expect("spawn loaded-format PDF-shell checkpoint helper")
}

fn rewrite_loaded_pdf_capsule(
    path: &Path,
    dest: &Path,
    mutate: impl FnOnce(&mut loaded_pdf::LoadedPdfCapsule),
) {
    let bytes = fs::read(path).expect("read loaded-pdf capsule");
    let mut capsule =
        loaded_pdf::decode_loaded_pdf(&bytes).expect("decode loaded-pdf capsule");
    mutate(&mut capsule);
    let encoded =
        loaded_pdf::encode_loaded_pdf(&capsule).expect("encode loaded-pdf capsule");
    fs::write(dest, encoded).expect("write loaded-pdf capsule");
}

fn pdf_object_dict<'a>(
    doc: &'a lopdf::Document,
    object: &'a lopdf::Object,
) -> &'a lopdf::Dictionary {
    match object {
        lopdf::Object::Reference(id) => doc
            .get_dictionary(*id)
            .expect("referenced PDF object is a dictionary"),
        lopdf::Object::Dictionary(dictionary) => dictionary,
        other => panic!("PDF object is not a dictionary: {other:?}"),
    }
}

fn pdf_object_array<'a>(
    doc: &'a lopdf::Document,
    object: &'a lopdf::Object,
) -> &'a Vec<lopdf::Object> {
    match object {
        lopdf::Object::Reference(id) => doc
            .get_object(*id)
            .expect("referenced PDF object exists")
            .as_array()
            .expect("referenced PDF object is an array"),
        lopdf::Object::Array(array) => array,
        other => panic!("PDF object is not an array: {other:?}"),
    }
}

fn assert_uri_action(_doc: &lopdf::Document, dictionary: &lopdf::Dictionary) {
    assert_eq!(
        dictionary.get(b"S").expect("action has /S").as_name().unwrap(),
        b"URI".as_slice(),
        "action is not a URI action"
    );
    assert_eq!(
        dictionary
            .get(b"URI")
            .expect("action has /URI")
            .as_str()
            .unwrap(),
        b"https://example.invalid/".as_slice(),
        "URI action target differs"
    );
}

fn pdf_literal_strings(content: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < content.len() {
        if content[index] != b'(' {
            index += 1;
            continue;
        }
        index += 1;
        let mut depth = 1usize;
        while index < content.len() && depth > 0 {
            match content[index] {
                b'\\' => {
                    index += 1;
                    if index >= content.len() {
                        break;
                    }
                    out.push(content[index]);
                    index += 1;
                }
                b'(' => {
                    depth += 1;
                    out.push(b'(');
                    index += 1;
                }
                b')' => {
                    depth -= 1;
                    if depth > 0 {
                        out.push(b')');
                    }
                    index += 1;
                }
                byte => {
                    out.push(byte);
                    index += 1;
                }
            }
        }
    }
    out
}

/// Parse the actual PDF and verify the startup OpenAction and link annotation
/// are real action dictionaries, not just raw byte equality.
fn assert_pdf_shell_semantics(bytes: &[u8]) -> String {
    assert!(bytes.starts_with(b"%PDF-1.7"), "unexpected PDF header");
    let doc = lopdf::Document::load_mem(bytes).expect("parse resumed PDF");
    let catalog = doc.catalog().expect("PDF catalog");
    let openaction = catalog
        .get(b"OpenAction")
        .expect("catalog has /OpenAction");
    let action = pdf_object_dict(&doc, openaction);
    assert_uri_action(&doc, action);
    assert!(
        doc.objects.values().any(|object| matches!(
            object,
            lopdf::Object::Stream(stream)
                if stream.dict.get(b"Type").ok().and_then(|value| value.as_name().ok())
                    == Some(b"ObjStm".as_slice())
        )),
        "PDF has no /ObjStm container"
    );

    let mut link_checked = false;
    let mut content_text = Vec::new();
    for page in doc.get_pages().values() {
        let page_dict = doc.get_dictionary(*page).expect("page dictionary");
        content_text.extend(doc.get_page_content(*page).expect("decompressed page content"));
        let Ok(annots) = page_dict.get(b"Annots") else {
            continue;
        };
        for annot in pdf_object_array(&doc, annots) {
            let annot_dict = pdf_object_dict(&doc, annot);
            let subtype = annot_dict
                .get(b"Subtype")
                .and_then(|value| value.as_name())
                .unwrap_or_default();
            if subtype == b"Link" {
                let action = annot_dict
                    .get(b"A")
                    .expect("link annotation has /A");
                assert_uri_action(&doc, pdf_object_dict(&doc, action));
                link_checked = true;
            }
        }
    }
    assert!(link_checked, "PDF has no URI link annotation");
    let literal_text = pdf_literal_strings(&content_text);
    assert!(
        literal_text
            .windows(b"SAVED-MACRO".len())
            .any(|window| window == b"SAVED-MACRO"),
        "saved macro text is not in the page content"
    );
    assert!(
        literal_text.windows(4).any(|window| window == b"4242"),
        "saved register value is not in the page content"
    );
    format!(
        "pages={} objects={} openaction=valid link=valid saved_macro/register=valid",
        doc.get_pages().len(),
        doc.objects.len()
    )
}

fn assert_loaded_pdf_failure(
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: &Path,
    needle: &str,
    captured_log: &[u8],
    captured_aux: &[u8],
) {
    let rejected = loaded_pdf_helper(
        "resume-pdf-loaded-fresh",
        dir,
        source,
        format,
        Some(capsule),
    );
    assert_eq!(
        rejected.status.code(),
        Some(40),
        "expected refusal `{needle}`, got stdout={} stderr={}",
        String::from_utf8_lossy(&rejected.stdout),
        stderr(&rejected)
    );
    assert!(
        stderr(&rejected).contains(needle),
        "expected refusal `{needle}`, got: {}",
        stderr(&rejected)
    );
    assert!(!dir.join("article.pdf").exists(), "refusal happened after PDF creation");
    assert_eq!(read(&dir.join("article.log")), captured_log, "log changed");
    assert_eq!(read(&dir.join("article.aux")), captured_aux, "aux changed");
    eprintln!("PDF-REFUSAL-OK: {needle}");
}

/// Primary V10 proof.  The new valid-action generic article runs once
/// uninterrupted, then captures at the natural pre-first-shipout boundary in
/// its own OS process and exits with no PDF.  A fresh tracked VM/Host resumes
/// from the capsule plus the unchanged current source and genuine format,
/// applies the owned PDF runtime, and must reproduce the complete log/PDF/aux
/// exactly.  The final PDF is parsed to verify the startup action and link
/// annotation are real dictionaries, not merely equal bytes.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_pdf_shell_independent_process_resume() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-pdf-shell");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, LATEX_LOADED_PDF_SHELL).expect("write PDF-shell fixture");

    let baseline_dir = make_job_dir(&root, "baseline");
    fs::copy(&source, baseline_dir.join("article.tex")).expect("copy baseline fixture");
    let baseline = loaded_pdf_helper("run", &baseline_dir, &source, &format, None);
    require_success(&baseline, "uninterrupted PDF-shell baseline");
    let baseline_log = read(&baseline_dir.join("article.log"));
    let baseline_pdf = read(&baseline_dir.join("article.pdf"));
    let baseline_aux = read(&baseline_dir.join("article.aux"));
    let baseline_semantics = assert_pdf_shell_semantics(&baseline_pdf);
    assert_eq!(count_bytes(&baseline_log, b"PDF-SHELL-PREFIX-ONCE"), 1);
    assert_eq!(count_bytes(&baseline_log, b"This is lrs-vm"), 1);

    let capture_dir = make_job_dir(&root, "capture");
    fs::copy(&source, capture_dir.join("article.tex")).expect("copy capture fixture");
    let capsule_path = capture_dir.join("loaded-pdf.cap");
    let capture = loaded_pdf_helper(
        "capture-pdf-loaded",
        &capture_dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&capture, "V10 capture process");
    assert!(!capture_dir.join("article.pdf").exists(), "capture wrote a PDF");
    let captured_log = read(&capture_dir.join("article.log"));
    let captured_aux = read(&capture_dir.join("article.aux"));
    assert!(
        baseline_log.starts_with(&captured_log),
        "captured log is not a prefix of the uninterrupted log"
    );
    assert!(
        baseline_aux.starts_with(&captured_aux),
        "captured auxiliary is not a prefix of the final auxiliary"
    );
    assert_eq!(count_bytes(&captured_log, b"PDF-SHELL-PREFIX-ONCE"), 1);
    assert_eq!(count_bytes(&captured_aux, b"\\relax"), 1);
    fs::write(capture_dir.join("captured.log"), &captured_log).unwrap();
    fs::write(capture_dir.join("captured.aux"), &captured_aux).unwrap();

    let capsule_bytes = read(&capsule_path);
    let capsule =
        loaded_pdf::decode_loaded_pdf(&capsule_bytes).expect("decode V10 capsule");
    assert_eq!(capsule.magic, loaded_pdf::LOADED_PDF_CAPSULE_MAGIC);
    assert_eq!(capsule.version, loaded_pdf::LOADED_PDF_CAPSULE_VERSION);
    assert_eq!(capsule.profile, loaded_pdf::LOADED_PDF_PROFILE_NAME);
    assert_eq!(
        capsule.profile_version,
        loaded_pdf::LOADED_PDF_PROFILE_VERSION
    );
    assert_eq!(capsule.engine, loaded_pdf::LOADED_PDF_ENGINE_IDENTITY);
    assert_eq!(capsule.boundary.mode, crate::cmd::VMODE);
    assert_eq!(capsule.boundary.total_pages, 0);
    assert!(capsule.boundary.page_head);
    assert_eq!(capsule.pdf.doc.output_name, "article.pdf");
    assert_eq!(capsule.pdf.doc.output_mode, 1);
    assert_eq!(capsule.pdf.doc.decimal_digits, 3);
    assert_eq!(capsule.pdf.doc.compress_level, 9);
    assert_eq!(capsule.pdf.doc.objcompress_level, 2);
    assert_eq!(capsule.pdf.doc.major_version, 1);
    assert_eq!(capsule.pdf.doc.minor_version, 7);
    assert_eq!(capsule.pdf.doc.mag, 1000);
    assert!(!capsule.pdf.doc.digits_frozen);
    assert!(!capsule.pdf.doc.page_settings_frozen);
    assert!(!capsule.pdf.objects.slots.is_empty());
    assert!(capsule.pdf.objects.dest_names.is_empty());
    assert!(capsule.pdf.objects.completed_streams.is_empty());
    assert!(capsule.pdf.objects.write_log.is_empty());
    assert!(capsule.pdf.objects.active_stream.is_some());
    assert!(capsule.pdf.catalog.is_some());
    let openaction = capsule.pdf.openaction.expect("captured openaction");
    let action_index = openaction.0 as usize - 1;
    assert!(
        !capsule.pdf.objects.slots[action_index]
            .body
            .as_deref()
            .expect("action body")
            .is_empty(),
        "captured action body is empty"
    );
    assert!(capsule.pdf.last_link > 0);
    assert!(capsule.pdf.image_config.is_some());
    assert_eq!(capsule.aux.prefix, captured_aux);
    eprintln!(
        "V10 capsule: doc={:?} slots={} active={:?} openaction={:?} last_link={} catalog={:?}",
        capsule.pdf.doc,
        capsule.pdf.objects.slots.len(),
        capsule.pdf.objects.active_stream,
        capsule.pdf.openaction,
        capsule.pdf.last_link,
        capsule.pdf.catalog.map(|reference| reference.index())
    );

    let resume = loaded_pdf_helper(
        "resume-pdf-loaded",
        &capture_dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&resume, "fresh full-load V10 resume");
    assert!(String::from_utf8_lossy(&resume.stdout).contains("RESUME-LOADED-PDF-OK"));
    let resumed_log = read(&capture_dir.join("article.log"));
    let resumed_pdf = read(&capture_dir.join("article.pdf"));
    let resumed_aux = read(&capture_dir.join("article.aux"));
    assert_eq!(resumed_log, baseline_log, "resumed log differs");
    assert_eq!(
        resumed_pdf,
        baseline_pdf,
        "resumed PDF differs: {}",
        diff(&resumed_pdf, &baseline_pdf)
    );
    assert_eq!(resumed_aux, baseline_aux, "resumed aux differs");
    assert_eq!(assert_pdf_shell_semantics(&resumed_pdf), baseline_semantics);
    assert_eq!(count_bytes(&resumed_log, b"PDF-SHELL-PREFIX-ONCE"), 1);
    assert_eq!(count_bytes(&resumed_log, b"This is lrs-vm"), 1);
    eprintln!("V10 full-load fresh resume matches uninterrupted native exactly");

    fs::write(capture_dir.join("article.log"), &captured_log).unwrap();
    fs::write(capture_dir.join("article.aux"), &captured_aux).unwrap();
    fs::remove_file(capture_dir.join("article.pdf")).unwrap();
    let resume_fresh = loaded_pdf_helper(
        "resume-pdf-loaded-fresh",
        &capture_dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&resume_fresh, "fresh prepared V10 resume");
    assert!(String::from_utf8_lossy(&resume_fresh.stdout)
        .contains("RESUME-LOADED-PDF-FRESH-OK"));
    assert_eq!(read(&capture_dir.join("article.log")), baseline_log);
    assert_eq!(read(&capture_dir.join("article.pdf")), baseline_pdf);
    assert_eq!(read(&capture_dir.join("article.aux")), baseline_aux);
    eprintln!("V10 prepared-format fresh resume matches uninterrupted native exactly");

    let old_dir = make_job_dir(&root, "old-v6-refusal");
    fs::copy(&source, old_dir.join("article.tex")).expect("copy old refusal source");
    let old_capsule = old_dir.join("v6.cap");
    let old = loaded_pdf_helper("capture", &old_dir, &source, &format, Some(&old_capsule));
    assert_eq!(old.status.code(), Some(20), "{}", stderr(&old));
    assert!(
        stderr(&old).contains("PDF document runtime already exists"),
        "{}",
        stderr(&old)
    );
    assert!(!old_capsule.exists());
    assert!(!old_dir.join("article.pdf").exists());
    eprintln!("V6 default profile still refuses the PDF-shell runtime");

    let mut results = String::new();
    results.push_str("loaded-format pre-first-shipout PDF-shell fresh-process checkpoint\n");
    results.push_str("independent_processes=true\n");
    results.push_str("same_vm_reuse=false\n");
    results.push_str(&format!(
        "format={} bytes={} sha256={}\n",
        format.display(),
        read(&format).len(),
        hex(&sha256(&read(&format)))
    ));
    results.push_str(&format!(
        "source={} bytes={} sha256={}\n",
        source.display(),
        read(&source).len(),
        hex(&sha256(&read(&source)))
    ));
    results.push_str(&format!("boundary={}\n", capsule.boundary));
    results.push_str(&format!("pdf_semantics={baseline_semantics}\n"));
    results.push_str(&format!(
        "pdf_doc output_name={:?} output_mode={} digits={} compress={} objcompress={} \
         major={} minor={} mag={} digits_frozen={} page_settings_frozen={}\n",
        capsule.pdf.doc.output_name,
        capsule.pdf.doc.output_mode,
        capsule.pdf.doc.decimal_digits,
        capsule.pdf.doc.compress_level,
        capsule.pdf.doc.objcompress_level,
        capsule.pdf.doc.major_version,
        capsule.pdf.doc.minor_version,
        capsule.pdf.doc.mag,
        capsule.pdf.doc.digits_frozen,
        capsule.pdf.doc.page_settings_frozen
    ));
    results.push_str(&format!(
        "objects slots={} active={:?} catalog={:?} openaction={:?} last_link={} image_config={:?}\n",
        capsule.pdf.objects.slots.len(),
        capsule.pdf.objects.active_stream,
        capsule.pdf.catalog.map(|reference| reference.index()),
        capsule.pdf.openaction,
        capsule.pdf.last_link,
        capsule.pdf.image_config
    ));
    results.push_str(&format!(
        "capsule bytes={} sha256={}\n",
        capsule_bytes.len(),
        hex(&sha256(&capsule_bytes))
    ));
    results.push_str(&format!(
        "captured_log bytes={} sha256={}\n",
        captured_log.len(),
        hex(&sha256(&captured_log))
    ));
    results.push_str(&format!(
        "captured_aux_prefix bytes={} sha256={} hex={}\n",
        captured_aux.len(),
        hex(&sha256(&captured_aux)),
        hex(&captured_aux)
    ));
    results.push_str(&format!(
        "final_log bytes={} sha256={}\n",
        resumed_log.len(),
        hex(&sha256(&resumed_log))
    ));
    results.push_str(&format!(
        "final_pdf bytes={} sha256={}\n",
        resumed_pdf.len(),
        hex(&sha256(&resumed_pdf))
    ));
    results.push_str(&format!(
        "final_aux bytes={} sha256={}\n",
        resumed_aux.len(),
        hex(&sha256(&resumed_aux))
    ));
    results.push_str(&format!("evidence_root={}\n", root.display()));
    fs::write(root.join("RESULTS.txt"), &results).expect("write V10 RESULTS.txt");
    println!("{results}");
}

fn run_loaded_pdf_capsule_case(
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule_path: &Path,
    label: &str,
    needle: &str,
    captured_log: &[u8],
    captured_aux: &[u8],
    mutate: impl FnOnce(&mut loaded_pdf::LoadedPdfCapsule),
) {
    let mutated = dir.join(format!("{label}.cap"));
    rewrite_loaded_pdf_capsule(capsule_path, &mutated, mutate);
    assert_loaded_pdf_failure(dir, source, format, &mutated, needle, captured_log, captured_aux);
}

// Rebuild the saved State without changing the independent PDF-runtime DTO.
fn edit_pdf_capsule_state(capsule: &mut loaded_pdf::LoadedPdfCapsule, f: impl FnOnce(&mut State)) {
    let replacement = crate::snapshot::FormatState::capture(State::new(3, true));
    let saved = std::mem::replace(&mut capsule.state, replacement);
    let mut state = saved.restore().expect("restore genuine test State");
    f(&mut state);
    capsule.state = crate::snapshot::FormatState::capture(state);
}

/// Semantic negative controls on the actual captured V10 State/runtime.  Each
/// mutation is re-framed with a recomputed digest so the semantic checks, not
/// the integrity hash, own the refusal.  One stale-digest case verifies the
/// hash itself.  The same capsule's fresh route is then exercised through an
/// injected append-acquisition failure and same-VM retry, and a late unrecorded
/// lookup proves prefix restoration and output cleanup.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_pdf_shell_negatives_and_retry_are_fail_closed() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-pdf-shell-negative");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, LATEX_LOADED_PDF_SHELL).expect("write PDF-shell fixture");

    let baseline_dir = make_job_dir(&root, "baseline");
    fs::copy(&source, baseline_dir.join("article.tex")).expect("copy baseline fixture");
    let baseline = loaded_pdf_helper("run", &baseline_dir, &source, &format, None);
    require_success(&baseline, "negative-control native baseline");
    let baseline_log = read(&baseline_dir.join("article.log"));
    let baseline_pdf = read(&baseline_dir.join("article.pdf"));
    let baseline_aux = read(&baseline_dir.join("article.aux"));

    let dir = make_job_dir(&root, "capture");
    fs::copy(&source, dir.join("article.tex")).expect("copy capture fixture");
    let capsule_path = dir.join("loaded-pdf.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-pdf-loaded",
            &dir,
            &source,
            &format,
            Some(&capsule_path),
        ),
        "negative-control capture",
    );
    let captured_log = read(&dir.join("article.log"));
    let captured_aux = read(&dir.join("article.aux"));
    assert!(!dir.join("article.pdf").exists());

    for owner in ["action", "attr", "annot", "dest", "raw"] {
        run_loaded_pdf_capsule_case(&dir, &source, &format, &capsule_path,
            &format!("pending-token-{owner}"), "State PDF token list",
            &captured_log, &captured_aux, |capsule| {
                let bad = TokenList::new(vec![Token::cs(crate::ids::CsId(10_000_000))]);
                edit_pdf_capsule_state(capsule, |state| {
                    if owner == "raw" {
                        state.pdf_objects.add_raw(crate::pdf::object::RawObjectDef {
                            stream: false, attr: None, file: false, data: bad,
                        });
                        return;
                    }
                    let id = state.nodes.live_nodes().find_map(|(id, node)| {
                        matches!(node, Node::Whatsit(crate::nodes::Whatsit::Pdf(
                            crate::nodes::PdfWhatsit::StartLink { .. }))).then_some(id)
                    }).expect("pending link");
                    let Node::Whatsit(crate::nodes::Whatsit::Pdf(link)) = state.nodes.get_mut(id).unwrap() else { unreachable!() };
                    if let crate::nodes::PdfWhatsit::StartLink { object, width, height, depth, geometry, attr, action } = link {
                        match owner {
                            "action" => action.kind = crate::pdf::link::PdfActionKind::User { tokens: bad },
                            "attr" => *attr = Some(bad),
                            "annot" => *link = crate::nodes::PdfWhatsit::Annot { object: *object, width: *width, height: *height, depth: *depth, geometry: geometry.clone(), data: bad },
                            "dest" => {
                                let dest = crate::nodes::PdfWhatsit::Dest {
                                    id: crate::pdf::link::PdfDestId::Name(bad),
                                    dest_type: crate::pdf::link::PdfDestType::Xyz, zoom: None,
                                    width: 0, height: 0, depth: 0,
                                };
                                state.nodes.alloc(Node::Whatsit(crate::nodes::Whatsit::Pdf(dest)));
                            }
                            _ => unreachable!(),
                        }
                    }
                });
                if owner == "annot" { capsule.pdf.last_link = 0; }
                if owner == "raw" {
                    capsule.pdf.objects.slots.push(crate::pdf::object::PdfObjectRuntimeSlot {
                        body: None, used: false, scheduled: false, rejected: false, os: None,
                    });
                }
                loaded_pdf::refresh_pdf_shell_digest(capsule);
            });
    }
    for annot in [false, true] {
        run_loaded_pdf_capsule_case(&dir, &source, &format, &capsule_path,
            if annot { "annot-container" } else { "link-container" },
            "claims active object-stream container", &captured_log, &captured_aux, |capsule| {
                let container = capsule.pdf.objects.active_stream.as_ref().unwrap().0;
                edit_pdf_capsule_state(capsule, |state| {
                    let id = state.nodes.live_nodes().find_map(|(id,node)| matches!(node,
                        Node::Whatsit(crate::nodes::Whatsit::Pdf(crate::nodes::PdfWhatsit::StartLink { .. }))).then_some(id)).unwrap();
                    let Node::Whatsit(crate::nodes::Whatsit::Pdf(link)) = state.nodes.get_mut(id).unwrap() else { unreachable!() };
                    let crate::nodes::PdfWhatsit::StartLink { object, width, height, depth, geometry, .. } = link else { unreachable!() };
                    *object = container;
                    if annot { *link = crate::nodes::PdfWhatsit::Annot { object: container, width: *width, height: *height, depth: *depth, geometry: geometry.clone(), data: TokenList::default() }; }
                });
                capsule.pdf.last_link = if annot { 0 } else { container.0 as i32 };
                loaded_pdf::refresh_pdf_shell_digest(capsule);
            });
    }
    run_loaded_pdf_capsule_case(&dir, &source, &format, &capsule_path,
        "off-page-pdf", "outside the unshipped page list", &captured_log, &captured_aux, |capsule| {
            edit_pdf_capsule_state(capsule, |state| {
                state.nodes.alloc(Node::Whatsit(crate::nodes::Whatsit::Pdf(crate::nodes::PdfWhatsit::Literal {
                    late: false, mode: crate::nodes::LiteralMode::SetOrigin, tokens: TokenList::default(),
                })));
            });
        });
    run_loaded_pdf_capsule_case(&dir, &source, &format, &capsule_path,
        "duplicate-pending-writer", "claim the same object", &captured_log, &captured_aux, |capsule| {
            edit_pdf_capsule_state(capsule, |state| {
                let node = state.nodes.live_nodes().find_map(|(_,node)| matches!(node,
                    Node::Whatsit(crate::nodes::Whatsit::Pdf(crate::nodes::PdfWhatsit::StartLink { .. }))).then_some(node.clone())).unwrap();
                state.nodes.alloc(node);
            });
        });
    // Genuine non-page owner: a retained box whose literal would be used later.
    let boxed_source = root.join("src/boxed.tex");
    let boxed_text = LATEX_LOADED_PDF_SHELL.replace("\\savedcount=4242", "\\savedcount=4242\n\\setbox0=\\hbox{\\pdfliteral{q Q}boxed}")
        .replace("Second paragraph", "\\box0 Second paragraph");
    fs::write(&boxed_source, boxed_text).unwrap();
    let boxed_native_dir = make_job_dir(&root, "boxed-native");
    require_success(&loaded_pdf_helper("run", &boxed_native_dir, &boxed_source, &format, None), "boxed native");
    let boxed_dir = make_job_dir(&root, "boxed-capture");
    let boxed_cap = boxed_dir.join("boxed.cap");
    let boxed = loaded_pdf_helper("capture-pdf-loaded", &boxed_dir, &boxed_source, &format, Some(&boxed_cap));
    assert_eq!(boxed.status.code(), Some(20), "{}", stderr(&boxed));
    assert!(stderr(&boxed).contains("outside the unshipped page list"), "{}", stderr(&boxed));
    assert!(!boxed_cap.exists());
    assert!(!boxed_dir.join("article.pdf").exists());

    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "body-missing",
        "complete body",
        &captured_log,
        &captured_aux,
        |capsule| {
            let index = capsule.pdf.openaction.unwrap().0 as usize - 1;
            capsule.pdf.objects.slots[index].body = None;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "body-unused",
        "not marked used",
        &captured_log,
        &captured_aux,
        |capsule| {
            let index = capsule.pdf.openaction.unwrap().0 as usize - 1;
            capsule.pdf.objects.slots[index].used = false;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "slot-scheduled",
        "scheduled",
        &captured_log,
        &captured_aux,
        |capsule| {
            let index = capsule.pdf.openaction.unwrap().0 as usize - 1;
            capsule.pdf.objects.slots[index].scheduled = true;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "slot-kind",
        "kind Font",
        &captured_log,
        &captured_aux,
        |capsule| {
            let index = capsule.pdf.openaction.unwrap().0 as usize - 1;
            capsule.state.pdf_objects.slots[index].kind = crate::pdf::PdfObjectKind::Font;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "slot-defined",
        "defined=true",
        &captured_log,
        &captured_aux,
        |capsule| {
            let index = capsule.pdf.openaction.unwrap().0 as usize - 1;
            capsule.state.pdf_objects.slots[index].defined = true;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "container-live",
        "complete body",
        &captured_log,
        &captured_aux,
        |capsule| {
            let container = capsule.pdf.objects.active_stream.as_ref().unwrap().0;
            let index = container.0 as usize - 1;
            capsule.pdf.objects.slots[index].used = true;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "member-duplicate",
        "twice",
        &captured_log,
        &captured_aux,
        |capsule| {
            let member = capsule.pdf.objects.active_stream.as_ref().unwrap().1[0];
            capsule.pdf.objects.active_stream.as_mut().unwrap().1.push(member);
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "member-range",
        "out-of-range",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.objects.active_stream.as_mut().unwrap().1[0] =
                crate::pdf::PdfObjId(999);
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "member-index",
        "membership",
        &captured_log,
        &captured_aux,
        |capsule| {
            let index = capsule.pdf.openaction.unwrap().0 as usize - 1;
            let container = capsule.pdf.objects.slots[index].os.unwrap().0;
            capsule.pdf.objects.slots[index].os = Some((container, 1, false));
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "self-container",
        "container",
        &captured_log,
        &captured_aux,
        |capsule| {
            let action = capsule.pdf.openaction.unwrap();
            capsule.pdf.objects.active_stream = Some((action, vec![action]));
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "completed-stream",
        "completed object streams",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.objects.completed_streams.push((
                crate::pdf::PdfObjId(2),
                vec![crate::pdf::PdfObjId(1)],
                9,
            ));
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "write-log",
        "write-log",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule
                .pdf
                .objects
                .write_log
                .push(crate::pdf::object::PdfObjectWriteRecord::Object(
                    crate::pdf::PdfObjId(1),
                ));
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "dest-names",
        "named-destination",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.objects.dest_names.push((
                b"x".to_vec(),
                capsule.pdf.openaction.unwrap(),
            ));
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "openaction-range",
        "outside the persistent table",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.openaction = Some(crate::pdf::PdfObjId(999));
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "last-link",
        "last StartLink",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.last_link = 0;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "output-name",
        "validated job output",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.doc.output_name = "other.pdf".to_string();
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "pdf-version",
        "below 1",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.doc.major_version = 0;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "freeze-order",
        "without freezing",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.doc.page_settings_frozen = true;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "image-table",
        "image table/counters",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.state.pdf_images.last = 1;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "unknown-cs",
        "outside the restored eqtb",
        &captured_log,
        &captured_aux,
        |capsule| {
            let mut capture = crate::ids::TokenCapture::new();
            let reference = capture.intern(&crate::ids::TokenList::new(vec![
                crate::token::Token::cs(crate::ids::CsId(10_000_000)),
            ]));
            capsule.pdf_tokens = capture.into_table();
            capsule.pdf.catalog = Some(reference);
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "missing-token",
        "token",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf_tokens = crate::ids::TokenCapture::new().into_table();
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "image-config",
        "image configuration is missing",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.image_config = None;
            loaded_pdf::refresh_pdf_shell_digest(capsule);
        },
    );
    run_loaded_pdf_capsule_case(
        &dir,
        &source,
        &format,
        &capsule_path,
        "stale-digest",
        "digest does not match",
        &captured_log,
        &captured_aux,
        |capsule| {
            capsule.pdf.last_link = 0;
        },
    );

    let geometry_dir = make_job_dir(&root, "geometry");
    fs::copy(&source, geometry_dir.join("article.tex")).expect("copy geometry fixture");
    let geometry_capsule = geometry_dir.join("geometry.cap");
    let geometry = loaded_pdf_helper(
        "capture-pdf-loaded-geometry",
        &geometry_dir,
        &source,
        &format,
        Some(&geometry_capsule),
    );
    assert_eq!(geometry.status.code(), Some(20), "{}", stderr(&geometry));
    assert!(
        stderr(&geometry).contains("scan-time dimensions"),
        "{}",
        stderr(&geometry)
    );
    assert!(!geometry_capsule.exists());
    assert!(!geometry_dir.join("article.pdf").exists());

    let retry = loaded_pdf_helper(
        "resume-pdf-loaded-fresh-retry",
        &dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&retry, "V10 same-VM append failure and retry");
    assert!(String::from_utf8_lossy(&retry.stdout).contains("RESUME-LOADED-PDF-FRESH-OK"));
    assert_eq!(read(&dir.join("article.log")), baseline_log);
    assert_eq!(read(&dir.join("article.pdf")), baseline_pdf);
    assert_eq!(read(&dir.join("article.aux")), baseline_aux);

    fs::write(dir.join("article.log"), &captured_log).unwrap();
    fs::write(dir.join("article.aux"), &captured_aux).unwrap();
    fs::remove_file(dir.join("article.pdf")).unwrap();
    fs::write(dir.join("keep.txt"), b"UNRELATED EXISTING FILE\n").unwrap();
    let late_source_dir = root.join("late-src");
    fs::create_dir_all(&late_source_dir).unwrap();
    let late_source = late_source_dir.join("article.tex");
    let late_text = LATEX_LOADED_PDF_SHELL.replacen(
        "|\nSecond paragraph",
        "|\n\\openin1=late-unknown-lookup.tex \\closein1\nSecond paragraph",
        1,
    );
    fs::write(&late_source, late_text).unwrap();
    let late_dir = make_job_dir(&root, "late");
    fs::copy(&late_source, late_dir.join("article.tex")).unwrap();
    let late_capsule = late_dir.join("late.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-pdf-loaded",
            &late_dir,
            &late_source,
            &format,
            Some(&late_capsule),
        ),
        "late-lookup capture",
    );
    let late_log = read(&late_dir.join("article.log"));
    let late_aux = read(&late_dir.join("article.aux"));
    fs::write(late_dir.join("keep.txt"), b"UNRELATED EXISTING FILE\n").unwrap();
    let late = loaded_pdf_helper(
        "resume-pdf-loaded-fresh",
        &late_dir,
        &late_source,
        &format,
        Some(&late_capsule),
    );
    assert_eq!(late.status.code(), Some(40), "{}", stderr(&late));
    assert!(
        stderr(&late).contains("unrecorded continuation lookup"),
        "{}",
        stderr(&late)
    );
    assert_eq!(read(&late_dir.join("article.log")), late_log);
    assert_eq!(read(&late_dir.join("article.aux")), late_aux);
    assert!(!late_dir.join("article.pdf").exists());
    assert_eq!(
        read(&late_dir.join("keep.txt")),
        b"UNRELATED EXISTING FILE\n"
    );

    let mut results = String::new();
    results.push_str("V10 semantic negatives and rollback\n");
    results.push_str("semantic_cases=32\n");
    results.push_str("geometry_capture_refusal=true\n");
    results.push_str("same_vm_append_failure_retry=true\n");
    results.push_str(&format!(
        "native_log bytes={} sha256={}\n",
        baseline_log.len(),
        hex(&sha256(&baseline_log))
    ));
    results.push_str(&format!(
        "native_pdf bytes={} sha256={}\n",
        baseline_pdf.len(),
        hex(&sha256(&baseline_pdf))
    ));
    results.push_str(&format!(
        "native_aux bytes={} sha256={}\n",
        baseline_aux.len(),
        hex(&sha256(&baseline_aux))
    ));
    results.push_str(&format!("evidence_root={}\n", root.display()));
    fs::write(root.join("RESULTS-NEGATIVE.txt"), &results).expect("write negative results");
    println!("{results}");
}

const PARA_UNMARKED: &str = include_str!(
    "../../../../docs/trial/loaded-open-paragraph-v9-2026-11-14/fixtures/case-v9-unmarked.tex"
);
const PARA_MARKED: &str = include_str!(
    "../../../../docs/trial/loaded-open-paragraph-v9-2026-11-14/fixtures/case-v9-marked.tex"
);
const PARA_EDITED: &str = include_str!(
    "../../../../docs/trial/loaded-open-paragraph-v9-2026-11-14/fixtures/case-v9-edited.tex"
);

fn para_late_lookup_source() -> String {
    PARA_MARKED.replacen(
        "|\n\\newpage",
        "|\n\\openin1=late-unknown-lookup.tex \\closein1\n\\newpage",
        1,
    )
}

/// Primary V9 proof.  Native memoir pass 1 creates the genuine auxiliary;
/// capture pass 2 reads it, records the V8 input baseline, and exits the OS
/// process at the still-open first paragraph.  A fresh tracked VM resumes the
/// exact State plus per-level context and reproduces the complete clean
/// second pass.  A single unread-suffix edit then appends plain text to the
/// same open paragraph and must match a clean edited pass 2 built from the
/// same pass-1 auxiliary.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_para_open_paragraph_second_pass_edit() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    assert_eq!(
        hex(&sha256(PARA_UNMARKED.as_bytes())),
        "c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df",
        "diagnostic copy is not the pinned memoir source"
    );
    let root = test_root("loaded-para-open-paragraph");
    let source = root.join("src").join("trims-example.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, PARA_UNMARKED).expect("write unmarked pass1 source");

    let pass1_dir = make_job_dir(&root, "pass1-native");
    fs::copy(&source, pass1_dir.join("trims-example.tex")).expect("copy pass1 source");
    let pass1 = loaded_para_helper(
        "run",
        &pass1_dir,
        &pass1_dir.join("trims-example.tex"),
        &format,
        None,
    );
    require_success(&pass1, "native memoir first pass");
    let pass1_aux = read(&pass1_dir.join("trims-example.aux"));
    assert!(!pass1_aux.is_empty(), "native pass 1 produced an empty aux");

    fs::write(&source, PARA_MARKED).expect("write marked pass2 source");

    // Marked/unmarked PDF/aux equality with identical typeset material.
    let unmarked_dir = make_job_dir(&root, "pass2-unmarked");
    fs::copy(&pass1_dir.join("trims-example.aux"), unmarked_dir.join("trims-example.aux"))
        .expect("seed unmarked aux");
    let unmarked_path = unmarked_dir.join("trims-example.tex");
    fs::write(&unmarked_path, PARA_UNMARKED).expect("write unmarked control source");
    let unmarked = loaded_para_helper("run", &unmarked_dir, &unmarked_path, &format, None);
    require_success(&unmarked, "unmarked pass 2 control");
    let unmarked_pdf = read(&unmarked_dir.join("trims-example.pdf"));
    let unmarked_aux = read(&unmarked_dir.join("trims-example.aux"));

    // Clean marked original pass 2 from the same pass-1 auxiliary.
    let original2_dir = make_job_dir(&root, "pass2-original");
    fs::copy(&pass1_dir.join("trims-example.aux"), original2_dir.join("trims-example.aux"))
        .expect("seed original pass1 aux");
    let original2 = loaded_para_helper("run", &original2_dir, &source, &format, None);
    require_success(&original2, "clean marked original second pass");
    let original2_log = read(&original2_dir.join("trims-example.log"));
    let original2_pdf = read(&original2_dir.join("trims-example.pdf"));
    let original2_aux = read(&original2_dir.join("trims-example.aux"));
    assert_eq!(original2_pdf, unmarked_pdf, "marked PDF differs from unmarked");
    assert_eq!(original2_aux, unmarked_aux, "marked aux differs from unmarked");

    // Capture the natural boundary in a separate process.
    let capture_dir = make_job_dir(&root, "pass2-capture");
    fs::copy(&pass1_dir.join("trims-example.aux"), capture_dir.join("trims-example.aux"))
        .expect("seed capture pass1 aux");
    let capsule_path = capture_dir.join("loaded-para.cap");
    let capture = loaded_para_helper(
        "capture-para-loaded",
        &capture_dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&capture, "V9 open-paragraph capture");
    assert!(!capture_dir.join("trims-example.pdf").exists(), "capture wrote a PDF");
    let captured_log = read(&capture_dir.join("trims-example.log"));
    let captured_aux = read(&capture_dir.join("trims-example.aux"));
    assert_ne!(captured_aux, pass1_aux, "capture did not truncate the pass1 aux");
    assert!(
        original2_aux.starts_with(&captured_aux),
        "captured NEW output prefix is not a prefix of the final aux"
    );
    let capsule_bytes = read(&capsule_path);
    let capsule =
        loaded_para::decode_loaded_para(&capsule_bytes).expect("decode V9 capsule");
    assert_eq!(capsule.magic, loaded_para::LOADED_PARA_CAPSULE_MAGIC);
    assert_eq!(capsule.version, loaded_para::LOADED_PARA_CAPSULE_VERSION);
    assert_eq!(capsule.profile, loaded_para::LOADED_PARA_PROFILE_NAME);
    assert_eq!(capsule.profile_version, loaded_para::LOADED_PARA_PROFILE_VERSION);
    assert_eq!(capsule.engine, loaded_para::LOADED_PARA_ENGINE_IDENTITY);
    assert_eq!(capsule.aux_input.bytes, pass1_aux, "input baseline is not pass1 aux");
    assert_eq!(capsule.aux_input.sha256, sha256(&pass1_aux));
    assert!(capsule.aux_input.read_seq < capsule.aux_input.open_seq);
    assert_eq!(capsule.aux_input.open_stream, capsule.aux.id);
    assert_eq!(capsule.aux_input.path, capsule.aux.path);
    assert_eq!(capsule.boundary.mode, crate::cmd::HMODE);
    assert_eq!(capsule.boundary.nest_levels, 1);
    assert_eq!(capsule.boundary.current.mode, crate::cmd::HMODE);
    assert!(capsule.boundary.current.head_present);
    assert!(capsule.boundary.current.tail_present);
    assert_eq!(capsule.boundary.current.clang, 0);
    assert!(!capsule.boundary.current.delim_present);
    assert_eq!(capsule.boundary.saved.len(), 1);
    assert_eq!(capsule.boundary.saved[0].mode, crate::cmd::VMODE);
    assert!(!capsule.boundary.saved[0].head_present);
    assert!(!capsule.boundary.saved[0].tail_present);
    assert_eq!(capsule.boundary.page_contents, crate::nodes::PAGE_EMPTY);
    assert_eq!(capsule.boundary.total_pages, 0);
    assert!(capsule.boundary.page_head);
    assert!(capsule.boundary.paragraph_nodes > 0);
    assert!(capsule.raw_phases.contains(&crate::RawFileObservationPhase::AuxInputBaseline));
    assert!(!capsule.raw_phases.contains(&crate::RawFileObservationPhase::AuxOwnedOutput));
    assert_eq!(capsule.aux.prefix, captured_aux);
    assert_eq!(capsule.prefix.sha256, sha256(&PARA_MARKED.as_bytes()[..capsule.prefix.len as usize]));
    eprintln!(
        "V9 capsule: input={}B output={}B line={} paragraph_nodes={} boundary={}",
        capsule.aux_input.len,
        capsule.aux.len,
        capsule.prefix.next_line,
        capsule.boundary.paragraph_nodes,
        capsule.boundary
    );

    // Original fresh-process resume in the capture directory.
    let resume = loaded_para_helper(
        "resume-para-loaded-fresh",
        &capture_dir,
        &source,
        &format,
        Some(&capsule_path),
    );
    require_success(&resume, "fresh V9 original resume");
    assert!(String::from_utf8_lossy(&resume.stdout).contains("RESUME-LOADED-PARA-FRESH-OK"));
    let resumed_log = read(&capture_dir.join("trims-example.log"));
    let resumed_pdf = read(&capture_dir.join("trims-example.pdf"));
    let resumed_aux = read(&capture_dir.join("trims-example.aux"));
    assert_eq!(resumed_log, original2_log, "resumed log differs: {}", diff(&resumed_log, &original2_log));
    assert_eq!(resumed_pdf, original2_pdf, "resumed PDF differs: {}", diff(&resumed_pdf, &original2_pdf));
    assert_eq!(resumed_aux, original2_aux, "resumed aux differs: {}", diff(&resumed_aux, &original2_aux));
    assert_eq!(count_bytes(&resumed_log, b"PENDING-PREFIX-ONCE"), 1);
    assert_eq!(count_bytes(&resumed_log, b"PENDING-REPLAYED-EVERYJOB"), 0);
    assert_eq!(count_bytes(&resumed_log, b"This is lrs-vm"), 1);
    eprintln!("V9 original fresh resume matches clean pass 2 in log/PDF/aux");

    // One real unread-suffix edit: append plain current-font text after the
    // marker and before the implicit \par in \newpage.  The marker line and
    // every consumed/buffered byte stay unchanged.
    assert_eq!(&PARA_EDITED.as_bytes()[..capsule.prefix.len as usize], &PARA_MARKED.as_bytes()[..capsule.prefix.len as usize]);
    fs::write(&source, PARA_EDITED).expect("apply single unread-suffix edit");

    // Clean edited pass 2 from the SAME genuine pass-1 auxiliary.
    let clean_dir = make_job_dir(&root, "pass2-clean-edited");
    fs::copy(&pass1_dir.join("trims-example.aux"), clean_dir.join("trims-example.aux"))
        .expect("seed clean edited pass1 aux");
    let clean = loaded_para_helper("run", &clean_dir, &source, &format, None);
    require_success(&clean, "clean edited second pass");
    let clean_log = read(&clean_dir.join("trims-example.log"));
    let clean_pdf = read(&clean_dir.join("trims-example.pdf"));
    let clean_aux = read(&clean_dir.join("trims-example.aux"));
    assert_ne!(original2_pdf, clean_pdf, "edit did not change the PDF");

    // A second capture process from the same pass-1 auxiliary, then resume
    // from its captured NEW output prefix using only the capsule and the
    // current edited source.
    let edit_capture_dir = make_job_dir(&root, "pass2-capture-edit");
    fs::copy(&pass1_dir.join("trims-example.aux"), edit_capture_dir.join("trims-example.aux"))
        .expect("seed edit capture pass1 aux");
    let edit_capsule_path = edit_capture_dir.join("loaded-para.cap");
    fs::write(&source, PARA_MARKED).expect("restore original source before capture");
    let edit_capture = loaded_para_helper(
        "capture-para-loaded",
        &edit_capture_dir,
        &source,
        &format,
        Some(&edit_capsule_path),
    );
    require_success(&edit_capture, "V9 capture before edit");
    let pre_edit_capsule = read(&edit_capsule_path);
    fs::write(&source, PARA_EDITED).expect("edit unread suffix after capture exited");
    // Resume the unchanged original-source capsule against the actual edit.
    let edit_resume = loaded_para_helper(
        "resume-para-loaded-fresh",
        &edit_capture_dir,
        &source,
        &format,
        Some(&edit_capsule_path),
    );
    require_success(&edit_resume, "fresh V9 edited resume");
    assert_eq!(read(&edit_capsule_path), pre_edit_capsule, "resume changed capsule bytes");
    let edited_log = read(&edit_capture_dir.join("trims-example.log"));
    let edited_pdf = read(&edit_capture_dir.join("trims-example.pdf"));
    let edited_aux = read(&edit_capture_dir.join("trims-example.aux"));
    assert_eq!(edited_log, clean_log, "edited resumed log differs: {}", diff(&edited_log, &clean_log));
    assert_eq!(edited_pdf, clean_pdf, "edited resumed PDF differs: {}", diff(&edited_pdf, &clean_pdf));
    assert_eq!(edited_aux, clean_aux, "edited resumed aux differs: {}", diff(&edited_aux, &clean_aux));
    assert_ne!(original2_pdf, edited_pdf);
    assert_ne!(original2_aux, edited_aux);
    assert_eq!(count_bytes(&edited_log, b"PENDING-PREFIX-ONCE"), 1);
    assert_eq!(count_bytes(&edited_log, b"PENDING-REPLAYED-EVERYJOB"), 0);
    eprintln!("V9 edited fresh resume matches clean edited pass 2 in log/PDF/aux");

    // Same-VM append failure must leave the fresh VM and captured files
    // unchanged, then retry the exact same capsule successfully.
    let retry_dir = make_job_dir(&root, "pass2-capture-retry");
    fs::copy(&pass1_dir.join("trims-example.aux"), retry_dir.join("trims-example.aux"))
        .expect("seed retry aux");
    let retry_capsule = retry_dir.join("loaded-para.cap");
    let retry_capture = loaded_para_helper(
        "capture-para-loaded",
        &retry_dir,
        &source,
        &format,
        Some(&retry_capsule),
    );
    require_success(&retry_capture, "V9 retry capture");
    let retry = loaded_para_helper(
        "resume-para-loaded-fresh-retry",
        &retry_dir,
        &source,
        &format,
        Some(&retry_capsule),
    );
    require_success(&retry, "V9 append-failure retry");
    assert!(stderr(&retry).contains("PARA-FRESH-APPEND-FAILURE-UNCHANGED"));
    assert_eq!(read(&retry_dir.join("trims-example.log")), clean_log);
    assert_eq!(read(&retry_dir.join("trims-example.pdf")), clean_pdf);
    assert_eq!(read(&retry_dir.join("trims-example.aux")), clean_aux);

    // Late unrecorded lookup: rollback restores the captured NEW aux/log
    // prefix, removes only attempt outputs, and keeps unrelated files.
    let late_dir = make_job_dir(&root, "pass2-capture-late");
    fs::copy(&pass1_dir.join("trims-example.aux"), late_dir.join("trims-example.aux"))
        .expect("seed late aux");
    let late_capsule = late_dir.join("loaded-para.cap");
    let late_capture = loaded_para_helper(
        "capture-para-loaded",
        &late_dir,
        &source,
        &format,
        Some(&late_capsule),
    );
    require_success(&late_capture, "V9 late-lookup capture");
    let late_log = read(&late_dir.join("trims-example.log"));
    let late_aux = read(&late_dir.join("trims-example.aux"));
    let keep = b"UNRELATED-KEEP-FILE\n";
    fs::write(late_dir.join("keep.txt"), keep).expect("write keep file");
    fs::write(&source, para_late_lookup_source()).expect("late lookup source");
    let late = loaded_para_helper(
        "resume-para-loaded-fresh",
        &late_dir,
        &source,
        &format,
        Some(&late_capsule),
    );
    assert_eq!(late.status.code(), Some(40), "late lookup accepted");
    let late_text = stderr(&late);
    assert!(
        late_text.contains("unrecorded continuation lookup")
            && late_text.contains("late-unknown-lookup.tex"),
        "wrong late-lookup rejection: {late_text}"
    );
    assert!(!late_dir.join("trims-example.pdf").exists());
    assert_eq!(read(&late_dir.join("trims-example.log")), late_log);
    assert_eq!(read(&late_dir.join("trims-example.aux")), late_aux);
    assert_eq!(read(&late_dir.join("keep.txt")), keep);
    eprintln!("REFUSAL-OK: V9 ContinuationLookup with log/aux rollback");

    // Preserve every compared artifact separately.
    let evidence = root.join("evidence");
    fs::create_dir_all(&evidence).expect("evidence dir");
    for (label, bytes) in [
        ("pass1.aux", pass1_aux.as_slice()),
        ("original2.log", original2_log.as_slice()),
        ("original2.pdf", original2_pdf.as_slice()),
        ("original2.aux", original2_aux.as_slice()),
        ("captured.log", captured_log.as_slice()),
        ("captured.aux", captured_aux.as_slice()),
        ("resumed.log", resumed_log.as_slice()),
        ("resumed.pdf", resumed_pdf.as_slice()),
        ("resumed.aux", resumed_aux.as_slice()),
        ("clean-edited.log", clean_log.as_slice()),
        ("clean-edited.pdf", clean_pdf.as_slice()),
        ("clean-edited.aux", clean_aux.as_slice()),
        ("edited-resumed.log", edited_log.as_slice()),
        ("edited-resumed.pdf", edited_pdf.as_slice()),
        ("edited-resumed.aux", edited_aux.as_slice()),
        ("late.log", late_log.as_slice()),
        ("late.aux", late_aux.as_slice()),
    ] {
        fs::write(evidence.join(label), bytes).unwrap();
    }
    fs::write(evidence.join("capsule.sha256"), hex(&sha256(&capsule_bytes))).unwrap();
    fs::write(evidence.join("format.sha256"), hex(&sha256(&read(&format)))).unwrap();
    let mut results = String::new();
    results.push_str("V9 loaded-format open paragraph pre-first-shipout\n");
    results.push_str("native_pass1=true\ncapture_pass2_os_exit=true\nfresh_process_resume=true\n");
    results.push_str("unread_suffix_edit=true\nsame_pass1_aux=true\ncaptured_new_prefix_used=true\n");
    results.push_str(&format!("format={} bytes={} sha256={}\n", format.display(), read(&format).len(), hex(&sha256(&read(&format)))));
    results.push_str(&format!("capsule bytes={} sha256={}\n", capsule_bytes.len(), hex(&sha256(&capsule_bytes))));
    results.push_str(&format!("pass1_aux bytes={} sha256={}\n", pass1_aux.len(), hex(&sha256(&pass1_aux))));
    results.push_str(&format!("aux_input bytes={} sha256={} read_seq={} open_seq={}\n", capsule.aux_input.len, hex(&capsule.aux_input.sha256), capsule.aux_input.read_seq, capsule.aux_input.open_seq));
    results.push_str(&format!("aux_output bytes={} sha256={} prefix={:?}\n", capsule.aux.len, hex(&capsule.aux.sha256), String::from_utf8_lossy(&capsule.aux.prefix)));
    results.push_str(&format!("prefix next_line={} line_count={} len={} sha256={}\n", capsule.prefix.next_line, capsule.prefix.line_count, capsule.prefix.len, hex(&capsule.prefix.sha256)));
    results.push_str(&format!("marked_source sha256={}\nedited_source sha256={}\n", hex(&sha256(PARA_MARKED.as_bytes())), hex(&sha256(PARA_EDITED.as_bytes()))));
    results.push_str(&format!("boundary={}\n", capsule.boundary));
    for (label, bytes) in [
        ("original2.log", &original2_log), ("original2.pdf", &original2_pdf), ("original2.aux", &original2_aux),
        ("captured.log", &captured_log), ("captured.aux", &captured_aux),
        ("resumed.log", &resumed_log), ("resumed.pdf", &resumed_pdf), ("resumed.aux", &resumed_aux),
        ("clean-edited.log", &clean_log), ("clean-edited.pdf", &clean_pdf), ("clean-edited.aux", &clean_aux),
        ("edited-resumed.log", &edited_log), ("edited-resumed.pdf", &edited_pdf), ("edited-resumed.aux", &edited_aux),
    ] {
        results.push_str(&format!("{label} bytes={} sha256={}\n", bytes.len(), hex(&sha256(bytes))));
    }
    fs::write(root.join("RESULTS.txt"), &results).expect("write RESULTS.txt");
    println!("{results}");
}

/// V9 live-shape and capsule negatives.  Every capsule mutation is re-encoded
/// with a valid frame digest, so the intended semantic validator must refuse,
/// and every refusal happens before log/aux/PDF effects.
#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT"]
fn loaded_para_negatives_are_fail_closed() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-para-negatives");
    let source = root.join("src").join("trims-example.tex");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, PARA_UNMARKED).unwrap();
    let pass1_dir = make_job_dir(&root, "pass1");
    fs::copy(&source, pass1_dir.join("trims-example.tex")).unwrap();
    require_success(&loaded_para_helper("run", &pass1_dir, &pass1_dir.join("trims-example.tex"), &format, None), "negative pass1");
    fs::write(&source, PARA_MARKED).unwrap();

    // Live negative: the same marker in vertical mode is not this profile.
    let vmode_dir = make_job_dir(&root, "vmode-capture");
    fs::copy(&pass1_dir.join("trims-example.aux"), vmode_dir.join("trims-example.aux")).unwrap();
    let vmode_source = root.join("src").join("vmode.tex");
    fs::write(
        &vmode_source,
        PARA_MARKED.replacen("\\catcode`\\|=13 \\let|=\\relax\n|", "\\par\n\\catcode`\\|=13 \\let|=\\relax\n|", 1),
    )
    .unwrap();
    let vmode = loaded_para_helper("capture-para-loaded", &vmode_dir, &vmode_source, &format, Some(&vmode_dir.join("vmode.cap")));
    assert_eq!(vmode.status.code(), Some(20), "vertical marker accepted: {}", stderr(&vmode));
    assert!(stderr(&vmode).contains("not positive horizontal"), "wrong vertical refusal: {}", stderr(&vmode));
    assert!(!vmode_dir.join("trims-example.pdf").exists());
    eprintln!("PARA-REFUSAL-OK: live vertical mode");

    // Capture a genuine capsule for semantic mutations.
    let dir = make_job_dir(&root, "capture");
    fs::copy(&pass1_dir.join("trims-example.aux"), dir.join("trims-example.aux")).unwrap();
    let capsule = dir.join("base.cap");
    require_success(&loaded_para_helper("capture-para-loaded", &dir, &source, &format, Some(&capsule)), "negative base capture");
    let captured_log = read(&dir.join("trims-example.log"));
    let captured_aux = read(&dir.join("trims-example.aux"));
    let format_bytes = read(&format);

    let cases: Vec<(&str, Box<dyn FnOnce(&mut loaded_para::LoadedParaCapsule)>, &str)> = vec![
        ("state-pdf-object", Box::new(|c| {
            c.state.pdf_objects.slots.push(crate::pdf::object::PdfPersistentSlot {
                kind: crate::pdf::object::PdfObjectKind::Raw,
                raw: None, form: None, ximage: None, ident: None,
                defined: false, annot: false,
            });
            c.state.pdf_objects.user_count = 1;
            c.state.pdf_objects.last_obj = 1;
        }), "capsule PDF object table is not empty"),
        ("state-pdf-user-count", Box::new(|c| c.state.pdf_objects.user_count = 1), "capsule PDF object table is not empty"),
        ("state-pdf-last-object", Box::new(|c| c.state.pdf_objects.last_obj = 1), "capsule PDF object table is not empty"),
        ("state-pdf-form-count", Box::new(|c| c.state.pdf_objects.xform_count = 1), "capsule PDF object table is not empty"),
        ("state-pdf-last-form", Box::new(|c| c.state.pdf_objects.last_xform = 1), "capsule PDF object table is not empty"),
        ("state-image-count", Box::new(|c| c.state.pdf_images.count = 1), "capsule PDF image table is not empty"),
        ("state-image-last", Box::new(|c| c.state.pdf_images.last = 1), "capsule PDF image table is not empty"),
        ("state-image-entry", Box::new(|c| {
            c.state.pdf_images.entries.push(crate::pdf::image::ImageEntry {
                name: b"checkpoint-forbidden-nonexistent-image.png".to_vec(),
                kind: crate::pdf::image::PdfImageKind::Png, color: 0,
                width: 1, height: 1, x_res: 72, y_res: 72, pages: 1,
                colorspace_ref: 0, group_ref: 0, rotate: 0, orig_x: 0,
                orig_y: 0, pdf: None,
            });
        }), "capsule PDF image table is not empty"),
        ("current-clang", Box::new(|c| c.boundary.current.clang = 1), "supported open paragraph"),
        ("saved-clang", Box::new(|c| c.boundary.saved[0].clang = 1), "empty vertical parent"),
        ("current-delim", Box::new(|c| c.boundary.current.delim_present = true), "supported open paragraph"),
        ("saved-delim", Box::new(|c| c.boundary.saved[0].delim_present = true), "empty vertical parent"),
        ("nest-count", Box::new(|c| c.boundary.nest_levels = 2), "saved semantic levels"),
        ("empty-parent-head", Box::new(|c| c.boundary.saved[0].head_present = true), "empty vertical parent"),
        ("missing-paragraph-head", Box::new(|c| c.boundary.current.head_present = false), "supported open paragraph"),
        ("digest", Box::new(|c| c.boundary.paragraph_digest[0] ^= 0x40), "boundary report differs"),
        ("page-contents", Box::new(|c| c.boundary.page_contents = crate::nodes::PAGE_BOX_THERE), "boundary report differs"),
        ("total-pages", Box::new(|c| c.boundary.total_pages = 1), "boundary report differs"),
        ("aux-baseline-bytes", Box::new(|c| c.aux_input.bytes.push(b'X')), "input bytes/translation"),
        ("phase-count", Box::new(|c| { c.raw_phases.pop(); }), "receipt/phase counts differ"),
        ("format-sha", Box::new(|c| c.format.sha256[0] ^= 0x40), "format"),
        ("late-prefix", Box::new(|c| c.prefix.sha256[0] ^= 0x40), "raw consumed/buffered"),
    ];
    for (name, mutate, needle) in cases {
        let mutated = dir.join(format!("{name}.cap"));
        rewrite_loaded_para_capsule(&capsule, &mutated, mutate);
        if name == "format-sha" {
            // Re-encoded capsules with a deliberately wrong full-file digest
            // must be bound to the real path/length so only SHA-256 refuses.
            let bytes = fs::read(&mutated).unwrap();
            let mut decoded = loaded_para::decode_loaded_para(&bytes).unwrap();
            bind_loaded_para_format(&mut decoded, &format, &format_bytes);
            decoded.format.sha256[0] ^= 0x40;
            fs::write(&mutated, loaded_para::encode_loaded_para(&decoded).unwrap()).unwrap();
        }
        assert_loaded_para_failure(&dir, &source, &format, &mutated, needle, &captured_log, &captured_aux);
    }

    // Old V8 still refuses this open-paragraph case (family separation in
    // the other direction); V9 must not decode an old envelope.
    let v8_dir = make_job_dir(&root, "v8-refusal");
    fs::copy(&pass1_dir.join("trims-example.aux"), v8_dir.join("trims-example.aux")).unwrap();
    let v8 = loaded_para_helper("capture-aux-loaded", &v8_dir, &source, &format, Some(&v8_dir.join("v8.cap")));
    assert_eq!(v8.status.code(), Some(20), "V8 unexpectedly accepted open paragraph: {}", stderr(&v8));
    assert!(stderr(&v8).contains("not positive vertical"), "wrong V8 refusal: {}", stderr(&v8));
    assert!(loaded_para::decode_loaded_para(&read(&capsule)).is_ok());
    eprintln!("PARA-REFUSAL-OK: unchanged V8 refuses the horizontal boundary");
    let _ = root;
}

// ---------------------------------------------------------------------------
// V11: two owned outputs, hyperref first and genuine second pass.
// ---------------------------------------------------------------------------

pub(crate) const LATEX_HYPERREF_TWO_PASS: &str = r#"\documentclass{article}
\usepackage{hyperref}
\begin{document}
\section{First section}
\subsection{First subsection}
First paragraph carries \textbf{bold text}, a bookmark target\label{sec:first}, a reference to \ref{sec:first}, and \url{https://example.invalid/}; it must resolve the section anchor and link.
\makeatletter
\@ifundefined{r@sec:first}{}{\section{Second section}\label{sec:second}}
\makeatother

\typeout{HYPERREF-PREFIX-ONCE}
\catcode`\|=13 \let|=\relax
|
Second paragraph references Section~\ref{sec:first} again and closes.
\end{document}
"#;

fn rewrite_two_output_capsule(
    path: &Path,
    dest: &Path,
    mutate: impl FnOnce(&mut loaded_two_output::LoadedTwoOutputCapsule),
) {
    let bytes = fs::read(path).expect("read two-output capsule");
    let mut capsule =
        loaded_two_output::decode_loaded_two_output(&bytes).expect("decode two-output capsule");
    mutate(&mut capsule);
    let encoded =
        loaded_two_output::encode_loaded_two_output(&capsule).expect("encode two-output capsule");
    fs::write(dest, encoded).expect("write two-output capsule");
}

fn edit_two_output_state(
    capsule: &mut loaded_two_output::LoadedTwoOutputCapsule,
    f: impl FnOnce(&mut State),
) {
    let replacement = crate::snapshot::FormatState::capture(State::new(3, true));
    let saved = std::mem::replace(&mut capsule.state, replacement);
    let mut state = saved.restore().expect("restore genuine test State");
    f(&mut state);
    capsule.state = crate::snapshot::FormatState::capture(state);
}

fn remove_two_output_files(dir: &Path) {
    for name in ["article.log", "article.pdf", "article.aux", "article.out"] {
        let _ = fs::remove_file(dir.join(name));
    }
}

fn save_two_output_files(dir: &Path, dest: &Path) {
    fs::create_dir_all(dest).expect("create evidence dir");
    for name in ["article.log", "article.pdf", "article.aux", "article.out"] {
        if dir.join(name).exists() {
            fs::copy(dir.join(name), dest.join(name)).expect("copy evidence output");
        }
    }
}

fn assert_two_output_failure(
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: &Path,
    needle: &str,
    captured_log: &[u8],
    captured_aux: &[u8],
    captured_out: &[u8],
) {
    let rejected = loaded_pdf_helper(
        "resume-two-output-loaded-fresh",
        dir,
        source,
        format,
        Some(capsule),
    );
    assert_eq!(
        rejected.status.code(),
        Some(40),
        "expected refusal `{needle}`, got stdout={} stderr={}",
        String::from_utf8_lossy(&rejected.stdout),
        stderr(&rejected)
    );
    assert!(
        stderr(&rejected).contains(needle),
        "expected refusal `{needle}`, got: {}",
        stderr(&rejected)
    );
    assert!(!dir.join("article.pdf").exists(), "refusal happened after PDF creation");
    assert_eq!(read(&dir.join("article.log")), captured_log, "log changed");
    assert_eq!(read(&dir.join("article.aux")), captured_aux, "aux changed");
    assert_eq!(read(&dir.join("article.out")), captured_out, "out changed");
    eprintln!("TWO-OUTPUT-REFUSAL-OK: {needle}");
}

fn pdf_dest_names(doc: &lopdf::Document) -> Vec<(Vec<u8>, lopdf::Object)> {
    let catalog = doc.catalog().expect("catalog");
    let Ok(names) = catalog.get(b"Names") else {
        return Vec::new();
    };
    let names = pdf_object_dict(doc, names);
    let Ok(dests) = names.get(b"Dests") else {
        return Vec::new();
    };
    let dests = pdf_object_dict(doc, dests);
    let Ok(entries) = dests.get(b"Names") else {
        return Vec::new();
    };
    let entries = pdf_object_array(doc, entries);
    entries
        .chunks(2)
        .filter_map(|pair| {
            let name = pair.first()?.as_str().ok()?.to_vec();
            Some((name, pair.get(1)?.clone()))
        })
        .collect()
}

fn pdf_object_text(doc: &lopdf::Document, object: &lopdf::Object) -> Vec<u8> {
    let bytes = match object {
        lopdf::Object::Reference(id) => doc
            .get_object(*id)
            .expect("text object")
            .as_str()
            .expect("text string")
            .to_vec(),
        other => other.as_str().expect("text string").to_vec(),
    };
    if bytes.starts_with(&[0xfe, 0xff]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units).into_bytes()
    } else {
        bytes
    }
}

fn assert_pdf_openaction(doc: &lopdf::Document, catalog: &lopdf::Dictionary) {
    let action = pdf_object_dict(
        doc,
        catalog.get(b"OpenAction").expect("catalog has /OpenAction"),
    );
    assert!(
        action.get(b"S").is_ok(),
        "catalog OpenAction has no /S action type"
    );
    assert!(
        action.get(b"D").is_ok() || action.get(b"URI").is_ok(),
        "catalog OpenAction has neither /D nor /URI"
    );
}

fn assert_hyperref_first_pass_pdf(bytes: &[u8]) -> String {
    let doc = lopdf::Document::load_mem(bytes).expect("parse first-pass PDF");
    assert_eq!(doc.get_pages().len(), 1, "first pass page count");
    let catalog = doc.catalog().expect("catalog");
    assert_pdf_openaction(&doc, catalog);
    assert!(
        catalog.get(b"Outlines").is_err(),
        "first pass unexpectedly carries an outline"
    );
    assert!(
        catalog.get(b"Names").is_ok(),
        "first pass has no named-destination name tree"
    );
    let names = pdf_dest_names(&doc);
    assert!(
        names.iter().any(|(name, _)| name == b"section.1"),
        "first pass has no section.1 destination"
    );
    assert!(
        names.iter().any(|(name, _)| name == b"subsection.1.1"),
        "first pass has no subsection.1.1 destination"
    );
    let mut uri = false;
    for page in doc.get_pages().values() {
        let page_dict = doc.get_dictionary(*page).expect("page");
        let Ok(annots) = page_dict.get(b"Annots") else {
            continue;
        };
        for annot in pdf_object_array(&doc, annots) {
            let annot = pdf_object_dict(&doc, annot);
            if annot
                .get(b"Subtype")
                .and_then(|value| value.as_name())
                .unwrap_or_default()
                == b"Link"
            {
                let action = pdf_object_dict(&doc, annot.get(b"A").expect("link action"));
                if action
                    .get(b"S")
                    .and_then(|value| value.as_name())
                    .unwrap_or_default()
                    == b"URI"
                {
                    uri = true;
                }
            }
        }
    }
    assert!(uri, "first pass has no URI link annotation");
    format!("pages=1 dests={} uri_link=true outline=none", names.len())
}

fn assert_hyperref_second_pass_pdf(bytes: &[u8]) -> String {
    let doc = lopdf::Document::load_mem(bytes).expect("parse second-pass PDF");
    assert_eq!(doc.get_pages().len(), 1, "second pass page count");
    let catalog = doc.catalog().expect("catalog");
    assert_pdf_openaction(&doc, catalog);
    assert!(
        catalog.get(b"Names").is_ok(),
        "second pass has no named-destination name tree"
    );
    let outlines = pdf_object_dict(
        &doc,
        catalog.get(b"Outlines").expect("second pass catalog outline"),
    );
    assert_eq!(
        outlines
            .get(b"Type")
            .and_then(|value| value.as_name())
            .unwrap_or_default(),
        b"Outlines",
        "outline root type"
    );
    let first = outlines.get(b"First").expect("outline first");
    let first_dict = pdf_object_dict(&doc, first);
    let title = first_dict.get(b"Title").expect("outline title");
    let title_bytes = pdf_object_text(&doc, title);
    assert!(
        title_bytes
            .windows("First section".len())
            .any(|window| window == b"First section"),
        "outline title does not contain First section"
    );
    assert!(
        first_dict.get(b"First").is_ok(),
        "first outline entry has no nested subsection"
    );
    let child = pdf_object_dict(&doc, first_dict.get(b"First").expect("child"));
    let child_title = pdf_object_text(&doc, child.get(b"Title").expect("child title"));
    assert!(
        child_title
            .windows("First subsection".len())
            .any(|window| window == b"First subsection"),
        "child outline title does not contain First subsection"
    );
    let first_id = match first {
        lopdf::Object::Reference(id) => Some(*id),
        _ => None,
    };
    assert_eq!(
        child.get(b"Parent").ok().and_then(|value| match value {
            lopdf::Object::Reference(id) => Some(*id),
            _ => None,
        }),
        first_id,
        "child outline parent is not the root section"
    );
    let names = pdf_dest_names(&doc);
    for expected in [b"section.1".as_slice(), b"subsection.1.1".as_slice()] {
        assert!(
            names.iter().any(|(name, _)| name == expected),
            "second pass lacks destination {}",
            String::from_utf8_lossy(expected)
        );
    }
    let mut named_links = 0usize;
    let mut uri = false;
    for page in doc.get_pages().values() {
        let page_dict = doc.get_dictionary(*page).expect("page");
        let Ok(annots) = page_dict.get(b"Annots") else {
            continue;
        };
        for annot in pdf_object_array(&doc, annots) {
            let annot = pdf_object_dict(&doc, annot);
            if annot
                .get(b"Subtype")
                .and_then(|value| value.as_name())
                .unwrap_or_default()
                != b"Link"
            {
                continue;
            }
            let action = pdf_object_dict(&doc, annot.get(b"A").expect("link action"));
            let subtype = action
                .get(b"S")
                .and_then(|value| value.as_name())
                .unwrap_or_default();
            if subtype == b"URI" {
                uri = true;
            } else if subtype == b"GoTo" && action.get(b"D").is_ok() {
                named_links += 1;
            }
        }
    }
    assert!(uri, "second pass has no URI link");
    assert!(named_links >= 1, "second pass has no resolving GoTo link");
    format!(
        "pages=1 outlines=2 dests={} named_links={named_links} uri_link=true",
        names.len()
    )
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_two_output_hyperref_first_and_second_pass_resume() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-two-output-hyperref");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, LATEX_HYPERREF_TWO_PASS).expect("write fixture");
    let source_bytes = read(&source);
    let job = make_job_dir(&root, "job");
    fs::copy(&source, job.join("article.tex")).expect("copy source into job");
    let job_source = job.join("article.tex");
    let evidence = root.join("evidence");
    fs::create_dir_all(&evidence).expect("evidence dir");

    // Native first pass from the same absolute job/source path used by all
    // restart variants, so complete log bytes are comparable.
    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "native hyperref first pass",
    );
    let pass1_native = evidence.join("pass1-native");
    save_two_output_files(&job, &pass1_native);
    let pass1_log = read(&pass1_native.join("article.log"));
    let pass1_pdf = read(&pass1_native.join("article.pdf"));
    let pass1_aux = read(&pass1_native.join("article.aux"));
    let pass1_out = read(&pass1_native.join("article.out"));
    assert!(!pass1_aux.is_empty() && !pass1_out.is_empty());
    let pass1_semantics = assert_hyperref_first_pass_pdf(&pass1_pdf);
    assert_eq!(count_bytes(&pass1_log, b"HYPERREF-PREFIX-ONCE"), 1);
    assert_eq!(count_bytes(&pass1_log, b"This is lrs-vm"), 1);

    // Capture pass 1 in its own OS process at the marker, then exit with no
    // PDF or finalised outputs.
    remove_two_output_files(&job);
    let capsule1 = job.join("two-output-1.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-loaded",
            &job,
            &job_source,
            &format,
            Some(&capsule1),
        ),
        "two-output first-pass capture",
    );
    assert!(capsule1.exists(), "capture wrote no capsule");
    assert!(!job.join("article.pdf").exists(), "capture wrote a PDF");
    let captured1_log = read(&job.join("article.log"));
    let captured1_aux = read(&job.join("article.aux"));
    let captured1_out = read(&job.join("article.out"));
    let prefix1 = evidence.join("pass1-captured-prefixes");
    save_two_output_files(&job, &prefix1);
    assert!(pass1_log.starts_with(&captured1_log), "captured log is not a prefix");
    assert!(pass1_aux.starts_with(&captured1_aux), "captured aux is not a prefix");
    assert!(pass1_out.starts_with(&captured1_out), "captured out is not a prefix");
    let capsule_bytes = read(&capsule1);
    let capsule = loaded_two_output::decode_loaded_two_output(&capsule_bytes)
        .expect("decode V11 capsule");
    assert_eq!(capsule.magic, loaded_two_output::LOADED_TWO_OUTPUT_CAPSULE_MAGIC);
    assert_eq!(capsule.version, loaded_two_output::LOADED_TWO_OUTPUT_CAPSULE_VERSION);
    assert_eq!(capsule.profile, loaded_two_output::LOADED_TWO_OUTPUT_PROFILE_NAME);
    assert_eq!(capsule.outputs.len(), 2);
    assert_eq!(capsule.outputs[0].kind, loaded_two_output::OwnedOutputKind::MainAux);
    assert_eq!(capsule.outputs[0].id, 1);
    assert_eq!(capsule.outputs[1].kind, loaded_two_output::OwnedOutputKind::Secondary);
    assert_eq!(capsule.outputs[1].id, 3);
    assert!(capsule.outputs[0].created_new && capsule.outputs[1].created_new);
    assert_eq!(capsule.outputs[0].register_name, "@mainaux");
    assert_eq!(capsule.outputs[1].register_name, "@outlinefile");
    assert_eq!(capsule.outputs[0].register_value, 1);
    assert_eq!(capsule.outputs[1].register_value, 3);
    assert!(capsule.outputs[0].input.is_none() && capsule.outputs[1].input.is_none());
    assert_eq!(capsule.pdf.outlines.len(), 0, "first pass unexpectedly has outlines");
    assert!(capsule.pdf.objects.dest_names.is_empty(), "first pass has named destinations");
    let pass1_capsule = format!(
        "slots={} outlines={} openaction={:?} last_link={} dests={}",
        capsule.pdf.objects.slots.len(),
        capsule.pdf.outlines.len(),
        capsule.pdf.openaction,
        capsule.pdf.last_link,
        capsule.pdf.objects.dest_names.len()
    );
    fs::write(evidence.join("pass1.cap"), &capsule_bytes).unwrap();

    // Fresh full-load VM/Host restart in the same directory.
    let resumed = loaded_pdf_helper(
        "resume-two-output-loaded",
        &job,
        &job_source,
        &format,
        Some(&capsule1),
    );
    require_success(&resumed, "full-load first-pass resume");
    assert_eq!(read(&job.join("article.log")), pass1_log, "full-load log differs");
    assert_eq!(read(&job.join("article.pdf")), pass1_pdf, "full-load PDF differs");
    assert_eq!(read(&job.join("article.aux")), pass1_aux, "full-load aux differs");
    assert_eq!(read(&job.join("article.out")), pass1_out, "full-load out differs");
    let pass1_full = evidence.join("pass1-full-load-resume");
    save_two_output_files(&job, &pass1_full);
    assert_eq!(assert_hyperref_first_pass_pdf(&read(&job.join("article.pdf"))), pass1_semantics);
    assert_eq!(count_bytes(&read(&job.join("article.log")), b"HYPERREF-PREFIX-ONCE"), 1);

    // Restore the capture prefixes and repeat from a bound fresh-format VM.
    for (name, bytes) in [
        ("article.log", &captured1_log),
        ("article.aux", &captured1_aux),
        ("article.out", &captured1_out),
    ] {
        fs::write(job.join(name), bytes).unwrap();
    }
    let _ = fs::remove_file(job.join("article.pdf"));
    let resumed = loaded_pdf_helper(
        "resume-two-output-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&capsule1),
    );
    require_success(&resumed, "prepared-format first-pass resume");
    assert_eq!(read(&job.join("article.log")), pass1_log, "prepared log differs");
    assert_eq!(read(&job.join("article.pdf")), pass1_pdf, "prepared PDF differs");
    assert_eq!(read(&job.join("article.aux")), pass1_aux, "prepared aux differs");
    assert_eq!(read(&job.join("article.out")), pass1_out, "prepared out differs");
    save_two_output_files(&job, &evidence.join("pass1-prepared-resume"));
    eprintln!("two-output first pass: full-load and prepared fresh restarts byte-equal");

    // Genuine second pass: clean native pass 2 from pass-1 outputs in the same
    // absolute directory, then capture/resume from the identical baselines.
    remove_two_output_files(&job);
    fs::copy(&pass1_native.join("article.aux"), job.join("article.aux")).unwrap();
    fs::copy(&pass1_native.join("article.out"), job.join("article.out")).unwrap();
    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "native hyperref second pass",
    );
    let pass2_native = evidence.join("pass2-native");
    save_two_output_files(&job, &pass2_native);
    let pass2_log = read(&pass2_native.join("article.log"));
    let pass2_pdf = read(&pass2_native.join("article.pdf"));
    let pass2_aux = read(&pass2_native.join("article.aux"));
    let pass2_out = read(&pass2_native.join("article.out"));
    assert_ne!(pass2_aux, pass1_aux, "second-pass aux did not advance");
    assert_ne!(pass2_out, pass1_out, "second-pass out did not advance");
    let pass2_semantics = assert_hyperref_second_pass_pdf(&pass2_pdf);
    assert_eq!(count_bytes(&pass2_log, b"HYPERREF-PREFIX-ONCE"), 1);
    assert_eq!(count_bytes(&pass2_log, b"This is lrs-vm"), 1);

    remove_two_output_files(&job);
    fs::copy(&pass1_native.join("article.aux"), job.join("article.aux")).unwrap();
    fs::copy(&pass1_native.join("article.out"), job.join("article.out")).unwrap();
    let capsule2 = job.join("two-output-2.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-loaded",
            &job,
            &job_source,
            &format,
            Some(&capsule2),
        ),
        "two-output second-pass capture",
    );
    assert!(!job.join("article.pdf").exists(), "second-pass capture wrote a PDF");
    let captured2_log = read(&job.join("article.log"));
    let captured2_aux = read(&job.join("article.aux"));
    let captured2_out = read(&job.join("article.out"));
    save_two_output_files(&job, &evidence.join("pass2-captured-prefixes"));
    assert!(pass2_log.starts_with(&captured2_log), "second-pass captured log not a prefix");
    assert!(pass2_aux.starts_with(&captured2_aux), "second-pass captured aux not a prefix");
    assert!(pass2_out.starts_with(&captured2_out), "second-pass captured out not a prefix");
    let capsule_bytes = read(&capsule2);
    let capsule = loaded_two_output::decode_loaded_two_output(&capsule_bytes)
        .expect("decode second-pass V11 capsule");
    assert_eq!(capsule.outputs.len(), 2);
    assert!(capsule.outputs[0].input.is_some() && capsule.outputs[1].input.is_some());
    assert_eq!(capsule.outputs[0].register_name, "@mainaux");
    assert_eq!(capsule.outputs[1].register_name, "@outlinefile");
    assert_eq!(capsule.outputs[0].register_value, 1);
    assert_eq!(capsule.outputs[1].register_value, 3);
    assert_eq!(capsule.outputs[0].input.as_ref().unwrap().reads.len(), 1);
    assert_eq!(capsule.outputs[1].input.as_ref().unwrap().reads.len(), 2);
    assert_eq!(capsule.outputs[0].input.as_ref().unwrap().bytes, pass1_aux);
    assert_eq!(capsule.outputs[1].input.as_ref().unwrap().bytes, pass1_out);
    assert_eq!(capsule.pdf.objects.dest_names.len(), 2);
    assert_eq!(capsule.pdf.outlines.len(), 2);
    assert!(capsule.pdf.first_outline.is_some() && capsule.pdf.last_outline.is_some());
    let pass2_capsule = format!(
        "slots={} outlines={} openaction={:?} last_link={} dests={}",
        capsule.pdf.objects.slots.len(),
        capsule.pdf.outlines.len(),
        capsule.pdf.openaction,
        capsule.pdf.last_link,
        capsule.pdf.objects.dest_names.len()
    );
    fs::write(evidence.join("pass2.cap"), &capsule_bytes).unwrap();

    let resumed = loaded_pdf_helper(
        "resume-two-output-loaded",
        &job,
        &job_source,
        &format,
        Some(&capsule2),
    );
    require_success(&resumed, "full-load second-pass resume");
    assert_eq!(read(&job.join("article.log")), pass2_log, "second-pass full log differs");
    assert_eq!(read(&job.join("article.pdf")), pass2_pdf, "second-pass full PDF differs");
    assert_eq!(read(&job.join("article.aux")), pass2_aux, "second-pass full aux differs");
    assert_eq!(read(&job.join("article.out")), pass2_out, "second-pass full out differs");
    save_two_output_files(&job, &evidence.join("pass2-full-load-resume"));
    assert_eq!(assert_hyperref_second_pass_pdf(&read(&job.join("article.pdf"))), pass2_semantics);

    for (name, bytes) in [
        ("article.log", &captured2_log),
        ("article.aux", &captured2_aux),
        ("article.out", &captured2_out),
    ] {
        fs::write(job.join(name), bytes).unwrap();
    }
    let _ = fs::remove_file(job.join("article.pdf"));
    let resumed = loaded_pdf_helper(
        "resume-two-output-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&capsule2),
    );
    require_success(&resumed, "prepared-format second-pass resume");
    assert_eq!(read(&job.join("article.log")), pass2_log, "second-pass prepared log differs");
    assert_eq!(read(&job.join("article.pdf")), pass2_pdf, "second-pass prepared PDF differs");
    assert_eq!(read(&job.join("article.aux")), pass2_aux, "second-pass prepared aux differs");
    assert_eq!(read(&job.join("article.out")), pass2_out, "second-pass prepared out differs");
    save_two_output_files(&job, &evidence.join("pass2-prepared-resume"));

    // Family/version separation: the V11 frame is not accepted by V10.
    assert!(
        loaded_pdf::decode_loaded_pdf(&read(&evidence.join("pass2.cap"))).is_err(),
        "V10 decoder accepted a V11 two-output capsule"
    );
    let mut foreign = Vec::new();
    foreign.extend_from_slice(b"LRSCKFRA");
    foreign.extend_from_slice(&0u64.to_le_bytes());
    foreign.extend_from_slice(&[0u8; 32]);
    assert!(
        loaded_two_output::decode_loaded_two_output(&foreign).is_err(),
        "V11 decoder accepted a V10 frame"
    );

    // Omitted live geometry is refused at capture, before a capsule exists.
    let geometry_dir = make_job_dir(&root, "geometry-refusal");
    fs::copy(&source, geometry_dir.join("article.tex")).unwrap();
    let geometry_capsule = geometry_dir.join("geometry.cap");
    let geometry = loaded_pdf_helper(
        "capture-two-output-loaded-geometry",
        &geometry_dir,
        &geometry_dir.join("article.tex"),
        &format,
        Some(&geometry_capsule),
    );
    assert_eq!(geometry.status.code(), Some(20), "{}", stderr(&geometry));
    assert!(
        stderr(&geometry).contains("scan-time dimensions"),
        "{}",
        stderr(&geometry)
    );
    assert!(!geometry_capsule.exists());
    assert!(!geometry_dir.join("article.pdf").exists());
    eprintln!("TWO-OUTPUT-GEOMETRY-REFUSAL-OK");

    // The ordinary tracking-disabled path refuses capture; it is not silently
    // widened by the new profile's existence.
    let ordinary_dir = make_job_dir(&root, "ordinary-refusal");
    fs::copy(&source, ordinary_dir.join("article.tex")).unwrap();
    let ordinary_capsule = ordinary_dir.join("ordinary.cap");
    let ordinary = loaded_pdf_helper(
        "capture-two-output-loaded-ordinary",
        &ordinary_dir,
        &ordinary_dir.join("article.tex"),
        &format,
        Some(&ordinary_capsule),
    );
    assert_eq!(ordinary.status.code(), Some(20), "{}", stderr(&ordinary));
    assert!(
        stderr(&ordinary).contains("tracking is not enabled"),
        "{}",
        stderr(&ordinary)
    );
    assert!(!ordinary_capsule.exists());
    eprintln!("TWO-OUTPUT-ORDINARY-REFUSAL-OK");

    // A TCX translation profile is outside the exact input-baseline contract.
    let tcx = crate::host::Host::find_file("natural.tcx", lrs_kpse::Format::Web2c)
        .expect("installed natural.tcx")
        .0;
    let tcx_dir = make_job_dir(&root, "tcx-refusal");
    fs::copy(&source, tcx_dir.join("article.tex")).unwrap();
    let tcx_capsule = tcx_dir.join("tcx.cap");
    let tcx_result = loaded_pdf_helper_env(
        "capture-two-output-loaded",
        &tcx_dir,
        &tcx_dir.join("article.tex"),
        &format,
        Some(&tcx_capsule),
        "LRS_CHECKPOINT_TCX",
        tcx.to_str().expect("utf-8 tcx path"),
    );
    assert_eq!(tcx_result.status.code(), Some(20), "{}", stderr(&tcx_result));
    assert!(
        stderr(&tcx_result).contains("TCX character translation"),
        "{}",
        stderr(&tcx_result)
    );
    assert!(!tcx_capsule.exists());
    eprintln!("TWO-OUTPUT-TCX-REFUSAL-OK");

    // The older V10 PDF-shell profile still refuses the genuine second-pass
    // shape with its unchanged reasons.
    let v10_dir = make_job_dir(&root, "v10-refusal");
    fs::copy(&source, v10_dir.join("article.tex")).unwrap();
    fs::copy(&pass1_native.join("article.aux"), v10_dir.join("article.aux")).unwrap();
    fs::copy(&pass1_native.join("article.out"), v10_dir.join("article.out")).unwrap();
    let v10_capsule = v10_dir.join("v10.cap");
    let v10 = loaded_pdf_helper(
        "capture-pdf-loaded",
        &v10_dir,
        &v10_dir.join("article.tex"),
        &format,
        Some(&v10_capsule),
    );
    assert_eq!(v10.status.code(), Some(20), "{}", stderr(&v10));
    assert!(
        stderr(&v10).contains("pre-capture pdffilesize observation"),
        "{}",
        stderr(&v10)
    );
    assert!(!v10_capsule.exists());
    assert!(!v10_dir.join("article.pdf").exists());
    eprintln!("TWO-OUTPUT-OLD-V10-REFUSAL-OK");

    assert_eq!(read(&source), source_bytes, "source changed during the proof");
    let summary = format!(
        "two-output hyperref independent-process proof\n\
         format={} bytes={} sha256={}\n\
         source={} bytes={} sha256={}\n\
         pass1_log_sha={} pass1_pdf_sha={} pass1_aux_sha={} pass1_out_sha={}\n\
         pass1_captured_log_sha={} pass1_captured_aux_sha={} pass1_captured_out_sha={}\n\
         pass1_semantics={pass1_semantics}\n\
         pass1_capsule={pass1_capsule}\n\
         pass2_log_sha={} pass2_pdf_sha={} pass2_aux_sha={} pass2_out_sha={}\n\
         pass2_captured_log_sha={} pass2_captured_aux_sha={} pass2_captured_out_sha={}\n\
         pass2_semantics={pass2_semantics}\n\
         pass2_capsule={pass2_capsule}\n",
        format.display(),
        read(&format).len(),
        hex(&sha256(&read(&format))),
        source.display(),
        source_bytes.len(),
        hex(&sha256(&source_bytes)),
        hex(&sha256(&pass1_log)),
        hex(&sha256(&pass1_pdf)),
        hex(&sha256(&pass1_aux)),
        hex(&sha256(&pass1_out)),
        hex(&sha256(&captured1_log)),
        hex(&sha256(&captured1_aux)),
        hex(&sha256(&captured1_out)),
        hex(&sha256(&pass2_log)),
        hex(&sha256(&pass2_pdf)),
        hex(&sha256(&pass2_aux)),
        hex(&sha256(&pass2_out)),
        hex(&sha256(&captured2_log)),
        hex(&sha256(&captured2_aux)),
        hex(&sha256(&captured2_out)),
    );
    fs::write(evidence.join("RESULTS.txt"), &summary).unwrap();
    println!("{summary}");
    eprintln!("EVIDENCE ROOT {}", evidence.display());
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_two_output_negatives_are_fail_closed() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-two-output-negatives");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, LATEX_HYPERREF_TWO_PASS).expect("write fixture");
    let job = make_job_dir(&root, "job");
    fs::copy(&source, job.join("article.tex")).expect("copy source");
    let job_source = job.join("article.tex");

    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "native first pass for negatives",
    );
    let pass1_aux = read(&job.join("article.aux"));
    let pass1_out = read(&job.join("article.out"));
    remove_two_output_files(&job);
    fs::write(job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(job.join("article.out"), &pass1_out).unwrap();
    let _ = fs::remove_file(job.join("article.aux"));
    let _ = fs::remove_file(job.join("article.out"));
    let capsule1 = job.join("pass1.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-loaded",
            &job,
            &job_source,
            &format,
            Some(&capsule1),
        ),
        "first-pass capture for negatives",
    );
    let captured1_log = read(&job.join("article.log"));
    let captured1_aux = read(&job.join("article.aux"));
    let captured1_out = read(&job.join("article.out"));
    let pass1_reverse = root.join("pass1-reverse-created-new.cap");
    rewrite_two_output_capsule(&capsule1, &pass1_reverse, |capsule| {
        capsule.outputs[0].created_new = false;
    });
    assert_two_output_failure(
        &job,
        &job_source,
        &format,
        &pass1_reverse,
        "not valid for a created-new",
        &captured1_log,
        &captured1_aux,
        &captured1_out,
    );
    let pass1_id = root.join("pass1-secondary-id.cap");
    rewrite_two_output_capsule(&capsule1, &pass1_id, |capsule| {
        capsule.outputs[1].id = 4;
    });
    assert_two_output_failure(
        &job,
        &job_source,
        &format,
        &pass1_id,
        "restored write register",
        &captured1_log,
        &captured1_aux,
        &captured1_out,
    );
    let pass1_renamed = root.join("pass1-renamed-register-retarget.cap");
    rewrite_two_output_capsule(&capsule1, &pass1_renamed, |capsule| {
        capsule.outputs[1].register_name = "or".to_string();
        capsule.outputs[1].register_value = 4;
        capsule.outputs[1].id = 4;
    });
    assert_two_output_failure(&job, &job_source, &format, &pass1_renamed,
        "restored write register", &captured1_log, &captured1_aux, &captured1_out);
    let pass1_mutated = root.join("pass1-missing-to-present.cap");
    rewrite_two_output_capsule(&capsule1, &pass1_mutated, |capsule| {
        for observation in &mut capsule.raw_files {
            if matches!(observation.role, crate::RawFileRole::OwnedOut { .. }) {
                observation.target = crate::RawFileTarget::Present(Vec::new());
                break;
            }
        }
    });
    assert_two_output_failure(
        &job,
        &job_source,
        &format,
        &pass1_mutated,
        "created-new",
        &captured1_log,
        &captured1_aux,
        &captured1_out,
    );
    remove_two_output_files(&job);
    fs::write(job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(job.join("article.out"), &pass1_out).unwrap();
    let capsule2 = job.join("pass2.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-loaded",
            &job,
            &job_source,
            &format,
            Some(&capsule2),
        ),
        "second-pass capture for negatives",
    );
    let captured2_log = read(&job.join("article.log"));
    let captured2_aux = read(&job.join("article.aux"));
    let captured2_out = read(&job.join("article.out"));
    fs::write(root.join("mutations.txt"), "").unwrap();
    let mut log = String::new();

    let mut check = |name: &str,
                     base: &Path,
                     log_bytes: &[u8],
                     aux_bytes: &[u8],
                     out_bytes: &[u8],
                     mutate: Box<dyn FnOnce(&mut loaded_two_output::LoadedTwoOutputCapsule)>,
                     needle: &str| {
        let mutated = root.join(format!("{name}.cap"));
        rewrite_two_output_capsule(base, &mutated, mutate);
        assert_two_output_failure(
            &job,
            &job_source,
            &format,
            &mutated,
            needle,
            log_bytes,
            aux_bytes,
            out_bytes,
        );
        log.push_str(&format!("{name}: {needle}\n"));
    };

    check(
        "out-prefix",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].prefix.push(b'X');
        }),
        "secondary output",
    );
    check(
        "aux-prefix",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[0].prefix.push(b'X');
        }),
        "main auxiliary",
    );
    check(
        "same-stream",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].id = capsule.outputs[0].id;
        }),
        "same stream id",
    );
    check(
        "register-name",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].register_name = "@mainaux".to_string();
        }),
        "restored write register",
    );
    check(
        "created-new-baseline",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].created_new = true;
        }),
        "created-new secondary",
    );
    check(
        "missing-baseline",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].input = None;
        }),
        "created-new output",
    );
    check(
        "baseline-bytes",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].input.as_mut().unwrap().bytes[0] ^= 0x40;
        }),
        "does not match the exact output input",
    );
    check(
        "baseline-order",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            let baseline = capsule.outputs[1].input.as_mut().unwrap();
            baseline.reads[0].read_seq = baseline.open_seq;
        }),
        "invalid/duplicate",
    );
    check(
        "baseline-stream",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].input.as_mut().unwrap().open_stream = 9;
        }),
        "input baseline",
    );
    check(
        "baseline-path",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].input.as_mut().unwrap().path =
                capsule.outputs[0].path.clone();
        }),
        "named a present target other than the bound output input",
    );
    check(
        "raw-phase",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            for (observation, phase) in capsule
                .raw_files
                .iter()
                .zip(capsule.raw_phases.iter_mut())
            {
                if matches!(observation.role, crate::RawFileRole::OwnedOut { .. })
                    && observation.utility == crate::RawFileUtility::FileSize
                {
                    *phase = crate::RawFileObservationPhase::SecondOutputOwnedOutput;
                }
            }
        }),
        "cannot be revalidated",
    );
    check(
        "raw-role",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            let aux = crate::observation_path_bytes(Path::new(&capsule.outputs[0].path));
            for observation in &mut capsule.raw_files {
                if matches!(observation.role, crate::RawFileRole::OwnedOut { .. }) {
                    observation.role = crate::RawFileRole::OwnedOut { expected: aux.clone() };
                }
            }
        }),
        "does not name either owned output",
    );
    check(
        "file-history",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.file_history[1].sha256[0] ^= 0x40;
        }),
        "file history 1",
    );
    check(
        "source",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.source.sha256[0] ^= 0x40;
        }),
        "source bytes changed",
    );
    check(
        "format",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.format.sha256[0] ^= 0x40;
        }),
        "format",
    );
    check(
        "output-dir",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.output_dir.push('x');
        }),
        "output directory",
    );
    check(
        "pdf-token",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            let mut capture = crate::ids::TokenCapture::new();
            let reference = capture.intern(&crate::ids::TokenList::new(vec![
                crate::token::Token::cs(crate::ids::CsId(10_000_000)),
            ]));
            capsule.pdf_tokens = capture.into_table();
            capsule.pdf.catalog = Some(reference);
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "outside the restored eqtb",
    );
    check(
        "pdf-dest-name",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.pdf.objects.dest_names[0].0.push(b'X');
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "named destination",
    );
    check(
        "pdf-dest-range",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.pdf.objects.dest_names[0].1 = crate::pdf::PdfObjId(9999);
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "out of range",
    );
    for (name, remaining) in [("pdf-dest-table-empty", 0), ("pdf-dest-table-incomplete", 1)] {
        check(
            name, &capsule2, &captured2_log, &captured2_aux, &captured2_out,
            Box::new(move |capsule| {
                assert_eq!(capsule.pdf.objects.dest_names.len(), 2);
                capsule.pdf.objects.dest_names.truncate(remaining);
                loaded_two_output::refresh_two_output_pdf_digest(capsule);
            }), "missing from the runtime name table",
        );
    }
    check(
        "pdf-outline-ancestry-cycle", &capsule2, &captured2_log,
        &captured2_aux, &captured2_out,
        Box::new(|capsule| {
            assert_eq!(capsule.pdf.outlines.len(), 2);
            let a = capsule.pdf.outlines[0].object;
            let b = capsule.pdf.outlines[1].object;
            for (entry, other) in capsule.pdf.outlines.iter_mut().zip([b, a]) {
                entry.parent = Some(other);
                entry.prev = None;
                entry.next = None;
                entry.first = Some(other);
                entry.last = Some(other);
                entry.count = -1;
            }
            capsule.pdf.first_outline = None;
            capsule.pdf.last_outline = None;
            capsule.pdf.parent_outline = None;
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }), "nonempty outline has no root chain ends",
    );
    check(
        "pdf-outline-disconnected-cycle", &capsule2, &captured2_log,
        &captured2_aux, &captured2_out,
        Box::new(|capsule| {
            let root = &mut capsule.pdf.outlines[0];
            root.first = None;
            root.last = None;
            root.count = 0;
            let child = &mut capsule.pdf.outlines[1];
            child.parent = Some(child.object);
            child.first = Some(child.object);
            child.last = Some(child.object);
            child.count = -1;
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }), "outline forest does not reach every entry",
    );
    check(
        "pdf-outline-kind",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            let object = capsule.pdf.outlines[0].object;
            edit_two_output_state(capsule, |state| {
                state.pdf_objects.set_persistent_kind_for_test(
                    object,
                    crate::pdf::PdfObjectKind::Raw,
                );
            });
        }),
        "capsule Raw object",
    );
    check(
        "pdf-outline-action",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            let index = capsule.pdf.outlines[0].action.0 as usize - 1;
            let slot = &mut capsule.pdf.objects.slots[index];
            slot.used = false;
            slot.body = None;
            slot.os = None;
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "action/title",
    );
    check(
        "pdf-role-collision",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            if let Some(openaction) = capsule.pdf.openaction {
                capsule.pdf.outlines[0].action = openaction;
            }
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "claimed by both",
    );
    check(
        "secondary-id-retarget",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].id = 4;
        }),
        "restored write register",
    );
    check(
        "secondary-id-with-baseline",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].id = 4;
            if let Some(baseline) = capsule.outputs[1].input.as_mut() {
                baseline.open_stream = 4;
            }
        }),
        "restored write register",
    );
    check(
        "secondary-name-and-id-retarget", &capsule2, &captured2_log,
        &captured2_aux, &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].register_name = "or".to_string();
            capsule.outputs[1].register_value = 4;
            capsule.outputs[1].id = 4;
            capsule.outputs[1].input.as_mut().unwrap().open_stream = 4;
        }), "restored write register",
    );
    check(
        "output-position",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].position += 1;
        }),
        "position",
    );
    check(
        "output-alias",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.outputs[1].name = capsule.outputs[0].name.clone();
        }),
        "resolves to",
    );
    check(
        "outline-count-sign",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.pdf.outlines[0].count = 1;
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "count",
    );
    check(
        "outline-attr-catalog",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.pdf.outlines[0].attr = capsule.pdf.catalog;
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "reuses the catalog",
    );
    check(
        "shell-object-level",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.pdf.objects.object_stream_level = 3;
            capsule.pdf.objects.object_streams_enabled = true;
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "object-stream configuration",
    );
    check(
        "state-token-root",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            edit_two_output_state(capsule, |state| {
                let ids: Vec<_> = state.nodes.live_nodes().map(|(id, _)| id).collect();
                for id in ids {
                    if let Some(Node::Whatsit(crate::nodes::Whatsit::Pdf(
                        crate::nodes::PdfWhatsit::StartLink { action, .. },
                    ))) = state.nodes.get_mut(id)
                    {
                        action.kind = crate::pdf::link::PdfActionKind::User {
                            tokens: crate::ids::TokenList::new(vec![crate::token::Token::cs(
                                crate::ids::CsId(10_000_000),
                            )]),
                        };
                        break;
                    }
                }
            });
        }),
        "outside the restored eqtb",
    );
    check(
        "outside-page-node",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            edit_two_output_state(capsule, |state| {
                state.nodes.alloc(Node::Whatsit(crate::nodes::Whatsit::Pdf(
                    crate::nodes::PdfWhatsit::Literal {
                        late: false,
                        mode: crate::nodes::LiteralMode::SetOrigin,
                        tokens: crate::ids::TokenList::new(vec![crate::token::Token::letter(b'x')]),
                    },
                )));
            });
        }),
        "outside the unshipped page list",
    );
    check(
        "host-xord",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.host.xord[65] ^= 1;
        }),
        "TCX character translation",
    );
    check(
        "source-date-epoch",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.host.source_date_epoch = Some(1);
        }),
        "SOURCE_DATE_EPOCH",
    );
    check(
        "container-pending-writer",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            let writer = crate::pdf::PdfObjId(capsule.pdf.last_link as u32);
            let members = capsule
                .pdf
                .objects
                .active_stream
                .as_ref()
                .expect("active stream")
                .1
                .clone();
            capsule.pdf.objects.active_stream = Some((writer, members.clone()));
            for (index, member) in members.iter().enumerate() {
                let slot = &mut capsule.pdf.objects.slots[member.0 as usize - 1];
                slot.os = Some((writer, index as u32, false));
            }
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "claimed by both",
    );
    check(
        "pdf-outline-link",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.pdf.outlines[0].next = Some(capsule.pdf.outlines[1].object);
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "outline",
    );
    check(
        "pdf-last-link",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.pdf.last_link += 1;
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "pdf_last_link",
    );
    check(
        "pdf-openaction",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.pdf.openaction = Some(crate::pdf::PdfObjId(9999));
            loaded_two_output::refresh_two_output_pdf_digest(capsule);
        }),
        "openaction",
    );
    check(
        "pdf-image-table",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.state.pdf_images.last = 1;
        }),
        "image table",
    );
    check(
        "pdf-stale-digest",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            capsule.pdf.digest[0] ^= 0x40;
        }),
        "digest",
    );
    check(
        "raw-external",
        &capsule2,
        &captured2_log,
        &captured2_aux,
        &captured2_out,
        Box::new(|capsule| {
            for (observation, phase) in capsule
                .raw_files
                .iter_mut()
                .zip(capsule.raw_phases.iter())
            {
                if *phase == crate::RawFileObservationPhase::NotAux
                    && matches!(observation.role, crate::RawFileRole::External)
                {
                    observation.result_sha256[0] ^= 0x40;
                    break;
                }
            }
        }),
        "no longer matches",
    );

    // Legal source-level neighbor: a different valid hyperref article at the
    // same path is refused by the bound source identity, not matched by text.
    let original_source = read(&job_source);
    let neighbor = original_source
        .clone()
        .into_iter()
        .collect::<Vec<u8>>();
    let neighbor_text = String::from_utf8(neighbor).unwrap().replacen(
        "First paragraph carries \\textbf{bold text}",
        "First paragraph carries changed but valid text",
        1,
    );
    fs::write(&job_source, neighbor_text.as_bytes()).unwrap();
    assert_two_output_failure(
        &job,
        &job_source,
        &format,
        &capsule2,
        "source bytes changed",
        &captured2_log,
        &captured2_aux,
        &captured2_out,
    );
    fs::write(&job_source, &original_source).unwrap();
    log.push_str("legal-neighbor-source: source bytes changed\n");

    let tcx = crate::host::Host::find_file("natural.tcx", lrs_kpse::Format::Web2c)
        .expect("installed natural.tcx")
        .0;
    let tcx_result = loaded_pdf_helper_env(
        "resume-two-output-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&capsule2),
        "LRS_CHECKPOINT_TCX",
        tcx.to_str().expect("utf-8 tcx path"),
    );
    assert_eq!(tcx_result.status.code(), Some(40), "{}", stderr(&tcx_result));
    assert!(
        stderr(&tcx_result).contains("TCX character translation differs"),
        "{}",
        stderr(&tcx_result)
    );
    assert!(!job.join("article.pdf").exists());
    assert_eq!(read(&job.join("article.log")), captured2_log);
    assert_eq!(read(&job.join("article.aux")), captured2_aux);
    assert_eq!(read(&job.join("article.out")), captured2_out);
    eprintln!("TWO-OUTPUT-RESUME-TCX-REFUSAL-OK");

    fs::write(root.join("mutations.txt"), &log).unwrap();
    eprintln!("TWO-OUTPUT NEGATIVES OK\n{log}");
}

fn two_output_late_lookup_source() -> String {
    let marker = "|\n";
    let index = LATEX_HYPERREF_TWO_PASS.find(marker).expect("marker") + marker.len();
    format!(
        "{}{}",
        &LATEX_HYPERREF_TWO_PASS[..index],
        "\\newwrite\\lateattempt\n\\immediate\\openout\\lateattempt=attempt.txt\\relax\n\\immediate\\write\\lateattempt{ATTEMPT}\n\\input{lookup-late.tex}\n\\end{document}\n"
    )
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_two_output_append_failures_retry_and_late_lookup_rollback() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-two-output-retry");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    fs::write(&source, LATEX_HYPERREF_TWO_PASS).expect("write fixture");
    let job = make_job_dir(&root, "job");
    fs::copy(&source, job.join("article.tex")).expect("copy source");
    let job_source = job.join("article.tex");

    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "native pass1 for retry",
    );
    let pass1_aux = read(&job.join("article.aux"));
    let pass1_out = read(&job.join("article.out"));
    remove_two_output_files(&job);
    fs::write(job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(job.join("article.out"), &pass1_out).unwrap();
    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "native pass2 for retry",
    );
    let native_log = read(&job.join("article.log"));
    let native_pdf = read(&job.join("article.pdf"));
    let native_aux = read(&job.join("article.aux"));
    let native_out = read(&job.join("article.out"));

    remove_two_output_files(&job);
    fs::write(job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(job.join("article.out"), &pass1_out).unwrap();
    let capsule = job.join("retry.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-loaded",
            &job,
            &job_source,
            &format,
            Some(&capsule),
        ),
        "capture for append failures",
    );
    let captured_log = read(&job.join("article.log"));
    let captured_aux = read(&job.join("article.aux"));
    let captured_out = read(&job.join("article.out"));
    fs::write(job.join("keep.txt"), b"UNRELATED-KEEP\n").unwrap();

    for (role, needle) in [
        ("resume-two-output-loaded-fresh-logfail", "TWO-OUTPUT-APPEND-FAILURE-OK"),
        ("resume-two-output-loaded-fresh-auxfail", "TWO-OUTPUT-APPEND-FAILURE-OK"),
        ("resume-two-output-loaded-fresh-outfail", "TWO-OUTPUT-APPEND-FAILURE-OK"),
    ] {
        fs::write(job.join("article.log"), &captured_log).unwrap();
        fs::write(job.join("article.aux"), &captured_aux).unwrap();
        fs::write(job.join("article.out"), &captured_out).unwrap();
        let _ = fs::remove_file(job.join("article.pdf"));
        let failed = loaded_pdf_helper(role, &job, &job_source, &format, Some(&capsule));
        assert_eq!(failed.status.code(), Some(47), "{role}: {}", stderr(&failed));
        assert!(stderr(&failed).contains(needle), "{role}: {}", stderr(&failed));
        assert!(!job.join("article.pdf").exists());
        assert_eq!(read(&job.join("article.log")), captured_log);
        assert_eq!(read(&job.join("article.aux")), captured_aux);
        assert_eq!(read(&job.join("article.out")), captured_out);
        assert_eq!(read(&job.join("keep.txt")), b"UNRELATED-KEEP\n");
        eprintln!("TWO-OUTPUT-APPEND-FAILURE-OK: {role}");
    }

    fs::write(job.join("article.log"), &captured_log).unwrap();
    fs::write(job.join("article.aux"), &captured_aux).unwrap();
    fs::write(job.join("article.out"), &captured_out).unwrap();
    let _ = fs::remove_file(job.join("article.pdf"));
    let retry = loaded_pdf_helper(
        "resume-two-output-loaded-fresh-retry",
        &job,
        &job_source,
        &format,
        Some(&capsule),
    );
    require_success(&retry, "same-VM retry after append failure");
    for which in ["log", "aux", "out"] {
        assert!(
            stderr(&retry).contains(&format!(
                "TWO-OUTPUT-FRESH-APPEND-FAILURE-UNCHANGED: {which} retrying same VM"
            )),
            "retry did not exercise {which}: {}",
            stderr(&retry)
        );
    }
    eprintln!("{}", stderr(&retry));
    assert_eq!(read(&job.join("article.log")), native_log);
    assert_eq!(read(&job.join("article.pdf")), native_pdf);
    assert_eq!(read(&job.join("article.aux")), native_aux);
    assert_eq!(read(&job.join("article.out")), native_out);
    assert_eq!(read(&job.join("keep.txt")), b"UNRELATED-KEEP\n");
    eprintln!("TWO-OUTPUT-SAME-VM-RETRY-OK");

    // Late unrecorded lookup: the suffix opens an attempt-created output and
    // then requests an input the capsule never recorded.  Rollback must
    // restore both new output prefixes and the log, remove only that attempt
    // output, and leave the unrelated keep.txt untouched.
    let late_source = two_output_late_lookup_source();
    let late_root = test_root("loaded-two-output-late-lookup");
    let late_path = late_root.join("src").join("article.tex");
    fs::create_dir_all(late_path.parent().unwrap()).unwrap();
    fs::write(&late_path, &late_source).unwrap();
    let late_job = make_job_dir(&late_root, "job");
    fs::copy(&late_path, late_job.join("article.tex")).unwrap();
    fs::write(late_job.join("lookup-late.tex"), b"LATE-INPUT\n").unwrap();
    let late_job_source = late_job.join("article.tex");
    require_success(
        &loaded_pdf_helper("run", &late_job, &late_job_source, &format, None),
        "native pass1 for late lookup",
    );
    let late_pass1_aux = read(&late_job.join("article.aux"));
    let late_pass1_out = read(&late_job.join("article.out"));
    remove_two_output_files(&late_job);
    let _ = fs::remove_file(late_job.join("attempt.txt"));
    fs::write(late_job.join("article.aux"), &late_pass1_aux).unwrap();
    fs::write(late_job.join("article.out"), &late_pass1_out).unwrap();
    let late_capsule = late_job.join("late.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-loaded",
            &late_job,
            &late_job_source,
            &format,
            Some(&late_capsule),
        ),
        "capture late-lookup case",
    );
    let late_log_prefix = read(&late_job.join("article.log"));
    let late_aux_prefix = read(&late_job.join("article.aux"));
    let late_out_prefix = read(&late_job.join("article.out"));
    fs::write(late_job.join("keep.txt"), b"UNRELATED-KEEP\n").unwrap();
    let rejected = loaded_pdf_helper(
        "resume-two-output-loaded-fresh",
        &late_job,
        &late_job_source,
        &format,
        Some(&late_capsule),
    );
    assert_eq!(rejected.status.code(), Some(40), "{}", stderr(&rejected));
    assert!(
        stderr(&rejected).contains("unrecorded continuation lookup"),
        "{}",
        stderr(&rejected)
    );
    assert!(!late_job.join("article.pdf").exists());
    assert!(!late_job.join("attempt.txt").exists(), "attempt output was not removed");
    assert_eq!(read(&late_job.join("keep.txt")), b"UNRELATED-KEEP\n");
    assert_eq!(read(&late_job.join("article.log")), late_log_prefix);
    assert_eq!(read(&late_job.join("article.aux")), late_aux_prefix);
    assert_eq!(read(&late_job.join("article.out")), late_out_prefix);
    eprintln!("TWO-OUTPUT-LATE-LOOKUP-ROLLBACK-OK");
}

fn hyperref_outline_attr_source() -> String {
    LATEX_HYPERREF_TWO_PASS.replacen(
        "\\subsection{First subsection}\n",
        "\\subsection{First subsection}\n\\pdfoutline attr {/C [1 0 0]} goto name{section.1} count 0 {Manual attr}\n",
        1,
    )
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_two_output_outline_attr_is_owned_end_to_end() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-two-output-attr");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, hyperref_outline_attr_source()).unwrap();
    let job = make_job_dir(&root, "job");
    fs::copy(&source, job.join("article.tex")).unwrap();
    let job_source = job.join("article.tex");

    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "native attr first pass",
    );
    let native_log = read(&job.join("article.log"));
    let native_pdf = read(&job.join("article.pdf"));
    let native_aux = read(&job.join("article.aux"));
    let native_out = read(&job.join("article.out"));
    let doc = lopdf::Document::load_mem(&native_pdf).expect("parse attr PDF");
    let outlines = pdf_object_dict(
        &doc,
        doc.catalog().unwrap().get(b"Outlines").expect("attr outline root"),
    );
    let first = pdf_object_dict(&doc, outlines.get(b"First").expect("attr outline first"));
    assert!(
        first.get(b"A").is_ok(),
        "manual outline entry has no action"
    );
    assert!(
        first.get(b"Attr").is_ok() || first.get(b"C").is_ok(),
        "manual outline entry has no attr dictionary"
    );

    remove_two_output_files(&job);
    fs::copy(&source, job.join("article.tex")).unwrap();
    let capsule = job.join("attr.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-loaded",
            &job,
            &job_source,
            &format,
            Some(&capsule),
        ),
        "attr capture",
    );
    let captured = loaded_two_output::decode_loaded_two_output(&read(&capsule))
        .expect("decode attr capsule");
    assert!(
        captured.pdf.outlines.iter().any(|entry| entry.attr.is_some()),
        "captured outline attr is missing"
    );
    assert!(!job.join("article.pdf").exists());
    let resumed = loaded_pdf_helper(
        "resume-two-output-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&capsule),
    );
    require_success(&resumed, "attr prepared resume");
    assert_eq!(read(&job.join("article.log")), native_log, "attr log differs");
    assert_eq!(read(&job.join("article.pdf")), native_pdf, "attr PDF differs");
    assert_eq!(read(&job.join("article.aux")), native_aux, "attr aux differs");
    assert_eq!(read(&job.join("article.out")), native_out, "attr out differs");
    eprintln!("TWO-OUTPUT-ATTR-END-TO-END-OK");
}

// ---------------------------------------------------------------------------
// V12: private two-output hyperref suffix-edit profile (nested V11 audit
// capsule + V7 raw-prefix admission).
// ---------------------------------------------------------------------------

pub(crate) const LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL: &str = r#"\documentclass{article}
\usepackage{hyperref}
\everyjob={\message{REPLAYED-EVERYJOB}}
\begin{document}
\section{First section}
\subsection{First subsection}
First paragraph carries \textbf{bold text}, a bookmark target\label{sec:first}, a reference to \ref{sec:first}, and \url{https://example.invalid/}; it must resolve the section anchor and link.
\makeatletter
\@ifundefined{r@sec:first}{}{\section{Second section}\label{sec:second}}
\makeatother

\typeout{HYPERREF-PREFIX-ONCE}
\catcode`\|=13 \let|=\relax
|
Second paragraph references Section~\ref{sec:first} again and closes.
\end{document}
"#;

const V12_EDIT_TAIL: &str =
    "Second paragraph references Section~\\ref{sec:first} again and closes.\n\\end{document}\n";

const V12_EDITED_TAIL: &str = "\\subsection{Edited destination}\\label{sec:edited}\nSecond paragraph references Sections~\\ref{sec:first} and~\\ref{sec:second} again and closes.\n\\end{document}\n";

const V12_SECOND_EDIT_TAIL: &str = "\\subsection{Second edited destination}\\label{sec:second-edit}\nSecond paragraph references Sections~\\ref{sec:first} and~\\ref{sec:second} again and reopens.\n\\end{document}\n";

fn v12_fixture_with_tail(tail: &str) -> String {
    LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL
        .strip_suffix(V12_EDIT_TAIL)
        .expect("V12 fixture tail")
        .to_string()
        + tail
}

fn v12_edited_fixture() -> String {
    v12_fixture_with_tail(V12_EDITED_TAIL)
}

fn v12_second_edited_fixture() -> String {
    v12_fixture_with_tail(V12_SECOND_EDIT_TAIL)
}

fn rewrite_two_output_edit_capsule(
    path: &Path,
    dest: &Path,
    mutate: impl FnOnce(&mut loaded_two_output_edit::LoadedTwoOutputEditCapsule),
) {
    let bytes = fs::read(path).expect("read V12 capsule");
    let mut capsule = loaded_two_output_edit::decode_loaded_two_output_edit(&bytes)
        .expect("decode V12 capsule");
    mutate(&mut capsule);
    let encoded =
        loaded_two_output_edit::encode_loaded_two_output_edit(&capsule).expect("encode V12 capsule");
    fs::write(dest, encoded).expect("write V12 capsule");
}

fn rewrite_two_output_edit_inner(
    path: &Path,
    dest: &Path,
    mutate: impl FnOnce(&mut loaded_two_output::LoadedTwoOutputCapsule),
) {
    let bytes = fs::read(path).expect("read V12 capsule");
    let mut capsule = loaded_two_output_edit::decode_loaded_two_output_edit(&bytes)
        .expect("decode V12 capsule");
    let mut inner = loaded_two_output::decode_loaded_two_output(&capsule.inner_capsule)
        .expect("decode nested V11 capsule");
    mutate(&mut inner);
    capsule.inner_capsule = loaded_two_output::encode_loaded_two_output(&inner)
        .expect("encode nested V11 capsule");
    capsule.inner_capsule_sha256 = sha256(&capsule.inner_capsule);
    let encoded =
        loaded_two_output_edit::encode_loaded_two_output_edit(&capsule).expect("encode V12 capsule");
    fs::write(dest, encoded).expect("write V12 capsule");
}

fn restore_two_output_edit_prefixes(
    dir: &Path,
    log: &[u8],
    aux: &[u8],
    out: &[u8],
) {
    fs::write(dir.join("article.log"), log).unwrap();
    fs::write(dir.join("article.aux"), aux).unwrap();
    fs::write(dir.join("article.out"), out).unwrap();
    let _ = fs::remove_file(dir.join("article.pdf"));
}

fn assert_two_output_edit_prefixes(
    dir: &Path,
    log: &[u8],
    aux: &[u8],
    out: &[u8],
) {
    assert!(!dir.join("article.pdf").exists(), "refusal created a PDF");
    assert_eq!(read(&dir.join("article.log")), log, "log changed");
    assert_eq!(read(&dir.join("article.aux")), aux, "aux changed");
    assert_eq!(read(&dir.join("article.out")), out, "out changed");
}

fn assert_two_output_edit_failure(
    role: &str,
    dir: &Path,
    source: &Path,
    format: &Path,
    capsule: &Path,
    needle: &str,
    captured_log: &[u8],
    captured_aux: &[u8],
    captured_out: &[u8],
) {
    let rejected = loaded_pdf_helper(role, dir, source, format, Some(capsule));
    assert_eq!(
        rejected.status.code(),
        Some(40),
        "expected `{needle}`, got stdout={} stderr={}",
        String::from_utf8_lossy(&rejected.stdout),
        stderr(&rejected)
    );
    assert!(
        stderr(&rejected).contains(needle),
        "expected `{needle}`, got: {}",
        stderr(&rejected)
    );
    assert_two_output_edit_prefixes(dir, captured_log, captured_aux, captured_out);
    eprintln!("V12-REFUSAL-OK: {needle}");
}

fn assert_hyperref_edited_pass2_pdf(bytes: &[u8]) -> String {
    let summary = assert_hyperref_second_pass_pdf(bytes);
    let doc = lopdf::Document::load_mem(bytes).expect("parse edited second-pass PDF");
    let names = pdf_dest_names(&doc);
    for expected in [
        b"Doc-Start".as_slice(),
        b"page.1".as_slice(),
        b"section.1".as_slice(),
        b"section.2".as_slice(),
        b"subsection.1.1".as_slice(),
        b"subsection.2.1".as_slice(),
    ] {
        assert!(
            names.iter().any(|(name, _)| name == expected),
            "edited pass 2 lacks destination {}",
            String::from_utf8_lossy(expected)
        );
    }
    let catalog = doc.catalog().expect("edited catalog");
    let outlines = pdf_object_dict(
        &doc,
        catalog.get(b"Outlines").expect("edited outline root"),
    );
    let mut titles = Vec::new();
    collect_pdf_outline_titles(
        &doc,
        outlines.get(b"First").expect("edited outline first"),
        &mut titles,
    );
    assert_eq!(titles.len(), 2, "edited pass-2 TOC must stay the reviewed two-entry tree");
    assert!(
        titles
            .iter()
            .any(|title| title.windows("First section".len()).any(|w| w == b"First section")),
        "edited pass-2 TOC lost First section"
    );
    assert!(
        titles
            .iter()
            .any(|title| title.windows("First subsection".len()).any(|w| w == b"First subsection")),
        "edited pass-2 TOC lost First subsection"
    );
    assert!(
        !titles
            .iter()
            .any(|title| title.windows("Edited destination".len()).any(|w| w == b"Edited destination")),
        "the new .out bookmark must not be claimed visible in the pass-2 PDF outline"
    );
    format!("{summary} toc_entries={} edited_dest=true", titles.len())
}

fn collect_pdf_outline_titles(
    doc: &lopdf::Document,
    first: &lopdf::Object,
    titles: &mut Vec<Vec<u8>>,
) {
    let mut current = first.clone();
    loop {
        let dict = pdf_object_dict(doc, &current);
        if let Ok(title) = dict.get(b"Title") {
            titles.push(pdf_object_text(doc, title));
        }
        if let Ok(child) = dict.get(b"First") {
            collect_pdf_outline_titles(doc, child, titles);
        }
        match dict.get(b"Next") {
            Ok(next) => current = next.clone(),
            Err(_) => break,
        }
    }
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_two_output_edit_suffix_reuse_matches_clean_edited_pass2() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-two-output-edit-positive");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).expect("source dir");
    let original_text = LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL.to_string();
    let original_bytes = original_text.clone().into_bytes();
    fs::write(&source, &original_bytes).expect("write V12 original fixture");
    assert_eq!(original_bytes.len(), 597);
    assert_eq!(sha256(&original_bytes), sha256(LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL.as_bytes()));

    let job = make_job_dir(&root, "job");
    fs::copy(&source, job.join("article.tex")).expect("copy source into job");
    let job_source = job.join("article.tex");
    let evidence = root.join("evidence");
    fs::create_dir_all(&evidence).expect("evidence dir");

    // First-pass unchanged positive: native pass 1, V12 capture and both
    // resume modes must reproduce all four artifacts exactly.
    remove_two_output_files(&job);
    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "V12 native first pass",
    );
    let pass1_native = evidence.join("pass1-native");
    save_two_output_files(&job, &pass1_native);
    let pass1_log = read(&pass1_native.join("article.log"));
    let pass1_pdf = read(&pass1_native.join("article.pdf"));
    let pass1_aux = read(&pass1_native.join("article.aux"));
    let pass1_out = read(&pass1_native.join("article.out"));
    assert_eq!(pass1_aux.len(), 462);
    assert_eq!(
        hex(&sha256(&pass1_aux)),
        "1f22ecfb0441a89a2222845215d88f424efca3de4bbc94fb8bdc5a21e4fa1785"
    );
    assert_eq!(pass1_out.len(), 251);
    assert_eq!(
        hex(&sha256(&pass1_out)),
        "467ae7920fa5059513e2376e66bb6ef0ab6e53af948eed27287a360b97e6a2a5"
    );
    let pass1_semantics = assert_hyperref_first_pass_pdf(&pass1_pdf);
    assert_eq!(count_bytes(&pass1_log, b"HYPERREF-PREFIX-ONCE"), 1);
    assert_eq!(count_bytes(&pass1_log, b"This is lrs-vm"), 1);
    assert_eq!(count_bytes(&pass1_log, b"REPLAYED-EVERYJOB"), 0);

    remove_two_output_files(&job);
    let capsule1 = job.join("v12-pass1.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-edit-loaded",
            &job,
            &job_source,
            &format,
            Some(&capsule1),
        ),
        "V12 first-pass capture",
    );
    assert!(!job.join("article.pdf").exists(), "capture wrote a PDF");
    let captured1_log = read(&job.join("article.log"));
    let captured1_aux = read(&job.join("article.aux"));
    let captured1_out = read(&job.join("article.out"));
    save_two_output_files(&job, &evidence.join("pass1-captured-prefixes"));
    assert!(pass1_log.starts_with(&captured1_log));
    assert!(pass1_aux.starts_with(&captured1_aux));
    assert!(pass1_out.starts_with(&captured1_out));

    let outer_bytes = read(&capsule1);
    let outer = loaded_two_output_edit::decode_loaded_two_output_edit(&outer_bytes)
        .expect("decode V12 first-pass capsule");
    assert_eq!(
        outer.magic,
        loaded_two_output_edit::LOADED_TWO_OUTPUT_EDIT_CAPSULE_MAGIC
    );
    assert_eq!(
        outer.version,
        loaded_two_output_edit::LOADED_TWO_OUTPUT_EDIT_CAPSULE_VERSION
    );
    assert_eq!(
        outer.engine,
        loaded_two_output_edit::LOADED_TWO_OUTPUT_EDIT_ENGINE_IDENTITY
    );
    assert_eq!(
        outer.profile,
        loaded_two_output_edit::LOADED_TWO_OUTPUT_EDIT_PROFILE_NAME
    );
    assert_eq!(
        outer.profile_version,
        loaded_two_output_edit::LOADED_TWO_OUTPUT_EDIT_PROFILE_VERSION
    );
    assert_eq!(sha256(&outer.inner_capsule), outer.inner_capsule_sha256);
    let inner1 = loaded_two_output::decode_loaded_two_output(&outer.inner_capsule)
        .expect("decode nested first-pass V11 capsule");
    assert_eq!(
        inner1.magic,
        loaded_two_output::LOADED_TWO_OUTPUT_CAPSULE_MAGIC
    );
    assert_eq!(inner1.version, loaded_two_output::LOADED_TWO_OUTPUT_CAPSULE_VERSION);
    assert_eq!(inner1.engine, loaded_two_output::LOADED_TWO_OUTPUT_ENGINE_IDENTITY);
    assert_eq!(inner1.source, outer.original_source);
    assert_eq!(inner1.source.len, 597);
    assert_eq!(
        inner1.source.sha256,
        sha256(&original_bytes)
    );
    assert_eq!(outer.prefix.len, 512);
    assert_eq!(outer.prefix.next_line, 14);
    assert_eq!(outer.prefix.line_count, 16);
    assert_eq!(
        outer.prefix.sha256,
        sha256(&original_bytes[..512])
    );
    assert_eq!(&outer.original_prefix, &original_bytes[..512]);
    assert_eq!(inner1.file_history[0].next, 14);
    assert_eq!(inner1.state.files[0].next, 14);
    assert_eq!(inner1.state.files[0].lines.len(), 16);
    assert_eq!(inner1.outputs.len(), 2);
    assert_eq!(inner1.outputs[0].id, 1);
    assert_eq!(inner1.outputs[0].register_name, "@mainaux");
    assert_eq!(inner1.outputs[1].id, 3);
    assert_eq!(inner1.outputs[1].register_name, "@outlinefile");
    assert!(inner1.outputs[0].created_new && inner1.outputs[1].created_new);
    assert!(inner1.outputs[0].input.is_none() && inner1.outputs[1].input.is_none());
    eprintln!(
        "V12 capsule: prefix={} next_line={} lines={} inner={} B",
        outer.prefix.len,
        outer.prefix.next_line,
        outer.prefix.line_count,
        outer.inner_capsule.len()
    );

    let resumed = loaded_pdf_helper(
        "resume-two-output-edit-loaded",
        &job,
        &job_source,
        &format,
        Some(&capsule1),
    );
    require_success(&resumed, "V12 full-load unchanged resume");
    assert_eq!(read(&job.join("article.log")), pass1_log);
    assert_eq!(read(&job.join("article.pdf")), pass1_pdf);
    assert_eq!(read(&job.join("article.aux")), pass1_aux);
    assert_eq!(read(&job.join("article.out")), pass1_out);
    save_two_output_files(&job, &evidence.join("pass1-full-load-resume"));

    restore_two_output_edit_prefixes(&job, &captured1_log, &captured1_aux, &captured1_out);
    let resumed = loaded_pdf_helper(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&capsule1),
    );
    require_success(&resumed, "V12 prepared-format unchanged resume");
    assert_eq!(read(&job.join("article.log")), pass1_log);
    assert_eq!(read(&job.join("article.pdf")), pass1_pdf);
    assert_eq!(read(&job.join("article.aux")), pass1_aux);
    assert_eq!(read(&job.join("article.out")), pass1_out);
    save_two_output_files(&job, &evidence.join("pass1-prepared-resume"));
    eprintln!("V12 first-pass unchanged positive: full-load and prepared byte-equal");

    // Genuine second pass from the same pass-1 aux/out baselines.
    remove_two_output_files(&job);
    fs::copy(&pass1_native.join("article.aux"), job.join("article.aux")).unwrap();
    fs::copy(&pass1_native.join("article.out"), job.join("article.out")).unwrap();
    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "V12 native unedited second pass",
    );
    let pass2_native = evidence.join("pass2-native-unedited");
    save_two_output_files(&job, &pass2_native);
    let pass2_aux = read(&pass2_native.join("article.aux"));
    let pass2_out = read(&pass2_native.join("article.out"));
    let pass2_pdf = read(&pass2_native.join("article.pdf"));
    let pass2_log = read(&pass2_native.join("article.log"));
    assert_ne!(pass2_aux, pass1_aux);
    assert_ne!(pass2_out, pass1_out);

    remove_two_output_files(&job);
    fs::copy(&pass1_native.join("article.aux"), job.join("article.aux")).unwrap();
    fs::copy(&pass1_native.join("article.out"), job.join("article.out")).unwrap();
    let capsule2 = job.join("v12-pass2.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-edit-loaded",
            &job,
            &job_source,
            &format,
            Some(&capsule2),
        ),
        "V12 genuine second-pass capture",
    );
    assert!(!job.join("article.pdf").exists(), "second-pass capture wrote a PDF");
    let captured2_log = read(&job.join("article.log"));
    let captured2_aux = read(&job.join("article.aux"));
    let captured2_out = read(&job.join("article.out"));
    save_two_output_files(&job, &evidence.join("pass2-captured-prefixes"));
    assert!(pass2_log.starts_with(&captured2_log));
    assert!(pass2_aux.starts_with(&captured2_aux));
    assert!(pass2_out.starts_with(&captured2_out));
    assert_eq!(captured2_aux.len(), 138);
    assert_eq!(
        hex(&sha256(&captured2_aux)),
        "c11b9095bba22a04ff04fa43fe49d7b17bbb033276a8422d267434ca545ad106"
    );
    assert!(captured2_out.is_empty());

    let outer2_bytes = read(&capsule2);
    let outer2 = loaded_two_output_edit::decode_loaded_two_output_edit(&outer2_bytes)
        .expect("decode V12 second-pass capsule");
    let inner2 = loaded_two_output::decode_loaded_two_output(&outer2.inner_capsule)
        .expect("decode nested second-pass V11 capsule");
    assert_eq!(inner2.outputs.len(), 2);
    assert!(inner2.outputs[0].input.is_some() && inner2.outputs[1].input.is_some());
    assert_eq!(inner2.outputs[0].input.as_ref().unwrap().bytes, pass1_aux);
    assert_eq!(inner2.outputs[1].input.as_ref().unwrap().bytes, pass1_out);
    assert_eq!(inner2.outputs[0].input.as_ref().unwrap().reads.len(), 1);
    assert_eq!(inner2.outputs[1].input.as_ref().unwrap().reads.len(), 2);
    assert_eq!(inner2.pdf.objects.dest_names.len(), 2);
    assert_eq!(inner2.pdf.outlines.len(), 2);

    // Field-diff evidence: re-encode the derived inner capsule with only the
    // allowlisted fields reverted and require exact equality with the original
    // nested bytes.  This proves every other FormatState field and every
    // output/receipt/PDF/format/host/log field is byte-identical.
    let edited_bytes = v12_edited_fixture().into_bytes();
    let edited_lines = split_lines(&edited_bytes, true, &loaded_edit::identity_xord());
    let derived = loaded_two_output_edit::derive_edited_inner(
        loaded_two_output::decode_loaded_two_output(&outer2.inner_capsule).unwrap(),
        &edited_lines,
        &edited_bytes,
    );
    let derived_bytes =
        loaded_two_output::encode_loaded_two_output(&derived).expect("encode derived inner");
    let mut reverted = loaded_two_output::decode_loaded_two_output(&derived_bytes)
        .expect("decode derived inner");
    let mut original_copy = loaded_two_output::decode_loaded_two_output(&outer2.inner_capsule)
        .expect("decode original inner");
    reverted.source.len = original_copy.source.len;
    reverted.source.sha256 = original_copy.source.sha256;
    reverted.file_history[0].len = original_copy.file_history[0].len;
    reverted.file_history[0].sha256 = original_copy.file_history[0].sha256;
    reverted.file_history[0].lines_sha256 = original_copy.file_history[0].lines_sha256;
    std::mem::swap(
        &mut reverted.state.files[0].lines,
        &mut original_copy.state.files[0].lines,
    );
    let reverted_bytes =
        loaded_two_output::encode_loaded_two_output(&reverted).expect("encode reverted inner");
    assert_eq!(
        reverted_bytes, outer2.inner_capsule,
        "derivation changed a field outside the declared allowlist"
    );
    assert_ne!(derived.source.sha256, inner2.source.sha256);
    assert_eq!(derived.source.sha256, sha256(&edited_bytes));
    assert_eq!(derived.source.len, edited_bytes.len() as u64);
    assert_eq!(derived.source.path, inner2.source.path);
    assert_eq!(derived.file_history[0].len, edited_bytes.len() as u64);
    assert_eq!(derived.file_history[0].sha256, sha256(&edited_bytes));
    assert_eq!(
        derived.file_history[0].lines_sha256,
        loaded::lines_sha256(&edited_lines)
    );
    assert_eq!(derived.file_history[0].path, inner2.file_history[0].path);
    assert_eq!(derived.file_history[0].next, inner2.file_history[0].next);
    assert_eq!(&derived.file_history[1..], &inner2.file_history[1..]);
    assert_eq!(derived.state.files[0].lines, edited_lines);
    assert_eq!(derived.state.files[0].next, inner2.state.files[0].next);
    assert_eq!(derived.state.files[0].name, inner2.state.files[0].name);
    assert_eq!(derived.state.files[0].display, inner2.state.files[0].display);
    assert_eq!(derived.state.files.len(), inner2.state.files.len());
    for (derived_file, original_file) in
        derived.state.files[1..].iter().zip(&inner2.state.files[1..])
    {
        assert_eq!(derived_file.name, original_file.name);
        assert_eq!(derived_file.display, original_file.display);
        assert_eq!(derived_file.lines, original_file.lines);
        assert_eq!(derived_file.next, original_file.next);
    }

    // Clean edited pass 2 from the same pass-1 aux/out (not a new pass 1).
    fs::write(&job_source, &edited_bytes).expect("write edited fixture");
    remove_two_output_files(&job);
    fs::copy(&pass1_native.join("article.aux"), job.join("article.aux")).unwrap();
    fs::copy(&pass1_native.join("article.out"), job.join("article.out")).unwrap();
    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "clean edited second pass",
    );
    let edited_native = evidence.join("pass2-native-edited");
    save_two_output_files(&job, &edited_native);
    let edited_log = read(&edited_native.join("article.log"));
    let edited_pdf = read(&edited_native.join("article.pdf"));
    let edited_aux = read(&edited_native.join("article.aux"));
    let edited_out = read(&edited_native.join("article.out"));
    assert_ne!(edited_log, pass2_log, "edit did not change the log");
    assert_ne!(edited_pdf, pass2_pdf, "edit did not change the PDF");
    assert_ne!(edited_aux, pass2_aux, "edit did not change the aux");
    assert_ne!(edited_out, pass2_out, "edit did not change the out");
    assert_eq!(edited_pdf.len(), 50_513);
    assert_eq!(
        hex(&sha256(&edited_pdf)),
        "c32b0cdcfdda07f1b84f40f0490904b9a777913d2575ea7b0708eff0a27b4091"
    );
    assert_eq!(edited_aux.len(), 827);
    assert_eq!(
        hex(&sha256(&edited_aux)),
        "8b5c7a98e05e7296bb803c2303b6255d6a7276a2c2c5213a9b080f4eb2b87355"
    );
    assert_eq!(edited_out.len(), 517);
    assert_eq!(
        hex(&sha256(&edited_out)),
        "55f80647de27247ef0f39491a68d072f72802e5790d4b3d55f751e3fe814d4ea"
    );
    let edited_semantics = assert_hyperref_edited_pass2_pdf(&edited_pdf);
    assert_eq!(count_bytes(&edited_log, b"HYPERREF-PREFIX-ONCE"), 1);
    assert_eq!(count_bytes(&edited_log, b"REPLAYED-EVERYJOB"), 0);
    assert_eq!(count_bytes(&edited_out, b"\\BOOKMARK"), 4);
    assert_eq!(count_bytes(&edited_out, b"subsection.2.1"), 1);
    assert_eq!(count_bytes(&edited_out, b"\\000E\\000d\\000i\\000t\\000e\\000d"), 1);
    assert_eq!(count_bytes(&edited_aux, b"\\newlabel{sec:edited}"), 1);

    // The original source is not available during resume: only the edited
    // file and the immutable capsule remain.  Restore the captured pass-2
    // prefixes and run both V12 resume modes.
    restore_two_output_edit_prefixes(&job, &captured2_log, &captured2_aux, &captured2_out);
    let resumed = loaded_pdf_helper(
        "resume-two-output-edit-loaded",
        &job,
        &job_source,
        &format,
        Some(&capsule2),
    );
    require_success(&resumed, "V12 full-load edited resume");
    assert_eq!(read(&job.join("article.log")), edited_log, "edited full log differs");
    assert_eq!(read(&job.join("article.pdf")), edited_pdf, "edited full PDF differs");
    assert_eq!(read(&job.join("article.aux")), edited_aux, "edited full aux differs");
    assert_eq!(read(&job.join("article.out")), edited_out, "edited full out differs");
    save_two_output_files(&job, &evidence.join("pass2-full-load-edited-resume"));

    restore_two_output_edit_prefixes(&job, &captured2_log, &captured2_aux, &captured2_out);
    let resumed = loaded_pdf_helper(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&capsule2),
    );
    require_success(&resumed, "V12 prepared-format edited resume");
    assert_eq!(read(&job.join("article.log")), edited_log, "edited prepared log differs");
    assert_eq!(read(&job.join("article.pdf")), edited_pdf, "edited prepared PDF differs");
    assert_eq!(read(&job.join("article.aux")), edited_aux, "edited prepared aux differs");
    assert_eq!(read(&job.join("article.out")), edited_out, "edited prepared out differs");
    save_two_output_files(&job, &evidence.join("pass2-prepared-edited-resume"));

    // Second actual edit reusing the immutable capsule bytes.
    let capsule_before = read(&capsule2);
    let second_bytes = v12_second_edited_fixture().into_bytes();
    fs::write(&job_source, &second_bytes).expect("write second edited fixture");
    remove_two_output_files(&job);
    fs::copy(&pass1_native.join("article.aux"), job.join("article.aux")).unwrap();
    fs::copy(&pass1_native.join("article.out"), job.join("article.out")).unwrap();
    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "clean second-edited second pass",
    );
    let second_native = evidence.join("pass2-native-second-edited");
    save_two_output_files(&job, &second_native);
    let second_log = read(&second_native.join("article.log"));
    let second_pdf = read(&second_native.join("article.pdf"));
    let second_aux = read(&second_native.join("article.aux"));
    let second_out = read(&second_native.join("article.out"));
    assert_ne!(second_pdf, edited_pdf);
    assert_ne!(second_aux, edited_aux);
    assert_ne!(second_out, edited_out);
    restore_two_output_edit_prefixes(&job, &captured2_log, &captured2_aux, &captured2_out);
    let resumed = loaded_pdf_helper(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&capsule2),
    );
    require_success(&resumed, "V12 prepared reuse for second actual edit");
    assert_eq!(read(&job.join("article.log")), second_log, "second edit log differs");
    assert_eq!(read(&job.join("article.pdf")), second_pdf, "second edit PDF differs");
    assert_eq!(read(&job.join("article.aux")), second_aux, "second edit aux differs");
    assert_eq!(read(&job.join("article.out")), second_out, "second edit out differs");
    assert_eq!(read(&capsule2), capsule_before, "V12 capsule was mutated by reuse");
    save_two_output_files(&job, &evidence.join("pass2-prepared-second-edit-resume"));
    eprintln!("V12-REUSE-SECOND-EDIT-OK");

    assert_eq!(
        read(&source), original_bytes,
        "the original backup path must not be required or changed"
    );
    let summary = format!(
        "V12 two-output hyperref suffix-edit proof\n\
         format={} bytes={} sha256={}\n\
         original_source={} bytes={} sha256={}\n\
         prefix_len={} next_line={} line_count={} prefix_sha={}\n\
         edited_source={} bytes={} sha256={}\n\
         pass1_log={} pass1_pdf={} pass1_aux={} pass1_out={}\n\
         pass1_semantics={pass1_semantics}\n\
         pass2_unedited_log={} pass2_unedited_pdf={} pass2_unedited_aux={} pass2_unedited_out={}\n\
         pass2_edited_log={} pass2_edited_pdf={} pass2_edited_aux={} pass2_edited_out={}\n\
         pass2_edited_semantics={edited_semantics}\n\
         captured2_log_len={} captured2_aux_len={} captured2_out_len={}\n\
         v12_capsule_bytes={} inner_v11_bytes={}\n",
        format.display(),
        read(&format).len(),
        hex(&sha256(&read(&format))),
        source.display(),
        original_bytes.len(),
        hex(&sha256(&original_bytes)),
        outer2.prefix.len,
        outer2.prefix.next_line,
        outer2.prefix.line_count,
        hex(&outer2.prefix.sha256),
        job_source.display(),
        edited_bytes.len(),
        hex(&sha256(&edited_bytes)),
        hex(&sha256(&pass1_log)),
        hex(&sha256(&pass1_pdf)),
        hex(&sha256(&pass1_aux)),
        hex(&sha256(&pass1_out)),
        hex(&sha256(&pass2_log)),
        hex(&sha256(&pass2_pdf)),
        hex(&sha256(&pass2_aux)),
        hex(&sha256(&pass2_out)),
        hex(&sha256(&edited_log)),
        hex(&sha256(&edited_pdf)),
        hex(&sha256(&edited_aux)),
        hex(&sha256(&edited_out)),
        captured2_log.len(),
        captured2_aux.len(),
        captured2_out.len(),
        outer2_bytes.len(),
        outer2.inner_capsule.len(),
    );
    fs::write(evidence.join("RESULTS.txt"), &summary).unwrap();
    println!("{summary}");
    eprintln!("EVIDENCE ROOT {}", evidence.display());
}

fn v12_capture_second_pass(
    root: &Path,
    name: &str,
    source_text: &str,
    pass1_aux: &[u8],
    pass1_out: &[u8],
    format: &Path,
) -> (PathBuf, PathBuf, PathBuf, Vec<u8>, Vec<u8>, Vec<u8>) {
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, source_text).unwrap();
    let job = make_job_dir(root, name);
    fs::copy(&source, job.join("article.tex")).unwrap();
    let job_source = job.join("article.tex");
    fs::write(job.join("article.aux"), pass1_aux).unwrap();
    fs::write(job.join("article.out"), pass1_out).unwrap();
    let capsule = job.join("two-output-edit.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-edit-loaded",
            &job,
            &job_source,
            format,
            Some(&capsule),
        ),
        "V12 second-pass capture",
    );
    assert!(!job.join("article.pdf").exists());
    let log = read(&job.join("article.log"));
    let aux = read(&job.join("article.aux"));
    let out = read(&job.join("article.out"));
    (source, job, job_source, log, aux, out)
}

#[test]
#[ignore = "requires LRS_CHECKPOINT_FORMAT and an independent-process evidence root"]
fn loaded_two_output_edit_negatives_are_fail_closed() {
    let Some(format) = retained_loaded_format() else {
        eprintln!("skipped: no retained loaded format");
        return;
    };
    let root = test_root("loaded-two-output-edit-negatives");
    let source = root.join("src").join("article.tex");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL).unwrap();
    let job = make_job_dir(&root, "job");
    fs::copy(&source, job.join("article.tex")).unwrap();
    let job_source = job.join("article.tex");

    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "V12 native first pass for negatives",
    );
    let pass1_aux = read(&job.join("article.aux"));
    let pass1_out = read(&job.join("article.out"));
    assert_eq!(pass1_aux.len(), 462);
    assert_eq!(pass1_out.len(), 251);

    remove_two_output_files(&job);
    fs::write(job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(job.join("article.out"), &pass1_out).unwrap();
    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "V12 native unedited second pass for negatives",
    );
    let unedited_log = read(&job.join("article.log"));
    let unedited_pdf = read(&job.join("article.pdf"));
    let unedited_aux = read(&job.join("article.aux"));
    let unedited_out = read(&job.join("article.out"));

    remove_two_output_files(&job);
    fs::write(job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(job.join("article.out"), &pass1_out).unwrap();
    let capsule = job.join("neg.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-edit-loaded",
            &job,
            &job_source,
            &format,
            Some(&capsule),
        ),
        "V12 second-pass capture for negatives",
    );
    let cap_log = read(&job.join("article.log"));
    let cap_aux = read(&job.join("article.aux"));
    let cap_out = read(&job.join("article.out"));
    assert!(!job.join("article.pdf").exists());
    let inner_base = loaded_two_output::decode_loaded_two_output(
        &loaded_two_output_edit::decode_loaded_two_output_edit(&read(&capsule))
            .unwrap()
            .inner_capsule,
    )
    .unwrap();
    assert!(!inner_base.raw_files.is_empty(), "fixture has no raw receipts");
    assert_eq!(inner_base.raw_files.len(), inner_base.raw_phases.len());

    let edited_text = v12_edited_fixture();
    let edited_bytes = edited_text.clone().into_bytes();
    fs::write(&job_source, &edited_bytes).unwrap();

    // B1/B2/B4: raw-prefix and consumed/buffered byte mutations.
    for (label, mutate) in [
        (
            "B1-prefix-lf",
            Box::new(|bytes: &mut Vec<u8>| {
                bytes[511] = b' ';
            }) as Box<dyn FnOnce(&mut Vec<u8>)>,
        ),
        (
            "B2-buffered-line",
            Box::new(|bytes: &mut Vec<u8>| {
                bytes[510] = b'X';
            }),
        ),
        (
            "B4-first-byte",
            Box::new(|bytes: &mut Vec<u8>| {
                bytes[0] = b'X';
            }),
        ),
        (
            "B3-trailing-space",
            Box::new(|bytes: &mut Vec<u8>| {
                let needle = b"\\typeout{HYPERREF-PREFIX-ONCE}\n";
                let at = bytes
                    .windows(needle.len())
                    .position(|window| window == needle)
                    .expect("prefix marker line");
                bytes.insert(at + needle.len() - 1, b' ');
            }),
        ),
    ] {
        let mut mutated = edited_bytes.clone();
        mutate(&mut mutated);
        fs::write(&job_source, &mutated).unwrap();
        restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
        assert_two_output_edit_failure(
            "resume-two-output-edit-loaded-fresh",
            &job,
            &job_source,
            &format,
            &capsule,
            "raw consumed/buffered main source prefix changed",
            &cap_log,
            &cap_aux,
            &cap_out,
        );
        eprintln!("V12-NEGATIVE-{label}-OK");
    }

    // B5: cursor/buffer/endlinechar mutations inside the nested V11 state.
    for (label, needle, mutate) in [
        (
            "B5-current-line",
            "nested V11 main translated lines do not match their bound history digest",
            Box::new(|inner: &mut loaded_two_output::LoadedTwoOutputCapsule| {
                inner.state.files[0].lines[13] = b"||".to_vec();
            }) as Box<dyn FnOnce(&mut loaded_two_output::LoadedTwoOutputCapsule)>,
        ),
        (
            "B5-buffer-byte",
            "restored buffer does not hold the saved current line",
            Box::new(|inner: &mut loaded_two_output::LoadedTwoOutputCapsule| {
                let top = inner.state.input_stack.last().unwrap();
                inner.state.buffer[top.start] ^= 1;
            }),
        ),
        (
            "B5-cursor-loc",
            "buffer cursor is inconsistent",
            Box::new(|inner: &mut loaded_two_output::LoadedTwoOutputCapsule| {
                let top = inner.state.input_stack.last_mut().unwrap();
                top.loc = top.limit + 2;
            }),
        ),
    ] {
        fs::write(&job_source, &edited_bytes).unwrap();
        let mutated = job.join(format!("{label}.cap"));
        rewrite_two_output_edit_inner(&capsule, &mutated, mutate);
        restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
        assert_two_output_edit_failure(
            "resume-two-output-edit-loaded-fresh",
            &job,
            &job_source,
            &format,
            &mutated,
            needle,
            &cap_log,
            &cap_aux,
            &cap_out,
        );
        eprintln!("V12-NEGATIVE-{label}-OK");
    }

    // B5 (endlinechar): the outer prefix and nested state must agree.
    let endline = job.join("endline.cap");
    rewrite_two_output_edit_capsule(&capsule, &endline, |outer| {
        outer.prefix.end_line_char = 10;
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &endline,
        "\\endlinechar does not match the nested V11 state",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B5-endlinechar-OK");

    // B6: no unread physical line after the preserved prefix.
    fs::write(&job_source, &edited_bytes[..512]).unwrap();
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &capsule,
        "no unread physical line",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    fs::write(&job_source, &edited_bytes).unwrap();
    eprintln!("V12-NEGATIVE-B6-no-unread-OK");

    // B7: normalized-equal but raw-different original capture pair (CRLF).
    // V12 capture itself refuses a non-canonical raw source, and a genuine
    // V11 CRLF capsule (which V11 accepts) is refused by the canonical
    // source reconstruction even when the outer original_source is rewritten
    // to that capsule's identity (the strongest pre-review hybrid).
    let crlf_root = test_root("loaded-two-output-edit-negatives-crlf");
    let crlf_text = LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL.replace('\n', "\r\n");
    let crlf_source = crlf_root.join("src").join("article.tex");
    fs::create_dir_all(crlf_source.parent().unwrap()).unwrap();
    fs::write(&crlf_source, &crlf_text).unwrap();
    let crlf_job = make_job_dir(&crlf_root, "job");
    fs::copy(&crlf_source, crlf_job.join("article.tex")).unwrap();
    let crlf_job_source = crlf_job.join("article.tex");
    fs::write(crlf_job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(crlf_job.join("article.out"), &pass1_out).unwrap();
    let crlf_v12_capsule = crlf_job.join("v12-crlf.cap");
    let crlf_refused = loaded_pdf_helper(
        "capture-two-output-edit-loaded",
        &crlf_job,
        &crlf_job_source,
        &format,
        Some(&crlf_v12_capsule),
    );
    assert_eq!(crlf_refused.status.code(), Some(20), "{}", stderr(&crlf_refused));
    assert!(
        stderr(&crlf_refused).contains("canonical LF source"),
        "{}",
        stderr(&crlf_refused)
    );
    assert!(!crlf_v12_capsule.exists());
    assert!(!crlf_job.join("article.pdf").exists());
    eprintln!("V12-NEGATIVE-B7-crlf-capture-refused-OK");

    remove_two_output_files(&crlf_job);
    fs::write(crlf_job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(crlf_job.join("article.out"), &pass1_out).unwrap();
    let crlf_v11_capsule = crlf_job.join("v11-crlf.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-loaded",
            &crlf_job,
            &crlf_job_source,
            &format,
            Some(&crlf_v11_capsule),
        ),
        "genuine V11 CRLF capture for hybrid",
    );
    let crlf_v11_bytes = read(&crlf_v11_capsule);
    let crlf_inner = loaded_two_output::decode_loaded_two_output(&crlf_v11_bytes)
        .expect("decode CRLF nested V11");
    assert_eq!(crlf_inner.source.len, 613);
    assert_ne!(crlf_inner.source.sha256, inner_base.source.sha256);
    assert_eq!(crlf_inner.state.files[0].lines, inner_base.state.files[0].lines);
    let paired = job.join("paired.cap");
    rewrite_two_output_edit_capsule(&capsule, &paired, |outer| {
        // Strongest hybrid: also rewrite the outer original identity to the
        // genuine CRLF inner source.  The canonical raw-prefix reconstruction
        // still has to reject the pair.
        outer.original_source = crlf_inner.source.clone();
        outer.inner_capsule = crlf_v11_bytes.clone();
        outer.inner_capsule_sha256 = sha256(&crlf_v11_bytes);
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &paired,
        "canonical LF reconstruction",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B7-normalized-equal-raw-different-OK");

    // B8: mutate nested bytes without updating the bound inner SHA.
    let digest_bad = job.join("digest-bad.cap");
    rewrite_two_output_edit_capsule(&capsule, &digest_bad, |outer| {
        outer.inner_capsule.push(0);
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &digest_bad,
        "do not match the bound inner SHA-256",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B8-inner-digest-OK");

    // B9/B10: stream alias and register retarget.
    let alias = job.join("alias.cap");
    rewrite_two_output_edit_inner(&capsule, &alias, |inner| {
        inner.outputs[1].id = inner.outputs[0].id;
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &alias,
        "both owned outputs claim the same stream id",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    let register = job.join("register.cap");
    rewrite_two_output_edit_inner(&capsule, &register, |inner| {
        inner.outputs[0].register_name = "@outlinefile".to_string();
        inner.outputs[0].register_value = 3;
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &register,
        "must bind canonical restored write register",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B9-B10-output-identity-OK");

    // B11: changed aux input baseline bytes.
    let baseline = job.join("baseline.cap");
    rewrite_two_output_edit_inner(&capsule, &baseline, |inner| {
        let input = inner.outputs[0].input.as_mut().unwrap();
        input.bytes[0] ^= 1;
        input.sha256 = sha256(&input.bytes);
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &baseline,
        "file history",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B11-output-baseline-OK");

    // B12: wrong event-time phase for a raw receipt.
    let phase = job.join("phase.cap");
    rewrite_two_output_edit_inner(&capsule, &phase, |inner| {
        inner.raw_phases[0] = crate::RawFileObservationPhase::AuxOwnedOutput;
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &phase,
        "cannot be revalidated",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B12-receipt-phase-OK");

    // B14: format identity, TCX environment and source-path association.
    let bad_format = job.join("format-bad.cap");
    rewrite_two_output_edit_inner(&capsule, &bad_format, |inner| {
        inner.format.sha256[0] ^= 1;
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &bad_format,
        "format",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    let tcx = crate::host::Host::find_file("natural.tcx", lrs_kpse::Format::Web2c)
        .expect("installed natural.tcx")
        .0;
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    let tcx_result = loaded_pdf_helper_env(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&capsule),
        "LRS_CHECKPOINT_TCX",
        tcx.to_str().expect("utf-8 tcx path"),
    );
    assert_eq!(tcx_result.status.code(), Some(40), "{}", stderr(&tcx_result));
    assert!(stderr(&tcx_result).contains("TCX character translation differs"));
    assert_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    let alternate = job.join("alternate.tex");
    fs::write(&alternate, &edited_bytes).unwrap();
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &alternate,
        &format,
        &capsule,
        "does not match captured",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B14-format-env-path-OK");

    // B15: changed non-main history/translated lines.
    let non_main = job.join("non-main.cap");
    rewrite_two_output_edit_inner(&capsule, &non_main, |inner| {
        inner.file_history[1].lines_sha256[0] ^= 1;
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &non_main,
        "translated lines",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B15-non-main-history-OK");

    // B16: cyclic outline graph, with a refreshed consistency digest.
    let outline = job.join("outline.cap");
    rewrite_two_output_edit_inner(&capsule, &outline, |inner| {
        assert!(inner.pdf.outlines.len() >= 2);
        inner.pdf.outlines[1].parent = Some(inner.pdf.outlines[1].object);
        loaded_two_output::refresh_two_output_pdf_digest(inner);
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &outline,
        "outline entry",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B16-outline-cycle-OK");

    // B17: token ownership/table corruption.
    let tokens = job.join("tokens.cap");
    rewrite_two_output_edit_inner(&capsule, &tokens, |inner| {
        inner.pdf_tokens = crate::ids::TokenCapture::new().into_table();
        loaded_two_output::refresh_two_output_pdf_digest(inner);
    });
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        &tokens,
        "token",
        &cap_log,
        &cap_aux,
        &cap_out,
    );
    eprintln!("V12-NEGATIVE-B17-token-ownership-OK");

    // B18: log bytes changed after capture.
    fs::write(job.join("article.log"), b"TRUNCATED-LOG\n").unwrap();
    let rejected = loaded_pdf_helper(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&capsule),
    );
    assert_eq!(rejected.status.code(), Some(40), "{}", stderr(&rejected));
    assert!(stderr(&rejected).contains("refusing to truncate or replay"));
    assert!(!job.join("article.pdf").exists());
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    eprintln!("V12-NEGATIVE-B18-log-OK");

    // B13: a main-source raw-file utility observed before capture must be
    // re-observed from the current edited file.  No path exemption exists.
    let filesize_root = test_root("loaded-two-output-edit-negatives-filesize");
    let filesize_source = LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL.replacen(
        "\\typeout{HYPERREF-PREFIX-ONCE}",
        "\\count255=\\pdffilesize{\\jobname.tex}\\relax\n\\typeout{HYPERREF-PREFIX-ONCE}",
        1,
    );
    let (filesize_path, filesize_job, filesize_job_source, _, _, _) =
        v12_capture_second_pass(
            &filesize_root,
            "job",
            &filesize_source,
            &pass1_aux,
            &pass1_out,
            &format,
        );
    let filesize_capsule = filesize_job.join("two-output-edit.cap");
    let filesize_cap_log = read(&filesize_job.join("article.log"));
    let filesize_cap_aux = read(&filesize_job.join("article.aux"));
    let filesize_cap_out = read(&filesize_job.join("article.out"));
    let filesize_edited = filesize_source
        .strip_suffix(V12_EDIT_TAIL)
        .unwrap()
        .to_string()
        + V12_EDITED_TAIL;
    fs::write(&filesize_job_source, filesize_edited.as_bytes()).unwrap();
    assert_two_output_edit_failure(
        "resume-two-output-edit-loaded-fresh",
        &filesize_job,
        &filesize_job_source,
        &format,
        &filesize_capsule,
        "no longer matches the current file",
        &filesize_cap_log,
        &filesize_cap_aux,
        &filesize_cap_out,
    );
    let _ = filesize_path;
    eprintln!("V12-NEGATIVE-B13-main-raw-file-OK");

    // B19/B24: a suffix `\input{...}` after an attempt-created output is an
    // unrecorded continuation lookup; both new output prefixes and the log
    // must roll back, the attempt output must be removed, unrelated files kept.
    let late_root = test_root("loaded-two-output-edit-negatives-late");
    let late_job = make_job_dir(&late_root, "job");
    let late_source = late_job.join("article.tex");
    fs::write(&late_source, LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL).unwrap();
    fs::write(late_job.join("lookup-late.tex"), b"LATE-INPUT\n").unwrap();
    let late_capsule = late_job.join("late.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-edit-loaded",
            &late_job,
            &late_source,
            &format,
            Some(&late_capsule),
        ),
        "V12 late-lookup capture",
    );
    let late_log = read(&late_job.join("article.log"));
    let late_aux = read(&late_job.join("article.aux"));
    let late_out = read(&late_job.join("article.out"));
    let late_suffix = "\\makeatletter\n\\immediate\\write\\@mainaux{V12-LATE-AUX}\n\\immediate\\write\\@outlinefile{V12-LATE-OUT}\n\\makeatother\n\\newwrite\\lateattempt\n\\immediate\\openout\\lateattempt=attempt.txt\\relax\n\\immediate\\write\\lateattempt{ATTEMPT}\n\\input{lookup-late.tex}\n\\end{document}\n";
    let late_edited = LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL
        .strip_suffix(V12_EDIT_TAIL)
        .unwrap()
        .to_string()
        + late_suffix;
    fs::write(&late_source, late_edited.as_bytes()).unwrap();
    fs::write(late_job.join("keep.txt"), b"UNRELATED-KEEP\n").unwrap();
    restore_two_output_edit_prefixes(&late_job, &late_log, &late_aux, &late_out);
    let rejected = loaded_pdf_helper(
        "resume-two-output-edit-loaded-fresh",
        &late_job,
        &late_source,
        &format,
        Some(&late_capsule),
    );
    assert_eq!(rejected.status.code(), Some(40), "{}", stderr(&rejected));
    assert!(stderr(&rejected).contains("unrecorded continuation lookup"));
    assert!(!late_job.join("article.pdf").exists());
    assert!(!late_job.join("attempt.txt").exists());
    assert_eq!(read(&late_job.join("keep.txt")), b"UNRELATED-KEEP\n");
    assert_two_output_edit_prefixes(&late_job, &late_log, &late_aux, &late_out);
    eprintln!("V12-NEGATIVE-B19-B24-late-lookup-rollback-OK");

    // B20-B23: log/aux/out append acquisition failures leave the VM fresh;
    // the same-VM retry then matches the clean edited pass 2.  The clean
    // edited pass runs in the same absolute job directory as the capsule.
    remove_two_output_files(&job);
    fs::write(job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(job.join("article.out"), &pass1_out).unwrap();
    require_success(
        &loaded_pdf_helper("run", &job, &job_source, &format, None),
        "clean edited second pass for negative retry comparison",
    );
    let clean_log = read(&job.join("article.log"));
    let clean_pdf = read(&job.join("article.pdf"));
    let clean_aux = read(&job.join("article.aux"));
    let clean_out = read(&job.join("article.out"));
    assert_ne!(clean_log, unedited_log);
    assert_ne!(clean_pdf, unedited_pdf);
    assert_ne!(clean_aux, unedited_aux);
    assert_ne!(clean_out, unedited_out);
    fs::write(job.join("keep.txt"), b"UNRELATED-KEEP\n").unwrap();
    for (role, label) in [
        ("resume-two-output-edit-loaded-fresh-logfail", "log"),
        ("resume-two-output-edit-loaded-fresh-auxfail", "aux"),
        ("resume-two-output-edit-loaded-fresh-outfail", "out"),
    ] {
        restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
        let failed = loaded_pdf_helper(role, &job, &job_source, &format, Some(&capsule));
        assert_eq!(failed.status.code(), Some(47), "{role}: {}", stderr(&failed));
        assert!(stderr(&failed).contains("TWO-OUTPUT-EDIT-APPEND-FAILURE-OK"));
        assert_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
        assert_eq!(read(&job.join("keep.txt")), b"UNRELATED-KEEP\n");
        eprintln!("V12-NEGATIVE-B20-22-{label}-append-failure-OK");
    }
    restore_two_output_edit_prefixes(&job, &cap_log, &cap_aux, &cap_out);
    let retry = loaded_pdf_helper(
        "resume-two-output-edit-loaded-fresh-retry",
        &job,
        &job_source,
        &format,
        Some(&capsule),
    );
    require_success(&retry, "V12 same-VM retry after append failures");
    for which in ["log", "aux", "out"] {
        assert!(
            stderr(&retry).contains(&format!(
                "TWO-OUTPUT-EDIT-FRESH-APPEND-FAILURE-UNCHANGED: {which} retrying same VM"
            )),
            "retry did not exercise {which}: {}",
            stderr(&retry)
        );
    }
    assert_eq!(read(&job.join("article.log")), clean_log);
    assert_eq!(read(&job.join("article.pdf")), clean_pdf);
    assert_eq!(read(&job.join("article.aux")), clean_aux);
    assert_eq!(read(&job.join("article.out")), clean_out);
    assert_eq!(read(&job.join("keep.txt")), b"UNRELATED-KEEP\n");
    assert_eq!(read(&job_source), edited_bytes);
    eprintln!("V12-NEGATIVE-B23-same-VM-retry-OK");

    // A refused V12 capture must leave the live VM usable.  The armed source
    // path is deliberately missing, so admission fails before any output
    // effect and the same process must complete the ordinary first pass.
    let continue_root = test_root("loaded-two-output-edit-negatives-continue");
    let continue_job = make_job_dir(&continue_root, "job");
    let continue_source = continue_job.join("article.tex");
    fs::write(&continue_source, LATEX_HYPERREF_SUFFIX_EDIT_ORIGINAL).unwrap();
    require_success(
        &loaded_pdf_helper(
            "run",
            &continue_job,
            &continue_source,
            &format,
            None,
        ),
        "V12 reject-continue native baseline",
    );
    let continue_baseline_log = read(&continue_job.join("article.log"));
    let continue_baseline_pdf = read(&continue_job.join("article.pdf"));
    let continue_baseline_aux = read(&continue_job.join("article.aux"));
    let continue_baseline_out = read(&continue_job.join("article.out"));
    remove_two_output_files(&continue_job);
    let continued = loaded_pdf_helper(
        "capture-two-output-edit-loaded-reject-continue",
        &continue_job,
        &continue_source,
        &format,
        Some(&continue_job.join("refused.cap")),
    );
    require_success(&continued, "V12 refused-capture continuation");
    assert!(String::from_utf8_lossy(&continued.stdout)
        .contains("V12-CAPTURE-REJECT-CONTINUE-OK"));
    assert!(!continue_job.join("refused.cap").exists());
    assert_eq!(read(&continue_job.join("article.log")), continue_baseline_log);
    assert_eq!(read(&continue_job.join("article.pdf")), continue_baseline_pdf);
    assert_eq!(read(&continue_job.join("article.aux")), continue_baseline_aux);
    assert_eq!(read(&continue_job.join("article.out")), continue_baseline_out);
    eprintln!("V12-NEGATIVE-refused-capture-continuation-OK");

    // Positive neighbor after all refusals: a fresh V12 capture (edited source
    // is itself a valid unchanged source at capture) must still settle to the
    // clean edited pass 2.
    remove_two_output_files(&job);
    fs::write(job.join("article.aux"), &pass1_aux).unwrap();
    fs::write(job.join("article.out"), &pass1_out).unwrap();
    let fresh_capsule = job.join("fresh-valid.cap");
    require_success(
        &loaded_pdf_helper(
            "capture-two-output-edit-loaded",
            &job,
            &job_source,
            &format,
            Some(&fresh_capsule),
        ),
        "V12 fresh valid capture after refusals",
    );
    let fresh_log = read(&job.join("article.log"));
    let fresh_aux = read(&job.join("article.aux"));
    let fresh_out = read(&job.join("article.out"));
    restore_two_output_edit_prefixes(&job, &fresh_log, &fresh_aux, &fresh_out);
    let resumed = loaded_pdf_helper(
        "resume-two-output-edit-loaded-fresh",
        &job,
        &job_source,
        &format,
        Some(&fresh_capsule),
    );
    require_success(&resumed, "V12 fresh valid resume after refusals");
    assert_eq!(read(&job.join("article.log")), clean_log);
    assert_eq!(read(&job.join("article.pdf")), clean_pdf);
    assert_eq!(read(&job.join("article.aux")), clean_aux);
    assert_eq!(read(&job.join("article.out")), clean_out);
    eprintln!("V12-NEGATIVE-fresh-valid-capture-positive-OK");
}
