//! TEMPORARY diagnostic instrumentation, not production code.
//!
//! Enabled only by `LRS_DIAG_FILE=<path>`; all records go to that file, never
//! the TeX log.  `LRS_DIAG_SNAPSHOT=endpreamble|shipout` additionally runs a
//! destructive State/FormatState capture probe at the chosen boundary and
//! exits with status 0 before any PDF/aux commit (a no-PDF diagnostic exit).
//!
//! This module and its call sites are retained in the measurement bundle as a
//! complete patch and are reverted before hand-off.

use std::cell::RefCell;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::Vm;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SnapshotMode {
    Off,
    EndPreamble,
    Shipout,
}

struct AuxTrack {
    main_fid: Option<usize>,
    main_depth: usize,
    aux_fid: Option<usize>,
    aux_eof_done: bool,
    pending: bool,
    preamble_done: bool,
}

struct Rec {
    t0: Instant,
    out: BufWriter<File>,
    aux: AuxTrack,
    snapshot: SnapshotMode,
}

thread_local! {
    static REC: RefCell<Option<Rec>> = RefCell::new(None);
}

static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

fn clean(value: &str) -> String {
    value.replace(['\t', '\r', '\n'], " ")
}

fn write_rec(rec: &mut Rec, event: &str, fields: &[(&str, String)]) {
    let t = rec.t0.elapsed().as_secs_f64() * 1000.0;
    let mut line = format!("{event}\t{t:.3}");
    for (key, value) in fields {
        line.push('\t');
        line.push_str(key);
        line.push('=');
        line.push_str(&clean(value));
    }
    line.push('\n');
    let _ = rec.out.write_all(line.as_bytes());
}

fn record(event: &str, fields: &[(&str, String)]) {
    if !active() {
        return;
    }
    REC.with(|cell| {
        if let Some(rec) = cell.borrow_mut().as_mut() {
            write_rec(rec, event, fields);
        }
    });
}

pub fn event(event: &str) {
    record(event, &[]);
}

pub fn init_process() {
    let Ok(path) = std::env::var("LRS_DIAG_FILE") else {
        return;
    };
    let file = match File::create(&path) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("lrs-diag: cannot create {path}: {error}");
            return;
        }
    };
    let snapshot = match std::env::var("LRS_DIAG_SNAPSHOT").ok().as_deref() {
        Some("endpreamble") => SnapshotMode::EndPreamble,
        Some("shipout") => SnapshotMode::Shipout,
        _ => SnapshotMode::Off,
    };
    REC.with(|cell| {
        *cell.borrow_mut() = Some(Rec {
            t0: Instant::now(),
            out: BufWriter::new(file),
            aux: AuxTrack {
                main_fid: None,
                main_depth: 0,
                aux_fid: None,
                aux_eof_done: false,
                pending: false,
                preamble_done: false,
            },
            snapshot,
        });
    });
    ACTIVE.store(true, Ordering::Relaxed);
    record("process_start", &[]);
    record(
        "diag_config",
        &[
            ("snapshot", format!("{snapshot:?}")),
            ("pid", std::process::id().to_string()),
        ],
    );
}

pub fn finish() {
    if !active() {
        return;
    }
    let (rss, hwm) = rss_fields();
    record(
        "process_end",
        &[("rss_kb", rss), ("hwm_kb", hwm)],
    );
    REC.with(|cell| {
        if let Some(rec) = cell.borrow_mut().as_mut() {
            let _ = rec.out.flush();
        }
    });
}

fn rss_fields() -> (String, String) {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let mut rss = String::new();
    let mut hwm = String::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            rss = rest.trim().split_whitespace().next().unwrap_or("").to_string();
        } else if let Some(rest) = line.strip_prefix("VmHWM:") {
            hwm = rest.trim().split_whitespace().next().unwrap_or("").to_string();
        }
    }
    (rss, hwm)
}

pub fn note_vm_new() {
    event("vm_new");
}

pub fn note_input_open(
    file: usize,
    name: &str,
    ext: &str,
    job: &str,
    depth: usize,
    display: &str,
) {
    if !active() {
        return;
    }
    REC.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(rec) = borrow.as_mut() else {
            return;
        };
        if rec.aux.main_fid.is_none() && file == 0 {
            rec.aux.main_fid = Some(file);
            rec.aux.main_depth = depth;
            write_rec(
                rec,
                "main_file",
                &[
                    ("file", file.to_string()),
                    ("depth", depth.to_string()),
                    ("display", display.to_string()),
                ],
            );
        }
        if rec.aux.aux_fid.is_none() && ext == ".aux" && name == job {
            rec.aux.aux_fid = Some(file);
            write_rec(
                rec,
                "aux_open",
                &[
                    ("file", file.to_string()),
                    ("depth", depth.to_string()),
                    ("display", display.to_string()),
                ],
            );
        }
        write_rec(
            rec,
            "input_open",
            &[
                ("file", file.to_string()),
                ("name", name.to_string()),
                ("ext", ext.to_string()),
                ("depth", depth.to_string()),
                ("display", display.to_string()),
            ],
        );
    });
}

pub fn note_file_eof(fid: usize, depth: usize) {
    if !active() {
        return;
    }
    REC.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(rec) = borrow.as_mut() else {
            return;
        };
        if rec.aux.aux_fid == Some(fid) && !rec.aux.aux_eof_done {
            rec.aux.aux_eof_done = true;
            rec.aux.pending = true;
            write_rec(
                rec,
                "aux_eof",
                &[
                    ("file", fid.to_string()),
                    ("depth", depth.to_string()),
                ],
            );
        }
    });
}

pub fn note_main_token(vm: &mut Vm) {
    if !active() {
        return;
    }
    let mut fire = false;
    REC.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(rec) = borrow.as_mut() else {
            return;
        };
        if !rec.aux.pending || rec.aux.preamble_done {
            return;
        }
        let name = vm.cur_input().name.clone();
        let crate::InputName::File(fid) = name else {
            return;
        };
        if Some(fid) != rec.aux.main_fid {
            return;
        }
        rec.aux.pending = false;
        rec.aux.preamble_done = true;
        write_rec(
            rec,
            "preamble_end",
            &[
                ("file", fid.to_string()),
                ("line", vm.cur_input().line.to_string()),
                ("depth", vm.input_stack.len().to_string()),
                ("mode", vm.mode.to_string()),
            ],
        );
        fire = rec.snapshot == SnapshotMode::EndPreamble;
    });
    if fire {
        snapshot_probe(vm, "endpreamble");
    }
}

pub fn note_shipout_begin(vm: &Vm) {
    if !active() {
        return;
    }
    let (rss, _) = rss_fields();
    record(
        "shipout_begin",
        &[
            ("page_done", vm.total_pages.to_string()),
            ("pdf_pages", pdf_pages(vm).to_string()),
            ("rss_kb", rss),
        ],
    );
}

pub fn note_shipout_end(vm: &mut Vm, ok: bool) {
    if !active() {
        return;
    }
    let (rss, hwm) = rss_fields();
    record(
        "shipout_end",
        &[
            ("page_done", vm.total_pages.to_string()),
            ("pdf_pages", pdf_pages(vm).to_string()),
            ("ok", ok.to_string()),
            ("rss_kb", rss),
            ("hwm_kb", hwm),
        ],
    );
    let fire = ok && vm.total_pages == 1 && {
        REC.with(|cell| {
            cell.borrow()
                .as_ref()
                .is_some_and(|rec| rec.snapshot == SnapshotMode::Shipout)
        })
    };
    if fire {
        snapshot_probe(vm, "first_shipout");
    }
}

fn pdf_pages(vm: &Vm) -> usize {
    vm.pdf_doc.as_ref().map(|doc| doc.page_count()).unwrap_or(0)
}

fn snapshot_probe(vm: &mut Vm, boundary: &str) {
    let (rss_before, hwm_before) = rss_fields();
    let cs_slots = vm.state.eqtb.cs.diag_names();
    let cs_entries = vm.state.eqtb.cs.diag_entries();
    let meanings = vm.state.eqtb.meanings.len();
    let save_stack = vm.state.eqtb.save_stack.len();
    let node_slots = vm.state.nodes.diag_slots();
    let node_used = vm.state.nodes.diag_used();
    let fonts = vm.state.fonts.len();
    let file_count = vm.state.files.len();
    let file_bytes: usize = vm
        .state
        .files
        .iter()
        .map(|file| file.lines.iter().map(Vec::len).sum::<usize>())
        .sum();
    let input_levels = vm.state.input_stack.len();
    let (obj_slots, obj_bodies, obj_dest_names, obj_write_log) =
        vm.state.pdf_objects.diag_runtime_stats();
    let pdf_pages = pdf_pages(vm);
    let pdf_fonts = vm
        .pdf_doc
        .as_ref()
        .map(|doc| doc.diag_font_count())
        .unwrap_or(0);

    let placeholder = crate::State::new(vm.state.interaction, vm.state.etex);
    let state = std::mem::replace(&mut vm.state, placeholder);

    let start = Instant::now();
    let format = crate::snapshot::FormatState::capture(state);
    let capture_ms = start.elapsed().as_secs_f64() * 1000.0;

    let start = Instant::now();
    let bytes = match bincode::serialize(&format) {
        Ok(bytes) => bytes,
        Err(error) => {
            record(
                "snapshot_error",
                &[("boundary", boundary.to_string()), ("error", error.to_string())],
            );
            flush_and_exit();
        }
    };
    let encode_ms = start.elapsed().as_secs_f64() * 1000.0;
    let digest = crate::checkpoint::sha256(&bytes);
    let digest = digest.iter().map(|b| format!("{b:02x}")).collect::<String>();

    let start = Instant::now();
    let decoded: crate::snapshot::FormatState = match bincode::deserialize(&bytes) {
        Ok(decoded) => decoded,
        Err(error) => {
            record(
                "snapshot_error",
                &[("boundary", boundary.to_string()), ("error", error.to_string())],
            );
            flush_and_exit();
        }
    };
    let decode_ms = start.elapsed().as_secs_f64() * 1000.0;

    let start = Instant::now();
    let restored = decoded.restore();
    let restore_ms = start.elapsed().as_secs_f64() * 1000.0;
    let (restored_ok, restore_error) = match restored {
        Ok(state) => {
            drop(state);
            (true, String::new())
        }
        Err(error) => (false, error),
    };

    let (rss_after, hwm_after) = rss_fields();
    record(
        "snapshot_probe",
        &[
            ("boundary", boundary.to_string()),
            ("capture_ms", format!("{capture_ms:.3}")),
            ("encode_ms", format!("{encode_ms:.3}")),
            ("decode_ms", format!("{decode_ms:.3}")),
            ("restore_ms", format!("{restore_ms:.3}")),
            ("bytes", bytes.len().to_string()),
            ("sha256", digest),
            ("restored_ok", restored_ok.to_string()),
            ("restore_error", restore_error),
            ("rss_before_kb", rss_before),
            ("hwm_before_kb", hwm_before),
            ("rss_after_kb", rss_after),
            ("hwm_after_kb", hwm_after),
            ("cs_slots", cs_slots.to_string()),
            ("cs_entries", cs_entries.to_string()),
            ("meanings", meanings.to_string()),
            ("save_stack", save_stack.to_string()),
            ("node_slots", node_slots.to_string()),
            ("node_used", node_used.to_string()),
            ("fonts", fonts.to_string()),
            ("file_count", file_count.to_string()),
            ("file_bytes", file_bytes.to_string()),
            ("input_levels", input_levels.to_string()),
            ("obj_slots", obj_slots.to_string()),
            ("obj_runtime_bodies_bytes", obj_bodies.to_string()),
            ("obj_dest_names_bytes", obj_dest_names.to_string()),
            ("obj_write_log", obj_write_log.to_string()),
            ("pdf_pages", pdf_pages.to_string()),
            ("pdf_fonts", pdf_fonts.to_string()),
            ("exit", "no-pdf-diagnostic-exit".to_string()),
        ],
    );
    flush_and_exit();
}

fn flush_and_exit() -> ! {
    REC.with(|cell| {
        if let Some(rec) = cell.borrow_mut().as_mut() {
            let _ = rec.out.flush();
        }
    });
    std::process::exit(0)
}
