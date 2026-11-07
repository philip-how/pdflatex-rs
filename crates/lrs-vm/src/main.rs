use std::io::Write;
use std::process::ExitCode;

use lrs_vm::Vm;
use lrs_vm::cmd::{BATCH_MODE, ERROR_STOP_MODE, NONSTOP_MODE, SCROLL_MODE};

fn main() -> ExitCode {
    let mut interaction = ERROR_STOP_MODE;
    let mut etex = false;
    let mut ini = false;
    let mut list_primitives = false;
    let mut format: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--list-primitives" {
            list_primitives = true;
        } else if arg == "-ini" {
            ini = true;
        } else if arg == "-etex" {
            etex = true;
        } else if arg == "-fmt" {
            format = args.next();
        } else if let Some(name) = arg.strip_prefix("-fmt=") {
            format = Some(name.to_string());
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
        } else {
            positional.push(arg);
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
    // pdfTeX's first-line convention: `lrs-vm '&name' file` loads NAME
    // before reading the file.
    let mut first_line = None;
    if format.is_none() && positional.first().is_some_and(|a| a.starts_with('&')) {
        let mut it = positional.into_iter();
        let spec = it.next().unwrap();
        let spec = &spec[1..];
        if let Some((name, rest)) = spec.split_once(' ') {
            format = Some(name.to_string());
            positional = it.collect();
            if !rest.trim().is_empty() {
                positional.insert(0, rest.trim().to_string());
            }
        } else {
            format = Some(spec.to_string());
            positional = it.collect();
        }
    }
    let Some(file) = positional.into_iter().next() else {
        eprintln!("Usage: lrs-vm [-ini] [-etex] [-fmt=NAME] [-interaction=...] FILE");
        return ExitCode::FAILURE;
    };
    if let Some(name) = &format {
        first_line = Some(format!("&{name} {file}"));
    }
    let mut vm = Vm::new(interaction, etex);
    vm.ini = ini;
    if let (Some(name), None) = (&format, &first_line) {
        if let Err(e) = vm.load_format(name) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    }
    vm.run(first_line.as_deref().unwrap_or(&file));
    if vm.fatal {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
