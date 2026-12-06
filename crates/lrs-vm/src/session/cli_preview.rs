//! Lean opt-in persistent CLI preview command (`lrs-vm preview`).
//!
//! Reuses the crate-private [`Session`], edit admission, [`SnapshotRetention`]
//! checkpoint/refresh paths, [`CachedPreviewRasterBackend`], and explicit
//! [`WarmPopplerPreviewRasterizer`] or single-shot [`PopplerPreviewRasterizer`].
//! Keeps one warm session and one raster backend across edits of the same
//! document, publishes a standard RGB PNG atomically outside the document root,
//! performs a single guarded fresh rebuild on prefix/dependency/nonadmissible
//! changes, and preserves the prior published image on errors.

use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::num::NonZeroUsize;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::cmd::BATCH_MODE;
use crate::host::Host;
use crate::shellescape::{ShellEscapePolicy, ShellEscapeRequest};

use super::continuity::ContinuityPolicy;
use super::edit::EditedInput;
use super::io::CommitError;
use super::observation::{Observation, ObservationPolicy, ReadPhase};
use super::preview::{
    CachedRetainedPreviewError, CachedRetainedPreviewOutcome, CachedRetainedPreviewTail,
    CleanTailFinish, PausedPagePreview, PreviewExportError, RetainedPreviewError,
    RetainedRefreshDisposition, RetainedRefreshPlan,
    preview_page_from_retention_cached_with_refresh,
};
use super::preview_raster::{
    PopplerPreviewRasterizer, PreviewRasterError, PreviewRasterLimits, PreviewRasterRequest,
    PreviewRasterResult,
};
use super::preview_raster_worker::{
    CachedPreviewRasterBackend, PreviewRasterBackend, WarmPopplerPreviewRasterizer,
};
use super::retention::{SelectionFailureKind, SnapshotRetention};
use super::snapshot::{RunToken, RunUntil, ShippedPageTarget, SnapshotBoundary};
use super::{
    AttemptPhase, ClockProfile, CompileAttempt, CompileRequest, Session, SessionProfile,
    SourceInput, StdinPolicy, TerminalPolicy,
};

pub(crate) const DEFAULT_PREVIEW_DPI: u32 = 150;
pub(crate) const MAX_POOL_CAPACITY: usize = 5;
const MAX_WATCHED_FILES: usize = 256;
const MAX_WATCHED_DIRS: usize = 64;
const MAX_WATCH_HASH_BYTES: u64 = 16 * 1024 * 1024;
const WATCH_POLL_MS: i32 = 100;
const WATCH_COALESCE_MS: u64 = 15;
const MISSING_MAIN_GRACE_MS: u64 = 100;
const MAX_ERROR_SUMMARY_BYTES: usize = 400;

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(0);
static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

const PREVIEW_USAGE: &str = "\
Usage: lrs-vm preview [OPTIONS] --fmt <FILE.lfmt> <FILE.tex>

Options:
  --watch                 Keep one warm session/worker and re-render on edits
  --fmt <PATH>            Path to lrs-vm .lfmt format file (required)
  --page <N>              1-based physical page number to preview (default: 1)
  --dpi <N>               Rasterization DPI, 1..=600 (default: 150)
  -o, --output <PATH>     PNG output path outside the document directory
  --worker <PATH>         Optional local lrs-poppler-worker executable
  --jobname <NAME>        Override TeX \\jobname
  --progname <NAME>       Override kpathsea progname (default: pdflatex)
  --no-shell-escape       Disable \\pdfshellescape (status 0)
  --shell-restricted      Keep restricted \\pdfshellescape (default, status 2)
  -h, --help              Show this help text";

/// Parsed raw CLI options before filesystem resolution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviewCliOptions {
    pub(crate) watch: bool,
    pub(crate) format: String,
    pub(crate) page: ShippedPageTarget,
    pub(crate) dpi: u32,
    pub(crate) output: Option<PathBuf>,
    pub(crate) worker: Option<PathBuf>,
    pub(crate) job_name: Option<String>,
    pub(crate) progname: String,
    pub(crate) shell_escape: ShellEscapePolicy,
    pub(crate) source: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ParsedCliAction {
    Help,
    Run(PreviewCliOptions),
}

pub(crate) fn parse_preview_args(args: &[String]) -> Result<ParsedCliAction, String> {
    let mut watch = false;
    let mut format: Option<String> = None;
    let mut page: i32 = 1;
    let mut dpi: u32 = DEFAULT_PREVIEW_DPI;
    let mut output: Option<PathBuf> = None;
    let mut worker: Option<PathBuf> = None;
    let mut job_name: Option<String> = None;
    let mut progname = String::from("pdflatex");
    let mut shell_escape_request = ShellEscapeRequest::Default;
    let mut restricted_shell = false;
    let mut positional: Vec<String> = Vec::new();
    let mut after_double_dash = false;

    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if after_double_dash {
            positional.push(arg.clone());
            i += 1;
            continue;
        }
        if arg == "--" {
            after_double_dash = true;
            i += 1;
            continue;
        }
        if arg == "-h" || arg == "--help" {
            return Ok(ParsedCliAction::Help);
        }
        if arg == "--watch" {
            watch = true;
            i += 1;
            continue;
        }
        if let Some(val) = take_opt_value(args, &mut i, &["--fmt", "-fmt"])? {
            if val.is_empty() {
                return Err("--fmt requires a non-empty format path".into());
            }
            format = Some(val);
            continue;
        }
        if let Some(val) = take_opt_value(args, &mut i, &["--page"])? {
            page = val
                .parse::<i32>()
                .map_err(|_| format!("invalid --page value {val:?}: expected positive integer"))?;
            continue;
        }
        if let Some(val) = take_opt_value(args, &mut i, &["--dpi"])? {
            dpi = val
                .parse::<u32>()
                .map_err(|_| format!("invalid --dpi value {val:?}: expected positive integer"))?;
            continue;
        }
        if let Some(val) = take_opt_value(args, &mut i, &["--output", "-o"])? {
            if val.is_empty() {
                return Err("--output requires a non-empty file path".into());
            }
            output = Some(PathBuf::from(val));
            continue;
        }
        if let Some(val) = take_opt_value(args, &mut i, &["--worker"])? {
            if val.is_empty() {
                return Err("--worker requires a non-empty executable path".into());
            }
            worker = Some(PathBuf::from(val));
            continue;
        }
        if let Some(val) = take_opt_value(args, &mut i, &["--jobname", "-jobname"])? {
            if val.is_empty() {
                return Err("--jobname requires a non-empty name".into());
            }
            job_name = Some(val);
            continue;
        }
        if let Some(val) = take_opt_value(args, &mut i, &["--progname", "-progname"])? {
            if val.is_empty() {
                return Err("--progname requires a non-empty name".into());
            }
            progname = val;
            continue;
        }
        if let Some(request) = ShellEscapeRequest::from_cli(arg) {
            restricted_shell |= request == ShellEscapeRequest::Restricted;
            shell_escape_request =
                if restricted_shell && request == ShellEscapeRequest::Unrestricted {
                    ShellEscapeRequest::Restricted
                } else {
                    request
                };
            i += 1;
            continue;
        }
        if arg.starts_with('-') {
            return Err(format!("unknown preview option {arg:?} (try `lrs-vm preview --help`)"));
        }
        positional.push(arg.clone());
        i += 1;
    }

    let shell_escape = ShellEscapePolicy::new(shell_escape_request).map_err(|e| e.to_string())?;
    let page = ShippedPageTarget::new(page)
        .map_err(|_| format!("--page must be >= 1, got {page}"))?;
    let max_dpi = PreviewRasterLimits::default().max_dpi;
    if dpi == 0 || dpi > max_dpi {
        return Err(format!("--dpi must be within 1..={max_dpi}, got {dpi}"));
    }
    let format = format.ok_or_else(|| {
        "missing required --fmt <FILE.lfmt> (try `lrs-vm preview --help`)".to_string()
    })?;
    if positional.is_empty() {
        return Err("missing input TeX file (try `lrs-vm preview --help`)".into());
    }
    if positional.len() > 1 {
        return Err(format!(
            "expected exactly one input TeX file, got {}",
            positional.len()
        ));
    }
    let source = positional.into_iter().next().expect("checked non-empty");
    if source.is_empty() {
        return Err("input TeX file path must not be empty".into());
    }
    if source.starts_with('&') {
        return Err("preview input file cannot start with '&'; pass the format via --fmt".into());
    }

    Ok(ParsedCliAction::Run(PreviewCliOptions {
        watch,
        format,
        page,
        dpi,
        output,
        worker,
        job_name,
        progname,
        shell_escape,
        source,
    }))
}

fn take_opt_value(args: &[String], index: &mut usize, names: &[&str]) -> Result<Option<String>, String> {
    let arg = &args[*index];
    for &name in names {
        if arg == name {
            let next = args
                .get(*index + 1)
                .ok_or_else(|| format!("option {name} requires a value"))?;
            *index += 2;
            return Ok(Some(next.clone()));
        }
        if let Some(rest) = arg.strip_prefix(name).and_then(|s| s.strip_prefix('=')) {
            *index += 1;
            return Ok(Some(rest.to_string()));
        }
    }
    Ok(None)
}

/// Validated, filesystem-resolved preview configuration.
#[derive(Clone, Debug)]
pub(crate) struct PreviewConfig {
    pub(crate) cwd: PathBuf,
    pub(crate) format_path: PathBuf,
    pub(crate) source_arg: String,
    pub(crate) main_entry_path: PathBuf,
    pub(crate) job_name: String,
    pub(crate) progname: String,
    pub(crate) shell_escape: ShellEscapePolicy,
    pub(crate) page: ShippedPageTarget,
    pub(crate) dpi: u32,
    pub(crate) output_path: PathBuf,
    pub(crate) worker_path: Option<PathBuf>,
    pub(crate) pdftoppm_path: PathBuf,
    pub(crate) watch: bool,
}

impl PreviewConfig {
    pub(crate) fn resolve(opts: PreviewCliOptions, cwd: &Path) -> Result<Self, String> {
        let cwd_canon = std::fs::canonicalize(cwd)
            .map_err(|e| format!("cannot resolve working directory {}: {e}", cwd.display()))?;
        if !cwd_canon.is_dir() {
            return Err(format!(
                "working directory is not a directory: {}",
                cwd_canon.display()
            ));
        }

        let format_path = resolve_format_path(&opts.format, &cwd_canon)?;
        let main_entry_path = resolve_main_source_path(&opts.source, &cwd_canon)?;
        let job_name = opts
            .job_name
            .filter(|s| !s.is_empty())
            .or_else(|| {
                Path::new(&opts.source)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "texput".to_string());

        let output_path = match opts.output {
            Some(path) => {
                if path.is_absolute() {
                    path
                } else {
                    cwd_canon.join(path)
                }
            }
            None => std::env::temp_dir().join(format!(
                "lrs-vm-preview-{job_name}-p{}.png",
                opts.page.get()
            )),
        };
        let output_path = validate_output_path(&output_path, &cwd_canon)?;

        let worker_path = match opts.worker {
            Some(path) => {
                let resolved = if path.is_absolute() {
                    path
                } else {
                    cwd_canon.join(path)
                };
                if !resolved.is_file() {
                    return Err(format!(
                        "warm preview worker executable not found: {}",
                        resolved.display()
                    ));
                }
                Some(resolved)
            }
            None => None,
        };

        Ok(Self {
            cwd: cwd_canon,
            format_path,
            source_arg: opts.source,
            main_entry_path,
            job_name,
            progname: opts.progname,
            shell_escape: opts.shell_escape,
            page: opts.page,
            dpi: opts.dpi,
            output_path,
            worker_path,
            pdftoppm_path: PathBuf::from(super::preview_raster::DEFAULT_PDFTOPPM_PATH),
            watch: opts.watch,
        })
    }

    pub(crate) fn compile_request(&self) -> CompileRequest {
        CompileRequest {
            source: SourceInput::Disk {
                path: self.source_arg.clone(),
            },
            job_name: Some(self.job_name.clone()),
        }
    }

    pub(crate) fn raster_request(&self) -> PreviewRasterRequest {
        PreviewRasterRequest::full_page(self.dpi)
    }

    fn aux_path(&self) -> PathBuf {
        self.cwd.join(format!("{}.aux", self.job_name))
    }
}

fn resolve_format_path(raw: &str, cwd: &Path) -> Result<PathBuf, String> {
    let base = Path::new(raw);
    let first = if base.is_absolute() {
        base.to_path_buf()
    } else {
        cwd.join(base)
    };
    if first.is_file() {
        return std::fs::canonicalize(&first)
            .map_err(|e| format!("cannot access format file {}: {e}", first.display()));
    }
    let with_ext = PathBuf::from(format!("{}.lfmt", first.display()));
    if with_ext.is_file() {
        return std::fs::canonicalize(&with_ext)
            .map_err(|e| format!("cannot access format file {}: {e}", with_ext.display()));
    }
    Err(format!(
        "format file not found: {} (expected a dumped .lfmt file)",
        first.display()
    ))
}

fn resolve_main_source_path(source_arg: &str, cwd: &Path) -> Result<PathBuf, String> {
    let raw = Path::new(source_arg);
    let candidate = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        cwd.join(raw)
    };
    if candidate.is_file() {
        return Ok(candidate);
    }
    if candidate.extension().is_none() {
        let with_tex = candidate.with_extension("tex");
        if with_tex.is_file() {
            return Ok(with_tex);
        }
    }
    Err(format!("input TeX file not found: {}", candidate.display()))
}

/// Validate that `output_path` is a safe regular-file target outside `cwd_canon`
/// so atomic PNG writes never disturb the session's verified local world.
pub(crate) fn validate_output_path(output_path: &Path, cwd_canon: &Path) -> Result<PathBuf, String> {
    let file_name = output_path
        .file_name()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("invalid --output path: {}", output_path.display()))?;
    let parent = output_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| format!("--output path has no parent directory: {}", output_path.display()))?;
    let parent_canon = std::fs::canonicalize(parent).map_err(|e| {
        format!(
            "--output parent directory does not exist ({}): {e}",
            parent.display()
        )
    })?;
    if !parent_canon.is_dir() {
        return Err(format!(
            "--output parent is not a directory: {}",
            parent_canon.display()
        ));
    }
    if parent_canon.starts_with(cwd_canon) {
        return Err(format!(
            "--output {} must be outside the document directory {} so preview writes do not \
             invalidate the verified checkpoint world (e.g. --output /tmp/{})",
            output_path.display(),
            cwd_canon.display(),
            file_name.to_string_lossy()
        ));
    }
    let normalized = parent_canon.join(file_name);
    match std::fs::symlink_metadata(&normalized) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "--output refuses symlink target: {}",
                    normalized.display()
                ));
            }
            if !meta.is_file() {
                return Err(format!(
                    "--output target is not a regular file: {}",
                    normalized.display()
                ));
            }
            if let Ok(target_canon) = std::fs::canonicalize(&normalized) {
                if target_canon.starts_with(cwd_canon) {
                    return Err(format!(
                        "--output {} resolves inside the document directory {}",
                        normalized.display(),
                        cwd_canon.display()
                    ));
                }
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(format!(
                "cannot inspect --output {}: {err}",
                normalized.display()
            ));
        }
    }
    Ok(normalized)
}

/// Encode opaque RGBA8888 pixels as a standard 8-bit RGB PNG using the
/// crate's existing `flate2` dependency (no extra crates).
pub(crate) fn encode_rgba_as_rgb_png(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err(format!("cannot encode empty PNG ({width}x{height})"));
    }
    let pixel_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "PNG pixel count overflow".to_string())?;
    let expected_rgba = pixel_count
        .checked_mul(4)
        .ok_or_else(|| "PNG RGBA byte length overflow".to_string())?;
    if rgba.len() != expected_rgba {
        return Err(format!(
            "PNG RGBA byte length mismatch: got {}, expected {expected_rgba}",
            rgba.len()
        ));
    }
    let row_rgb_len = (width as usize)
        .checked_mul(3)
        .ok_or_else(|| "PNG row byte length overflow".to_string())?;

    let mut encoder =
        flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut scanline = vec![0u8; 1 + row_rgb_len];
    let row_rgba_len = (width as usize) * 4;
    for row in rgba.chunks_exact(row_rgba_len) {
        scanline[0] = 0; // PNG filter type 0 (None)
        let mut dst = 1usize;
        for px in row.chunks_exact(4) {
            scanline[dst] = px[0];
            scanline[dst + 1] = px[1];
            scanline[dst + 2] = px[2];
            dst += 3;
        }
        encoder
            .write_all(&scanline)
            .map_err(|e| format!("PNG zlib compression failed: {e}"))?;
    }
    let compressed = encoder
        .finish()
        .map_err(|e| format!("PNG zlib finalization failed: {e}"))?;

    let mut out = Vec::with_capacity(8 + 25 + compressed.len() + 24);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 2; // color type: Truecolor (RGB)
    ihdr[10] = 0; // compression: deflate
    ihdr[11] = 0; // filter: adaptive
    ihdr[12] = 0; // interlace: none
    write_png_chunk(&mut out, b"IHDR", &ihdr)?;
    write_png_chunk(&mut out, b"IDAT", &compressed)?;
    write_png_chunk(&mut out, b"IEND", &[])?;
    Ok(out)
}

fn write_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) -> Result<(), String> {
    let len = u32::try_from(data.len())
        .map_err(|_| format!("PNG chunk exceeds u32 length ({} bytes)", data.len()))?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = flate2::Crc::new();
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(&crc.sum().to_be_bytes());
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PublishedFileStat {
    dev: u64,
    ino: u64,
    len: u64,
    mtime_sec: i64,
    mtime_nsec: i64,
}

impl PublishedFileStat {
    fn capture(path: &Path) -> Option<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let meta = std::fs::symlink_metadata(path).ok()?;
            if !meta.is_file() || meta.file_type().is_symlink() {
                return None;
            }
            Some(Self {
                dev: meta.dev(),
                ino: meta.ino(),
                len: meta.len(),
                mtime_sec: meta.mtime(),
                mtime_nsec: meta.mtime_nsec(),
            })
        }
        #[cfg(not(unix))]
        {
            let _ = path;
            None
        }
    }
}

struct TempPathGuard {
    path: Option<PathBuf>,
}

impl TempPathGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for TempPathGuard {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Atomically publish `bytes` to `output_path` via a unique same-directory
/// sibling temp file + `rename(2)`, leaving prior output untouched on any error.
pub(crate) fn write_file_atomic(output_path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = output_path
        .parent()
        .ok_or_else(|| format!("output path has no parent directory: {}", output_path.display()))?;

    match std::fs::symlink_metadata(output_path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(format!(
                    "refusing to overwrite non-regular output target: {}",
                    output_path.display()
                ));
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(format!(
                "cannot inspect output target {}: {err}",
                output_path.display()
            ));
        }
    }

    let pid = std::process::id();
    let mut created: Option<(PathBuf, File)> = None;
    for _ in 0..32 {
        let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp_path = parent.join(format!(".lrs-preview.{pid}.{seq}.tmp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
        {
            Ok(file) => {
                created = Some((tmp_path, file));
                break;
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(format!(
                    "cannot create staging file in {}: {err}",
                    parent.display()
                ));
            }
        }
    }
    let (tmp_path, mut file) = created
        .ok_or_else(|| format!("exhausted unique staging names in {}", parent.display()))?;
    let mut guard = TempPathGuard::new(tmp_path.clone());

    file.write_all(bytes)
        .and_then(|()| file.flush())
        .map_err(|err| format!("failed writing preview staging file: {err}"))?;
    drop(file);

    // Re-check target right before rename so a concurrent swap to symlink/dir is refused.
    if let Ok(meta) = std::fs::symlink_metadata(output_path) {
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(format!(
                "refusing to overwrite non-regular output target: {}",
                output_path.display()
            ));
        }
    }

    std::fs::rename(&tmp_path, output_path).map_err(|err| {
        format!(
            "failed publishing preview atomically to {}: {err}",
            output_path.display()
        )
    })?;
    guard.disarm();
    Ok(())
}

/// Extract a concise, human-readable TeX error summary from captured terminal bytes.
pub(crate) fn summarize_tex_error(terminal: Option<&[u8]>) -> String {
    let Some(bytes) = terminal.filter(|b| !b.is_empty()) else {
        return "TeX compilation failed".to_string();
    };
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();

    if let Some(pos) = lines.iter().position(|line| line.starts_with("! ")) {
        let mut parts: Vec<&str> = vec![lines[pos]];
        for &line in lines.iter().skip(pos + 1).take(6) {
            if line.is_empty() {
                continue;
            }
            if line.starts_with("l.") || parts.len() < 2 {
                parts.push(line);
                if parts.len() >= 3 || line.starts_with("l.") {
                    break;
                }
            }
        }
        return truncate_clean(&parts.join(" | "), MAX_ERROR_SUMMARY_BYTES);
    }

    if let Some(&fatal) = lines
        .iter()
        .find(|line| line.contains("Emergency stop") || line.contains("Fatal error"))
    {
        return truncate_clean(fatal, MAX_ERROR_SUMMARY_BYTES);
    }

    let tail: Vec<&str> = lines
        .iter()
        .rev()
        .copied()
        .filter(|line| !line.is_empty())
        .take(2)
        .collect();
    if !tail.is_empty() {
        let mut ordered = tail;
        ordered.reverse();
        return truncate_clean(&ordered.join(" | "), MAX_ERROR_SUMMARY_BYTES);
    }
    "TeX compilation failed".to_string()
}

fn truncate_clean(input: &str, max_bytes: usize) -> String {
    let mut cleaned = String::with_capacity(input.len().min(max_bytes));
    let mut prev_space = false;
    for ch in input.chars() {
        let mapped = if ch.is_control() { ' ' } else { ch };
        if mapped == ' ' {
            if prev_space {
                continue;
            }
            prev_space = true;
        } else {
            prev_space = false;
        }
        if cleaned.len() + mapped.len_utf8() > max_bytes {
            cleaned.push_str("...");
            break;
        }
        cleaned.push(mapped);
    }
    cleaned.trim().to_string()
}

/// Plan up to 4 strictly increasing page checkpoints `<= target_page`, always
/// including `target_page - 1` (when `target_page > 1`) and `target_page`.
pub(crate) fn plan_initial_checkpoints(target_page: ShippedPageTarget) -> Vec<ShippedPageTarget> {
    let target = target_page.get();
    let mut raw = Vec::with_capacity(4);
    if target >= 4 {
        raw.push(target / 3);
        raw.push((target * 2) / 3);
    } else if target == 3 {
        raw.push(1);
    }
    if target > 1 {
        raw.push(target - 1);
    }
    raw.push(target);
    raw.retain(|&p| p >= 1 && p <= target);
    raw.sort_unstable();
    raw.dedup();
    debug_assert!(raw.len() <= MAX_POOL_CAPACITY - 1);
    raw.into_iter()
        .map(|p| ShippedPageTarget::new(p).expect("filtered >= 1"))
        .collect()
}

fn selection_failure_reason(kind: &SelectionFailureKind) -> &'static str {
    match kind {
        SelectionFailureKind::NoPrefixCompatible { .. } => "prefix-changed",
        SelectionFailureKind::NeedsClean { .. } => "dependency-changed",
        SelectionFailureKind::NeedsNewSession { detail } => {
            if detail.contains("stale publication world") || detail.contains("local entry") {
                "dependency-changed"
            } else {
                "session-reset"
            }
        }
        SelectionFailureKind::EmptyPool
        | SelectionFailureKind::WrongRun
        | SelectionFailureKind::NoCheckpointBeforePage { .. }
        | SelectionFailureKind::NoCheckpointAtOrBeforePage { .. } => "no-checkpoint",
        SelectionFailureKind::RequestNotAdvanced { .. }
        | SelectionFailureKind::RequestMismatch { .. }
        | SelectionFailureKind::InputMismatch { .. }
        | SelectionFailureKind::Unsupported { .. } => "nonadmissible",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreviewMode {
    Fresh,
    Fast,
    FastExact,
    FastRefresh,
    Rebuild,
}

impl PreviewMode {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            PreviewMode::Fresh => "fresh",
            PreviewMode::Fast => "fast",
            PreviewMode::FastExact => "fast-exact",
            PreviewMode::FastRefresh => "fast-refresh",
            PreviewMode::Rebuild => "rebuild",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PreviewReport {
    pub(crate) revision: u64,
    pub(crate) mode: PreviewMode,
    pub(crate) rebuild_reason: Option<&'static str>,
    pub(crate) page: i32,
    pub(crate) checkpoint_pages: Option<i32>,
    pub(crate) pool_generation: Option<u64>,
    pub(crate) raster_cache_hit: bool,
    pub(crate) wrote_output: bool,
    pub(crate) preview_elapsed: Duration,
    pub(crate) total_elapsed: Duration,
    pub(crate) output_path: PathBuf,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl PreviewReport {
    pub(crate) fn format_status_line(&self) -> String {
        let mut line = format!(
            "ok rev={} mode={} page={}",
            self.revision,
            self.mode.as_str(),
            self.page
        );
        if let Some(reason) = self.rebuild_reason {
            line.push_str(&format!(" reason={reason}"));
        }
        if let Some(cp) = self.checkpoint_pages {
            if cp == 0 {
                line.push_str(" checkpoint=preamble");
            } else {
                line.push_str(&format!(" checkpoint=p{cp}"));
            }
        }
        if let Some(gen_num) = self.pool_generation {
            line.push_str(&format!(" gen={gen_num}"));
        }
        line.push_str(if self.raster_cache_hit {
            " cache=hit"
        } else {
            " cache=miss"
        });
        line.push_str(&format!(
            " size={}x{} preview_ms={:.1} total_ms={:.1} output={}",
            self.width,
            self.height,
            self.preview_elapsed.as_secs_f64() * 1000.0,
            self.total_elapsed.as_secs_f64() * 1000.0,
            self.output_path.display()
        ));
        line
    }
}

#[derive(Debug)]
pub(crate) enum PreviewRunError {
    TexError(String),
    DocumentEndedBeforeTarget {
        requested_page: i32,
        actual_pages: i32,
        tex_error: Option<String>,
    },
    TargetPageOvershot {
        requested_page: i32,
        actual_pages: i32,
    },
    Export(String),
    Raster(PreviewRasterError),
    Output(String),
    Session(String),
    TailTexError(String),
    TailCommit(String),
}

impl PreviewRunError {
    pub(crate) fn reason_code(&self) -> &'static str {
        match self {
            PreviewRunError::TexError(_) => "tex-error",
            PreviewRunError::DocumentEndedBeforeTarget { .. } => "page-missing",
            PreviewRunError::TargetPageOvershot { .. } => "page-overshot",
            PreviewRunError::Export(_) => "preview-export",
            PreviewRunError::Raster(_) => "raster-error",
            PreviewRunError::Output(_) => "output-error",
            PreviewRunError::Session(_) => "session-error",
            PreviewRunError::TailTexError(_) => "tail-tex-error",
            PreviewRunError::TailCommit(_) => "tail-commit",
        }
    }

    pub(crate) fn is_fatal_worker_error(&self) -> bool {
        matches!(
            self,
            PreviewRunError::Raster(
                PreviewRasterError::WorkerUnavailable(_)
                    | PreviewRasterError::WorkerProtocol(_)
                    | PreviewRasterError::WorkerHandshake(_)
                    | PreviewRasterError::Timeout { .. }
                    | PreviewRasterError::OutputLimitExceeded { .. }
                    | PreviewRasterError::StderrLimitExceeded { .. }
                    | PreviewRasterError::Io(_)
            )
        )
    }
}

impl std::fmt::Display for PreviewRunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PreviewRunError::TexError(msg) => write!(f, "TeX error: {msg}"),
            PreviewRunError::DocumentEndedBeforeTarget {
                requested_page,
                actual_pages,
                tex_error: Some(err),
            } => write!(
                f,
                "document ended at page {actual_pages} before requested page {requested_page}: {err}"
            ),
            PreviewRunError::DocumentEndedBeforeTarget {
                requested_page,
                actual_pages,
                tex_error: None,
            } => write!(
                f,
                "document has only {actual_pages} page(s); cannot preview page {requested_page}"
            ),
            PreviewRunError::TargetPageOvershot {
                requested_page,
                actual_pages,
            } => write!(
                f,
                "multi-page shipout skipped exact pause at page {requested_page} (landed on page {actual_pages})"
            ),
            PreviewRunError::Export(msg) => write!(f, "preview export refused: {msg}"),
            PreviewRunError::Raster(err) => write!(f, "preview raster failed: {err}"),
            PreviewRunError::Output(msg) => write!(f, "preview output failed: {msg}"),
            PreviewRunError::Session(msg) => write!(f, "preview session failed: {msg}"),
            PreviewRunError::TailTexError(msg) => write!(
                f,
                "later pages failed to compile (durable PDF/aux unchanged): {msg}"
            ),
            PreviewRunError::TailCommit(msg) => write!(
                f,
                "durable commit did not finish (will re-check source): {msg}"
            ),
        }
    }
}

struct WarmDocState {
    session: Session,
    run_token: RunToken,
    pool: SnapshotRetention,
    has_end_preamble: bool,
    watched_deps: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PublishedPreviewRecord {
    pdf_sha256: [u8; 32],
    page_number: usize,
    dpi: u32,
    stat: PublishedFileStat,
}

/// Persistent single-document preview coordinator owning one warm `Session`
/// (with bounded retained checkpoints) and one `CachedPreviewRasterBackend`
/// (either an explicit `WarmPopplerPreviewRasterizer` or `PopplerPreviewRasterizer`).
pub(crate) struct PreviewRunner {
    config: PreviewConfig,
    raster_backend: CachedPreviewRasterBackend,
    warm: Option<WarmDocState>,
    revision: u64,
    last_published: Option<PublishedPreviewRecord>,
    worker_dead: bool,
}

impl PreviewRunner {
    pub(crate) fn new(config: PreviewConfig) -> Result<Self, String> {
        let backend = match &config.worker_path {
            Some(worker_path) => {
                let warm = WarmPopplerPreviewRasterizer::start(
                    worker_path,
                    PreviewRasterLimits::default(),
                )
                .map_err(|err| format!("failed to start warm Poppler worker: {err}"))?;
                PreviewRasterBackend::WarmWorker(warm)
            }
            None => {
                if !config.pdftoppm_path.is_file() {
                    return Err(format!(
                        "pdftoppm not found at {} (install poppler-utils or pass --worker <PATH>)",
                        config.pdftoppm_path.display()
                    ));
                }
                PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::with_binary(
                    &config.pdftoppm_path,
                    PreviewRasterLimits::default(),
                ))
            }
        };
        Ok(Self {
            config,
            raster_backend: CachedPreviewRasterBackend::new(backend),
            warm: None,
            revision: 0,
            last_published: None,
            worker_dead: false,
        })
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn worker_dead(&self) -> bool {
        self.worker_dead
    }

    pub(crate) fn watched_deps(&self) -> &[PathBuf] {
        self.warm
            .as_ref()
            .map(|w| w.watched_deps.as_slice())
            .unwrap_or(&[])
    }

    #[cfg(test)]
    pub(crate) fn pool_generation(&self) -> Option<u64> {
        self.warm.as_ref().map(|w| w.pool.generation())
    }

    #[cfg(test)]
    pub(crate) fn pool_len(&self) -> usize {
        self.warm.as_ref().map_or(0, |w| w.pool.len())
    }

    #[cfg(test)]
    pub(crate) fn worker_requests_sent(&self) -> Option<u64> {
        match self.raster_backend.backend() {
            PreviewRasterBackend::WarmWorker(worker) => Some(worker.requests_sent()),
            PreviewRasterBackend::SingleShot(_) => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn worker_pid(&self) -> Option<u32> {
        match self.raster_backend.backend() {
            PreviewRasterBackend::WarmWorker(worker) => worker.worker_pid(),
            PreviewRasterBackend::SingleShot(_) => None,
        }
    }

    /// Execute one initial render or warm edit render, publishing the PNG
    /// atomically on success and preserving prior output on error.
    pub(crate) fn render_revision(&mut self) -> Result<PreviewReport, PreviewRunError> {
        if self.worker_dead || !self.raster_backend.backend().is_usable() {
            self.worker_dead = true;
            return Err(PreviewRunError::Raster(
                PreviewRasterError::WorkerUnavailable(
                    "warm Poppler worker is no longer usable".into(),
                ),
            ));
        }
        self.revision = self.revision.saturating_add(1);
        let rev = self.revision;
        let t_total = Instant::now();

        if self.warm.is_some() {
            match self.try_warm_retained_edit(rev, t_total) {
                WarmEditStep::Done(res) => return res,
                WarmEditStep::NeedsFreshRebuild(reason) => {
                    // Drop the old session and checkpoint pool before building
                    // the fresh one so peak state stays strictly bounded.
                    self.warm = None;
                    return self.render_fresh(rev, t_total, Some(reason));
                }
            }
        }

        self.render_fresh(rev, t_total, None)
    }

    /// On a brand-new LaTeX document that had no `.aux` before the initial
    /// pass, run one bounded warm-pool prime pass in `--watch` mode once pass 1
    /// creates `<jobname>.aux` so the very first user edit hits `EndPreamble`.
    pub(crate) fn prime_watch_pool_if_needed(&mut self) {
        if !self.config.watch || self.worker_dead {
            return;
        }
        let needs_prime = self
            .warm
            .as_ref()
            .is_some_and(|w| !w.has_end_preamble);
        if !needs_prime || !self.config.aux_path().is_file() {
            return;
        }
        let t_total = Instant::now();
        self.warm = None;
        let _ = self.render_fresh(self.revision, t_total, None);
    }

    pub(crate) fn shutdown(mut self) -> Result<(), PreviewRasterError> {
        self.warm = None;
        self.raster_backend.shutdown_worker()
    }

    fn try_warm_retained_edit(&mut self, rev: u64, t_total: Instant) -> WarmEditStep {
        let req = self.config.compile_request();
        let target_page = self.config.page;
        let raster_request = self.config.raster_request();
        let refresh_plan = RetainedRefreshPlan::new(true, vec![target_page]).ok();

        let warm = self.warm.as_mut().expect("checked warm.is_some()");
        if warm.pool.is_empty() {
            return WarmEditStep::NeedsFreshRebuild("no-checkpoint");
        }
        let pool_gen_before = warm.pool.generation();
        if warm.session.request_source_revision(&req).is_err() {
            return WarmEditStep::NeedsFreshRebuild("session-reset");
        }

        let outcome = match preview_page_from_retention_cached_with_refresh(
            &mut warm.pool,
            &warm.session,
            &warm.run_token,
            EditedInput::Disk,
            target_page,
            refresh_plan,
            &mut self.raster_backend,
            raster_request,
        ) {
            Ok(outcome) => outcome,
            Err(CachedRetainedPreviewError::Retained(RetainedPreviewError::Selection(failure))) => {
                return WarmEditStep::NeedsFreshRebuild(selection_failure_reason(&failure.kind));
            }
            Err(CachedRetainedPreviewError::Retained(
                RetainedPreviewError::Instantiate(_) | RetainedPreviewError::Continue(_),
            )) => {
                return WarmEditStep::NeedsFreshRebuild("session-reset");
            }
            Err(CachedRetainedPreviewError::Retained(RetainedPreviewError::Export(
                PreviewExportError::Continuity(_),
            ))) => {
                return WarmEditStep::NeedsFreshRebuild("session-reset");
            }
            Err(CachedRetainedPreviewError::Stage { .. }) => {
                return WarmEditStep::NeedsFreshRebuild("session-reset");
            }
            Err(CachedRetainedPreviewError::TexError { terminal_bytes, .. }) => {
                return WarmEditStep::Done(Err(PreviewRunError::TexError(summarize_tex_error(
                    terminal_bytes.as_deref(),
                ))));
            }
            Err(CachedRetainedPreviewError::DocumentEndedBeforeTarget {
                requested_page,
                actual_pages,
                exit_failure,
                terminal_bytes,
            }) => {
                let tex_error = exit_failure
                    .then(|| summarize_tex_error(terminal_bytes.as_deref()));
                return WarmEditStep::Done(Err(PreviewRunError::DocumentEndedBeforeTarget {
                    requested_page,
                    actual_pages,
                    tex_error,
                }));
            }
            Err(CachedRetainedPreviewError::Retained(
                RetainedPreviewError::DocumentEndedBeforeTarget {
                    requested_page,
                    actual_pages,
                    exit_failure,
                },
            )) => {
                return WarmEditStep::Done(Err(PreviewRunError::DocumentEndedBeforeTarget {
                    requested_page,
                    actual_pages,
                    tex_error: exit_failure.then(|| "TeX compilation failed".to_string()),
                }));
            }
            Err(CachedRetainedPreviewError::Retained(
                RetainedPreviewError::TargetPageOvershot {
                    requested_page,
                    actual_pages,
                },
            )) => {
                return WarmEditStep::Done(Err(PreviewRunError::TargetPageOvershot {
                    requested_page,
                    actual_pages,
                }));
            }
            Err(CachedRetainedPreviewError::Retained(RetainedPreviewError::Export(err))) => {
                return WarmEditStep::Done(Err(PreviewRunError::Export(err.to_string())));
            }
            Err(CachedRetainedPreviewError::Retained(RetainedPreviewError::Raster(err))) => {
                if !self.raster_backend.backend().is_usable() {
                    self.worker_dead = true;
                }
                return WarmEditStep::Done(Err(PreviewRunError::Raster(err)));
            }
        };

        let CachedRetainedPreviewOutcome {
            selected_captured_pages,
            used_exact_target,
            preview,
            raster,
            raster_cache_hit,
            tail,
            ..
        } = outcome;
        let width = raster.width;
        let height = raster.height;

        // Publish the updated preview PNG immediately (before running the tail)
        // so viewers and benchmarks observe the fast interactive preview wall.
        let wrote_output = match publish_frame(
            &self.config.output_path,
            self.config.dpi,
            &preview,
            &raster,
            raster_cache_hit,
            &mut self.last_published,
        ) {
            Ok(wrote) => wrote,
            Err(err) => {
                drop(tail);
                return WarmEditStep::Done(Err(PreviewRunError::Output(err)));
            }
        };
        let preview_elapsed = t_total.elapsed();

        let cwd = self.config.cwd.clone();
        let main_entry = self.config.main_entry_path.clone();
        let mut new_deps: Option<Vec<PathBuf>> = None;
        let mut drop_warm = false;

        let (mode, pool_generation, tail_err) = match tail {
            CachedRetainedPreviewTail::PendingRefresh(pending) => {
                let mut collector = |attempt: &CompileAttempt| {
                    new_deps = Some(extract_watched_local_paths(attempt, &cwd, &main_entry));
                };
                match pending.finish_and_promote_clean(&warm.session, Some(&mut collector)) {
                    CleanTailFinish::Disposition(RetainedRefreshDisposition::Promoted {
                        promoted_generation,
                        ..
                    }) => (PreviewMode::FastRefresh, Some(promoted_generation), None),
                    CleanTailFinish::Disposition(
                        RetainedRefreshDisposition::CommittedNotPromoted { .. },
                    ) => (PreviewMode::Fast, Some(pool_gen_before), None),
                    CleanTailFinish::TexError { terminal_bytes, .. } => (
                        PreviewMode::Fast,
                        Some(pool_gen_before),
                        Some(PreviewRunError::TailTexError(summarize_tex_error(
                            terminal_bytes.as_deref(),
                        ))),
                    ),
                    CleanTailFinish::Disposition(RetainedRefreshDisposition::CommitFailed {
                        error,
                        ..
                    }) => {
                        if matches!(
                            error,
                            CommitError::Partial { .. } | CommitError::ContinuityUnknown { .. }
                        ) {
                            drop_warm = true;
                        }
                        (
                            PreviewMode::Fast,
                            Some(pool_gen_before),
                            Some(PreviewRunError::TailCommit(format!("{error:?}"))),
                        )
                    }
                    CleanTailFinish::Disposition(RetainedRefreshDisposition::StageFailed {
                        error,
                        ..
                    }) => (
                        PreviewMode::Fast,
                        Some(pool_gen_before),
                        Some(PreviewRunError::TailCommit(format!("staging failed: {error:?}"))),
                    ),
                    CleanTailFinish::Disposition(RetainedRefreshDisposition::ContinueFailed {
                        error,
                        ..
                    }) => (
                        PreviewMode::Fast,
                        Some(pool_gen_before),
                        Some(PreviewRunError::TailCommit(error.to_string())),
                    ),
                }
            }
            CachedRetainedPreviewTail::Owner(mut owner) => {
                let mode = if used_exact_target {
                    PreviewMode::FastExact
                } else {
                    PreviewMode::Fast
                };
                match owner.try_continue() {
                    Ok(final_status) => {
                        if final_status.exit_failure || owner.phase() == AttemptPhase::Fatal {
                            let summary = summarize_tex_error(owner.terminal_bytes());
                            owner.discard();
                            (
                                mode,
                                Some(pool_gen_before),
                                Some(PreviewRunError::TailTexError(summary)),
                            )
                        } else {
                            new_deps = Some(extract_watched_local_paths(&owner, &cwd, &main_entry));
                            match owner.commit() {
                                Ok(_) => (mode, Some(pool_gen_before), None),
                                Err(error) => {
                                    if matches!(
                                        error,
                                        CommitError::Partial { .. }
                                            | CommitError::ContinuityUnknown { .. }
                                    ) {
                                        drop_warm = true;
                                    }
                                    (
                                        mode,
                                        Some(pool_gen_before),
                                        Some(PreviewRunError::TailCommit(format!("{error:?}"))),
                                    )
                                }
                            }
                        }
                    }
                    Err(error) => {
                        owner.discard();
                        (
                            mode,
                            Some(pool_gen_before),
                            Some(PreviewRunError::TailCommit(error.to_string())),
                        )
                    }
                }
            }
        };

        if let Some(deps) = new_deps {
            warm.watched_deps = deps;
        }
        if drop_warm {
            self.warm = None;
        }
        if let Some(err) = tail_err {
            return WarmEditStep::Done(Err(err));
        }

        WarmEditStep::Done(Ok(PreviewReport {
            revision: rev,
            mode,
            rebuild_reason: None,
            page: target_page.get(),
            checkpoint_pages: Some(selected_captured_pages),
            pool_generation,
            raster_cache_hit,
            wrote_output,
            preview_elapsed,
            total_elapsed: t_total.elapsed(),
            output_path: self.config.output_path.clone(),
            width,
            height,
        }))
    }

    fn render_fresh(
        &mut self,
        rev: u64,
        t_total: Instant,
        rebuild_reason: Option<&'static str>,
    ) -> Result<PreviewReport, PreviewRunError> {
        let (secs, micros) = Host::now_parts();
        let profile = SessionProfile {
            interaction: BATCH_MODE,
            etex: true,
            shell_escape: self.config.shell_escape,
            progname: self.config.progname.clone(),
            clock: ClockProfile::Fixed { secs, micros },
            terminal: TerminalPolicy::Capture,
            stdin: StdinPolicy::Closed,
            translate_file: None,
            observation: ObservationPolicy::FieldSensitive,
            continuity: ContinuityPolicy::Enabled,
        };
        let session = Session::new(&self.config.format_path, &self.config.cwd, profile)
            .map_err(|err| PreviewRunError::Session(err.to_string()))?;

        let try_end_preamble = self.config.aux_path().is_file();
        let fresh = match run_fresh_to_target(&session, &self.config, try_end_preamble) {
            FreshRunOutcome::Ready(ready) => ready,
            FreshRunOutcome::RetryWithoutPreamble => {
                // Plain TeX document with an unrelated `.aux` present: retry
                // once pausing directly at the target page.
                let (secs2, micros2) = Host::now_parts();
                let profile2 = SessionProfile {
                    interaction: BATCH_MODE,
                    etex: true,
                    shell_escape: self.config.shell_escape,
                    progname: self.config.progname.clone(),
                    clock: ClockProfile::Fixed {
                        secs: secs2,
                        micros: micros2,
                    },
                    terminal: TerminalPolicy::Capture,
                    stdin: StdinPolicy::Closed,
                    translate_file: None,
                    observation: ObservationPolicy::FieldSensitive,
                    continuity: ContinuityPolicy::Enabled,
                };
                let session2 =
                    Session::new(&self.config.format_path, &self.config.cwd, profile2)
                        .map_err(|err| PreviewRunError::Session(err.to_string()))?;
                return self.finish_fresh_session(session2, rev, t_total, rebuild_reason, false);
            }
            FreshRunOutcome::Error(err) => return Err(err),
        };

        self.complete_fresh(session, fresh, rev, t_total, rebuild_reason)
    }

    fn finish_fresh_session(
        &mut self,
        session: Session,
        rev: u64,
        t_total: Instant,
        rebuild_reason: Option<&'static str>,
        try_end_preamble: bool,
    ) -> Result<PreviewReport, PreviewRunError> {
        let fresh = match run_fresh_to_target(&session, &self.config, try_end_preamble) {
            FreshRunOutcome::Ready(ready) => ready,
            FreshRunOutcome::RetryWithoutPreamble => {
                return Err(PreviewRunError::Session(
                    "fresh preview failed to reach target page".into(),
                ));
            }
            FreshRunOutcome::Error(err) => return Err(err),
        };
        self.complete_fresh(session, fresh, rev, t_total, rebuild_reason)
    }

    fn complete_fresh(
        &mut self,
        session: Session,
        mut fresh: FreshReady,
        rev: u64,
        t_total: Instant,
        rebuild_reason: Option<&'static str>,
    ) -> Result<PreviewReport, PreviewRunError> {
        let (raster, raster_cache_hit) = match self
            .raster_backend
            .rasterize_preview(&fresh.preview, self.config.raster_request())
        {
            Ok(res) => res,
            Err(err) => {
                fresh.attempt.discard();
                if !self.raster_backend.backend().is_usable() {
                    self.worker_dead = true;
                }
                return Err(PreviewRunError::Raster(err));
            }
        };

        // On a fresh build, finish and verify clean exit before publishing PNG
        // and installing warm state so errored documents preserve prior output.
        let final_status = match fresh.attempt.try_continue() {
            Ok(status) => status,
            Err(err) => {
                fresh.attempt.discard();
                return Err(PreviewRunError::Session(err.to_string()));
            }
        };
        if final_status.exit_failure || fresh.attempt.phase() == AttemptPhase::Fatal {
            let summary = summarize_tex_error(fresh.attempt.terminal_bytes());
            fresh.attempt.discard();
            return Err(PreviewRunError::TexError(summary));
        }

        let watched_deps = extract_watched_local_paths(
            &fresh.attempt,
            &self.config.cwd,
            &self.config.main_entry_path,
        );
        if let Err(err) = fresh.attempt.commit() {
            return Err(PreviewRunError::TailCommit(format!("{err:?}")));
        }

        let wrote_output = publish_frame(
            &self.config.output_path,
            self.config.dpi,
            &fresh.preview,
            &raster,
            raster_cache_hit,
            &mut self.last_published,
        )
        .map_err(PreviewRunError::Output)?;

        let pool_generation = (!fresh.pool.is_empty()).then_some(fresh.pool.generation());
        self.warm = Some(WarmDocState {
            session,
            run_token: fresh.run_token,
            pool: fresh.pool,
            has_end_preamble: fresh.has_end_preamble,
            watched_deps,
        });

        let elapsed = t_total.elapsed();
        Ok(PreviewReport {
            revision: rev,
            mode: if rebuild_reason.is_some() {
                PreviewMode::Rebuild
            } else {
                PreviewMode::Fresh
            },
            rebuild_reason,
            page: self.config.page.get(),
            checkpoint_pages: None,
            pool_generation,
            raster_cache_hit,
            wrote_output,
            preview_elapsed: elapsed,
            total_elapsed: elapsed,
            output_path: self.config.output_path.clone(),
            width: raster.width,
            height: raster.height,
        })
    }
}

enum WarmEditStep {
    Done(Result<PreviewReport, PreviewRunError>),
    NeedsFreshRebuild(&'static str),
}

struct FreshReady {
    run_token: RunToken,
    pool: SnapshotRetention,
    has_end_preamble: bool,
    attempt: CompileAttempt,
    preview: PausedPagePreview,
}

enum FreshRunOutcome {
    Ready(FreshReady),
    RetryWithoutPreamble,
    Error(PreviewRunError),
}

fn retain_best_effort(
    pool: &mut SnapshotRetention,
    session: &Session,
    attempt: &CompileAttempt,
) -> bool {
    if let Ok(snap) = attempt.snapshot() {
        return pool.retain(session, Arc::new(snap)).is_ok();
    }
    false
}

fn run_fresh_to_target(
    session: &Session,
    config: &PreviewConfig,
    try_end_preamble: bool,
) -> FreshRunOutcome {
    let mut attempt = match session.start(config.compile_request()) {
        Ok(attempt) => attempt,
        Err(err) => return FreshRunOutcome::Error(PreviewRunError::Session(err.to_string())),
    };
    let Some(run_token) = attempt.run_token().cloned() else {
        attempt.discard();
        return FreshRunOutcome::Error(PreviewRunError::Session(
            "continuity session missing original run token".into(),
        ));
    };
    let mut pool =
        SnapshotRetention::new(NonZeroUsize::new(MAX_POOL_CAPACITY).expect("non-zero capacity"));
    let mut has_end_preamble = false;
    let target_page = config.page;
    let checkpoints = plan_initial_checkpoints(target_page);

    if try_end_preamble {
        match attempt.try_run_until(SnapshotBoundary::EndPreamble) {
            Ok(RunUntil::Paused(status)) => {
                if status.exit_failure {
                    let summary = summarize_tex_error(attempt.terminal_bytes());
                    attempt.discard();
                    return FreshRunOutcome::Error(PreviewRunError::TexError(summary));
                }
                if status.pages == 0 {
                    has_end_preamble = retain_best_effort(&mut pool, session, &attempt);
                }
            }
            Ok(RunUntil::Finished(status)) => {
                let summary = summarize_tex_error(attempt.terminal_bytes());
                attempt.discard();
                if status.exit_failure {
                    return FreshRunOutcome::Error(PreviewRunError::TexError(summary));
                }
                if status.pages < target_page.get() {
                    return FreshRunOutcome::Error(PreviewRunError::DocumentEndedBeforeTarget {
                        requested_page: target_page.get(),
                        actual_pages: status.pages,
                        tex_error: None,
                    });
                }
                return FreshRunOutcome::RetryWithoutPreamble;
            }
            Err(err) => {
                attempt.discard();
                return FreshRunOutcome::Error(PreviewRunError::Session(err.to_string()));
            }
        }
    }

    for &cp in &checkpoints {
        let step_result = if attempt.phase() == AttemptPhase::Prepared {
            attempt
                .try_run_until(SnapshotBoundary::AfterShippedPages(cp))
                .map_err(|e| e.to_string())
        } else {
            if attempt.status().pages >= cp.get() {
                continue;
            }
            attempt
                .try_continue_until(cp)
                .map_err(|e| e.to_string())
        };
        match step_result {
            Ok(RunUntil::Paused(status)) => {
                if status.exit_failure {
                    let summary = summarize_tex_error(attempt.terminal_bytes());
                    attempt.discard();
                    return FreshRunOutcome::Error(PreviewRunError::TexError(summary));
                }
                if status.pages > target_page.get() {
                    attempt.discard();
                    return FreshRunOutcome::Error(PreviewRunError::TargetPageOvershot {
                        requested_page: target_page.get(),
                        actual_pages: status.pages,
                    });
                }
                if status.pages < target_page.get() {
                    retain_best_effort(&mut pool, session, &attempt);
                } else {
                    // Reached exact target_page. Retain only if the pause
                    // boundary itself matches target_page (not an overshoot of
                    // an earlier checkpoint).
                    if cp == target_page {
                        retain_best_effort(&mut pool, session, &attempt);
                    }
                    break;
                }
            }
            Ok(RunUntil::Finished(status)) => {
                let tex_error = status
                    .exit_failure
                    .then(|| summarize_tex_error(attempt.terminal_bytes()));
                attempt.discard();
                return FreshRunOutcome::Error(PreviewRunError::DocumentEndedBeforeTarget {
                    requested_page: target_page.get(),
                    actual_pages: status.pages,
                    tex_error,
                });
            }
            Err(msg) => {
                attempt.discard();
                return FreshRunOutcome::Error(PreviewRunError::Session(msg));
            }
        }
    }

    if attempt.phase() != AttemptPhase::Paused || attempt.status().pages != target_page.get() {
        let actual_pages = attempt.status().pages;
        attempt.discard();
        return FreshRunOutcome::Error(PreviewRunError::TargetPageOvershot {
            requested_page: target_page.get(),
            actual_pages,
        });
    }

    let preview = match attempt.export_last_shipped_page_preview() {
        Ok(preview) => preview,
        Err(err) => {
            attempt.discard();
            return FreshRunOutcome::Error(PreviewRunError::Export(err.to_string()));
        }
    };
    if preview.page_number != target_page.get() as usize {
        attempt.discard();
        return FreshRunOutcome::Error(PreviewRunError::TargetPageOvershot {
            requested_page: target_page.get(),
            actual_pages: preview.page_number as i32,
        });
    }

    FreshRunOutcome::Ready(FreshReady {
        run_token,
        pool,
        has_end_preamble,
        attempt,
        preview,
    })
}

fn publish_frame(
    output_path: &Path,
    dpi: u32,
    preview: &PausedPagePreview,
    raster: &PreviewRasterResult,
    raster_cache_hit: bool,
    last_published: &mut Option<PublishedPreviewRecord>,
) -> Result<bool, String> {
    let pdf_sha256 = crate::checkpoint::sha256(&preview.bytes);
    if raster_cache_hit {
        if let Some(prev) = last_published.as_ref() {
            if prev.pdf_sha256 == pdf_sha256
                && prev.page_number == preview.page_number
                && prev.dpi == dpi
                && PublishedFileStat::capture(output_path) == Some(prev.stat)
            {
                return Ok(false);
            }
        }
    }
    let png = encode_rgba_as_rgb_png(raster.width, raster.height, &raster.rgba)?;
    write_file_atomic(output_path, &png)?;
    *last_published = PublishedFileStat::capture(output_path).map(|stat| PublishedPreviewRecord {
        pdf_sha256,
        page_number: preview.page_number,
        dpi,
        stat,
    });
    Ok(true)
}

fn extract_watched_local_paths(
    attempt: &CompileAttempt,
    cwd_canon: &Path,
    main_entry: &Path,
) -> Vec<PathBuf> {
    let mut paths = BTreeSet::new();
    paths.insert(main_entry.to_path_buf());

    let Some(ledger) = attempt.observation_ledger() else {
        return paths.into_iter().collect();
    };
    for obs in ledger.entries().iter() {
        if paths.len() >= MAX_WATCHED_FILES {
            break;
        }
        match obs {
            Observation::SourceOpen { target, .. } => {
                maybe_add_local_path(&mut paths, &target.entry_path, cwd_canon);
            }
            Observation::Read { target, phase, .. }
            | Observation::OpenInput { target, phase, .. }
            | Observation::Stat { target, phase, .. }
            | Observation::MetaProbe { target, phase, .. }
                if *phase == ReadPhase::ExternalInputBaseline =>
            {
                maybe_add_local_path(&mut paths, &target.entry_path, cwd_canon);
            }
            Observation::Lookup {
                request,
                absence: true,
                ..
            } => {
                if let Ok(req_str) = std::str::from_utf8(request) {
                    if let Some(candidate) = safe_local_lookup_path(req_str, cwd_canon) {
                        if paths.len() < MAX_WATCHED_FILES {
                            paths.insert(candidate);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    paths.into_iter().collect()
}

fn maybe_add_local_path(set: &mut BTreeSet<PathBuf>, path: &Path, cwd_canon: &Path) {
    if set.len() >= MAX_WATCHED_FILES {
        return;
    }
    if path.starts_with(cwd_canon) {
        set.insert(path.to_path_buf());
    }
}

fn safe_local_lookup_path(request: &str, cwd_canon: &Path) -> Option<PathBuf> {
    let cleaned = request.trim().trim_matches('"');
    if cleaned.is_empty() || cleaned.contains('\0') {
        return None;
    }
    let rel = Path::new(cleaned);
    if rel.is_absolute() {
        return None;
    }
    for comp in rel.components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            _ => return None,
        }
    }
    Some(cwd_canon.join(rel))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileFingerprint {
    exists: bool,
    dev: u64,
    ino: u64,
    len: u64,
    mtime_sec: i64,
    mtime_nsec: i64,
    sha256: Option<[u8; 32]>,
}

impl FileFingerprint {
    fn capture(path: &Path, hash_budget: &mut u64, force_hash: bool) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let Ok(meta) = std::fs::metadata(path) else {
                return Self {
                    exists: false,
                    dev: 0,
                    ino: 0,
                    len: 0,
                    mtime_sec: 0,
                    mtime_nsec: 0,
                    sha256: None,
                };
            };
            let is_file = meta.is_file();
            let len = meta.len();
            let sha256 = if is_file && (force_hash || *hash_budget >= len) {
                if let Ok(bytes) = std::fs::read(path) {
                    if !force_hash {
                        *hash_budget = hash_budget.saturating_sub(bytes.len() as u64);
                    }
                    Some(crate::checkpoint::sha256(&bytes))
                } else {
                    None
                }
            } else {
                None
            };
            Self {
                exists: true,
                dev: meta.dev(),
                ino: meta.ino(),
                len,
                mtime_sec: meta.mtime(),
                mtime_nsec: meta.mtime_nsec(),
                sha256,
            }
        }
        #[cfg(not(unix))]
        {
            let Ok(meta) = std::fs::metadata(path) else {
                return Self {
                    exists: false,
                    dev: 0,
                    ino: 0,
                    len: 0,
                    mtime_sec: 0,
                    mtime_nsec: 0,
                    sha256: None,
                };
            };
            let len = meta.len();
            let sha256 = if meta.is_file() && (force_hash || *hash_budget >= len) {
                std::fs::read(path).ok().map(|bytes| {
                    if !force_hash {
                        *hash_budget = hash_budget.saturating_sub(bytes.len() as u64);
                    }
                    crate::checkpoint::sha256(&bytes)
                })
            } else {
                None
            };
            Self {
                exists: true,
                dev: 0,
                ino: 0,
                len,
                mtime_sec: 0,
                mtime_nsec: 0,
                sha256,
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct WatchSnapshot {
    entries: Vec<(PathBuf, FileFingerprint)>,
}

impl WatchSnapshot {
    fn capture(main_entry: &Path, deps: &[PathBuf]) -> Self {
        let mut all = BTreeSet::new();
        all.insert(main_entry.to_path_buf());
        for dep in deps {
            if all.len() >= MAX_WATCHED_FILES {
                break;
            }
            all.insert(dep.clone());
        }
        let mut budget = MAX_WATCH_HASH_BYTES;
        let entries = all
            .into_iter()
            .map(|path| {
                let is_main = path == main_entry;
                let fp = FileFingerprint::capture(&path, &mut budget, is_main);
                (path, fp)
            })
            .collect();
        Self { entries }
    }

    fn main_exists(&self, main_entry: &Path) -> bool {
        self.entries
            .iter()
            .find(|(p, _)| p == main_entry)
            .is_some_and(|(_, fp)| fp.exists)
    }
}

enum WatchWait {
    Changed(WatchSnapshot),
    Stopped,
}

#[cfg(unix)]
extern "C" fn handle_stop_signal(_sig: libc::c_int) {
    STOP_REQUESTED.store(true, Ordering::SeqCst);
}

#[cfg(unix)]
fn install_stop_signal_handlers() {
    STOP_REQUESTED.store(false, Ordering::SeqCst);
    let mut sa: libc::sigaction = unsafe { std::mem::zeroed() };
    sa.sa_sigaction =
        (handle_stop_signal as extern "C" fn(libc::c_int)) as *const () as libc::sighandler_t;
    sa.sa_flags = 0; // Omit SA_RESTART so poll(2) wakes immediately with EINTR.
    unsafe {
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(libc::SIGINT, &sa, std::ptr::null_mut());
        libc::sigaction(libc::SIGTERM, &sa, std::ptr::null_mut());
    }
}

#[cfg(not(unix))]
fn install_stop_signal_handlers() {
    STOP_REQUESTED.store(false, Ordering::SeqCst);
}

fn stop_requested() -> bool {
    STOP_REQUESTED.load(Ordering::SeqCst)
}

#[cfg(target_os = "linux")]
struct DirectoryWatcher {
    fd: libc::c_int,
    watched_dirs: BTreeSet<PathBuf>,
}

#[cfg(target_os = "linux")]
impl DirectoryWatcher {
    fn new() -> Self {
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        Self {
            fd,
            watched_dirs: BTreeSet::new(),
        }
    }

    fn sync_dirs(&mut self, main_entry: &Path, deps: &[PathBuf]) {
        if self.fd < 0 {
            return;
        }
        let mut dirs = BTreeSet::new();
        if let Some(parent) = main_entry.parent() {
            dirs.insert(parent.to_path_buf());
        }
        for dep in deps {
            if let Some(parent) = dep.parent() {
                dirs.insert(parent.to_path_buf());
            }
        }
        let mask = libc::IN_CLOSE_WRITE
            | libc::IN_MOVED_TO
            | libc::IN_CREATE
            | libc::IN_DELETE
            | libc::IN_MODIFY
            | libc::IN_ATTRIB;
        for dir in dirs {
            if self.watched_dirs.len() >= MAX_WATCHED_DIRS {
                break;
            }
            if self.watched_dirs.contains(&dir) {
                continue;
            }
            use std::os::unix::ffi::OsStrExt;
            let Ok(c_path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
                continue;
            };
            let wd = unsafe { libc::inotify_add_watch(self.fd, c_path.as_ptr(), mask) };
            if wd >= 0 {
                self.watched_dirs.insert(dir);
            }
        }
    }

    fn drain_events(&self) -> bool {
        if self.fd < 0 {
            return false;
        }
        let mut saw_any = false;
        let mut buf = [0u8; 4096];
        loop {
            let n = unsafe {
                libc::read(
                    self.fd,
                    buf.as_mut_ptr().cast::<libc::c_void>(),
                    buf.len(),
                )
            };
            if n > 0 {
                saw_any = true;
                continue;
            }
            break;
        }
        saw_any
    }

    fn wait_for_change(
        &mut self,
        main_entry: &Path,
        deps: &[PathBuf],
        baseline: &WatchSnapshot,
    ) -> WatchWait {
        self.sync_dirs(main_entry, deps);
        while !stop_requested() {
            let current = WatchSnapshot::capture(main_entry, deps);
            if current != *baseline {
                let settled = self.settle_snapshot(main_entry, deps, current);
                return if stop_requested() {
                    WatchWait::Stopped
                } else {
                    WatchWait::Changed(settled)
                };
            }

            if self.fd >= 0 {
                let mut pfd = libc::pollfd {
                    fd: self.fd,
                    events: libc::POLLIN,
                    revents: 0,
                };
                let ready = unsafe { libc::poll(&mut pfd, 1, WATCH_POLL_MS) };
                if stop_requested() {
                    return WatchWait::Stopped;
                }
                if ready > 0 && self.drain_events() {
                    std::thread::sleep(Duration::from_millis(WATCH_COALESCE_MS));
                    let _ = self.drain_events();
                }
            } else {
                std::thread::sleep(Duration::from_millis(WATCH_POLL_MS as u64));
            }
        }
        WatchWait::Stopped
    }

    fn settle_snapshot(
        &self,
        main_entry: &Path,
        deps: &[PathBuf],
        mut current: WatchSnapshot,
    ) -> WatchSnapshot {
        // Coalesce rapid multi-write / atomic-rename editor saves and allow a
        // brief grace period if main.tex is transiently unlinked mid-replace.
        let deadline = Instant::now() + Duration::from_millis(MISSING_MAIN_GRACE_MS);
        while !stop_requested() && Instant::now() < deadline {
            let _ = self.drain_events();
            if current.main_exists(main_entry) {
                std::thread::sleep(Duration::from_millis(WATCH_COALESCE_MS));
                let _ = self.drain_events();
                let next = WatchSnapshot::capture(main_entry, deps);
                if next == current {
                    return current;
                }
                current = next;
            } else {
                std::thread::sleep(Duration::from_millis(10));
                current = WatchSnapshot::capture(main_entry, deps);
            }
        }
        current
    }
}

#[cfg(target_os = "linux")]
impl Drop for DirectoryWatcher {
    fn drop(&mut self) {
        if self.fd >= 0 {
            unsafe {
                libc::close(self.fd);
            }
            self.fd = -1;
        }
    }
}

#[cfg(not(target_os = "linux"))]
struct DirectoryWatcher;

#[cfg(not(target_os = "linux"))]
impl DirectoryWatcher {
    fn new() -> Self {
        Self
    }

    fn wait_for_change(
        &mut self,
        main_entry: &Path,
        deps: &[PathBuf],
        baseline: &WatchSnapshot,
    ) -> WatchWait {
        while !stop_requested() {
            let current = WatchSnapshot::capture(main_entry, deps);
            if current != *baseline {
                std::thread::sleep(Duration::from_millis(WATCH_COALESCE_MS));
                return WatchWait::Changed(WatchSnapshot::capture(main_entry, deps));
            }
            std::thread::sleep(Duration::from_millis(WATCH_POLL_MS as u64));
        }
        WatchWait::Stopped
    }
}

/// Top-level CLI entry point invoked by `lrs-vm preview ...`.
pub(crate) fn run_preview_cli(args: &[String]) -> ExitCode {
    let options = match parse_preview_args(args) {
        Ok(ParsedCliAction::Help) => {
            println!("{PREVIEW_USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(ParsedCliAction::Run(options)) => options,
        Err(err) => {
            eprintln!("lrs-vm preview: {err}");
            return ExitCode::FAILURE;
        }
    };

    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(err) => {
            eprintln!("lrs-vm preview: cannot determine current directory: {err}");
            return ExitCode::FAILURE;
        }
    };
    let config = match PreviewConfig::resolve(options, &cwd) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("lrs-vm preview: {err}");
            return ExitCode::FAILURE;
        }
    };

    let watch = config.watch;
    let main_entry = config.main_entry_path.clone();
    let mut runner = match PreviewRunner::new(config) {
        Ok(runner) => runner,
        Err(err) => {
            eprintln!("lrs-vm preview: {err}");
            return ExitCode::FAILURE;
        }
    };

    if !watch {
        let result = runner.render_revision();
        let shutdown_res = runner.shutdown();
        match result {
            Ok(report) => {
                println!("{}", report.format_status_line());
                let _ = std::io::stdout().flush();
                if let Err(err) = shutdown_res {
                    eprintln!("lrs-vm preview: worker shutdown warning: {err}");
                }
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("lrs-vm preview: {err}");
                if let Err(shut_err) = shutdown_res {
                    eprintln!("lrs-vm preview: worker shutdown warning: {shut_err}");
                }
                return ExitCode::FAILURE;
            }
        }
    }

    install_stop_signal_handlers();
    let mut watcher = DirectoryWatcher::new();
    let mut exit_code = ExitCode::SUCCESS;

    let mut target_snapshot = WatchSnapshot::capture(&main_entry, runner.watched_deps());
    match runner.render_revision() {
        Ok(report) => {
            runner.prime_watch_pool_if_needed();
            // Re-capture after our own commit (and optional prime) so our own
            // durable .aux/.pdf/.log writes do not self-trigger a rebuild.
            target_snapshot = WatchSnapshot::capture(&main_entry, runner.watched_deps());
            println!("{}", report.format_status_line());
            let _ = std::io::stdout().flush();
        }
        Err(err) => {
            eprintln!("lrs-vm preview: error (prior output preserved): {err}");
            println!(
                "error rev={} reason={} preserved=true",
                runner.revision(),
                err.reason_code()
            );
            let _ = std::io::stdout().flush();
            if err.is_fatal_worker_error() || runner.worker_dead() {
                exit_code = ExitCode::FAILURE;
                let _ = runner.shutdown();
                return exit_code;
            }
        }
    }

    while !stop_requested() {
        let next_snapshot = match watcher.wait_for_change(
            &main_entry,
            runner.watched_deps(),
            &target_snapshot,
        ) {
            WatchWait::Changed(snap) => snap,
            WatchWait::Stopped => break,
        };

        if !next_snapshot.main_exists(&main_entry) {
            eprintln!(
                "lrs-vm preview: error (prior output preserved): source file missing: {}",
                main_entry.display()
            );
            println!(
                "error rev={} reason=source-missing preserved=true",
                runner.revision() + 1
            );
            let _ = std::io::stdout().flush();
            target_snapshot = next_snapshot;
            continue;
        }

        let pre_render_main = FileFingerprint::capture(&main_entry, &mut 0, true);
        match runner.render_revision() {
            Ok(report) => {
                let post_render_main = FileFingerprint::capture(&main_entry, &mut 0, true);
                if post_render_main == pre_render_main {
                    target_snapshot = WatchSnapshot::capture(&main_entry, runner.watched_deps());
                } else {
                    // Main source changed while we were rendering; keep the
                    // older snapshot so the next loop immediately picks up the
                    // newer revision without leaving a stale image.
                    target_snapshot = next_snapshot;
                }
                println!("{}", report.format_status_line());
                let _ = std::io::stdout().flush();
            }
            Err(err) => {
                let post_render_main = FileFingerprint::capture(&main_entry, &mut 0, true);
                if post_render_main != pre_render_main {
                    // Main source changed mid-render; keep watching against the
                    // pre-edit baseline so we immediately re-run for the newer
                    // revision without leaving a stale image.
                    target_snapshot = next_snapshot;
                } else {
                    eprintln!("lrs-vm preview: error (prior output preserved): {err}");
                    println!(
                        "error rev={} reason={} preserved=true",
                        runner.revision(),
                        err.reason_code()
                    );
                    let _ = std::io::stdout().flush();
                    target_snapshot = WatchSnapshot::capture(&main_entry, runner.watched_deps());
                }
                if err.is_fatal_worker_error() || runner.worker_dead() {
                    exit_code = ExitCode::FAILURE;
                    break;
                }
            }
        }
    }

    if let Err(err) = runner.shutdown() {
        eprintln!("lrs-vm preview: worker shutdown warning: {err}");
    }
    exit_code
}
