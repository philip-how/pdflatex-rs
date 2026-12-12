use std::io::Write;
use std::process::ExitCode;

use pdflatex_rs::Vm;
use pdflatex_rs::cmd::{BATCH_MODE, ERROR_STOP_MODE, NONSTOP_MODE, SCROLL_MODE};
use pdflatex_rs::shellescape::{ShellEscapePolicy, ShellEscapeRequest};

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.first().map(String::as_str) == Some("preview") {
        return pdflatex_rs::run_preview_cli(&raw_args[1..]);
    }
    let mut interaction = ERROR_STOP_MODE;
    let mut etex = false;
    let mut ini = false;
    let mut list_primitives = false;
    let mut format: Option<String> = None;
    let mut jobname: Option<String> = None;
    let mut progname: Option<String> = None;
    let mut translate_file: Option<String> = None;
    let mut shell_escape_request = ShellEscapeRequest::Default;
    let mut restricted_shell = false;
    let mut positional: Vec<String> = Vec::new();
    let mut args = raw_args.into_iter();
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
        } else if arg == "-jobname" {
            jobname = args.next();
        } else if let Some(name) = arg.strip_prefix("-jobname=") {
            jobname = Some(name.to_string());
        } else if arg == "-progname" {
            progname = args.next();
        } else if let Some(name) = arg.strip_prefix("-progname=") {
            progname = Some(name.to_string());
        } else if arg == "-translate-file" {
            translate_file = args.next();
        } else if let Some(name) = arg.strip_prefix("-translate-file=") {
            translate_file = Some(name.to_string());
        } else if let Some(mode) = arg.strip_prefix("-interaction=") {
            interaction = match mode {
                "batchmode" => BATCH_MODE,
                "nonstopmode" => NONSTOP_MODE,
                "scrollmode" => SCROLL_MODE,
                "errorstopmode" => ERROR_STOP_MODE,
                _ => ERROR_STOP_MODE,
            };
        } else if let Some(request) = ShellEscapeRequest::from_cli(&arg) {
            // web2c keeps restrictedshell independently of shellenabledp.
            // Enable/disable aliases never clear an earlier restriction.
            restricted_shell |= request == ShellEscapeRequest::Restricted;
            shell_escape_request =
                if restricted_shell && request == ShellEscapeRequest::Unrestricted {
                    ShellEscapeRequest::Restricted
                } else {
                    request
                };
        } else if arg.starts_with('-') {
            // Ignore unknown engine options for now.
        } else {
            positional.push(arg);
        }
    }
    if list_primitives {
        let out = match pdflatex_rs::list_primitives::list() {
            Ok(out) => out,
            Err(error) => {
                let _ = error.write_stderr();
                return ExitCode::FAILURE;
            }
        };
        let mut stdout = std::io::stdout().lock();
        if stdout.write_all(&out).is_err() {
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    // pdfTeX's first-line convention: `pdflatex-rs '&name' file` loads NAME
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
        eprintln!(
            "Usage: pdflatex-rs [-ini] [-etex] [-fmt=NAME] [-jobname=NAME] [-progname=NAME] \
             [-translate-file=FILE] [-interaction=...] [-no-shell-escape] FILE"
        );
        return ExitCode::FAILURE;
    };
    // etex.ch §53a: an INITEX run whose first input line begins with `*`
    // enters extended mode (the `*` stays on the first line for the log).
    if ini && file.starts_with('*') {
        etex = true;
    }
    if let Some(name) = &format {
        first_line = Some(format!("&{name} {file}"));
    }
    if let Some(name) = &progname {
        pdflatex_rs::host::set_program_name(name);
    }
    let shell_escape = match ShellEscapePolicy::new(shell_escape_request) {
        Ok(policy) => policy,
        Err(error) => {
            eprintln!("pdflatex-rs: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut vm = match Vm::new(interaction, etex) {
        Ok(vm) => vm,
        Err(error) => {
            let _ = error.write_stderr();
            return ExitCode::FAILURE;
        }
    };
    vm.set_shell_escape_policy(shell_escape);
    vm.ini = ini;
    if let Some(name) = &jobname {
        vm.job_name = name.clone();
    }
    if let Some(tcx) = &translate_file {
        vm.host.set_translate_file(tcx);
    }
    if let (Some(name), None) = (&format, &first_line) {
        if let Err(e) = vm.load_format(name) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    }
    vm.run(first_line.as_deref().unwrap_or(&file));
    // Pinned pdfTeX propagates `history >= error_message_issued` to the
    // process status.  A recovered TeX error therefore exits 1 even though
    // the completed PDF (including later pages) is kept; warnings stay 0 and
    // fatal errors still discard the PDF elsewhere.
    let status = if vm.exit_failure() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    };
    // The PDF and any format dump are written and closed synchronously.
    // Close the remaining file writers so their buffers are written, even
    // when TeX leaves a stream open or takes an early error path.
    vm.host.flush_term();
    drop(vm.host.log_file.take());
    vm.host.open_out.clear();

    // Only this one-shot CLI can let the OS reclaim the engine allocations.
    std::mem::forget(vm);
    status
}
