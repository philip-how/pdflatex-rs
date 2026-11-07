use std::io::Write;
use std::process::ExitCode;

use lrs_vm::Vm;
use lrs_vm::cmd::{BATCH_MODE, ERROR_STOP_MODE, NONSTOP_MODE, SCROLL_MODE};

fn main() -> ExitCode {
    let mut interaction = ERROR_STOP_MODE;
    let mut etex = false;
    let mut list_primitives = false;
    let mut file: Option<String> = None;
    for arg in std::env::args().skip(1) {
        if arg == "--list-primitives" {
            list_primitives = true;
        } else if arg == "-ini" {
            continue;
        } else if arg == "-etex" {
            etex = true;
        } else if let Some(mode) = arg.strip_prefix("-interaction=") {
            interaction = match mode {
                "batchmode" => BATCH_MODE,
                "nonstopmode" => NONSTOP_MODE,
                "scrollmode" => SCROLL_MODE,
                "errorstopmode" => ERROR_STOP_MODE,
                _ => ERROR_STOP_MODE,
            };
        } else if arg.starts_with('-') {
            // Ignore unknown engine options for now.
        } else if file.is_none() {
            file = Some(arg);
        }
    }
    if list_primitives {
        let out = lrs_vm::list_primitives::list();
        let mut stdout = std::io::stdout().lock();
        if stdout.write_all(&out).is_err() {
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    let Some(file) = file else {
        eprintln!("Usage: lrs-vm [-ini] [-etex] [-interaction=...] FILE");
        return ExitCode::FAILURE;
    };
    let mut vm = Vm::new(interaction, etex);
    vm.run(&file);
    if vm.fatal {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
