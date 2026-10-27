use lrs_engine::Engine;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        usage();
        return ExitCode::SUCCESS;
    }
    match args[0].as_str() {
        "build" => build(&args[1..]),
        "watch" => watch(&args[1..]),
        "bench" => bench(&args[1..]),
        "--version" | "-V" => {
            println!("lrs {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("unknown command {other:?}");
            usage();
            ExitCode::from(2)
        }
    }
}

fn usage() {
    eprintln!(
        "lrs — a fast LaTeX-compatible typesetting engine\n\n\
         Usage:\n  lrs build <file.tex> [-o out.pdf] [--stats] [--no-compress]\n  lrs watch <file.tex> [-o out.pdf] [--stats]\n  lrs bench <file.tex> [--edits N]\n"
    );
}

fn parse_output(args: &[String]) -> (Option<PathBuf>, bool, bool) {
    let mut out = None;
    let mut stats = false;
    let mut compress = true;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                if i < args.len() {
                    out = Some(PathBuf::from(&args[i]));
                }
            }
            "--stats" => stats = true,
            "--no-compress" => compress = false,
            _ => {}
        }
        i += 1;
    }
    (out, stats, compress)
}

fn default_output(input: &Path) -> PathBuf {
    input.with_extension("pdf")
}

fn compile_once(engine: &mut Engine, input: &Path, output: &Path, stats: bool) -> bool {
    let result = match engine.compile_file(input) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}: {e}", input.display());
            return false;
        }
    };
    let source = std::fs::read_to_string(input).unwrap_or_default();
    if !result.diagnostics.is_empty() {
        eprint!("{}", result.diagnostics.render(&source, &input.display().to_string()));
    }
    if let Err(e) = write_atomic(output, &result.pdf) {
        eprintln!("{}: {e}", output.display());
        return false;
    }
    if stats {
        let s = &result.stats;
        println!(
            "{}: {:?} total (parse {:?}, layout {:?}, pdf {:?}), {} pages, {} layout passes",
            output.display(),
            s.total,
            s.parse,
            s.layout,
            s.pdf,
            s.pages,
            s.layout_passes
        );
    }
    !result.diagnostics.has_errors()
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!(
        "pdf.tmp-{}",
        std::process::id()
    ));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

fn build(args: &[String]) -> ExitCode {
    let Some(input) = args.iter().find(|a| !a.starts_with('-') && a.ends_with(".tex")) else {
        usage();
        return ExitCode::from(2);
    };
    let input = PathBuf::from(input);
    let (out, stats, compress) = parse_output(args);
    let output = out.unwrap_or_else(|| default_output(&input));
    let mut engine = Engine::new();
    engine.set_compress(compress);
    if compile_once(&mut engine, &input, &output, true || stats) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn watch(args: &[String]) -> ExitCode {
    let Some(input) = args.iter().find(|a| !a.starts_with('-') && a.ends_with(".tex")) else {
        usage();
        return ExitCode::from(2);
    };
    let input = PathBuf::from(input);
    let (out, stats, compress) = parse_output(args);
    let output = out.unwrap_or_else(|| default_output(&input));
    let mut engine = Engine::new();
    engine.set_compress(compress);
    let mut last = file_stamp(&input);
    compile_once(&mut engine, &input, &output, stats);
    eprintln!("watching {} (Ctrl-C to stop)", input.display());
    loop {
        std::thread::sleep(Duration::from_millis(20));
        let stamp = file_stamp(&input);
        if stamp != last && stamp.is_some() {
            last = stamp;
            let t = std::time::Instant::now();
            compile_once(&mut engine, &input, &output, stats);
            eprintln!("edit-to-pdf: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}

fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos() as u64;
    Some((mtime, meta.len()))
}

fn bench(args: &[String]) -> ExitCode {
    let Some(input) = args.iter().find(|a| !a.starts_with('-') && a.ends_with(".tex")) else {
        usage();
        return ExitCode::from(2);
    };
    let edits = args
        .iter()
        .position(|a| a == "--edits")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(20);
    let input = PathBuf::from(input);
    let source = match std::fs::read_to_string(&input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let mut engine = Engine::new();
    let t = std::time::Instant::now();
    let first = engine.compile_source(&input.to_string_lossy(), &source);
    let cold = t.elapsed().as_secs_f64() * 1000.0;
    println!(
        "cold: {:.2} ms, {} pages, {} cache misses",
        cold,
        first.stats.pages,
        first.stats.cache_misses
    );
    // Edit a paragraph in the middle of the document.  The same source string
    // is patched in place, emulating an editor's incremental update.
    let mut text = source.clone();
    let anchor = text
        .find(r"\section{")
        .and_then(|_| text.rfind(r"\section{"))
        .map(|p| p / 2)
        .unwrap_or(text.len() / 2);
    let mut insert_at = text[anchor..]
        .find(' ')
        .map(|o| anchor + o + 1)
        .unwrap_or(anchor);
    let mut times = Vec::new();
    let mut hits = 0u64;
    let mut misses = 0u64;
    for i in 0..edits {
        // Keep the edit small but make the paragraph genuinely different.
        let needle = format!(" cache ");
        if let Some(pos) = text[insert_at..].find(&needle) {
            let pos = insert_at + pos + 1;
            text.replace_range(pos..pos + 5, if i % 2 == 0 { "cache" } else { "caches" });
            insert_at = pos;
        } else {
            text.insert(insert_at, 'x');
        }
        let t = std::time::Instant::now();
        let r = engine.compile_source(&input.to_string_lossy(), &text);
        let elapsed = t.elapsed().as_secs_f64() * 1000.0;
        times.push(elapsed);
        hits = r.stats.cache_hits;
        misses = r.stats.cache_misses;
        if i + 1 == edits {
            eprintln!(
                "  last pass: parse {:.2} ms, layout {:.2} ms, pdf {:.2} ms",
                r.stats.parse.as_secs_f64() * 1000.0,
                r.stats.layout.as_secs_f64() * 1000.0,
                r.stats.pdf.as_secs_f64() * 1000.0
            );
        }
        // Match real preview behaviour: atomically replace the PDF.
        let out = PathBuf::from("/tmp/lrs-bench-preview.pdf");
        let _ = write_atomic(&out, &r.pdf);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = times[times.len() / 2];
    let p95 = times[(times.len() * 95 / 100).min(times.len() - 1)];
    let mean: f64 = times.iter().sum::<f64>() / times.len() as f64;
    println!(
        "incremental: median {:.2} ms, mean {:.2} ms, p95 {:.2} ms, min {:.2} ms, max {:.2} ms",
        median,
        mean,
        p95,
        times[0],
        times[times.len() - 1]
    );
    println!("layout cache: {hits} hits / {misses} misses");
    ExitCode::SUCCESS
}
