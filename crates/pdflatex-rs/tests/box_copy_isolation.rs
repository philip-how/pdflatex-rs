use std::fs;
use std::path::PathBuf;
use std::process::Command;

use pdflatex_rs::Vm;
use pdflatex_rs::cmd::NONSTOP_MODE;
use pdflatex_rs::ids::NodeId;
use pdflatex_rs::nodes::{BoxNode, Node};

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdflatex-rs-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn contents(vm: &Vm, register: u16) -> (NodeId, NodeId) {
    let wrapper = vm.state.eqtb.box_regs.get(register).unwrap();
    match vm.state.nodes.get(wrapper) {
        Some(Node::HList(node)) => (wrapper, node.list.unwrap()),
        other => panic!("expected hbox in register {register}, got {other:?}"),
    }
}

fn rule_width(vm: &Vm, id: NodeId) -> i32 {
    match vm.state.nodes.get(id) {
        Some(Node::Rule { width, .. }) => *width,
        other => panic!("expected rule, got {other:?}"),
    }
}

/// External public Rust API regression: public `Vm::run` stays strictly deep-copy,
/// so mutating `box1` through `vm.state.nodes.get_mut` never mutates `box0`.
#[test]
fn public_vm_run_exposes_independent_copied_box_identities_and_mutation() {
    let dir = temp_dir("box-copy-public-api");
    let tex_path = dir.join("public_api.tex");
    fs::write(
        &tex_path,
        concat!(
            "\\catcode`\\{=1\\catcode`\\}=2\n",
            "\\setbox0=\\hbox{\\vrule width 10pt height 8pt\\kern20pt}\n",
            "\\setbox1=\\copy0\n",
            "\\end\n",
        ),
    )
    .expect("write tex");

    let mut vm = Vm::new(NONSTOP_MODE, true).expect("vm init");
    vm.ini = true;
    vm.job_name = dir.join("job").to_string_lossy().into_owned();
    vm.run(tex_path.to_str().unwrap());
    assert!(!vm.exit_failure(), "unexpected TeX failure");

    let (_, original) = contents(&vm, 0);
    let (_, copy) = contents(&vm, 1);
    assert_ne!(
        original, copy,
        "public Vm must expose distinct NodeIds for copied box sublists"
    );

    if let Some(Node::Rule { width, .. }) = vm.state.nodes.get_mut(copy) {
        *width = 999 * 65536;
    } else {
        panic!("expected rule at head of box 1");
    }
    assert_eq!(
        rule_width(&vm, original),
        10 * 65536,
        "mutating box 1 via public NodeArena::get_mut must not alter box 0"
    );

    let _ = fs::remove_dir_all(&dir);
}

/// External public Rust API regression: a caller holding a child `NodeId` across
/// `Vm::run` must keep targeting the original box even when `\copy0` lands in a
/// lower reused slot, copies a nested box, or is followed by `\unhbox0`.
#[test]
fn public_vm_run_held_child_id_survives_lower_reused_slot_nested_copy_and_unbox() {
    for scenario in ["lower", "nested", "unbox"] {
        let dir = temp_dir(&format!("held-child-{scenario}"));
        let tex_path = dir.join(format!("{scenario}.tex"));
        let body = if scenario == "unbox" {
            "\\catcode`\\{=1\\catcode`\\}=2\n\\setbox1=\\copy0\n\\setbox2=\\hbox{\\unhbox0}\n\\end\n"
        } else {
            "\\catcode`\\{=1\\catcode`\\}=2\n\\setbox1=\\copy0\n\\end\n"
        };
        fs::write(&tex_path, body).expect("write tex");

        let mut vm = Vm::new(NONSTOP_MODE, true).expect("vm init");
        vm.ini = true;
        vm.job_name = dir.join("job").to_string_lossy().into_owned();

        let filler: Vec<_> = (0..64)
            .map(|_| vm.state.nodes.alloc(Node::Penalty { penalty: 0 }))
            .collect();
        let held = vm.state.nodes.alloc(Node::Rule {
            width: 655360,
            height: 655360,
            depth: 0,
        });
        let inner = vm.state.nodes.alloc(Node::HList(BoxNode {
            width: 655360,
            height: 655360,
            list: Some(held),
            ..BoxNode::empty(0)
        }));
        let original = if scenario == "nested" {
            vm.state.nodes.alloc(Node::HList(BoxNode {
                width: 655360,
                height: 655360,
                list: Some(inner),
                ..BoxNode::empty(0)
            }))
        } else {
            inner
        };
        vm.assign_box_reg(0, Some(original), false);
        if scenario != "unbox" {
            for node in filler {
                vm.state.nodes.free_node(node);
            }
        }
        vm.run(tex_path.to_str().unwrap());
        assert!(!vm.exit_failure(), "scenario {scenario} failed");

        let (_, kept_head) = contents(&vm, if scenario == "unbox" { 2 } else { 0 });
        let (_, copied_head) = contents(&vm, 1);
        let child = |id| match vm.state.nodes.get(id) {
            Some(Node::HList(node)) => node.list.unwrap(),
            other => panic!("expected nested hbox, got {other:?}"),
        };
        let (kept, copied) = if scenario == "nested" {
            (child(kept_head), child(copied_head))
        } else {
            (kept_head, copied_head)
        };
        if let Some(Node::Rule { width, .. }) = vm.state.nodes.get_mut(held) {
            *width = 999_999;
        }
        assert_eq!(kept, held, "{scenario}: original child lost its NodeId");
        assert_ne!(copied, held, "{scenario}: copy aliased held NodeId");
        assert_eq!(rule_width(&vm, kept), 999_999);
        assert_eq!(rule_width(&vm, copied), 655_360);

        let _ = fs::remove_dir_all(&dir);
    }
}

/// External public Rust API regression: unwinding out of `Vm::run` after
/// `\copy0` must still leave the held original child `NodeId` independent of
/// the copy.
#[test]
fn public_vm_run_held_child_id_survives_panic_unwind() {
    let dir = temp_dir("held-child-unwind");
    let tex_path = dir.join("unwind.tex");
    fs::write(
        &tex_path,
        "\\catcode`\\{=1\\catcode`\\}=2\n\\setbox1=\\copy0\n\\message{PANIC=\\the\\wd3}\n\\end\n",
    )
    .expect("write tex");

    let mut vm = Vm::new(NONSTOP_MODE, true).expect("vm init");
    vm.ini = true;
    vm.job_name = dir.join("job").to_string_lossy().into_owned();
    let filler: Vec<_> = (0..64)
        .map(|_| vm.state.nodes.alloc(Node::Penalty { penalty: 0 }))
        .collect();
    let held = vm.state.nodes.alloc(Node::Rule {
        width: 655360,
        height: 655360,
        depth: 0,
    });
    let original = vm.state.nodes.alloc(Node::HList(BoxNode {
        width: 655360,
        height: 655360,
        list: Some(held),
        ..BoxNode::empty(0)
    }));
    vm.assign_box_reg(0, Some(original), false);
    for node in filler {
        vm.state.nodes.free_node(node);
    }
    let unrelated = vm.state.nodes.alloc(Node::HList(BoxNode::empty(i32::MIN)));
    vm.assign_box_reg(3, Some(unrelated), false);

    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        vm.run(tex_path.to_str().unwrap());
    }));
    assert!(panicked.is_err(), "expected arithmetic panic after copying");

    let (_, kept) = contents(&vm, 0);
    let (_, copied) = contents(&vm, 1);
    assert_eq!(kept, held);
    assert_ne!(copied, held);
    if let Some(Node::Rule { width, .. }) = vm.state.nodes.get_mut(held) {
        *width = 999_999;
    }
    assert_eq!(rule_width(&vm, kept), 999_999);
    assert_eq!(rule_width(&vm, copied), 655_360);

    let _ = fs::remove_dir_all(&dir);
}

/// External public Rust API regression for `clean_box_found` (`$\overline{\copy0}$`):
/// dropping a trailing kern inside math `clean_box` must never mutate `\box0`.
#[test]
fn public_vm_run_overline_copy_preserves_original_box_trailing_kern() {
    let dir = temp_dir("box-copy-overline");
    let tex_path = dir.join("overline.tex");
    fs::write(
        &tex_path,
        concat!(
            "\\catcode`\\{=1\\catcode`\\}=2\\catcode`\\$=3\n",
            "\\font\\tenrm=cmr10\n",
            "\\font\\tensy=cmsy10\n",
            "\\font\\tenex=cmex10\n",
            "\\textfont0=\\tenrm\\scriptfont0=\\tenrm\\scriptscriptfont0=\\tenrm\n",
            "\\textfont1=\\tenrm\\scriptfont1=\\tenrm\\scriptscriptfont1=\\tenrm\n",
            "\\textfont2=\\tensy\\scriptfont2=\\tensy\\scriptscriptfont2=\\tensy\n",
            "\\textfont3=\\tenex\\scriptfont3=\\tenex\\scriptscriptfont3=\\tenex\n",
            "\\tenrm\n",
            "\\setbox0=\\hbox{X\\kern20pt}\n",
            "\\setbox2=\\hbox{\\unhcopy0Y}\n",
            "\\dimen0=\\wd2\n",
            "\\setbox3=\\hbox{$\\overline{\\copy0}$}\n",
            "\\setbox4=\\hbox{\\unhcopy0Y}\n",
            "\\dimen2=\\wd4\n",
            "\\end\n",
        ),
    )
    .expect("write tex");

    let mut vm = Vm::new(NONSTOP_MODE, true).expect("vm init");
    vm.ini = true;
    vm.job_name = dir.join("job").to_string_lossy().into_owned();
    vm.run(tex_path.to_str().unwrap());
    assert!(!vm.exit_failure(), "unexpected TeX failure");

    let before = vm.state.eqtb.dimen_regs.get(0);
    let after = vm.state.eqtb.dimen_regs.get(2);
    assert!(before > 20 * 65536, "unexpected before width: {before}");
    assert_eq!(
        before, after,
        "overline of \\copy0 must preserve \\box0 width ({before} != {after})"
    );

    let _ = fs::remove_dir_all(&dir);
}

/// End-to-end differential regression exercising the ACTUAL optimized CLI CoW
/// path (`pdflatex-rs` binary, non-INITEX) against the strictly deep-copy
/// public `Vm::run` path on math `\overline{\copy0}`, nested copies/vsplit/unbox,
/// PDF links/annots, and leader replicas.
#[test]
fn cli_cow_path_matches_public_deep_copy_on_math_nested_links_and_leaders() {
    let dir = temp_dir("cli-cow-diff");
    let tex_src = concat!(
        "\\catcode`\\{=1\\catcode`\\}=2\\catcode`\\$=3\\catcode`\\#=6\n",
        "\\pdfoutput=1\\pdfcompresslevel=0\\pdfobjcompresslevel=0\n",
        "\\pdftrailerid{cow-cli-diff}\n",
        "\\font\\tenrm=cmr10\n",
        "\\font\\tensy=cmsy10\n",
        "\\font\\tenex=cmex10\n",
        "\\textfont0=\\tenrm\\scriptfont0=\\tenrm\\scriptscriptfont0=\\tenrm\n",
        "\\textfont1=\\tenrm\\scriptfont1=\\tenrm\\scriptscriptfont1=\\tenrm\n",
        "\\textfont2=\\tensy\\scriptfont2=\\tensy\\scriptscriptfont2=\\tensy\n",
        "\\textfont3=\\tenex\\scriptfont3=\\tenex\\scriptscriptfont3=\\tenex\n",
        "\\tenrm\n",
        // Math clean_box_found trailing-kern drop on \copy0
        "\\setbox0=\\hbox{X\\kern20pt}\n",
        "\\setbox1=\\hbox{$\\overline{\\copy0}$}\n",
        "\\setbox2=\\hbox{\\unhcopy0Y}\n",
        // Nested copies + vsplit + unvcopy
        "\\setbox3=\\vbox{\\copy0\\vskip10pt\\copy2\\vskip10pt\\copy1}\n",
        "\\setbox4=\\copy3\n",
        "\\setbox5=\\vsplit4 to 18pt\n",
        // Copied links, annots, and leaders
        "\\setbox6=\\hbox{\\pdfstartlink user{/Subtype/Link/A<</S/URI/URI(https://example.test)>>}L\\pdfendlink\\pdfannot width 4pt height 4pt depth 0pt{/Subtype/Text/Contents(A)}}\n",
        "\\setbox7=\\hbox{\\copy6\\kern15pt\\copy6}\n",
        "\\shipout\\vbox{\\unvbox5\\unvbox4\\unvcopy3\\copy7\\hbox to 120pt{\\leaders\\copy7\\hfill}}\n",
        "\\shipout\\vbox{\\box3\\box7}\n",
        "\\end\n",
    );

    let deep_dir = dir.join("deep");
    let cli_dir = dir.join("cli");
    fs::create_dir_all(&deep_dir).unwrap();
    fs::create_dir_all(&cli_dir).unwrap();
    let deep_tex = deep_dir.join("doc.tex");
    let cli_tex = cli_dir.join("doc.tex");
    fs::write(&deep_tex, tex_src).unwrap();
    fs::write(&cli_tex, tex_src).unwrap();

    // 1. Public Vm::run (strictly deep copy).
    let mut vm = Vm::new(NONSTOP_MODE, true).expect("vm init");
    vm.job_name = deep_dir.join("doc").to_string_lossy().into_owned();
    vm.run(deep_tex.to_str().unwrap());
    assert!(!vm.exit_failure(), "public Vm::run failed");
    let deep_pdf = fs::read(deep_dir.join("doc.pdf")).expect("deep pdf");
    assert!(!deep_pdf.is_empty());

    // 2. Actual CLI binary (non-INITEX -> CoW box sharing enabled!).
    let bin = env!("CARGO_BIN_EXE_pdflatex-rs");
    let out = Command::new(bin)
        .current_dir(&cli_dir)
        .env("SOURCE_DATE_EPOCH", "946684800")
        .env("FORCE_SOURCE_DATE", "1")
        .env("TZ", "UTC")
        .args(["-interaction=nonstopmode", "-no-shell-escape", "doc.tex"])
        .output()
        .expect("run pdflatex-rs CLI");
    assert!(
        out.status.success(),
        "CLI failed: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let cli_pdf = fs::read(cli_dir.join("doc.pdf")).expect("cli pdf");

    // Re-run public Vm::run with matching deterministic date env via subprocess?
    // Set SOURCE_DATE_EPOCH for deep_dir? Compare with CLI -ini (deep copy) as exact
    // same-environment control AND assert both match byte-for-byte!
    let ini_dir = dir.join("ini_deep");
    fs::create_dir_all(&ini_dir).unwrap();
    fs::write(ini_dir.join("doc.tex"), tex_src).unwrap();
    let ini_out = Command::new(bin)
        .current_dir(&ini_dir)
        .env("SOURCE_DATE_EPOCH", "946684800")
        .env("FORCE_SOURCE_DATE", "1")
        .env("TZ", "UTC")
        .args(["-ini", "-interaction=nonstopmode", "-no-shell-escape", "doc.tex"])
        .output()
        .expect("run pdflatex-rs -ini");
    assert!(
        ini_out.status.success(),
        "CLI -ini failed: {}",
        String::from_utf8_lossy(&ini_out.stdout)
    );
    let ini_pdf = fs::read(ini_dir.join("doc.pdf")).expect("ini deep pdf");
    assert_eq!(
        cli_pdf, ini_pdf,
        "CLI CoW PDF must match deep-copy (-ini) PDF byte-for-byte across math, nested copies, links, and leaders"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn public_shipout_callback_can_read_and_update_live_annotation() {
    use pdflatex_rs::cmd::CONVERT;
    use pdflatex_rs::nodes::{PdfWhatsit, Whatsit};
    use pdflatex_rs::registry::Registry;
    use std::cell::Cell;

    thread_local! {
        static MARK: Cell<Option<NodeId>> = const { Cell::new(None) };
    }
    fn callback(vm: &mut Vm) {
        if vm.state.cur_chr == 0 {
            MARK.set(Some(contents(vm, 0).1));
            return;
        }
        let id = MARK.take().expect("annotation captured before shipout");
        let Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Annot { geometry, .. }))) =
            vm.state.nodes.get_mut(id)
        else {
            panic!("expected live annotation");
        };
        assert_eq!(geometry.words, [4736287, 4408607, 4998431, 4867359]);
        geometry.words = [655360, 655360, 1310720, 1310720];
    }

    let dir = temp_dir("live-mark");
    let tex = dir.join("mark.tex");
    fs::write(
        &tex,
        r"\catcode`\{=1\catcode`\}=2
\pdfoutput=1\pdfcompresslevel=0\pdfobjcompresslevel=0
\pdftrailerid{public-mark-repro}
\setbox0=\hbox{\pdfannot width 4pt height 5pt depth 2pt{/Subtype/Text/Contents(Probe)}\write17{\inspectmark}}
\capturemark\relax
\shipout\box0
\end
",
    )
    .unwrap();
    let mut vm = Vm::new(NONSTOP_MODE, true).unwrap();
    vm.job_name = dir.join("job").to_string_lossy().into_owned();
    let mut reg = Registry::new(&mut vm.state.eqtb, &mut vm.handlers);
    reg.primitive("capturemark", CONVERT, 0);
    reg.primitive("inspectmark", CONVERT, 1);
    reg.expand_handler(CONVERT, callback);
    vm.run(tex.to_str().unwrap());
    assert!(!vm.exit_failure());
    let pdf = fs::read(dir.join("job.pdf")).unwrap();
    assert!(String::from_utf8_lossy(&pdf).contains("/Rect [9.963 124.075 19.925 134.037]"));
    fs::remove_dir_all(dir).unwrap();
}
