//! Lean opt-in persistent CLI preview command (`pdflatex-rs preview`).
//!
//! Reuses the crate-private [`Session`], edit admission, [`SnapshotRetention`]
//! checkpoint/refresh paths, [`CachedPreviewRasterBackend`], and explicit
//! [`WarmPopplerPreviewRasterizer`] or single-shot [`PopplerPreviewRasterizer`].
//! Keeps one warm session and one raster backend across edits of the same
//! document, gates final RGB PNG replacement on a successful current commit,
//! publishes atomically outside the document root, tracks pre-attempt input
//! fingerprints so mid-render/prime/tail saves are never swallowed, performs a
//! single guarded fresh rebuild on prefix/dependency/nonadmissible changes, and
//! preserves the prior published image on errors.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::num::NonZeroUsize;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Weak};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};

use crate::cmd::BATCH_MODE;
use crate::host::Host;
use crate::shellescape::{ShellEscapePolicy, ShellEscapeRequest};

use super::continuity::ContinuityPolicy;
use super::edit::EditedInput;
use super::io::CommitError;
use super::observation::{MetaProbeKind, Observation, ObservationPolicy, ReadPhase, TargetIdentity};
use super::preview::{
    CachedRetainedPreviewError, CachedRetainedPreviewOutcome, CachedRetainedPreviewTail,
    CleanTailFinish, PausedPagePreview, PreviewExportError, RetainedPreviewError,
    RetainedRefreshDisposition, RetainedRefreshPlan,
    preview_page_from_retention_cached_with_refresh,
};
use super::preview_raster::{
    PixelViewport, PopplerPreviewRasterizer, PreviewCompactPixels, PreviewRasterError,
    PreviewRasterLimits, PreviewRasterRegion, PreviewRasterRequest, PreviewRasterResult,
    validate_viewport_geometry,
};
use super::preview_raster_worker::{
    CachedPreviewRasterBackend, PreviewRasterBackend, WarmPopplerPreviewRasterizer,
};
use super::retention::{SelectionFailureKind, SnapshotRetention};
use super::snapshot::{RunToken, RunUntil, ShippedPageTarget, SnapshotBoundary};
use super::{
    AttemptPhase, ClockProfile, CommittedAttempt, CompileAttempt, CompileRequest, Session,
    SessionProfile, SourceInput, StdinPolicy, TerminalPolicy,
};

pub(crate) const DEFAULT_PREVIEW_DPI: u32 = 150;
pub(crate) const MAX_POOL_CAPACITY: usize = 5;
const MAX_WATCHED_FILES: usize = 256;
const MAX_WATCHED_DIRS: usize = 64;
const MAX_WATCH_HASH_BYTES: u64 = 16 * 1024 * 1024;
const WATCH_POLL_MS: i32 = 100;
const WATCH_COALESCE_MS: u64 = 15;
const INCOMPLETE_WRITE_COALESCE_MS: u64 = 50;
const MISSING_MAIN_GRACE_MS: u64 = 100;
const MAX_TOTAL_COALESCE_MS: u64 = 250;
const MAX_INOTIFY_DRAIN_READS: usize = 16;
const MAX_ERROR_SUMMARY_BYTES: usize = 400;

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(0);
static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

const PREVIEW_USAGE: &str = "\
Usage: pdflatex-rs preview [OPTIONS] --fmt <FILE.lfmt> <FILE.tex>

Options:
  --watch                 Keep one warm session/worker and re-render on edits
  --page-only             With --watch, publish warm edits at --page without running/committing later pages or updating .pdf/.aux
  --fmt <PATH>            Path to pdflatex-rs .lfmt format file (required)
  --page <N>              1-based physical page number to preview (default: 1)
  --dpi <N>               Rasterization DPI, 1..=600 (default: 150)
  --viewport <X,Y,W,H>    Crop rectangle in integer pixels at --dpi (default: full page)
  -o, --output <PATH>     PNG output path outside the document directory
  --worker <PATH>         Optional local warm Poppler worker executable
  --jobname <NAME>        Override TeX \\jobname (single ordinary path segment)
  --progname <NAME>       Override kpathsea progname (default: pdflatex)
  --no-shell-escape       Disable \\pdfshellescape (status 0)
  --shell-restricted      Keep restricted \\pdfshellescape (default, status 2)
  -h, --help              Show this help text";

/// Validate that a jobname is one ordinary path segment with no separators
/// (including backslash), `.` / `..`, NUL, or control characters before using
/// it to construct any path.
pub(crate) fn validate_job_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("--jobname requires a non-empty name".into());
    }
    if name == "." || name == ".." {
        return Err(format!(
            "invalid --jobname {name:?}: '.' and '..' are not allowed"
        ));
    }
    if name.chars().any(|ch| {
        ch == '\0'
            || ch == '/'
            || ch == '\\'
            || ch == std::path::MAIN_SEPARATOR
            || ch.is_control()
    }) {
        return Err(format!(
            "invalid --jobname {name:?}: must be a single path segment without separators or control characters"
        ));
    }
    let mut comps = Path::new(name).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(seg)), None) if seg == OsStr::new(name) => Ok(()),
        _ => Err(format!(
            "invalid --jobname {name:?}: must be a single ordinary path segment"
        )),
    }
}

/// Parsed raw CLI options before filesystem resolution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviewCliOptions {
    pub(crate) watch: bool,
    pub(crate) page_only: bool,
    pub(crate) format: String,
    pub(crate) page: ShippedPageTarget,
    pub(crate) dpi: u32,
    pub(crate) viewport: Option<PixelViewport>,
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
    let mut page_only = false;
    let mut format: Option<String> = None;
    let mut page: i32 = 1;
    let mut dpi: u32 = DEFAULT_PREVIEW_DPI;
    let mut viewport: Option<PixelViewport> = None;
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
        if arg == "--page-only" {
            page_only = true;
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
        if let Some(val) = take_opt_value(args, &mut i, &["--viewport"])? {
            viewport = Some(parse_viewport(&val)?);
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
            validate_job_name(&val)?;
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
            return Err(format!(
                "unknown preview option {arg:?} (try `pdflatex-rs preview --help`)"
            ));
        }
        positional.push(arg.clone());
        i += 1;
    }

    let shell_escape = ShellEscapePolicy::new(shell_escape_request).map_err(|e| e.to_string())?;
    let page = ShippedPageTarget::new(page)
        .map_err(|_| format!("--page must be >= 1, got {page}"))?;
    let limits = PreviewRasterLimits::default();
    let max_dpi = limits.max_dpi;
    if dpi == 0 || dpi > max_dpi {
        return Err(format!("--dpi must be within 1..={max_dpi}, got {dpi}"));
    }
    if let Some(vp) = viewport {
        validate_viewport_geometry(vp, limits.max_width, limits.max_height, limits.max_pixels)
            .map_err(|err| format!("invalid --viewport: {err}"))?;
    }
    let format = format.ok_or_else(|| {
        "missing required --fmt <FILE.lfmt> (try `pdflatex-rs preview --help`)".to_string()
    })?;
    if positional.is_empty() {
        return Err("missing input TeX file (try `pdflatex-rs preview --help`)".into());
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
    if page_only && !watch {
        return Err("--page-only requires --watch (try `pdflatex-rs preview --help`)".into());
    }

    Ok(ParsedCliAction::Run(PreviewCliOptions {
        watch,
        page_only,
        format,
        page,
        dpi,
        viewport,
        output,
        worker,
        job_name,
        progname,
        shell_escape,
        source,
    }))
}

fn parse_viewport(raw: &str) -> Result<PixelViewport, String> {
    let mut parts = raw.split(',');
    let parse_part = |part: Option<&str>| -> Result<u32, String> {
        let Some(s) = part else {
            return Err(format!(
                "invalid --viewport {raw:?}: expected X,Y,W,H integer pixels at --dpi"
            ));
        };
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!(
                "invalid --viewport {raw:?}: expected non-negative integer pixels X,Y,W,H"
            ));
        }
        s.parse::<u32>().map_err(|_| {
            format!("invalid --viewport {raw:?}: coordinate {s:?} overflows u32 pixel range")
        })
    };
    let x = parse_part(parts.next())?;
    let y = parse_part(parts.next())?;
    let width = parse_part(parts.next())?;
    let height = parse_part(parts.next())?;
    if parts.next().is_some() {
        return Err(format!(
            "invalid --viewport {raw:?}: expected exactly four comma-separated integers X,Y,W,H"
        ));
    }
    Ok(PixelViewport {
        x,
        y,
        width,
        height,
    })
}

fn take_opt_value(
    args: &[String],
    index: &mut usize,
    names: &[&str],
) -> Result<Option<String>, String> {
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
    pub(crate) viewport: Option<PixelViewport>,
    pub(crate) output_path: PathBuf,
    pub(crate) worker_path: Option<PathBuf>,
    pub(crate) pdftoppm_path: PathBuf,
    pub(crate) watch: bool,
    pub(crate) page_only: bool,
}

impl PreviewConfig {
    pub(crate) fn resolve(opts: PreviewCliOptions, cwd: &Path) -> Result<Self, String> {
        if opts.page_only && !opts.watch {
            return Err("--page-only requires --watch".into());
        }
        if let Some(vp) = opts.viewport {
            let limits = PreviewRasterLimits::default();
            validate_viewport_geometry(vp, limits.max_width, limits.max_height, limits.max_pixels)
                .map_err(|err| format!("invalid --viewport: {err}"))?;
        }
        let cwd_canon = std::fs::canonicalize(cwd)
            .map_err(|e| format!("cannot resolve working directory {}: {e}", cwd.display()))?;
        if !cwd_canon.is_dir() {
            return Err(format!(
                "working directory is not a directory: {}",
                cwd_canon.display()
            ));
        }

        let job_name = match opts.job_name {
            Some(explicit) => {
                validate_job_name(&explicit)?;
                explicit
            }
            None => {
                let derived = Path::new(&opts.source)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "texput".to_string());
                validate_job_name(&derived)?;
                derived
            }
        };

        let format_path = resolve_format_path(&opts.format, &cwd_canon)?;
        let main_entry_path = resolve_main_source_path(&opts.source, &cwd_canon)?;

        let output_path = match opts.output {
            Some(path) => {
                if path.is_absolute() {
                    path
                } else {
                    cwd_canon.join(path)
                }
            }
            None => std::env::temp_dir().join(format!(
                "pdflatex-rs-preview-{job_name}-p{}.png",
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
            viewport: opts.viewport,
            output_path,
            worker_path,
            pdftoppm_path: PathBuf::from(super::preview_raster::DEFAULT_PDFTOPPM_PATH),
            watch: opts.watch,
            page_only: opts.page_only,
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
        match self.viewport {
            Some(vp) => PreviewRasterRequest::viewport(self.dpi, vp),
            None => PreviewRasterRequest::full_page(self.dpi),
        }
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
        .ok_or_else(|| {
            format!(
                "--output path has no parent directory: {}",
                output_path.display()
            )
        })?;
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

/// Check whether a single RGBA8888 scanline contains only grayscale pixels
/// (`r == g && g == b`), fast-skipping 4-pixel solid-white runs.
#[inline]
fn rgba_row_is_grayscale(row: &[u8]) -> bool {
    let mut chunks = row.chunks_exact(16);
    for p in &mut chunks {
        let w0 = u64::from_ne_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
        let w1 = u64::from_ne_bytes([p[8], p[9], p[10], p[11], p[12], p[13], p[14], p[15]]);
        if (w0 & w1) == u64::MAX {
            continue;
        }
        if p[0] != p[1]
            || p[1] != p[2]
            || p[4] != p[5]
            || p[5] != p[6]
            || p[8] != p[9]
            || p[9] != p[10]
            || p[12] != p[13]
            || p[13] != p[14]
        {
            return false;
        }
    }
    for px in chunks.remainder().chunks_exact(4) {
        if px[0] != px[1] || px[1] != px[2] {
            return false;
        }
    }
    true
}

/// Single-pass lossless extraction of 8-bit Grayscale filter-0 scanlines when
/// every pixel in `rgba` satisfies `r == g && g == b`. Returns `None` on the
/// first non-gray pixel so colored pages fall back to 8-bit RGB encoding.
fn try_build_gray_scanlines(width: usize, height: usize, rgba: &[u8]) -> Option<Vec<u8>> {
    let row_rgba = width * 4;
    // Quick sampled probe so obviously colored pages skip allocating the gray buffer.
    let step = (height / 16).max(1);
    let mut probe_y = 0usize;
    while probe_y < height {
        if !rgba_row_is_grayscale(&rgba[probe_y * row_rgba..(probe_y + 1) * row_rgba]) {
            return None;
        }
        probe_y += step;
    }

    let stride = 1 + width;
    let mut out = Vec::with_capacity(stride * height);
    let n4 = width & !3;
    for row in rgba.chunks_exact(row_rgba) {
        out.push(0); // PNG filter type 0 (None)
        let mut x = 0usize;
        while x < n4 {
            let p = &row[x * 4..x * 4 + 16];
            let w0 = u64::from_ne_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
            let w1 = u64::from_ne_bytes([p[8], p[9], p[10], p[11], p[12], p[13], p[14], p[15]]);
            if (w0 & w1) == u64::MAX {
                out.extend_from_slice(&[255, 255, 255, 255]);
            } else {
                if p[0] != p[1]
                    || p[1] != p[2]
                    || p[4] != p[5]
                    || p[5] != p[6]
                    || p[8] != p[9]
                    || p[9] != p[10]
                    || p[12] != p[13]
                    || p[13] != p[14]
                {
                    return None;
                }
                out.extend_from_slice(&[p[0], p[4], p[8], p[12]]);
            }
            x += 4;
        }
        while x < width {
            let p = &row[x * 4..x * 4 + 4];
            if p[0] != p[1] || p[1] != p[2] {
                return None;
            }
            out.push(p[0]);
            x += 1;
        }
    }
    Some(out)
}

#[inline]
fn strip_rgba_row_to_rgb_scanline(row: &[u8], width: usize, dst_scanline: &mut [u8]) {
    dst_scanline[0] = 0; // PNG filter type 0 (None)
    let px_dst = &mut dst_scanline[1..];
    let n4 = width & !3;
    let mut x = 0usize;
    let mut o = 0usize;
    while x < n4 {
        let p = &row[x * 4..x * 4 + 16];
        let w0 = u64::from_ne_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
        let w1 = u64::from_ne_bytes([p[8], p[9], p[10], p[11], p[12], p[13], p[14], p[15]]);
        if (w0 & w1) == u64::MAX {
            px_dst[o..o + 12].fill(255);
        } else {
            px_dst[o] = p[0];
            px_dst[o + 1] = p[1];
            px_dst[o + 2] = p[2];
            px_dst[o + 3] = p[4];
            px_dst[o + 4] = p[5];
            px_dst[o + 5] = p[6];
            px_dst[o + 6] = p[8];
            px_dst[o + 7] = p[9];
            px_dst[o + 8] = p[10];
            px_dst[o + 9] = p[12];
            px_dst[o + 10] = p[13];
            px_dst[o + 11] = p[14];
        }
        x += 4;
        o += 12;
    }
    while x < width {
        let p = &row[x * 4..x * 4 + 4];
        px_dst[o] = p[0];
        px_dst[o + 1] = p[1];
        px_dst[o + 2] = p[2];
        x += 1;
        o += 3;
    }
}

#[cfg(not(target_arch = "wasm32"))]
const MAX_PNG_PARALLEL_WORKERS: usize = 4;
#[cfg(not(target_arch = "wasm32"))]
const PNG_PARALLEL_STRIPES: usize = 12;
#[cfg(not(target_arch = "wasm32"))]
const MIN_PNG_STRIPE_BYTES: usize = 160 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const MIN_PARALLEL_RGB_PNG_BYTES: usize = 1024 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const MIN_PARALLEL_GRAY_PNG_BYTES: usize = 4 * 1024 * 1024;
/// Cap on owned parallel PNG stripe and worker buffers (worker Deflate
/// states, output/batch buffers, and worst-case incompressible Vec capacities
/// across every stripe). Covers ordinary dense 150-DPI RGB24 pages (up to 16 MiB
/// worst case) while routing oversized frames (e.g. 4096x4096) directly to the
/// single-allocation serial encoder before allocating any parallel state.
#[cfg(not(target_arch = "wasm32"))]
const MAX_PARALLEL_PNG_WORST_CASE_BYTES: usize = 16 * 1024 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const MIN_PARALLEL_PNG_ROWS: usize = 64;
#[cfg(not(target_arch = "wasm32"))]
const MAX_PNG_BATCH_BYTES: usize = 128 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const MAX_PNG_BATCH_RETAIN_BYTES: usize = 256 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const PNG_DEFLATE_OUT_BUF_BYTES: usize = 65_536;
#[cfg(not(target_arch = "wasm32"))]
// zlib-rs 0.6.8 requests 380,032 bytes for level 1 with a 15-bit window
// on x86-64. Leave room for state layout and alignment across targets.
const PNG_DEFLATE_STATE_EST_BYTES: usize = 512 * 1024;

#[cfg(not(target_arch = "wasm32"))]
struct PngDeflateSlot {
    def: zlib_rs::Deflate,
    batch: Vec<u8>,
    out_buf: Vec<u8>,
}

#[cfg(not(target_arch = "wasm32"))]
impl PngDeflateSlot {
    fn new(zlib_header: bool) -> Self {
        Self {
            def: zlib_rs::Deflate::new(1, zlib_header, 15),
            batch: Vec::new(),
            out_buf: vec![0u8; PNG_DEFLATE_OUT_BUF_BYTES],
        }
    }

    fn trim_batch(&mut self) {
        if self.batch.capacity() > MAX_PNG_BATCH_RETAIN_BYTES {
            self.batch = Vec::new();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn deflate_preview_stream_feed(
    def: &mut zlib_rs::Deflate,
    input: &[u8],
    flush: zlib_rs::DeflateFlush,
    out_buf: &mut [u8],
    compressed: &mut Vec<u8>,
) -> Result<(), String> {
    let mut in_pos = 0usize;
    loop {
        let prev_in = def.total_in();
        let prev_out = def.total_out();
        let status = def
            .compress(&input[in_pos..], out_buf, flush)
            .map_err(|e| format!("PNG zlib compression failed: {e:?}"))?;
        let consumed = (def.total_in() - prev_in) as usize;
        let wrote = (def.total_out() - prev_out) as usize;
        in_pos += consumed;
        compressed.extend_from_slice(&out_buf[..wrote]);
        match flush {
            zlib_rs::DeflateFlush::Finish => {
                if status == zlib_rs::Status::StreamEnd {
                    return Ok(());
                }
                if consumed == 0 && wrote == 0 {
                    return Err("PNG zlib finish made no progress".to_string());
                }
            }
            _ => {
                if in_pos == input.len() && wrote < out_buf.len() {
                    return Ok(());
                }
                if consumed == 0 && wrote == 0 {
                    return Err("PNG zlib compression made no progress".to_string());
                }
            }
        }
    }
}

enum PngRowSource<'a> {
    Gray8 {
        width: usize,
        data: &'a [u8],
    },
    PrebuiltGrayScanlines {
        stride: usize,
        data: &'a [u8],
    },
    Rgb24 {
        row_rgb_len: usize,
        data: &'a [u8],
    },
    RgbaToRgb {
        width: usize,
        row_rgba_len: usize,
        row_rgb_len: usize,
        data: &'a [u8],
    },
}

impl<'a> PngRowSource<'a> {
    fn color_type(&self) -> u8 {
        match self {
            Self::Gray8 { .. } | Self::PrebuiltGrayScanlines { .. } => 0,
            Self::Rgb24 { .. } | Self::RgbaToRgb { .. } => 2,
        }
    }

    fn stride(&self) -> usize {
        match self {
            Self::Gray8 { width, .. } => 1 + width,
            Self::PrebuiltGrayScanlines { stride, .. } => *stride,
            Self::Rgb24 { row_rgb_len, .. } | Self::RgbaToRgb { row_rgb_len, .. } => {
                1 + row_rgb_len
            }
        }
    }

    #[inline]
    fn write_row(&self, y: usize, dst: &mut [u8]) {
        match self {
            Self::Gray8 { width, data } => {
                let start = y * width;
                dst[0] = 0; // PNG filter type 0 (None)
                dst[1..].copy_from_slice(&data[start..start + width]);
            }
            Self::PrebuiltGrayScanlines { stride, data } => {
                let start = y * stride;
                dst.copy_from_slice(&data[start..start + stride]);
            }
            Self::Rgb24 { row_rgb_len, data } => {
                let start = y * row_rgb_len;
                dst[0] = 0; // PNG filter type 0 (None)
                dst[1..].copy_from_slice(&data[start..start + row_rgb_len]);
            }
            Self::RgbaToRgb {
                width,
                row_rgba_len,
                data,
                ..
            } => {
                let start = y * row_rgba_len;
                strip_rgba_row_to_rgb_scanline(&data[start..start + row_rgba_len], *width, dst);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn compress_png_row_range(
    source: &PngRowSource<'_>,
    y0: usize,
    y1: usize,
    slot: &mut PngDeflateSlot,
    end_flush: zlib_rs::DeflateFlush,
    compute_adler: bool,
    out: &mut Vec<u8>,
) -> Result<(u32, u64), String> {
    let stride = source.stride();
    slot.def.reset();
    let mut adler = 1u32;
    let mut raw_bytes = 0u64;

    if let PngRowSource::PrebuiltGrayScanlines { data, .. } = source {
        let slice = &data[y0 * stride..y1 * stride];
        if compute_adler {
            adler = zlib_rs::adler32::adler32(adler, slice);
            raw_bytes = slice.len() as u64;
        }
        deflate_preview_stream_feed(&mut slot.def, slice, end_flush, &mut slot.out_buf, out)?;
        return Ok((adler, raw_bytes));
    }

    let rows = y1 - y0;
    let batch_rows = (MAX_PNG_BATCH_BYTES / stride.max(1)).clamp(1, 16).min(rows);
    let need = stride * batch_rows;
    if slot.batch.len() < need {
        slot.batch.resize(need, 0);
    }

    let mut y = y0;
    while y < y1 {
        let count = (y1 - y).min(batch_rows);
        for i in 0..count {
            let dst = &mut slot.batch[i * stride..(i + 1) * stride];
            source.write_row(y + i, dst);
        }
        let chunk = &slot.batch[..count * stride];
        if compute_adler {
            adler = zlib_rs::adler32::adler32(adler, chunk);
            raw_bytes += chunk.len() as u64;
        }
        deflate_preview_stream_feed(
            &mut slot.def,
            chunk,
            zlib_rs::DeflateFlush::NoFlush,
            &mut slot.out_buf,
            out,
        )?;
        y += count;
    }
    deflate_preview_stream_feed(&mut slot.def, &[], end_flush, &mut slot.out_buf, out)?;
    slot.trim_batch();
    Ok((adler, raw_bytes))
}

#[cfg(not(target_arch = "wasm32"))]
fn default_png_parallel_workers() -> usize {
    std::thread::available_parallelism()
        .map(NonZeroUsize::get)
        .unwrap_or(1)
        .min(MAX_PNG_PARALLEL_WORKERS)
}

#[cfg(not(target_arch = "wasm32"))]
fn stripe_initial_capacity(stripe_raw_bytes: usize) -> usize {
    // Power-of-two capacity >= PNG_DEFLATE_OUT_BUF_BYTES ensures every
    // <=64 KiB append doubles cleanly to exact powers of two with a tight,
    // provable worst-case capacity bound.
    (stripe_raw_bytes / 10)
        .clamp(PNG_DEFLATE_OUT_BUF_BYTES, 256 * 1024)
        .next_power_of_two()
}

/// Conservative upper bound on the compressed byte length of one RFC 1951
/// level-1 (`deflate_quick`, static Huffman) stripe with `SyncFlush`/`Finish`
/// framing. Static Huffman encodes any byte in at most 9 bits (1.125x); using
/// 1.25x + 128 bytes conservatively covers incompressible inputs and framing.
#[cfg(not(target_arch = "wasm32"))]
fn worst_case_stripe_deflate_bytes(stripe_raw_bytes: usize) -> usize {
    stripe_raw_bytes
        .saturating_add(stripe_raw_bytes / 4)
        .saturating_add(128)
}

/// Provable conservative upper bound on one stripe output `Vec<u8>` capacity,
/// including exponential doubling from [`stripe_initial_capacity`] up to
/// [`worst_case_stripe_deflate_bytes`].
#[cfg(not(target_arch = "wasm32"))]
fn worst_case_stripe_vec_capacity(stripe_raw_bytes: usize) -> usize {
    let init_cap = stripe_initial_capacity(stripe_raw_bytes);
    let worst_len = worst_case_stripe_deflate_bytes(stripe_raw_bytes);
    worst_len
        .max(init_cap)
        .checked_next_power_of_two()
        .unwrap_or(usize::MAX)
}

/// Conservative upper bound on owned stripe and worker buffer capacities for
/// a frame: every worker slot (`Deflate` state + `out_buf` + `batch` capacity)
/// plus worst-case incompressible `Vec` capacities across every stripe.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn parallel_png_worst_case_bytes(
    stride: usize,
    height: usize,
    stripes: usize,
    active_workers: usize,
) -> usize {
    // A reused batch can retain twice the current request after Vec growth.
    // Keep each parallel request within the normal batch size so even a
    // growing slot fits the full retained capacity charged below.
    if stride > MAX_PNG_BATCH_BYTES {
        return usize::MAX;
    }
    let per_worker = PNG_DEFLATE_STATE_EST_BYTES
        .saturating_add(PNG_DEFLATE_OUT_BUF_BYTES)
        .saturating_add(MAX_PNG_BATCH_RETAIN_BYTES);
    let mut total = active_workers.saturating_mul(per_worker);
    for sid in 0..stripes {
        let y0 = sid * height / stripes;
        let y1 = (sid + 1) * height / stripes;
        let stripe_raw = (y1 - y0).saturating_mul(stride);
        total = total.saturating_add(worst_case_stripe_vec_capacity(stripe_raw));
    }
    total
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn plan_parallel_png_encode(
    color_type: u8,
    stride: usize,
    height: usize,
    max_workers: usize,
) -> Option<(usize, usize)> {
    let raw_scanline_bytes = stride.checked_mul(height)?;
    let min_parallel_bytes = if color_type == 0 {
        MIN_PARALLEL_GRAY_PNG_BYTES
    } else {
        MIN_PARALLEL_RGB_PNG_BYTES
    };
    let worker_budget = max_workers.min(MAX_PNG_PARALLEL_WORKERS);
    if worker_budget < 2
        || height < MIN_PARALLEL_PNG_ROWS
        || raw_scanline_bytes < min_parallel_bytes
    {
        return None;
    }
    let stripes = (raw_scanline_bytes / MIN_PNG_STRIPE_BYTES)
        .min(PNG_PARALLEL_STRIPES)
        .min(height);
    if stripes < 2 {
        return None;
    }
    let active_workers = worker_budget.min(stripes);
    if parallel_png_worst_case_bytes(stride, height, stripes, active_workers)
        > MAX_PARALLEL_PNG_WORST_CASE_BYTES
    {
        return None;
    }
    Some((stripes, active_workers))
}

#[cfg(not(target_arch = "wasm32"))]
fn encode_zlib_into_png(
    source: &PngRowSource<'_>,
    height: usize,
    deflate: &mut PngDeflateCache,
    max_workers: usize,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    let Some((stripes, active_workers)) =
        plan_parallel_png_encode(source.color_type(), source.stride(), height, max_workers)
    else {
        if !deflate.parallel.is_empty() {
            deflate.parallel.clear();
            deflate.parallel.shrink_to_fit();
        }
        let slot = deflate
            .single
            .get_or_insert_with(|| PngDeflateSlot::new(true));
        let res = compress_png_row_range(
            source,
            0,
            height,
            slot,
            zlib_rs::DeflateFlush::Finish,
            false,
            out,
        );
        if res.is_err() {
            deflate.single = None;
        }
        return res.map(|_| ());
    };

    deflate.single = None;
    if deflate.parallel.len() > active_workers {
        deflate.parallel.truncate(active_workers);
        deflate.parallel.shrink_to_fit();
    }
    while deflate.parallel.len() < active_workers {
        deflate.parallel.push(PngDeflateSlot::new(false));
    }

    let next_idx = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let stripe_outputs: Vec<Mutex<Option<Result<(Vec<u8>, u32, u64), String>>>> =
        (0..stripes).map(|_| Mutex::new(None)).collect();

    let run_worker = |slot: &mut PngDeflateSlot| {
        loop {
            if failed.load(Ordering::Acquire) {
                break;
            }
            let sid = next_idx.fetch_add(1, Ordering::Relaxed);
            if sid >= stripes {
                break;
            }
            let y0 = sid * height / stripes;
            let y1 = (sid + 1) * height / stripes;
            let end_flush = if sid + 1 == stripes {
                zlib_rs::DeflateFlush::Finish
            } else {
                zlib_rs::DeflateFlush::SyncFlush
            };
            let approx_cap = stripe_initial_capacity((y1 - y0) * source.stride());
            let mut stripe_buf = Vec::with_capacity(approx_cap);
            let res = compress_png_row_range(
                source,
                y0,
                y1,
                slot,
                end_flush,
                true,
                &mut stripe_buf,
            )
            .map(|(adler, raw_len)| (stripe_buf, adler, raw_len));
            if res.is_err() {
                failed.store(true, Ordering::Release);
            }
            if let Ok(mut guard) = stripe_outputs[sid].lock() {
                *guard = Some(res);
            }
        }
    };

    let (first_slot, helper_slots) = deflate.parallel[..active_workers]
        .split_first_mut()
        .expect("active_workers >= 2");
    std::thread::scope(|scope| {
        for slot in helper_slots.iter_mut() {
            // If OS thread spawning fails (e.g. RLIMIT_NPROC), fall back cleanly:
            // the calling thread and any spawned helpers drain every remaining stripe.
            if std::thread::Builder::new()
                .name("lrs-png".to_string())
                .spawn_scoped(scope, || run_worker(slot))
                .is_err()
            {
                break;
            }
        }
        run_worker(first_slot);
    });

    let mut assembled = Vec::with_capacity(stripes);
    let mut total_payload = 0usize;
    for slot_mutex in stripe_outputs {
        let result = match slot_mutex.into_inner() {
            Ok(Some(res)) => res,
            Ok(None) => Err("PNG parallel stripe missing output".to_string()),
            Err(_) => Err("PNG parallel stripe lock poisoned".to_string()),
        };
        match result {
            Ok((bytes, adler, raw_len)) => {
                total_payload += bytes.len();
                assembled.push((bytes, adler, raw_len));
            }
            Err(err) => {
                deflate.parallel.clear();
                deflate.parallel.shrink_to_fit();
                return Err(err);
            }
        }
    }

    // Standard RFC 1950 zlib header for level=1, 32 KiB window (0x7801 % 31 == 0).
    out.reserve_exact(2 + total_payload + 4 + 16);
    out.extend_from_slice(&[0x78, 0x01]);
    let mut combined_adler = 1u32;
    for (bytes, adler, raw_len) in assembled {
        out.extend_from_slice(&bytes);
        combined_adler = zlib_rs::adler32::adler32_combine(combined_adler, adler, raw_len);
    }
    out.extend_from_slice(&combined_adler.to_be_bytes());
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn encode_zlib_into_png(
    source: &PngRowSource<'_>,
    height: usize,
    _deflate: &mut PngDeflateCache,
    _max_workers: usize,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    let stride = source.stride();
    let mut encoder = flate2::write::ZlibEncoder::new(out, flate2::Compression::fast());
    if let PngRowSource::PrebuiltGrayScanlines { data, .. } = source {
        encoder
            .write_all(data)
            .map_err(|e| format!("PNG zlib compression failed: {e}"))?;
    } else {
        let mut scanline = vec![0u8; stride];
        for y in 0..height {
            source.write_row(y, &mut scanline);
            encoder
                .write_all(&scanline)
                .map_err(|e| format!("PNG zlib compression failed: {e}"))?;
        }
    }
    encoder
        .finish()
        .map_err(|e| format!("PNG zlib finalization failed: {e}"))?;
    Ok(())
}

#[inline]
fn rgb24_row_is_grayscale(row: &[u8]) -> bool {
    let mut chunks = row.chunks_exact(24);
    for p in &mut chunks {
        let w0 = u64::from_ne_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
        let w1 = u64::from_ne_bytes([p[8], p[9], p[10], p[11], p[12], p[13], p[14], p[15]]);
        let w2 = u64::from_ne_bytes([p[16], p[17], p[18], p[19], p[20], p[21], p[22], p[23]]);
        if (w0 & w1 & w2) == u64::MAX {
            continue;
        }
        if p[0] != p[1]
            || p[1] != p[2]
            || p[3] != p[4]
            || p[4] != p[5]
            || p[6] != p[7]
            || p[7] != p[8]
            || p[9] != p[10]
            || p[10] != p[11]
            || p[12] != p[13]
            || p[13] != p[14]
            || p[15] != p[16]
            || p[16] != p[17]
            || p[18] != p[19]
            || p[19] != p[20]
            || p[21] != p[22]
            || p[22] != p[23]
        {
            return false;
        }
    }
    for px in chunks.remainder().chunks_exact(3) {
        if px[0] != px[1] || px[1] != px[2] {
            return false;
        }
    }
    true
}

fn try_build_gray_scanlines_from_rgb24(width: usize, height: usize, rgb: &[u8]) -> Option<Vec<u8>> {
    let row_rgb = width * 3;
    let step = (height / 16).max(1);
    let mut probe_y = 0usize;
    while probe_y < height {
        if !rgb24_row_is_grayscale(&rgb[probe_y * row_rgb..(probe_y + 1) * row_rgb]) {
            return None;
        }
        probe_y += step;
    }

    let stride = 1 + width;
    let mut out = Vec::with_capacity(stride * height);
    let n8 = width & !7;
    for row in rgb.chunks_exact(row_rgb) {
        out.push(0); // PNG filter type 0 (None)
        let mut x = 0usize;
        while x < n8 {
            let p = &row[x * 3..x * 3 + 24];
            let w0 = u64::from_ne_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
            let w1 = u64::from_ne_bytes([p[8], p[9], p[10], p[11], p[12], p[13], p[14], p[15]]);
            let w2 = u64::from_ne_bytes([p[16], p[17], p[18], p[19], p[20], p[21], p[22], p[23]]);
            if (w0 & w1 & w2) == u64::MAX {
                out.extend_from_slice(&[255; 8]);
            } else {
                if p[0] != p[1]
                    || p[1] != p[2]
                    || p[3] != p[4]
                    || p[4] != p[5]
                    || p[6] != p[7]
                    || p[7] != p[8]
                    || p[9] != p[10]
                    || p[10] != p[11]
                    || p[12] != p[13]
                    || p[13] != p[14]
                    || p[15] != p[16]
                    || p[16] != p[17]
                    || p[18] != p[19]
                    || p[19] != p[20]
                    || p[21] != p[22]
                    || p[22] != p[23]
                {
                    return None;
                }
                out.extend_from_slice(&[p[0], p[3], p[6], p[9], p[12], p[15], p[18], p[21]]);
            }
            x += 8;
        }
        while x < width {
            let p = &row[x * 3..x * 3 + 3];
            if p[0] != p[1] || p[1] != p[2] {
                return None;
            }
            out.push(p[0]);
            x += 1;
        }
    }
    Some(out)
}

fn encode_png_from_source(
    width: u32,
    height: u32,
    source: &PngRowSource<'_>,
    deflate: &mut PngDeflateCache,
    max_workers: usize,
) -> Result<Vec<u8>, String> {
    let raw_bytes = source.stride().saturating_mul(height as usize);
    let est_idat = (raw_bytes / 10).clamp(4096, 512 * 1024);
    let mut out = Vec::with_capacity(8 + 25 + 12 + est_idat + 12);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = source.color_type(); // 0 = Grayscale (exact (g,g,g) RGB), 2 = Truecolor RGB
    ihdr[10] = 0; // compression: deflate
    ihdr[11] = 0; // filter: adaptive
    ihdr[12] = 0; // interlace: none
    write_png_chunk(&mut out, b"IHDR", &ihdr)?;

    let idat_len_pos = out.len();
    out.extend_from_slice(&0u32.to_be_bytes());
    let idat_kind_pos = out.len();
    out.extend_from_slice(b"IDAT");
    let idat_data_pos = out.len();

    encode_zlib_into_png(source, height as usize, deflate, max_workers, &mut out)?;

    let idat_len = u32::try_from(out.len() - idat_data_pos).map_err(|_| {
        format!(
            "PNG chunk exceeds u32 length ({} bytes)",
            out.len() - idat_data_pos
        )
    })?;
    out[idat_len_pos..idat_len_pos + 4].copy_from_slice(&idat_len.to_be_bytes());
    let crc = png_crc32(&out[idat_kind_pos..]);
    out.extend_from_slice(&crc.to_be_bytes());
    write_png_chunk(&mut out, b"IEND", &[])?;
    Ok(out)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) struct PngDeflateCache {
    single: Option<PngDeflateSlot>,
    parallel: Vec<PngDeflateSlot>,
}

#[cfg(target_arch = "wasm32")]
pub(super) struct PngDeflateCache;

impl PngDeflateCache {
    pub(super) fn new() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self {
                single: None,
                parallel: Vec::new(),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self
        }
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) fn parallel_slot_count(&self) -> usize {
        self.parallel.len()
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) fn max_retained_batch_capacity(&self) -> usize {
        self.single
            .iter()
            .chain(self.parallel.iter())
            .map(|slot| slot.batch.capacity())
            .max()
            .unwrap_or(0)
    }
}

pub(super) fn encode_preview_raster_as_png(
    raster: &PreviewRasterResult,
    deflate: &mut PngDeflateCache,
) -> Result<Vec<u8>, String> {
    #[cfg(not(target_arch = "wasm32"))]
    let max_workers = default_png_parallel_workers();
    #[cfg(target_arch = "wasm32")]
    let max_workers = 1usize;
    encode_preview_raster_as_png_with_workers(raster, deflate, max_workers)
}

pub(super) fn encode_preview_raster_as_png_with_workers(
    raster: &PreviewRasterResult,
    deflate: &mut PngDeflateCache,
    max_workers: usize,
) -> Result<Vec<u8>, String> {
    let width = raster.width;
    let height = raster.height;
    if width == 0 || height == 0 {
        return Err(format!("cannot encode empty PNG ({width}x{height})"));
    }
    let pixel_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "PNG pixel count overflow".to_string())?;

    match &raster.compact {
        Some(PreviewCompactPixels::Gray8(gray)) => {
            if gray.len() != pixel_count {
                return Err(format!(
                    "PNG Gray8 byte length mismatch: got {}, expected {pixel_count}",
                    gray.len()
                ));
            }
            let source = PngRowSource::Gray8 {
                width: width as usize,
                data: gray,
            };
            encode_png_from_source(width, height, &source, deflate, max_workers)
        }
        Some(PreviewCompactPixels::Rgb24 {
            bytes: rgb,
            known_non_gray,
        }) => {
            let expected_rgb = pixel_count
                .checked_mul(3)
                .ok_or_else(|| "PNG RGB24 byte length overflow".to_string())?;
            if rgb.len() != expected_rgb {
                return Err(format!(
                    "PNG RGB24 byte length mismatch: got {}, expected {expected_rgb}",
                    rgb.len()
                ));
            }
            if !*known_non_gray {
                if let Some(gray_scanlines) =
                    try_build_gray_scanlines_from_rgb24(width as usize, height as usize, rgb)
                {
                    let source = PngRowSource::PrebuiltGrayScanlines {
                        stride: 1 + width as usize,
                        data: &gray_scanlines,
                    };
                    return encode_png_from_source(width, height, &source, deflate, max_workers);
                }
            }
            let source = PngRowSource::Rgb24 {
                row_rgb_len: (width as usize) * 3,
                data: rgb,
            };
            encode_png_from_source(width, height, &source, deflate, max_workers)
        }
        None => {
            encode_rgba_as_rgb_png_with_cache(width, height, &raster.rgba, deflate, max_workers)
        }
    }
}

fn encode_rgba_as_rgb_png_with_cache(
    width: u32,
    height: u32,
    rgba: &[u8],
    deflate: &mut PngDeflateCache,
    max_workers: usize,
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
    let row_rgba_len = (width as usize) * 4;

    if let Some(gray_scanlines) = try_build_gray_scanlines(width as usize, height as usize, rgba) {
        let source = PngRowSource::PrebuiltGrayScanlines {
            stride: 1 + width as usize,
            data: &gray_scanlines,
        };
        encode_png_from_source(width, height, &source, deflate, max_workers)
    } else {
        let source = PngRowSource::RgbaToRgb {
            width: width as usize,
            row_rgba_len,
            row_rgb_len,
            data: rgba,
        };
        encode_png_from_source(width, height, &source, deflate, max_workers)
    }
}

/// Encode opaque RGBA8888 pixels as a standard lossless 8-bit PNG (color type
/// 0 Grayscale when every pixel satisfies `r == g == b`, otherwise color type
/// 2 Truecolor RGB). Both decode to exact RGB pixels in every standard PNG
/// decoder.
pub(crate) fn encode_rgba_as_rgb_png(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<Vec<u8>, String> {
    let mut cache = PngDeflateCache::new();
    #[cfg(not(target_arch = "wasm32"))]
    let max_workers = default_png_parallel_workers();
    #[cfg(target_arch = "wasm32")]
    let max_workers = 1usize;
    encode_rgba_as_rgb_png_with_cache(width, height, rgba, &mut cache, max_workers)
}

fn png_crc32(bytes: &[u8]) -> u32 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        zlib_rs::crc32::crc32(0, bytes)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let mut crc = flate2::Crc::new();
        crc.update(bytes);
        crc.sum()
    }
}

fn write_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) -> Result<(), String> {
    let len = u32::try_from(data.len())
        .map_err(|_| format!("PNG chunk exceeds u32 length ({} bytes)", data.len()))?;
    out.extend_from_slice(&len.to_be_bytes());
    let kind_pos = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let sum = png_crc32(&out[kind_pos..]);
    out.extend_from_slice(&sum.to_be_bytes());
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

pub(super) enum PublishFrameError {
    Output(String),
    CheckRejected,
}

/// Atomically publish `bytes` to `output_path` via a unique same-directory
/// sibling temp file + `rename(2)`, leaving prior output untouched on any error.
pub(crate) fn write_file_atomic(output_path: &Path, bytes: &[u8]) -> Result<(), String> {
    match write_file_atomic_with_check(output_path, bytes, || Ok(())) {
        Ok(()) => Ok(()),
        Err(PublishFrameError::Output(err)) => Err(err),
        Err(PublishFrameError::CheckRejected) => unreachable!("no-op check never rejects"),
    }
}

/// Atomically publish `bytes` to `output_path`, invoking `before_rename`
/// immediately before `rename(2)` after the staging file has been written.
/// If `before_rename` returns `Err(())`, the staging file is removed by
/// [`TempPathGuard`] and `output_path` is left untouched.
fn write_file_atomic_with_check<F>(
    output_path: &Path,
    bytes: &[u8],
    mut before_rename: F,
) -> Result<(), PublishFrameError>
where
    F: FnMut() -> Result<(), ()>,
{
    let parent = output_path.parent().ok_or_else(|| {
        PublishFrameError::Output(format!(
            "output path has no parent directory: {}",
            output_path.display()
        ))
    })?;

    match std::fs::symlink_metadata(output_path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(PublishFrameError::Output(format!(
                    "refusing to overwrite non-regular output target: {}",
                    output_path.display()
                )));
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(PublishFrameError::Output(format!(
                "cannot inspect output target {}: {err}",
                output_path.display()
            )));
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
                return Err(PublishFrameError::Output(format!(
                    "cannot create staging file in {}: {err}",
                    parent.display()
                )));
            }
        }
    }
    let (tmp_path, mut file) = created.ok_or_else(|| {
        PublishFrameError::Output(format!(
            "exhausted unique staging names in {}",
            parent.display()
        ))
    })?;
    let mut guard = TempPathGuard::new(tmp_path.clone());

    file.write_all(bytes)
        .and_then(|()| file.flush())
        .map_err(|err| {
            PublishFrameError::Output(format!("failed writing preview staging file: {err}"))
        })?;
    drop(file);

    // Final freshness verification immediately before rename(2) so concurrent
    // edits arriving during PNG encoding or staging never publish stale pixels.
    before_rename().map_err(|()| PublishFrameError::CheckRejected)?;

    // Re-check target right before rename so a concurrent swap to symlink/dir is refused.
    if let Ok(meta) = std::fs::symlink_metadata(output_path) {
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(PublishFrameError::Output(format!(
                "refusing to overwrite non-regular output target: {}",
                output_path.display()
            )));
        }
    }

    std::fs::rename(&tmp_path, output_path).map_err(|err| {
        PublishFrameError::Output(format!(
            "failed publishing preview atomically to {}: {err}",
            output_path.display()
        ))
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

fn is_late_unreceipted_edit_poison(first: &str) -> bool {
    first.starts_with("AdmittedChildAliasedByOutput:")
        || first.starts_with("AdmittedParentDirObservedLate:")
        || first.starts_with("UnreceiptedExternalLookup:")
        || first.starts_with("UnreceiptedExternalAbsence:")
        || first.starts_with("UnreceiptedExternalScalarProbe:")
        || first.starts_with("UnsupportedLocalSymlinkScalarProbe:")
        || first.starts_with("UnsupportedLocalSymlinkRead:")
        || first.starts_with("UnsupportedLocalSymlinkStat:")
        || first.starts_with("UnreceiptedExternalStat:")
        || first.starts_with("UnreceiptedExternalRead:")
        || first.starts_with("LateResourceUnread:")
        || first.starts_with("LateResourceOverflow:")
        || first.starts_with("LateScalarProbeOverflow:")
        || first.starts_with("LateLookupOverflow:")
}

/// True when a warm attempt's `EditGuard` rejected publication because the
/// warm session's captured local/external baseline diverged from current disk
/// mid-render. Dropping `self.warm` and forcing one bounded fresh retry ensures
/// neither newly discovered scalar-probed dependencies nor mtime/in-place
/// local mutations can leave watch stuck on stale output.
fn is_warm_stale_world_poison(first: &str) -> bool {
    first.starts_with("LocalBaselineChanged:")
        || first.starts_with("ExternalScalarMetadataUnavailable:")
        || first.starts_with("ExternalInputChanged:")
        || first.starts_with("ExternalMetadataChanged:")
        || first.starts_with("ExternalSourceChanged:")
        || first.starts_with("ExternalReadMissing:")
        || first.starts_with("ExternalSourceMissing:")
        || first.starts_with("ExternalScalarDateChanged:")
        || first.starts_with("ExternalScalarSizeChanged:")
        || first.starts_with("ExternalScalarProvenanceChanged:")
        || first.starts_with("ExternalScalarMetadataRecovered:")
        || first.starts_with("LateResourceChanged:")
        || first.starts_with("LateResourceMissing:")
        || first.starts_with("LookupBecameAbsent:")
        || first.starts_with("AbsenceBecamePresent:")
        || first.starts_with("LookupPathChanged:")
        || first.starts_with("LateLookupIdentityChanged:")
        || first.starts_with("TargetIdentityChanged:")
        || first.starts_with("ExternalIdentityMissing:")
        || first.starts_with("ResolverConfigMissing:")
        || first.starts_with("ResolverConfigChanged:")
        || first.starts_with("ResolverDatabaseMissing:")
        || first.starts_with("ResolverDatabaseChanged:")
        || first.starts_with("ResolverDatabaseAppeared:")
}

/// Event-time local stat metadata recorded by an attempt's `ObservationLedger`
/// (`Observation::Stat` or `Observation::MetaProbe`) so newly discovered
/// dependencies are baselined against what TeX saw without post-failure disk
/// absorption or unbounded hashing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ObservedStat {
    pub(crate) len: Option<u64>,
    // Outer None means no date probe. Some(None) is the observed
    // fallback for a timestamp before the Unix epoch (Host::file_metadata).
    pub(crate) mtime_sec: Option<Option<i64>>,
    pub(crate) inode: Option<(u64, u64)>,
}

impl ObservedStat {
    fn matches(self, actual: DiskStat) -> bool {
        if let Some(len) = self.len {
            if actual.len != len {
                return false;
            }
        }
        if let Some(mtime) = self.mtime_sec {
            if (actual.mtime_sec >= 0).then_some(actual.mtime_sec) != mtime {
                return false;
            }
        }
        if let Some((dev, ino)) = self.inode {
            if actual.dev != dev || actual.ino != ino {
                return false;
            }
        }
        true
    }

    /// Merge another event-time observation of the same path within one
    /// attempt. Returns `false` if any non-`None` field conflicts (proving the
    /// file changed mid-attempt).
    fn merge(&mut self, incoming: ObservedStat) -> bool {
        if let (Some(a), Some(b)) = (self.len, incoming.len) {
            if a != b {
                return false;
            }
        } else if self.len.is_none() {
            self.len = incoming.len;
        }
        if let (Some(a), Some(b)) = (self.mtime_sec, incoming.mtime_sec) {
            if a != b {
                return false;
            }
        } else if self.mtime_sec.is_none() {
            self.mtime_sec = incoming.mtime_sec;
        }
        if let (Some(a), Some(b)) = (self.inode, incoming.inode) {
            if a != b {
                return false;
            }
        } else if self.inode.is_none() {
            self.inode = incoming.inode;
        }
        true
    }
}

/// Event-time local input fact captured from an attempt's `ObservationLedger`
/// so newly discovered dependencies can be baselined against what TeX actually
/// read (never silently adopting a concurrent mid-render save).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ObservedInputFact {
    /// Conflicting event-time observations of the same path within one attempt.
    Changed,
    Bytes {
        sha256: [u8; 32],
        stat: Option<ObservedStat>,
    },
    Stat(ObservedStat),
    Absent,
    NoReadableShadow,
    StatOnly,
}

impl ObservedInputFact {
    fn merge(&mut self, incoming: ObservedInputFact) {
        match (self, incoming) {
            // A shadow slot is weaker evidence than an actual observation.
            (_, ObservedInputFact::NoReadableShadow) => {}
            (slot @ ObservedInputFact::NoReadableShadow, fact) => *slot = fact,
            (ObservedInputFact::Changed, _) => {}
            (slot, ObservedInputFact::Changed) => {
                *slot = ObservedInputFact::Changed;
            }
            (
                slot @ ObservedInputFact::Bytes { .. },
                ObservedInputFact::Bytes {
                    sha256: inc_sha,
                    stat: inc_stat,
                },
            ) => {
                let conflict = match slot {
                    ObservedInputFact::Bytes { sha256, stat } => {
                        if *sha256 != inc_sha {
                            true
                        } else if let Some(inc) = inc_stat {
                            match stat {
                                Some(cur) => !cur.merge(inc),
                                None => {
                                    *stat = Some(inc);
                                    false
                                }
                            }
                        } else {
                            false
                        }
                    }
                    _ => unreachable!(),
                };
                if conflict {
                    *slot = ObservedInputFact::Changed;
                }
            }
            (slot @ ObservedInputFact::Bytes { .. }, ObservedInputFact::Stat(inc_stat)) => {
                let conflict = match slot {
                    ObservedInputFact::Bytes { stat, .. } => match stat {
                        Some(cur) => !cur.merge(inc_stat),
                        None => {
                            *stat = Some(inc_stat);
                            false
                        }
                    },
                    _ => unreachable!(),
                };
                if conflict {
                    *slot = ObservedInputFact::Changed;
                }
            }
            (slot @ ObservedInputFact::Bytes { .. }, ObservedInputFact::Absent) => {
                *slot = ObservedInputFact::Changed;
            }
            (ObservedInputFact::Bytes { .. }, ObservedInputFact::StatOnly) => {}
            (slot @ ObservedInputFact::Stat(_), ObservedInputFact::Bytes { sha256, stat }) => {
                let mut merged = match *slot {
                    ObservedInputFact::Stat(s) => s,
                    _ => unreachable!(),
                };
                let ok = stat.is_none_or(|inc| merged.merge(inc));
                if ok {
                    *slot = ObservedInputFact::Bytes {
                        sha256,
                        stat: Some(merged),
                    };
                } else {
                    *slot = ObservedInputFact::Changed;
                }
            }
            (slot @ ObservedInputFact::Stat(_), ObservedInputFact::Stat(inc)) => {
                let ok = match slot {
                    ObservedInputFact::Stat(cur) => cur.merge(inc),
                    _ => unreachable!(),
                };
                if !ok {
                    *slot = ObservedInputFact::Changed;
                }
            }
            (slot @ ObservedInputFact::Stat(_), ObservedInputFact::Absent) => {
                *slot = ObservedInputFact::Changed;
            }
            (ObservedInputFact::Stat(_), ObservedInputFact::StatOnly) => {}
            (slot @ ObservedInputFact::Absent, ObservedInputFact::Bytes { .. } | ObservedInputFact::Stat(_)) => {
                *slot = ObservedInputFact::Changed;
            }
            (ObservedInputFact::StatOnly, _) => {}
            (slot @ ObservedInputFact::Absent, ObservedInputFact::StatOnly) => {
                *slot = ObservedInputFact::StatOnly;
            }
            (ObservedInputFact::Absent, ObservedInputFact::Absent) => {}
        }
    }
}

pub(crate) fn extract_observed_local_inputs(
    attempt: &CompileAttempt,
    cwd_canon: &Path,
) -> Vec<(PathBuf, ObservedInputFact)> {
    let Some(ledger) = attempt.observation_ledger() else {
        return Vec::new();
    };
    let mut map: BTreeMap<PathBuf, ObservedInputFact> = BTreeMap::new();
    for obs in ledger.entries().iter() {
        if map.len() >= MAX_WATCHED_FILES {
            break;
        }
        match obs {
            Observation::SourceOpen {
                target, raw_sha256, ..
            } => {
                record_local_target(
                    &mut map,
                    target,
                    cwd_canon,
                    ObservedInputFact::Bytes {
                        sha256: *raw_sha256,
                        stat: None,
                    },
                );
            }
            Observation::Read {
                target,
                phase,
                whole_sha256,
                ..
            } if *phase == ReadPhase::ExternalInputBaseline => {
                record_local_target(
                    &mut map,
                    target,
                    cwd_canon,
                    ObservedInputFact::Bytes {
                        sha256: *whole_sha256,
                        stat: None,
                    },
                );
            }
            Observation::OpenInput {
                target,
                phase,
                bytes_sha256,
                ..
            } if *phase == ReadPhase::ExternalInputBaseline => {
                record_local_target(
                    &mut map,
                    target,
                    cwd_canon,
                    ObservedInputFact::Bytes {
                        sha256: *bytes_sha256,
                        stat: None,
                    },
                );
            }
            Observation::Stat {
                target,
                len,
                mtime,
                inode,
                phase,
                ..
            } if *phase == ReadPhase::ExternalInputBaseline => {
                record_local_target(
                    &mut map,
                    target,
                    cwd_canon,
                    ObservedInputFact::Stat(ObservedStat {
                        len: Some(*len),
                        mtime_sec: Some(*mtime),
                        inode: *inode,
                    }),
                );
            }
            Observation::MetaProbe {
                target,
                probe,
                phase,
                ..
            } if *phase == ReadPhase::ExternalInputBaseline => {
                let fact = match probe {
                    MetaProbeKind::Size { len } => ObservedInputFact::Stat(ObservedStat {
                        len: Some(*len),
                        mtime_sec: None,
                        inode: target.inode,
                    }),
                    MetaProbeKind::ModDate { mtime } => ObservedInputFact::Stat(ObservedStat {
                        len: None,
                        mtime_sec: Some(*mtime),
                        inode: target.inode,
                    }),
                    MetaProbeKind::Unavailable => ObservedInputFact::Absent,
                };
                record_local_target(&mut map, target, cwd_canon, fact);
            }
            Observation::Lookup {
                request,
                absence: true,
                ..
            } => {
                if let Ok(req_str) = std::str::from_utf8(request) {
                    if let Some(candidate) = safe_local_lookup_path(req_str, cwd_canon) {
                        record_local_input(
                            &mut map,
                            &candidate,
                            cwd_canon,
                            ObservedInputFact::Absent,
                        );
                    }
                }
            }
            _ => {}
        }
    }
    // Second pass: watch local shadow slots for non-local `mt-*.cfg` lookups
    // without crowding out real local inputs, so creating a local `mt-*.cfg`
    // override wakes `--watch` immediately instead of waiting for a main edit.
    for obs in ledger.entries().iter() {
        if map.len() >= MAX_WATCHED_FILES {
            break;
        }
        if let Observation::Lookup {
            request,
            format: pdflatex_rs_kpse::Format::Tex,
            origin,
            absence: false,
            ..
        } = obs
        {
            if !matches!(
                origin,
                Some(super::io::LookupVia::Local | super::io::LookupVia::Overlay)
            ) && super::edit::is_microtype_font_cfg(request)
            {
                if let Ok(req_str) = std::str::from_utf8(request) {
                    if let Some(candidate) = safe_local_lookup_path(req_str, cwd_canon) {
                        if !map.contains_key(&candidate) {
                            record_local_input(
                                &mut map,
                                &candidate,
                                cwd_canon,
                                ObservedInputFact::NoReadableShadow,
                            );
                        }
                    }
                }
            }
        }
    }
    map.into_iter().collect()
}

fn record_local_target(
    map: &mut BTreeMap<PathBuf, ObservedInputFact>,
    target: &TargetIdentity,
    cwd_canon: &Path,
    fact: ObservedInputFact,
) {
    if target.entry_path.starts_with(cwd_canon) {
        record_local_input(map, &target.entry_path, cwd_canon, fact.clone());
    }
    if target.id != target.entry_path && target.id.starts_with(cwd_canon) {
        record_local_input(map, &target.id, cwd_canon, fact);
    }
}

fn record_local_input(
    map: &mut BTreeMap<PathBuf, ObservedInputFact>,
    path: &Path,
    cwd_canon: &Path,
    fact: ObservedInputFact,
) {
    if !path.starts_with(cwd_canon) {
        return;
    }
    if let Some(existing) = map.get_mut(path) {
        existing.merge(fact);
    } else if map.len() < MAX_WATCHED_FILES {
        map.insert(path.to_path_buf(), fact);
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

fn own_written_paths(committed: &CommittedAttempt) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for file in committed.files.published() {
        out.push(file.path);
    }
    out
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AttemptWatchFacts {
    pub(crate) observed_inputs: Vec<(PathBuf, ObservedInputFact)>,
    pub(crate) own_written_paths: Vec<PathBuf>,
    /// Set only when a warm retained attempt failed publication due to a stale
    /// warm local/external world and dropped `self.warm = None`, scheduling at
    /// most one fresh retry without spinning.
    pub(crate) stale_warm_local_world: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreviewMode {
    Fresh,
    Fast,
    FastExact,
    FastRefresh,
    PageOnly,
    PageOnlyExact,
    PageOnlyVerified,
    Rebuild,
}

impl PreviewMode {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            PreviewMode::Fresh => "fresh",
            PreviewMode::Fast => "fast",
            PreviewMode::FastExact => "fast-exact",
            PreviewMode::FastRefresh => "fast-refresh",
            PreviewMode::PageOnly => "page-only",
            PreviewMode::PageOnlyExact => "page-only-exact",
            PreviewMode::PageOnlyVerified => "page-only-verified",
            PreviewMode::Rebuild => "rebuild",
        }
    }

    pub(crate) const fn skips_commit(self) -> bool {
        matches!(
            self,
            PreviewMode::PageOnly | PreviewMode::PageOnlyExact | PreviewMode::PageOnlyVerified
        )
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
    /// Pre-commit compile + export + raster time (never labeled as publication).
    pub(crate) render_elapsed: Duration,
    /// Full edit-to-visible-PNG wall time including verified commit and atomic PNG publish.
    pub(crate) total_elapsed: Duration,
    pub(crate) output_path: PathBuf,
    pub(crate) viewport: Option<PixelViewport>,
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
        if self.mode.skips_commit() {
            line.push_str(" commit=skipped");
        }
        if let Some(vp) = self.viewport {
            line.push_str(&format!(
                " viewport={},{},{},{}",
                vp.x, vp.y, vp.width, vp.height
            ));
        }
        line.push_str(&format!(
            " size={}x{} render_ms={:.1} total_ms={:.1} output={}",
            self.width,
            self.height,
            self.render_elapsed.as_secs_f64() * 1000.0,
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
    PageOnlyFreshness(String),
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
            PreviewRunError::PageOnlyFreshness(_) => "stale-preview",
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
                "later pages failed to compile (prior preview and durable PDF/aux preserved): {msg}"
            ),
            PreviewRunError::TailCommit(msg) => write!(
                f,
                "durable commit did not finish (prior preview preserved): {msg}"
            ),
            PreviewRunError::PageOnlyFreshness(msg) => write!(
                f,
                "page-only freshness verification failed (prior preview preserved): {msg}"
            ),
        }
    }
}

struct WarmDocState {
    session: Session,
    run_token: RunToken,
    pool: SnapshotRetention,
    has_end_preamble: bool,
}

#[derive(Clone, Debug)]
pub(super) struct PublishedPreviewRecord {
    /// Weak pointer to the live cached `PreviewRasterResult` that produced the
    /// currently published file. Only matches when `CachedPreviewRasterBackend`
    /// already verified exact byte equality of `preview.bytes` and returned the
    /// same `Arc`, avoiding a redundant multi-megabyte SHA-256 on every frame.
    raster: Weak<PreviewRasterResult>,
    page_number: usize,
    dpi: u32,
    region: PreviewRasterRegion,
    stat: PublishedFileStat,
}

/// Persistent single-document preview coordinator owning one warm `Session`
/// (with bounded retained checkpoints) and one `CachedPreviewRasterBackend`
/// (either an explicit `WarmPopplerPreviewRasterizer` or `PopplerPreviewRasterizer`).
pub(crate) struct PreviewRunner {
    config: PreviewConfig,
    raster_backend: CachedPreviewRasterBackend,
    png_deflate: PngDeflateCache,
    /// Strictly job-local, byte-bounded deterministic compression and PNG
    /// payload cache owned by this single-document runner so fresh rebuilds
    /// of the same job reuse compressed streams and decoded PNGs without
    /// retaining per-session font maps/faces/subsets or cross-job state.
    pdf_compression: crate::pdf::font::PdfCompressionCacheHandle,
    warm: Option<WarmDocState>,
    pending_rebuild_reason: Option<&'static str>,
    watched_deps: BTreeSet<PathBuf>,
    last_attempt_facts: AttemptWatchFacts,
    revision: u64,
    last_published: Option<PublishedPreviewRecord>,
    worker_dead: bool,
    #[cfg(test)]
    on_after_raster_before_tail: Option<Box<dyn FnMut()>>,
    #[cfg(test)]
    on_before_page_only_rename: Option<Box<dyn FnMut()>>,
    #[cfg(test)]
    on_before_prime: Option<Box<dyn FnMut()>>,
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
        let mut watched_deps = BTreeSet::new();
        watched_deps.insert(config.main_entry_path.clone());
        Ok(Self {
            config,
            raster_backend: CachedPreviewRasterBackend::new_compact(backend),
            png_deflate: PngDeflateCache::new(),
            pdf_compression: crate::pdf::font::PdfCompressionCache::new_handle(),
            warm: None,
            pending_rebuild_reason: None,
            watched_deps,
            last_attempt_facts: AttemptWatchFacts::default(),
            revision: 0,
            last_published: None,
            worker_dead: false,
            #[cfg(test)]
            on_after_raster_before_tail: None,
            #[cfg(test)]
            on_before_page_only_rename: None,
            #[cfg(test)]
            on_before_prime: None,
        })
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn worker_dead(&self) -> bool {
        self.worker_dead
    }

    pub(crate) fn main_entry_path(&self) -> &Path {
        &self.config.main_entry_path
    }

    pub(crate) fn watched_deps_vec(&self) -> Vec<PathBuf> {
        self.watched_deps.iter().cloned().collect()
    }

    pub(crate) fn last_attempt_facts(&self) -> &AttemptWatchFacts {
        &self.last_attempt_facts
    }

    pub(crate) fn needs_watch_pool_prime(&self) -> bool {
        self.config.watch
            && !self.worker_dead
            && self.warm.as_ref().is_some_and(|w| !w.has_end_preamble)
            && self.config.aux_path().is_file()
    }

    fn record_attempt_facts(&mut self, facts: AttemptWatchFacts) {
        for (path, _) in &facts.observed_inputs {
            if self.watched_deps.len() >= MAX_WATCHED_FILES {
                break;
            }
            self.watched_deps.insert(path.clone());
        }
        self.last_attempt_facts = facts;
    }

    #[cfg(test)]
    pub(crate) fn set_on_after_raster_before_tail(&mut self, hook: Option<Box<dyn FnMut()>>) {
        self.on_after_raster_before_tail = hook;
    }

    #[cfg(test)]
    pub(crate) fn set_on_before_page_only_rename(&mut self, hook: Option<Box<dyn FnMut()>>) {
        self.on_before_page_only_rename = hook;
    }

    #[cfg(test)]
    pub(crate) fn set_on_before_prime(&mut self, hook: Option<Box<dyn FnMut()>>) {
        self.on_before_prime = hook;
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
    pub(crate) fn has_end_preamble(&self) -> bool {
        self.warm.as_ref().is_some_and(|w| w.has_end_preamble)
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

    /// Execute one initial render or warm edit render. Final PNG replacement is
    /// strictly gated on a successful current commit; prior output is preserved
    /// on any error or refused commit.
    pub(crate) fn render_revision(&mut self) -> Result<PreviewReport, PreviewRunError> {
        self.last_attempt_facts = AttemptWatchFacts::default();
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

        let pending_reason = self.pending_rebuild_reason.take();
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

        self.render_fresh(rev, t_total, pending_reason)
    }

    /// On a brand-new LaTeX document that had no `.aux` before pass 1, run one
    /// bounded warm-pool prime pass in `--watch` mode once pass 1 creates
    /// `<jobname>.aux` so the very first user edit hits `EndPreamble`.
    pub(crate) fn run_watch_pool_prime(&mut self) -> Result<PreviewReport, PreviewRunError> {
        self.last_attempt_facts = AttemptWatchFacts::default();
        #[cfg(test)]
        if let Some(hook) = self.on_before_prime.take() {
            let mut hook = hook;
            hook();
        }
        let t_total = Instant::now();
        self.warm = None;
        self.render_fresh(self.revision, t_total, None)
    }

    pub(crate) fn shutdown(mut self) -> Result<(), PreviewRasterError> {
        self.warm = None;
        self.raster_backend.shutdown_worker()
    }

    fn try_warm_retained_edit(&mut self, rev: u64, t_total: Instant) -> WarmEditStep {
        enum WarmPhase {
            NeedsFreshRebuild(&'static str, Option<AttemptWatchFacts>),
            EarlyError {
                err: PreviewRunError,
                facts: Option<AttemptWatchFacts>,
                worker_dead: bool,
            },
            TailError {
                err: PreviewRunError,
                facts: AttemptWatchFacts,
                drop_warm: bool,
            },
            Committed {
                selected_captured_pages: i32,
                preview: PausedPagePreview,
                raster: Arc<PreviewRasterResult>,
                raster_cache_hit: bool,
                render_elapsed: Duration,
                mode: PreviewMode,
                pool_generation: Option<u64>,
                facts: AttemptWatchFacts,
            },
            PageOnlyReady {
                selected_captured_pages: i32,
                preview: PausedPagePreview,
                raster: Arc<PreviewRasterResult>,
                raster_cache_hit: bool,
                render_elapsed: Duration,
                mode: PreviewMode,
                pool_generation: Option<u64>,
                owner: Box<CompileAttempt>,
            },
        }

        let req = self.config.compile_request();
        let target_page = self.config.page;
        let raster_request = self.config.raster_request();
        let page_only = self.config.page_only;
        let refresh_plan = if page_only {
            None
        } else {
            RetainedRefreshPlan::new(true, vec![target_page]).ok()
        };
        let cwd = self.config.cwd.clone();

        let phase = {
            let warm = self.warm.as_mut().expect("checked warm.is_some()");
            if warm.pool.is_empty() {
                WarmPhase::NeedsFreshRebuild("no-checkpoint", None)
            } else {
                let pool_gen_before = warm.pool.generation();
                if warm.session.request_source_revision(&req).is_err() {
                    WarmPhase::NeedsFreshRebuild("session-reset", None)
                } else {
                    let mut current_plan = refresh_plan;
                    loop {
                        let had_plan = current_plan.is_some();
                        let attempt = match preview_page_from_retention_cached_with_refresh(
                            &mut warm.pool,
                            &warm.session,
                            &warm.run_token,
                            EditedInput::Disk,
                            target_page,
                            current_plan.take(),
                            &mut self.raster_backend,
                            raster_request,
                        ) {
                        Ok(outcome) => {
                            let CachedRetainedPreviewOutcome {
                                selected_captured_pages,
                                used_exact_target,
                                preview,
                                raster,
                                raster_cache_hit,
                                tail,
                                ..
                            } = outcome;
                            let render_elapsed = t_total.elapsed();

                            #[cfg(test)]
                            if let Some(mut hook) = self.on_after_raster_before_tail.take() {
                                hook();
                            }

                            if page_only {
                                match tail {
                                    CachedRetainedPreviewTail::Owner(owner) => {
                                        let mode = if used_exact_target {
                                            PreviewMode::PageOnlyExact
                                        } else {
                                            PreviewMode::PageOnly
                                        };
                                        break WarmPhase::PageOnlyReady {
                                            selected_captured_pages,
                                            preview,
                                            raster,
                                            raster_cache_hit,
                                            render_elapsed,
                                            mode,
                                            pool_generation: Some(pool_gen_before),
                                            owner: Box::new(owner),
                                        };
                                    }
                                    CachedRetainedPreviewTail::PendingRefresh(_) => {
                                        unreachable!("page_only always passes refresh_plan=None");
                                    }
                                }
                            }

                            let mut observed_inputs: Vec<(PathBuf, ObservedInputFact)> = Vec::new();
                            let mut written_paths: Vec<PathBuf> = Vec::new();
                            let mut drop_warm = false;
                            let mut stale_warm_local_world = false;
                            let mut rebuild_non_admissible = false;

                            // Finish tail and verify commit BEFORE publishing PNG so a refused
                            // commit or tail error never overwrites the last good published image.
                            let (mode, pool_generation, tail_err) = match tail {
                                CachedRetainedPreviewTail::PendingRefresh(pending) => {
                                    let mut collector = |attempt: &CompileAttempt| {
                                        observed_inputs =
                                            extract_observed_local_inputs(attempt, &cwd);
                                    };
                                    match pending
                                        .finish_and_promote_clean(&warm.session, Some(&mut collector))
                                    {
                                        CleanTailFinish::Disposition(
                                            RetainedRefreshDisposition::Promoted {
                                                committed,
                                                promoted_generation,
                                                ..
                                            },
                                        ) => {
                                            written_paths = own_written_paths(&committed);
                                            (
                                                PreviewMode::FastRefresh,
                                                Some(promoted_generation),
                                                None,
                                            )
                                        }
                                        CleanTailFinish::Disposition(
                                            RetainedRefreshDisposition::CommittedNotPromoted {
                                                committed,
                                                ..
                                            },
                                        ) => {
                                            written_paths = own_written_paths(&committed);
                                            (PreviewMode::Fast, Some(pool_gen_before), None)
                                        }
                                        CleanTailFinish::TexError { terminal_bytes, .. } => (
                                            PreviewMode::Fast,
                                            Some(pool_gen_before),
                                            Some(PreviewRunError::TailTexError(
                                                summarize_tex_error(terminal_bytes.as_deref()),
                                            )),
                                        ),
                                        CleanTailFinish::PreviewSemanticsUnsafe {
                                            reason, ..
                                        } => {
                                            drop_warm = true;
                                            (
                                                PreviewMode::Fast,
                                                Some(pool_gen_before),
                                                Some(PreviewRunError::Export(
                                                    PreviewExportError::UnsupportedSemantics(
                                                        reason,
                                                    )
                                                    .to_string(),
                                                )),
                                            )
                                        }
                                        CleanTailFinish::Disposition(
                                            RetainedRefreshDisposition::CommitFailed {
                                                error, ..
                                            },
                                        ) => {
                                            if matches!(
                                                error,
                                                CommitError::Partial { .. }
                                                    | CommitError::ContinuityUnknown { .. }
                                            ) {
                                                drop_warm = true;
                                            } else if matches!(
                                                &error,
                                                CommitError::EditEpochChanged { first }
                                                    if is_late_unreceipted_edit_poison(first)
                                            ) {
                                                rebuild_non_admissible = true;
                                            } else if matches!(
                                                &error,
                                                CommitError::EditEpochChanged { first }
                                                    if is_warm_stale_world_poison(first)
                                            ) {
                                                drop_warm = true;
                                                stale_warm_local_world = true;
                                            }
                                            (
                                                PreviewMode::Fast,
                                                Some(pool_gen_before),
                                                Some(PreviewRunError::TailCommit(format!(
                                                    "{error:?}"
                                                ))),
                                            )
                                        }
                                        CleanTailFinish::Disposition(
                                            RetainedRefreshDisposition::StageFailed {
                                                error, ..
                                            },
                                        ) => (
                                            PreviewMode::Fast,
                                            Some(pool_gen_before),
                                            Some(PreviewRunError::TailCommit(format!(
                                                "staging failed: {error:?}"
                                            ))),
                                        ),
                                        CleanTailFinish::Disposition(
                                            RetainedRefreshDisposition::ContinueFailed {
                                                error,
                                                ..
                                            },
                                        ) => (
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
                                            observed_inputs =
                                                extract_observed_local_inputs(&owner, &cwd);
                                            if final_status.exit_failure
                                                || owner.phase() == AttemptPhase::Fatal
                                            {
                                                let summary =
                                                    summarize_tex_error(owner.terminal_bytes());
                                                owner.discard();
                                                (
                                                    mode,
                                                    Some(pool_gen_before),
                                                    Some(PreviewRunError::TailTexError(summary)),
                                                )
                                            } else if let Some(reason) =
                                                owner.completed_preview_semantics_error()
                                            {
                                                let err = PreviewExportError::UnsupportedSemantics(
                                                    reason.to_string(),
                                                );
                                                owner.discard();
                                                drop_warm = true;
                                                (
                                                    mode,
                                                    Some(pool_gen_before),
                                                    Some(PreviewRunError::Export(err.to_string())),
                                                )
                                            } else {
                                                match owner.commit() {
                                                    Ok(committed) => {
                                                        written_paths =
                                                            own_written_paths(&committed);
                                                        (mode, Some(pool_gen_before), None)
                                                    }
                                                    Err(error) => {
                                                        if matches!(
                                                            error,
                                                            CommitError::Partial { .. }
                                                                | CommitError::ContinuityUnknown {
                                                                    ..
                                                                }
                                                        ) {
                                                            drop_warm = true;
                                                        } else if matches!(
                                                            &error,
                                                            CommitError::EditEpochChanged { first }
                                                                if is_late_unreceipted_edit_poison(
                                                                    first
                                                                )
                                                        ) {
                                                            rebuild_non_admissible = true;
                                                        } else if matches!(
                                                            &error,
                                                            CommitError::EditEpochChanged { first }
                                                                if is_warm_stale_world_poison(
                                                                    first
                                                                )
                                                        ) {
                                                            drop_warm = true;
                                                            stale_warm_local_world = true;
                                                        }
                                                        (
                                                            mode,
                                                            Some(pool_gen_before),
                                                            Some(PreviewRunError::TailCommit(
                                                                format!("{error:?}"),
                                                            )),
                                                        )
                                                    }
                                                }
                                            }
                                        }
                                        Err(error) => {
                                            observed_inputs =
                                                extract_observed_local_inputs(&owner, &cwd);
                                            owner.discard();
                                            (
                                                mode,
                                                Some(pool_gen_before),
                                                Some(PreviewRunError::TailCommit(
                                                    error.to_string(),
                                                )),
                                            )
                                        }
                                    }
                                }
                            };

                            let facts = AttemptWatchFacts {
                                observed_inputs,
                                own_written_paths: written_paths,
                                stale_warm_local_world,
                            };
                            if rebuild_non_admissible {
                                Some(WarmPhase::NeedsFreshRebuild("nonadmissible", Some(facts)))
                            } else if let Some(err) = tail_err {
                                Some(WarmPhase::TailError {
                                    err,
                                    facts,
                                    drop_warm,
                                })
                            } else {
                                Some(WarmPhase::Committed {
                                    selected_captured_pages,
                                    preview,
                                    raster,
                                    raster_cache_hit,
                                    render_elapsed,
                                    mode,
                                    pool_generation,
                                    facts,
                                })
                            }
                        }
                        Err(CachedRetainedPreviewError::Retained(
                            RetainedPreviewError::Selection(failure),
                        )) => Some(WarmPhase::NeedsFreshRebuild(
                            selection_failure_reason(&failure.kind),
                            None,
                        )),
                        Err(CachedRetainedPreviewError::Retained(
                            RetainedPreviewError::Instantiate(_)
                            | RetainedPreviewError::Continue(_),
                        )) => Some(WarmPhase::NeedsFreshRebuild("session-reset", None)),
                        Err(CachedRetainedPreviewError::Retained(
                            RetainedPreviewError::Export(PreviewExportError::Continuity(_)),
                        )) => Some(WarmPhase::NeedsFreshRebuild("session-reset", None)),
                        Err(CachedRetainedPreviewError::Stage { .. }) => {
                            if had_plan {
                                None
                            } else {
                                Some(WarmPhase::NeedsFreshRebuild("session-reset", None))
                            }
                        }
                        Err(CachedRetainedPreviewError::TexError {
                            terminal_bytes,
                            observed_inputs,
                            ..
                        }) => Some(WarmPhase::EarlyError {
                            err: PreviewRunError::TexError(summarize_tex_error(
                                terminal_bytes.as_deref(),
                            )),
                            facts: Some(AttemptWatchFacts {
                                observed_inputs,
                                own_written_paths: Vec::new(),
                                stale_warm_local_world: false,
                            }),
                            worker_dead: false,
                        }),
                        Err(CachedRetainedPreviewError::DocumentEndedBeforeTarget {
                            requested_page,
                            actual_pages,
                            exit_failure,
                            terminal_bytes,
                            observed_inputs,
                        }) => {
                            let tex_error = exit_failure
                                .then(|| summarize_tex_error(terminal_bytes.as_deref()));
                            Some(WarmPhase::EarlyError {
                                err: PreviewRunError::DocumentEndedBeforeTarget {
                                    requested_page,
                                    actual_pages,
                                    tex_error,
                                },
                                facts: Some(AttemptWatchFacts {
                                    observed_inputs,
                                    own_written_paths: Vec::new(),
                                    stale_warm_local_world: false,
                                }),
                                worker_dead: false,
                            })
                        }
                        Err(CachedRetainedPreviewError::Retained(
                            RetainedPreviewError::DocumentEndedBeforeTarget {
                                requested_page,
                                actual_pages,
                                exit_failure,
                            },
                        )) => Some(WarmPhase::EarlyError {
                            err: PreviewRunError::DocumentEndedBeforeTarget {
                                requested_page,
                                actual_pages,
                                tex_error: exit_failure
                                    .then(|| "TeX compilation failed".to_string()),
                            },
                            facts: None,
                            worker_dead: false,
                        }),
                        Err(CachedRetainedPreviewError::Retained(
                            RetainedPreviewError::TargetPageOvershot {
                                requested_page,
                                actual_pages,
                            },
                        )) => Some(WarmPhase::EarlyError {
                            err: PreviewRunError::TargetPageOvershot {
                                requested_page,
                                actual_pages,
                            },
                            facts: None,
                            worker_dead: false,
                        }),
                        Err(CachedRetainedPreviewError::Retained(
                            RetainedPreviewError::Export(err),
                        )) => Some(WarmPhase::EarlyError {
                            err: PreviewRunError::Export(err.to_string()),
                            facts: None,
                            worker_dead: false,
                        }),
                        Err(CachedRetainedPreviewError::Retained(
                            RetainedPreviewError::Raster(err),
                        )) => Some(WarmPhase::EarlyError {
                            err: PreviewRunError::Raster(err),
                            facts: None,
                            worker_dead: !self.raster_backend.backend().is_usable(),
                        }),
                        };
                        if let Some(phase) = attempt {
                            break phase;
                        }
                    }
                }
            }
        };

        match phase {
            WarmPhase::NeedsFreshRebuild(reason, facts) => {
                if let Some(facts) = facts {
                    self.record_attempt_facts(facts);
                }
                WarmEditStep::NeedsFreshRebuild(reason)
            }
            WarmPhase::EarlyError {
                err,
                facts,
                worker_dead,
            } => {
                if worker_dead {
                    self.worker_dead = true;
                }
                if let Some(facts) = facts {
                    self.record_attempt_facts(facts);
                }
                WarmEditStep::Done(Err(err))
            }
            WarmPhase::TailError {
                err,
                facts,
                drop_warm,
            } => {
                if drop_warm {
                    self.warm = None;
                    if facts.stale_warm_local_world {
                        self.pending_rebuild_reason = Some("dependency-changed");
                    }
                }
                self.record_attempt_facts(facts);
                WarmEditStep::Done(Err(err))
            }
            WarmPhase::Committed {
                selected_captured_pages,
                preview,
                raster,
                raster_cache_hit,
                render_elapsed,
                mode,
                pool_generation,
                facts,
            } => {
                let width = raster.width;
                let height = raster.height;
                self.record_attempt_facts(facts);

                let wrote_output = match publish_frame(
                    &self.config.output_path,
                    self.config.dpi,
                    &preview,
                    &raster,
                    raster_cache_hit,
                    &mut self.last_published,
                    &mut self.png_deflate,
                ) {
                    Ok(wrote) => wrote,
                    Err(err) => return WarmEditStep::Done(Err(PreviewRunError::Output(err))),
                };

                WarmEditStep::Done(Ok(PreviewReport {
                    revision: rev,
                    mode,
                    rebuild_reason: None,
                    page: target_page.get(),
                    checkpoint_pages: Some(selected_captured_pages),
                    pool_generation,
                    raster_cache_hit,
                    wrote_output,
                    render_elapsed,
                    total_elapsed: t_total.elapsed(),
                    output_path: self.config.output_path.clone(),
                    viewport: self.config.viewport,
                    width,
                    height,
                }))
            }
            WarmPhase::PageOnlyReady {
                selected_captured_pages,
                preview,
                raster,
                raster_cache_hit,
                render_elapsed,
                mut mode,
                pool_generation,
                mut owner,
            } => {
                let width = raster.width;
                let height = raster.height;
                let verified_tail = preview.requires_tail_verification;
                if verified_tail {
                    // Newly admitted viewer-catalog previews must verify the
                    // full document tail in memory before publishing so late
                    // `/OCProperties`, `\pdfpagesattr`, `\pdfnames`,
                    // `\pdftrailer`, or unsafe `openaction` cannot slip
                    // through `--page-only` (including exact-target cache),
                    // while still performing zero durable disk writes.
                    match owner.try_continue() {
                        Ok(final_status) => {
                            let observed_inputs = extract_observed_local_inputs(&owner, &cwd);
                            self.record_attempt_facts(AttemptWatchFacts {
                                observed_inputs,
                                own_written_paths: Vec::new(),
                                stale_warm_local_world: false,
                            });
                            if final_status.exit_failure || owner.phase() == AttemptPhase::Fatal {
                                let summary = summarize_tex_error(owner.terminal_bytes());
                                owner.discard();
                                return WarmEditStep::Done(Err(PreviewRunError::TailTexError(
                                    summary,
                                )));
                            }
                            if let Some(reason) = owner.completed_preview_semantics_error() {
                                let err = PreviewExportError::UnsupportedSemantics(
                                    reason.to_string(),
                                );
                                owner.discard();
                                self.warm = None;
                                return WarmEditStep::Done(Err(PreviewRunError::Export(
                                    err.to_string(),
                                )));
                            }
                            mode = PreviewMode::PageOnlyVerified;
                        }
                        Err(err) => {
                            let observed_inputs = extract_observed_local_inputs(&owner, &cwd);
                            owner.discard();
                            self.record_attempt_facts(AttemptWatchFacts {
                                observed_inputs,
                                own_written_paths: Vec::new(),
                                stale_warm_local_world: false,
                            });
                            return WarmEditStep::Done(Err(PreviewRunError::TailCommit(
                                err.to_string(),
                            )));
                        }
                    }
                } else {
                    let observed_inputs = extract_observed_local_inputs(&owner, &cwd);
                    self.record_attempt_facts(AttemptWatchFacts {
                        observed_inputs,
                        own_written_paths: Vec::new(),
                        stale_warm_local_world: false,
                    });
                }

                #[cfg(test)]
                let mut before_rename_hook = self.on_before_page_only_rename.take();

                // Verify edit-epoch, readset, continuity, and local world
                // immediately before rename(2) (after PNG encoding/staging) so
                // saves landing during PNG preparation never publish stale pixels,
                // and always discard the attempt with zero durable writes.
                let mut freshness_err: Option<CommitError> = None;
                let publish_res = publish_frame_with_check(
                    &self.config.output_path,
                    self.config.dpi,
                    &preview,
                    &raster,
                    raster_cache_hit,
                    &mut self.last_published,
                    &mut self.png_deflate,
                    || {
                        #[cfg(test)]
                        if let Some(hook) = before_rename_hook.as_mut() {
                            hook();
                        }
                        let verify_res = if verified_tail {
                            owner.verify_finished_preview_current()
                        } else {
                            owner.verify_paused_preview_current()
                        };
                        if let Err(err) = verify_res {
                            freshness_err = Some(err);
                            return Err(());
                        }
                        Ok(())
                    },
                );
                owner.discard();

                if let Some(error) = freshness_err {
                    if matches!(
                        error,
                        CommitError::Partial { .. } | CommitError::ContinuityUnknown { .. }
                    ) {
                        self.warm = None;
                    } else if matches!(
                        &error,
                        CommitError::EditEpochChanged { first }
                            if is_late_unreceipted_edit_poison(first)
                    ) {
                        return WarmEditStep::NeedsFreshRebuild("nonadmissible");
                    } else if matches!(
                        &error,
                        CommitError::EditEpochChanged { first }
                            if is_warm_stale_world_poison(first)
                    ) {
                        self.warm = None;
                        self.pending_rebuild_reason = Some("dependency-changed");
                        self.last_attempt_facts.stale_warm_local_world = true;
                    }
                    return WarmEditStep::Done(Err(PreviewRunError::PageOnlyFreshness(format!(
                        "{error:?}"
                    ))));
                }

                let wrote_output = match publish_res {
                    Ok(wrote) => wrote,
                    Err(PublishFrameError::Output(err)) => {
                        return WarmEditStep::Done(Err(PreviewRunError::Output(err)));
                    }
                    Err(PublishFrameError::CheckRejected) => {
                        unreachable!("CheckRejected always sets freshness_err");
                    }
                };

                WarmEditStep::Done(Ok(PreviewReport {
                    revision: rev,
                    mode,
                    rebuild_reason: None,
                    page: target_page.get(),
                    checkpoint_pages: Some(selected_captured_pages),
                    pool_generation,
                    raster_cache_hit,
                    wrote_output,
                    render_elapsed,
                    total_elapsed: t_total.elapsed(),
                    output_path: self.config.output_path.clone(),
                    viewport: self.config.viewport,
                    width,
                    height,
                }))
            }
        }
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
        let session = Session::new_with_compression_cache(
            &self.config.format_path,
            &self.config.cwd,
            profile,
            Arc::clone(&self.pdf_compression),
        )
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
                let session2 = Session::new_with_compression_cache(
                    &self.config.format_path,
                    &self.config.cwd,
                    profile2,
                    Arc::clone(&self.pdf_compression),
                )
                .map_err(|err| PreviewRunError::Session(err.to_string()))?;
                return self.finish_fresh_session(session2, rev, t_total, rebuild_reason, false);
            }
            FreshRunOutcome::Error {
                error,
                observed_inputs,
            } => {
                self.record_attempt_facts(AttemptWatchFacts {
                    observed_inputs,
                    own_written_paths: Vec::new(),
                    stale_warm_local_world: false,
                });
                return Err(error);
            }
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
            FreshRunOutcome::Error {
                error,
                observed_inputs,
            } => {
                self.record_attempt_facts(AttemptWatchFacts {
                    observed_inputs,
                    own_written_paths: Vec::new(),
                    stale_warm_local_world: false,
                });
                return Err(error);
            }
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
                let observed_inputs =
                    extract_observed_local_inputs(&fresh.attempt, &self.config.cwd);
                fresh.attempt.discard();
                self.record_attempt_facts(AttemptWatchFacts {
                    observed_inputs,
                    own_written_paths: Vec::new(),
                    stale_warm_local_world: false,
                });
                if !self.raster_backend.backend().is_usable() {
                    self.worker_dead = true;
                }
                return Err(PreviewRunError::Raster(err));
            }
        };
        let render_elapsed = t_total.elapsed();

        #[cfg(test)]
        if let Some(hook) = self.on_after_raster_before_tail.take() {
            let mut hook = hook;
            hook();
        }

        // Finish and verify clean exit and commit BEFORE publishing PNG and
        // installing warm state so errored or superseded documents preserve
        // prior output.
        let final_status = match fresh.attempt.try_continue() {
            Ok(status) => status,
            Err(err) => {
                let observed_inputs =
                    extract_observed_local_inputs(&fresh.attempt, &self.config.cwd);
                fresh.attempt.discard();
                self.record_attempt_facts(AttemptWatchFacts {
                    observed_inputs,
                    own_written_paths: Vec::new(),
                    stale_warm_local_world: false,
                });
                return Err(PreviewRunError::Session(err.to_string()));
            }
        };
        let observed_inputs = extract_observed_local_inputs(&fresh.attempt, &self.config.cwd);
        if final_status.exit_failure || fresh.attempt.phase() == AttemptPhase::Fatal {
            let summary = summarize_tex_error(fresh.attempt.terminal_bytes());
            fresh.attempt.discard();
            self.record_attempt_facts(AttemptWatchFacts {
                observed_inputs,
                own_written_paths: Vec::new(),
                stale_warm_local_world: false,
            });
            return Err(PreviewRunError::TexError(summary));
        }
        if let Some(reason) = fresh.attempt.completed_preview_semantics_error() {
            let err = PreviewExportError::UnsupportedSemantics(reason.to_string());
            fresh.attempt.discard();
            self.record_attempt_facts(AttemptWatchFacts {
                observed_inputs,
                own_written_paths: Vec::new(),
                stale_warm_local_world: false,
            });
            return Err(PreviewRunError::Export(err.to_string()));
        }

        let committed = match fresh.attempt.commit() {
            Ok(committed) => committed,
            Err(err) => {
                self.record_attempt_facts(AttemptWatchFacts {
                    observed_inputs,
                    own_written_paths: Vec::new(),
                    stale_warm_local_world: false,
                });
                return Err(PreviewRunError::TailCommit(format!("{err:?}")));
            }
        };
        let written_paths = own_written_paths(&committed);
        self.record_attempt_facts(AttemptWatchFacts {
            observed_inputs,
            own_written_paths: written_paths,
            stale_warm_local_world: false,
        });

        let wrote_output = publish_frame(
            &self.config.output_path,
            self.config.dpi,
            &fresh.preview,
            &raster,
            raster_cache_hit,
            &mut self.last_published,
            &mut self.png_deflate,
        )
        .map_err(PreviewRunError::Output)?;

        let pool_generation = (!fresh.pool.is_empty()).then_some(fresh.pool.generation());
        self.warm = Some(WarmDocState {
            session,
            run_token: fresh.run_token,
            pool: fresh.pool,
            has_end_preamble: fresh.has_end_preamble,
        });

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
            render_elapsed,
            total_elapsed: t_total.elapsed(),
            output_path: self.config.output_path.clone(),
            viewport: self.config.viewport,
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
    Error {
        error: PreviewRunError,
        observed_inputs: Vec<(PathBuf, ObservedInputFact)>,
    },
}

fn retain_best_effort(
    pool: &mut SnapshotRetention,
    session: &Session,
    attempt: &mut CompileAttempt,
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
        Err(err) => {
            return FreshRunOutcome::Error {
                error: PreviewRunError::Session(err.to_string()),
                observed_inputs: Vec::new(),
            };
        }
    };
    let Some(run_token) = attempt.run_token().cloned() else {
        attempt.discard();
        return FreshRunOutcome::Error {
            error: PreviewRunError::Session(
                "continuity session missing original run token".into(),
            ),
            observed_inputs: Vec::new(),
        };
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
                    let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
                    attempt.discard();
                    return FreshRunOutcome::Error {
                        error: PreviewRunError::TexError(summary),
                        observed_inputs,
                    };
                }
                if status.pages == 0 {
                    has_end_preamble = retain_best_effort(&mut pool, session, &mut attempt);
                }
            }
            Ok(RunUntil::Finished(status)) => {
                let summary = summarize_tex_error(attempt.terminal_bytes());
                let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
                attempt.discard();
                if status.exit_failure {
                    return FreshRunOutcome::Error {
                        error: PreviewRunError::TexError(summary),
                        observed_inputs,
                    };
                }
                if status.pages < target_page.get() {
                    return FreshRunOutcome::Error {
                        error: PreviewRunError::DocumentEndedBeforeTarget {
                            requested_page: target_page.get(),
                            actual_pages: status.pages,
                            tex_error: None,
                        },
                        observed_inputs,
                    };
                }
                return FreshRunOutcome::RetryWithoutPreamble;
            }
            Err(err) => {
                let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
                attempt.discard();
                return FreshRunOutcome::Error {
                    error: PreviewRunError::Session(err.to_string()),
                    observed_inputs,
                };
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
            attempt.try_continue_until(cp).map_err(|e| e.to_string())
        };
        match step_result {
            Ok(RunUntil::Paused(status)) => {
                if status.exit_failure {
                    let summary = summarize_tex_error(attempt.terminal_bytes());
                    let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
                    attempt.discard();
                    return FreshRunOutcome::Error {
                        error: PreviewRunError::TexError(summary),
                        observed_inputs,
                    };
                }
                if status.pages > target_page.get() {
                    let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
                    attempt.discard();
                    return FreshRunOutcome::Error {
                        error: PreviewRunError::TargetPageOvershot {
                            requested_page: target_page.get(),
                            actual_pages: status.pages,
                        },
                        observed_inputs,
                    };
                }
                if status.pages < target_page.get() {
                    if attempt.can_seek_clean_main_boundary() {
                        match attempt.try_continue_until_clean_main_or_page(target_page) {
                            Ok(RunUntil::Paused(st2)) => {
                                if st2.exit_failure {
                                    let summary = summarize_tex_error(attempt.terminal_bytes());
                                    let observed_inputs =
                                        extract_observed_local_inputs(&attempt, &config.cwd);
                                    attempt.discard();
                                    return FreshRunOutcome::Error {
                                        error: PreviewRunError::TexError(summary),
                                        observed_inputs,
                                    };
                                }
                                if st2.pages > target_page.get() {
                                    let observed_inputs =
                                        extract_observed_local_inputs(&attempt, &config.cwd);
                                    attempt.discard();
                                    return FreshRunOutcome::Error {
                                        error: PreviewRunError::TargetPageOvershot {
                                            requested_page: target_page.get(),
                                            actual_pages: st2.pages,
                                        },
                                        observed_inputs,
                                    };
                                }
                                if st2.pages < target_page.get() {
                                    if attempt.is_paused_at_clean_main_boundary() {
                                        retain_best_effort(&mut pool, session, &mut attempt);
                                    }
                                } else {
                                    if attempt.paused_at
                                        == Some(SnapshotBoundary::AfterShippedPages(target_page))
                                        && attempt.is_paused_at_clean_main_boundary()
                                    {
                                        retain_best_effort(&mut pool, session, &mut attempt);
                                    }
                                    break;
                                }
                            }
                            Ok(RunUntil::Finished(st2)) => {
                                let tex_error = st2
                                    .exit_failure
                                    .then(|| summarize_tex_error(attempt.terminal_bytes()));
                                let observed_inputs =
                                    extract_observed_local_inputs(&attempt, &config.cwd);
                                attempt.discard();
                                return FreshRunOutcome::Error {
                                    error: PreviewRunError::DocumentEndedBeforeTarget {
                                        requested_page: target_page.get(),
                                        actual_pages: st2.pages,
                                        tex_error,
                                    },
                                    observed_inputs,
                                };
                            }
                            Err(err) => {
                                let observed_inputs =
                                    extract_observed_local_inputs(&attempt, &config.cwd);
                                attempt.discard();
                                return FreshRunOutcome::Error {
                                    error: PreviewRunError::Session(err.to_string()),
                                    observed_inputs,
                                };
                            }
                        }
                    } else if attempt.is_paused_at_clean_main_boundary() {
                        retain_best_effort(&mut pool, session, &mut attempt);
                    }
                } else {
                    // Reached exact target_page. Retain only if the pause
                    // boundary itself matches target_page (not an overshoot of
                    // an earlier checkpoint).
                    if cp == target_page && attempt.is_paused_at_clean_main_boundary() {
                        retain_best_effort(&mut pool, session, &mut attempt);
                    }
                    break;
                }
            }
            Ok(RunUntil::Finished(status)) => {
                let tex_error = status
                    .exit_failure
                    .then(|| summarize_tex_error(attempt.terminal_bytes()));
                let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
                attempt.discard();
                return FreshRunOutcome::Error {
                    error: PreviewRunError::DocumentEndedBeforeTarget {
                        requested_page: target_page.get(),
                        actual_pages: status.pages,
                        tex_error,
                    },
                    observed_inputs,
                };
            }
            Err(msg) => {
                let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
                attempt.discard();
                return FreshRunOutcome::Error {
                    error: PreviewRunError::Session(msg),
                    observed_inputs,
                };
            }
        }
    }

    if attempt.phase() != AttemptPhase::Paused || attempt.status().pages != target_page.get() {
        let actual_pages = attempt.status().pages;
        let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
        attempt.discard();
        return FreshRunOutcome::Error {
            error: PreviewRunError::TargetPageOvershot {
                requested_page: target_page.get(),
                actual_pages,
            },
            observed_inputs,
        };
    }

    let preview = match attempt.export_last_shipped_page_preview() {
        Ok(preview) => preview,
        Err(err) => {
            let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
            attempt.discard();
            return FreshRunOutcome::Error {
                error: PreviewRunError::Export(err.to_string()),
                observed_inputs,
            };
        }
    };
    if preview.page_number != target_page.get() as usize {
        let observed_inputs = extract_observed_local_inputs(&attempt, &config.cwd);
        attempt.discard();
        return FreshRunOutcome::Error {
            error: PreviewRunError::TargetPageOvershot {
                requested_page: target_page.get(),
                actual_pages: preview.page_number as i32,
            },
            observed_inputs,
        };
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
    raster: &Arc<PreviewRasterResult>,
    raster_cache_hit: bool,
    last_published: &mut Option<PublishedPreviewRecord>,
    png_deflate: &mut PngDeflateCache,
) -> Result<bool, String> {
    match publish_frame_with_check(
        output_path,
        dpi,
        preview,
        raster,
        raster_cache_hit,
        last_published,
        png_deflate,
        || Ok(()),
    ) {
        Ok(wrote) => Ok(wrote),
        Err(PublishFrameError::Output(err)) => Err(err),
        Err(PublishFrameError::CheckRejected) => unreachable!("no-op check never rejects"),
    }
}

pub(super) fn publish_frame_with_check<F>(
    output_path: &Path,
    dpi: u32,
    preview: &PausedPagePreview,
    raster: &Arc<PreviewRasterResult>,
    raster_cache_hit: bool,
    last_published: &mut Option<PublishedPreviewRecord>,
    png_deflate: &mut PngDeflateCache,
    mut before_rename: F,
) -> Result<bool, PublishFrameError>
where
    F: FnMut() -> Result<(), ()>,
{
    if raster_cache_hit {
        if let Some(prev) = last_published.as_ref() {
            if prev
                .raster
                .upgrade()
                .is_some_and(|prev_raster| Arc::ptr_eq(&prev_raster, raster))
                && prev.page_number == preview.page_number
                && prev.dpi == dpi
                && prev.region == raster.region
                && PublishedFileStat::capture(output_path) == Some(prev.stat)
            {
                before_rename().map_err(|()| PublishFrameError::CheckRejected)?;
                return Ok(false);
            }
        }
    }
    let png = encode_preview_raster_as_png(raster, png_deflate).map_err(PublishFrameError::Output)?;
    write_file_atomic_with_check(output_path, &png, before_rename)?;
    *last_published = PublishedFileStat::capture(output_path).map(|stat| PublishedPreviewRecord {
        raster: Arc::downgrade(raster),
        page_number: preview.page_number,
        dpi,
        region: raster.region,
        stat,
    });
    Ok(true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DiskStat {
    dev: u64,
    ino: u64,
    len: u64,
    mtime_sec: i64,
    mtime_nsec: i64,
    is_file: bool,
}

impl DiskStat {
    fn from_metadata(meta: &std::fs::Metadata) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Self {
                dev: meta.dev(),
                ino: meta.ino(),
                len: meta.len(),
                mtime_sec: meta.mtime(),
                mtime_nsec: meta.mtime_nsec(),
                is_file: meta.is_file(),
            }
        }
        #[cfg(not(unix))]
        {
            let (mtime_sec, mtime_nsec) = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or((0, 0), |d| (d.as_secs() as i64, d.subsec_nanos() as i64));
            Self {
                dev: 0,
                ino: 0,
                len: meta.len(),
                mtime_sec,
                mtime_nsec,
                is_file: meta.is_file(),
            }
        }
    }

    fn capture(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Self::from_metadata(&meta))
    }
}

fn read_sha256_bounded(path: &Path, max_bytes: Option<u64>) -> Option<([u8; 32], u64)> {
    use std::io::Read;
    match max_bytes {
        None => {
            let bytes = std::fs::read(path).ok()?;
            let len = bytes.len() as u64;
            Some((crate::checkpoint::sha256(&bytes), len))
        }
        Some(limit) => {
            let file = File::open(path).ok()?;
            let mut buf = Vec::new();
            file.take(limit.saturating_add(1))
                .read_to_end(&mut buf)
                .ok()?;
            if (buf.len() as u64) > limit {
                return None;
            }
            let len = buf.len() as u64;
            Some((crate::checkpoint::sha256(&buf), len))
        }
    }
}

/// Read `path` and its `DiskStat` from the same open file descriptor, returning
/// `Some((stat, sha256, bytes_read))` only when metadata before and after the
/// read agree with `bytes_read == stat.len`. Prevents pairing a stale pre-write
/// or mid-truncate `DiskStat` with newer content bytes.
fn read_consistent_stat_and_sha256(
    path: &Path,
    max_bytes: Option<u64>,
) -> Option<(DiskStat, [u8; 32], u64)> {
    use std::io::Read;
    let file = File::open(path).ok()?;
    let stat_before = DiskStat::from_metadata(&file.metadata().ok()?);
    if !stat_before.is_file {
        return None;
    }
    if let Some(limit) = max_bytes {
        if stat_before.len > limit {
            return None;
        }
    }
    let mut buf = Vec::with_capacity(stat_before.len.min(1024 * 1024) as usize);
    match max_bytes {
        None => {
            (&file).read_to_end(&mut buf).ok()?;
        }
        Some(limit) => {
            (&file)
                .take(limit.saturating_add(1))
                .read_to_end(&mut buf)
                .ok()?;
            if (buf.len() as u64) > limit {
                return None;
            }
        }
    }
    let stat_after = DiskStat::from_metadata(&file.metadata().ok()?);
    let len = buf.len() as u64;
    if stat_before != stat_after || len != stat_after.len {
        return None;
    }
    Some((stat_after, crate::checkpoint::sha256(&buf), len))
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DiskFileFingerprint {
    Absent,
    Present {
        stat: DiskStat,
        sha256: Option<[u8; 32]>,
    },
}

impl DiskFileFingerprint {
    fn exists(&self) -> bool {
        matches!(self, Self::Present { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiskWatchSnapshot {
    entries: BTreeMap<PathBuf, DiskFileFingerprint>,
}

impl DiskWatchSnapshot {
    pub(crate) fn capture(main_entry: &Path, deps: &[PathBuf]) -> Self {
        Self::capture_with_budget(main_entry, deps, MAX_WATCH_HASH_BYTES)
    }

    pub(crate) fn capture_with_budget(
        main_entry: &Path,
        deps: &[PathBuf],
        hash_budget: u64,
    ) -> Self {
        let mut all = BTreeSet::new();
        all.insert(main_entry.to_path_buf());
        for dep in deps {
            if all.len() >= MAX_WATCHED_FILES {
                break;
            }
            all.insert(dep.clone());
        }

        // Pass 1: cheap stat() for every watched path.
        let mut entries: BTreeMap<PathBuf, DiskFileFingerprint> = BTreeMap::new();
        let mut non_main_candidates: Vec<(u64, PathBuf)> = Vec::new();
        let mut main_stat: Option<DiskStat> = None;

        for path in all {
            match DiskStat::capture(&path) {
                None => {
                    entries.insert(path, DiskFileFingerprint::Absent);
                }
                Some(stat) => {
                    if path == main_entry {
                        main_stat = Some(stat);
                    } else if stat.is_file {
                        non_main_candidates.push((stat.len, path.clone()));
                    }
                    entries.insert(path, DiskFileFingerprint::Present { stat, sha256: None });
                }
            }
        }

        // Pass 2: always hash main_entry (single primary source file), then
        // allocate the shared non-main hash_budget deterministically smallest-
        // files-first so small source/aux files stay digest-tracked even when
        // large binary assets exceed the budget.
        if let Some(stat) = main_stat {
            if stat.is_file {
                let consistent = read_consistent_stat_and_sha256(main_entry, None)
                    .or_else(|| read_consistent_stat_and_sha256(main_entry, None));
                if let Some((consistent_stat, digest, _)) = consistent {
                    entries.insert(
                        main_entry.to_path_buf(),
                        DiskFileFingerprint::Present {
                            stat: consistent_stat,
                            sha256: Some(digest),
                        },
                    );
                }
            }
        }

        non_main_candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let mut remaining_budget = hash_budget;
        for (len, path) in non_main_candidates {
            if len > remaining_budget {
                continue;
            }
            if let Some((consistent_stat, digest, bytes_read)) =
                read_consistent_stat_and_sha256(&path, Some(remaining_budget))
            {
                if bytes_read == len {
                    remaining_budget = remaining_budget.saturating_sub(len);
                    entries.insert(
                        path,
                        DiskFileFingerprint::Present {
                            stat: consistent_stat,
                            sha256: Some(digest),
                        },
                    );
                }
            }
        }

        debug_assert!(
            entries
                .iter()
                .filter(|(p, _)| p.as_path() != main_entry)
                .filter_map(|(_, fp)| match fp {
                    DiskFileFingerprint::Present {
                        stat,
                        sha256: Some(_),
                    } => Some(stat.len),
                    _ => None,
                })
                .sum::<u64>()
                <= hash_budget
        );

        Self { entries }
    }

    fn main_exists(&self, main_entry: &Path) -> bool {
        self.entries
            .get(main_entry)
            .is_some_and(DiskFileFingerprint::exists)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum BaselineEntry {
    Absent,
    NoReadableShadow,
    /// Known-dirty entry (e.g. a newly discovered file whose size already
    /// diverged from its event-time `Observation::Stat` length mid-render).
    Changed,
    /// Event-time stat metadata from `Observation::Stat` for a newly discovered
    /// file that is either stat-only or larger than the hash budget.
    ObservedStat(ObservedStat),
    /// Exact content digest read by TeX during an attempt for a newly
    /// discovered dependency that was not yet in `pre_inputs`, together with
    /// the budget reservation accounted for in `WatchBaseline::hash_budget`.
    ObservedBytes {
        sha256: [u8; 32],
        max_budget_len: u64,
    },
    /// Full pre-attempt (or post-own-commit) disk fingerprint.
    Captured(DiskFileFingerprint),
}

fn entry_budget_cost(path: &Path, entry: &BaselineEntry, main_entry: &Path) -> u64 {
    if path == main_entry {
        return 0;
    }
    match entry {
        BaselineEntry::Captured(DiskFileFingerprint::Present {
            stat,
            sha256: Some(_),
        }) => stat.len,
        BaselineEntry::ObservedBytes { max_budget_len, .. } => *max_budget_len,
        _ => 0,
    }
}

/// Pre-attempt input baseline maintained across watch iterations.
///
/// Every non-own-written input retains its **pre-attempt** fingerprint (or
/// event-time observed digest/stat for newly discovered dependencies) so edits
/// that land during initial build, prime pass, fast render, tail commit, or a
/// failed attempt are never swallowed, while stable errors settle once without
/// spinning.
///
/// **Unified Hash Budget Invariant**: across all non-`main_entry` entries in a
/// `WatchBaseline`, the sum of lengths of digest-tracked entries
/// (`Captured { sha256: Some(_) }` plus `ObservedBytes`) is always
/// `<= self.hash_budget`. `after_attempt` uses ONLY the remaining shared budget
/// (never a fresh private budget), and `matches_current_disk` checks stat-only
/// entries (`sha256: None`) by stat metadata alone without hashing them — so
/// digest availability alone never causes a false mismatch or spin, while every
/// tracked digest is guaranteed to be verified within `self.hash_budget` even
/// when file metadata is unchanged.
#[derive(Clone, Debug)]
pub(crate) struct WatchBaseline {
    entries: BTreeMap<PathBuf, BaselineEntry>,
    hash_budget: u64,
    stale_warm_local_world: bool,
}

impl Default for WatchBaseline {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            hash_budget: MAX_WATCH_HASH_BYTES,
            stale_warm_local_world: false,
        }
    }
}

/// Result of checking tracked baseline entries against disk while distinguishing
/// completed paths from uncompleted paths without hashing unchanged files once
/// any stat mismatch already determines the outcome.
#[cfg(any(target_os = "linux", test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BaselineChangeCheck {
    /// Disk matches every tracked baseline entry.
    Unchanged,
    /// At least one tracked entry changed and every stat-changed entry is
    /// covered by the caller's completed set (or a completed entry's digest
    /// changed while all stats matched).
    Ready,
    /// At least one tracked entry changed that is not in the completed set.
    Uncompleted(Vec<PathBuf>),
}

impl WatchBaseline {
    fn from_snapshot_with_budget(snap: &DiskWatchSnapshot, hash_budget: u64) -> Self {
        let entries = snap
            .entries
            .iter()
            .map(|(p, fp)| (p.clone(), BaselineEntry::Captured(fp.clone())))
            .collect();
        Self {
            entries,
            hash_budget,
            stale_warm_local_world: false,
        }
    }

    pub(crate) fn after_attempt(
        pre_inputs: &DiskWatchSnapshot,
        facts: &AttemptWatchFacts,
        main_entry: &Path,
    ) -> Self {
        Self::after_attempt_with_budget(pre_inputs, facts, main_entry, MAX_WATCH_HASH_BYTES)
    }

    pub(crate) fn after_attempt_with_budget(
        pre_inputs: &DiskWatchSnapshot,
        facts: &AttemptWatchFacts,
        main_entry: &Path,
        hash_budget: u64,
    ) -> Self {
        let mut own_written: BTreeSet<PathBuf> = BTreeSet::new();
        for path in &facts.own_written_paths {
            if path != main_entry {
                own_written.insert(path.clone());
                if let Ok(canon) = std::fs::canonicalize(path) {
                    if canon != main_entry {
                        own_written.insert(canon);
                    }
                }
            }
        }

        let mut entries: BTreeMap<PathBuf, BaselineEntry> = BTreeMap::new();
        let mut used_budget: u64 = 0;
        let mut deferred_disk_capture: BTreeSet<PathBuf> = BTreeSet::new();

        // 1. Keep pre-attempt fingerprints verbatim for every existing watched
        //    input NOT written by our own successful commit, accounting for
        //    their already-committed hash budget.
        for (path, pre_fp) in &pre_inputs.entries {
            if entries.len() + deferred_disk_capture.len() >= MAX_WATCHED_FILES {
                break;
            }
            if own_written.contains(path) {
                deferred_disk_capture.insert(path.clone());
            } else {
                let entry = BaselineEntry::Captured(pre_fp.clone());
                used_budget =
                    used_budget.saturating_add(entry_budget_cost(path, &entry, main_entry));
                entries.insert(path.clone(), entry);
            }
        }

        // If pre_inputs ever exceeded hash_budget (defensive), demote largest
        // non-main Captured digests to stat-only while keeping full stat.
        if used_budget > hash_budget {
            let excess = used_budget - hash_budget;
            let freed = demote_largest_captured_digests(&mut entries, main_entry, 0, excess);
            used_budget = used_budget.saturating_sub(freed);
        }
        let mut remaining_budget = hash_budget.saturating_sub(used_budget);

        // 2. Fold in newly discovered dependencies using event-time facts from
        //    the attempt's ObservationLedger (never blindly adopting a newer
        //    post-render disk save).
        let mut newly_observed_bytes: Vec<(PathBuf, [u8; 32], Option<ObservedStat>)> = Vec::new();
        for (path, fact) in &facts.observed_inputs {
            // The resolver checked readability even if this slot was already
            // watched. Keep that condition across saves, including chmod changes
            // that cannot be detected from length, mtime and inode alone.
            if path != main_entry && matches!(fact, ObservedInputFact::NoReadableShadow) {
                if let Some(entry) = entries.get_mut(path) {
                    *entry = BaselineEntry::NoReadableShadow;
                    continue;
                }
            }
            if entries.contains_key(path) || deferred_disk_capture.contains(path) {
                continue;
            }
            if entries.len() + deferred_disk_capture.len() + newly_observed_bytes.len()
                >= MAX_WATCHED_FILES
            {
                break;
            }
            if own_written.contains(path) {
                deferred_disk_capture.insert(path.clone());
                continue;
            }
            match fact {
                ObservedInputFact::Changed => {
                    entries.insert(path.clone(), BaselineEntry::Changed);
                }
                ObservedInputFact::Bytes { sha256, stat } => {
                    newly_observed_bytes.push((path.clone(), *sha256, *stat));
                }
                ObservedInputFact::Stat(obs_stat) => {
                    entries.insert(path.clone(), BaselineEntry::ObservedStat(*obs_stat));
                }
                ObservedInputFact::NoReadableShadow => {
                    entries.insert(path.clone(), BaselineEntry::NoReadableShadow);
                }
                ObservedInputFact::Absent => {
                    entries.insert(path.clone(), BaselineEntry::Absent);
                }
                ObservedInputFact::StatOnly => {
                    deferred_disk_capture.insert(path.clone());
                }
            }
        }

        // Place newly discovered ObservedBytes smallest-first so small newly
        // included .tex/.sty files always receive digest tracking even when
        // large assets already filled the pre-attempt budget.
        let mut staged_obs: Vec<(u64, PathBuf, [u8; 32], Option<ObservedStat>, Option<DiskStat>)> =
            newly_observed_bytes
                .into_iter()
                .map(|(path, sha256, obs_stat)| {
                    let disk_stat = DiskStat::capture(&path);
                    let len = disk_stat.map_or(0, |s| s.len);
                    (len, path, sha256, obs_stat, disk_stat)
                })
                .collect();
        staged_obs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        for (len, path, sha256, obs_stat, disk_stat) in staged_obs {
            let Some(stat) = disk_stat else {
                // Vanished mid-render: keep ObservedBytes with 0 budget so
                // matches_current_disk immediately flags the missing file.
                entries.insert(
                    path,
                    BaselineEntry::ObservedBytes {
                        sha256,
                        max_budget_len: 0,
                    },
                );
                continue;
            };
            if let Some(obs) = obs_stat {
                if !obs.matches(stat) {
                    entries.insert(path, BaselineEntry::Changed);
                    continue;
                }
            }
            if path == main_entry {
                entries.insert(
                    path,
                    BaselineEntry::ObservedBytes {
                        sha256,
                        max_budget_len: 0,
                    },
                );
                continue;
            }
            if !stat.is_file {
                entries.insert(path, BaselineEntry::Changed);
                continue;
            }
            if len <= hash_budget {
                if len > remaining_budget {
                    let needed = len - remaining_budget;
                    let available_strictly_larger: u64 = entries
                        .iter()
                        .filter(|(p, _)| p.as_path() != main_entry)
                        .filter_map(|(_, e)| match e {
                            BaselineEntry::Captured(DiskFileFingerprint::Present {
                                stat,
                                sha256: Some(_),
                            }) if stat.len > len => Some(stat.len),
                            _ => None,
                        })
                        .sum();
                    if available_strictly_larger >= needed {
                        let freed =
                            demote_largest_captured_digests(&mut entries, main_entry, len, needed);
                        remaining_budget = remaining_budget.saturating_add(freed);
                    }
                }
                if len <= remaining_budget {
                    remaining_budget = remaining_budget.saturating_sub(len);
                    entries.insert(
                        path,
                        BaselineEntry::ObservedBytes {
                            sha256,
                            max_budget_len: len,
                        },
                    );
                    continue;
                }
            }
            // Over-budget newly discovered file: keep event-time ObservedStat
            // when available, else stat-only disk fingerprint (bounded, no spin).
            let fallback = match obs_stat {
                Some(obs) => BaselineEntry::ObservedStat(obs),
                None => BaselineEntry::Captured(DiskFileFingerprint::Present {
                    stat,
                    sha256: None,
                }),
            };
            entries.insert(path, fallback);
        }

        // 3. Capture own-written outputs (e.g. main.aux) and newly discovered
        //    StatOnly paths using ONLY the remaining shared budget (smallest-
        //    files-first), NEVER a fresh private budget.
        let mut deferred_present: Vec<(u64, PathBuf, DiskStat)> = Vec::new();
        for path in deferred_disk_capture {
            match DiskStat::capture(&path) {
                None => {
                    entries.insert(path, BaselineEntry::Captured(DiskFileFingerprint::Absent));
                }
                Some(stat) => {
                    if stat.is_file {
                        deferred_present.push((stat.len, path.clone(), stat));
                    }
                    entries.insert(
                        path,
                        BaselineEntry::Captured(DiskFileFingerprint::Present {
                            stat,
                            sha256: None,
                        }),
                    );
                }
            }
        }
        deferred_present.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for (len, path, stat) in deferred_present {
            if len > remaining_budget {
                continue;
            }
            if let Some((digest, bytes_read)) = read_sha256_bounded(&path, Some(remaining_budget)) {
                if bytes_read == len {
                    remaining_budget = remaining_budget.saturating_sub(len);
                    entries.insert(
                        path,
                        BaselineEntry::Captured(DiskFileFingerprint::Present {
                            stat,
                            sha256: Some(digest),
                        }),
                    );
                }
            }
        }

        debug_assert!(
            entries
                .iter()
                .map(|(p, e)| entry_budget_cost(p, e, main_entry))
                .sum::<u64>()
                <= hash_budget
        );

        Self {
            entries,
            hash_budget,
            stale_warm_local_world: facts.stale_warm_local_world,
        }
    }

    pub(crate) fn matches_current_disk(&self, main_entry: &Path) -> bool {
        self.matches_current_disk_counting(main_entry).0
    }

    /// Check tracked baseline entries against disk relative to `is_completed`,
    /// returning `(outcome, non_main_bytes_hashed)`.
    ///
    /// Pass 1 runs cheap `stat()` checks across all tracked entries:
    /// - If any uncompleted entry's stat/presence changed, returns
    ///   `BaselineChangeCheck::Uncompleted(..)` immediately with 0 bytes hashed.
    /// - If no uncompleted entry's stat changed and at least one completed entry's
    ///   stat changed, returns `BaselineChangeCheck::Ready` immediately with 0
    ///   bytes hashed (avoiding re-hashing large unchanged dependencies on normal
    ///   saves).
    ///
    /// Pass 2 runs only when every entry's `stat()` matched (e.g. a same-stat
    /// in-place overwrite preserving nanosecond mtime, or a stale completion
    /// event on unchanged disk), checking completed digests first and then
    /// uncompleted digests within `self.hash_budget`.
    #[cfg(any(target_os = "linux", test))]
    pub(crate) fn check_changes_against_completed_counting<F>(
        &self,
        main_entry: &Path,
        mut is_completed: F,
    ) -> (BaselineChangeCheck, u64)
    where
        F: FnMut(&Path) -> bool,
    {
        let mut any_completed_changed = false;
        let mut uncompleted_changed: Vec<PathBuf> = Vec::new();
        let mut completed_to_hash: Vec<(&Path, DiskStat, [u8; 32], bool)> = Vec::new();
        let mut uncompleted_to_hash: Vec<(&Path, DiskStat, [u8; 32], bool)> = Vec::new();

        for (path, expected) in &self.entries {
            let completed = is_completed(path);
            let mut record_mismatch = || {
                if completed {
                    any_completed_changed = true;
                } else {
                    uncompleted_changed.push(path.clone());
                }
            };
            match expected {
                BaselineEntry::Changed => record_mismatch(),
                BaselineEntry::NoReadableShadow => {
                    if crate::host::readable_input(path) {
                        record_mismatch();
                    }
                }
                BaselineEntry::Absent | BaselineEntry::Captured(DiskFileFingerprint::Absent) => {
                    if DiskStat::capture(path).is_some() {
                        record_mismatch();
                    }
                }
                BaselineEntry::ObservedStat(obs_stat) => {
                    let Some(actual) = DiskStat::capture(path) else {
                        record_mismatch();
                        continue;
                    };
                    if !obs_stat.matches(actual) {
                        record_mismatch();
                    }
                }
                BaselineEntry::Captured(DiskFileFingerprint::Present {
                    stat: exp_stat,
                    sha256: exp_sha,
                }) => {
                    let Some(actual) = DiskStat::capture(path) else {
                        record_mismatch();
                        continue;
                    };
                    if actual != *exp_stat {
                        record_mismatch();
                        continue;
                    }
                    if let Some(expected_sha) = exp_sha {
                        let item = (path.as_path(), actual, *expected_sha, path == main_entry);
                        if completed {
                            completed_to_hash.push(item);
                        } else {
                            uncompleted_to_hash.push(item);
                        }
                    }
                }
                BaselineEntry::ObservedBytes { sha256, .. } => {
                    let Some(actual) = DiskStat::capture(path) else {
                        record_mismatch();
                        continue;
                    };
                    if !actual.is_file {
                        record_mismatch();
                        continue;
                    }
                    let item = (path.as_path(), actual, *sha256, path == main_entry);
                    if completed {
                        completed_to_hash.push(item);
                    } else {
                        uncompleted_to_hash.push(item);
                    }
                }
            }
        }

        if !uncompleted_changed.is_empty() {
            return (BaselineChangeCheck::Uncompleted(uncompleted_changed), 0);
        }
        if any_completed_changed {
            return (BaselineChangeCheck::Ready, 0);
        }

        // Pass 2: all stats matched. Check completed entries' digests first so a
        // same-stat save on main.tex short-circuits before hashing large
        // unchanged dependencies, while still honoring self.hash_budget across
        // all non-main entries.
        let mut remaining_budget = self.hash_budget;
        let mut non_main_bytes_hashed: u64 = 0;

        for (path, actual_stat, expected_sha, is_main) in completed_to_hash {
            if is_main {
                let Some((actual_sha, _)) = read_sha256_bounded(path, None) else {
                    return (BaselineChangeCheck::Ready, non_main_bytes_hashed);
                };
                if actual_sha != expected_sha {
                    return (BaselineChangeCheck::Ready, non_main_bytes_hashed);
                }
            } else {
                if actual_stat.len > remaining_budget {
                    return (BaselineChangeCheck::Ready, non_main_bytes_hashed);
                }
                let Some((actual_sha, bytes_read)) =
                    read_sha256_bounded(path, Some(remaining_budget))
                else {
                    return (BaselineChangeCheck::Ready, non_main_bytes_hashed);
                };
                non_main_bytes_hashed = non_main_bytes_hashed.saturating_add(bytes_read);
                remaining_budget = remaining_budget.saturating_sub(bytes_read);
                if actual_sha != expected_sha {
                    return (BaselineChangeCheck::Ready, non_main_bytes_hashed);
                }
            }
        }

        for (path, actual_stat, expected_sha, is_main) in uncompleted_to_hash {
            if is_main {
                let Some((actual_sha, _)) = read_sha256_bounded(path, None) else {
                    uncompleted_changed.push(path.to_path_buf());
                    continue;
                };
                if actual_sha != expected_sha {
                    uncompleted_changed.push(path.to_path_buf());
                }
            } else {
                if actual_stat.len > remaining_budget {
                    uncompleted_changed.push(path.to_path_buf());
                    continue;
                }
                let Some((actual_sha, bytes_read)) =
                    read_sha256_bounded(path, Some(remaining_budget))
                else {
                    uncompleted_changed.push(path.to_path_buf());
                    continue;
                };
                non_main_bytes_hashed = non_main_bytes_hashed.saturating_add(bytes_read);
                remaining_budget = remaining_budget.saturating_sub(bytes_read);
                if actual_sha != expected_sha {
                    uncompleted_changed.push(path.to_path_buf());
                }
            }
        }

        if !uncompleted_changed.is_empty() {
            return (
                BaselineChangeCheck::Uncompleted(uncompleted_changed),
                non_main_bytes_hashed,
            );
        }

        if self.stale_warm_local_world {
            return (BaselineChangeCheck::Ready, non_main_bytes_hashed);
        }

        (BaselineChangeCheck::Unchanged, non_main_bytes_hashed)
    }

    #[cfg(any(target_os = "linux", test))]
    pub(crate) fn check_changes_against_completed<F>(
        &self,
        main_entry: &Path,
        is_completed: F,
    ) -> BaselineChangeCheck
    where
        F: FnMut(&Path) -> bool,
    {
        self.check_changes_against_completed_counting(main_entry, is_completed)
            .0
    }

    /// Compare the baseline against current disk state and return
    /// `(matches, non_main_bytes_hashed)`.
    pub(crate) fn matches_current_disk_counting(&self, main_entry: &Path) -> (bool, u64) {
        if self.stale_warm_local_world {
            return (false, 0);
        }
        let mut to_hash: Vec<(&Path, DiskStat, [u8; 32], bool)> = Vec::new();

        // Pass 1: cheap stat() check for every entry. Stat-only entries
        // (`sha256: None`) are verified here with 0 bytes hashed so digest
        // availability alone never causes a false mismatch.
        for (path, expected) in &self.entries {
            match expected {
                BaselineEntry::Changed => return (false, 0),
                BaselineEntry::NoReadableShadow => {
                    if crate::host::readable_input(path) {
                        return (false, 0);
                    }
                }
                BaselineEntry::Absent | BaselineEntry::Captured(DiskFileFingerprint::Absent) => {
                    if DiskStat::capture(path).is_some() {
                        return (false, 0);
                    }
                }
                BaselineEntry::ObservedStat(obs_stat) => {
                    let Some(actual) = DiskStat::capture(path) else {
                        return (false, 0);
                    };
                    if !obs_stat.matches(actual) {
                        return (false, 0);
                    }
                }
                BaselineEntry::Captured(DiskFileFingerprint::Present {
                    stat: exp_stat,
                    sha256: exp_sha,
                }) => {
                    let Some(actual) = DiskStat::capture(path) else {
                        return (false, 0);
                    };
                    if actual != *exp_stat {
                        return (false, 0);
                    }
                    if let Some(expected_sha) = exp_sha {
                        to_hash.push((path.as_path(), actual, *expected_sha, path == main_entry));
                    }
                }
                BaselineEntry::ObservedBytes { sha256, .. } => {
                    let Some(actual) = DiskStat::capture(path) else {
                        return (false, 0);
                    };
                    if !actual.is_file {
                        return (false, 0);
                    }
                    to_hash.push((path.as_path(), actual, *sha256, path == main_entry));
                }
            }
        }

        // Pass 2: verify every tracked digest within self.hash_budget. By the
        // unified Budget Invariant, all unchanged non-main entries fit inside
        // self.hash_budget; an entry exceeding remaining_budget can only occur
        // if an ObservedBytes file grew on disk since after_attempt.
        let mut remaining_budget = self.hash_budget;
        let mut non_main_bytes_hashed: u64 = 0;
        for (path, actual_stat, expected_sha, is_main) in to_hash {
            if is_main {
                let Some((actual_sha, _)) = read_sha256_bounded(path, None) else {
                    return (false, non_main_bytes_hashed);
                };
                if actual_sha != expected_sha {
                    return (false, non_main_bytes_hashed);
                }
            } else {
                if actual_stat.len > remaining_budget {
                    return (false, non_main_bytes_hashed);
                }
                let Some((actual_sha, bytes_read)) =
                    read_sha256_bounded(path, Some(remaining_budget))
                else {
                    return (false, non_main_bytes_hashed);
                };
                non_main_bytes_hashed = non_main_bytes_hashed.saturating_add(bytes_read);
                remaining_budget = remaining_budget.saturating_sub(bytes_read);
                if actual_sha != expected_sha {
                    return (false, non_main_bytes_hashed);
                }
            }
        }

        (true, non_main_bytes_hashed)
    }

    #[cfg(test)]
    pub(crate) fn has_tracked_digest(&self, path: &Path) -> bool {
        matches!(
            self.entries.get(path),
            Some(
                BaselineEntry::Captured(DiskFileFingerprint::Present {
                    sha256: Some(_),
                    ..
                }) | BaselineEntry::ObservedBytes { .. }
            )
        )
    }

    #[cfg(test)]
    pub(crate) fn budgeted_hash_bytes(&self, main_entry: &Path) -> u64 {
        self.entries
            .iter()
            .map(|(p, e)| entry_budget_cost(p, e, main_entry))
            .sum()
    }
}

/// Demote the largest non-main `Captured { sha256: Some(_) }` entries strictly
/// larger than `min_len_exclusive` to `sha256: None` (preserving their full
/// pre-attempt stat metadata) until at least `target_bytes` of budget are freed.
fn demote_largest_captured_digests(
    entries: &mut BTreeMap<PathBuf, BaselineEntry>,
    main_entry: &Path,
    min_len_exclusive: u64,
    target_bytes: u64,
) -> u64 {
    let mut victims: Vec<(u64, PathBuf)> = entries
        .iter()
        .filter(|(p, _)| p.as_path() != main_entry)
        .filter_map(|(p, e)| match e {
            BaselineEntry::Captured(DiskFileFingerprint::Present {
                stat,
                sha256: Some(_),
            }) if stat.len > min_len_exclusive => Some((stat.len, p.clone())),
            _ => None,
        })
        .collect();
    victims.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    let mut freed = 0u64;
    for (len, path) in victims {
        if freed >= target_bytes {
            break;
        }
        if let Some(BaselineEntry::Captured(DiskFileFingerprint::Present { sha256, .. })) =
            entries.get_mut(&path)
        {
            if sha256.take().is_some() {
                freed = freed.saturating_add(len);
            }
        }
    }
    freed
}

/// Outcome of one watch cycle executed by [`WatchLoopState`].
#[derive(Debug)]
pub(crate) enum WatchStepOutcome {
    Ok(PreviewReport),
    Error {
        revision: u64,
        error: PreviewRunError,
        superseded_by_concurrent_edit: bool,
    },
    SourceMissing {
        next_revision: u64,
    },
}

/// Testable watch-loop coordinator that owns the pre-attempt input baseline and
/// drives initial, prime, and incremental watch steps without swallowing saves
/// or spinning on stable errors.
pub(crate) struct WatchLoopState {
    main_entry: PathBuf,
    baseline: WatchBaseline,
    hash_budget: u64,
}

impl WatchLoopState {
    pub(crate) fn new(main_entry: PathBuf) -> Self {
        Self::with_hash_budget(main_entry, MAX_WATCH_HASH_BYTES)
    }

    pub(crate) fn with_hash_budget(main_entry: PathBuf, hash_budget: u64) -> Self {
        Self {
            main_entry,
            baseline: WatchBaseline {
                entries: BTreeMap::new(),
                hash_budget,
                stale_warm_local_world: false,
            },
            hash_budget,
        }
    }

    pub(crate) fn baseline(&self) -> &WatchBaseline {
        &self.baseline
    }

    pub(crate) fn has_pending_change(&self) -> bool {
        !self.baseline.matches_current_disk(&self.main_entry)
    }

    /// Execute the initial watch pass (and optional one-time warm-pool prime
    /// when a brand-new LaTeX document created `.aux`), keeping pre-attempt
    /// fingerprints so saves arriving during pass 1 or prime trigger immediate
    /// re-render.
    pub(crate) fn run_initial(&mut self, runner: &mut PreviewRunner) -> WatchStepOutcome {
        let deps = runner.watched_deps_vec();
        let pre_inputs =
            DiskWatchSnapshot::capture_with_budget(&self.main_entry, &deps, self.hash_budget);
        let result = runner.render_revision();
        let facts = runner.last_attempt_facts().clone();
        self.baseline = WatchBaseline::after_attempt_with_budget(
            &pre_inputs,
            &facts,
            &self.main_entry,
            self.hash_budget,
        );

        match result {
            Ok(mut report) => {
                // Only run the optional prime pass if no newer edit already
                // arrived during pass 1; otherwise let the watch loop render
                // the newer revision directly (which will now see the new .aux).
                if runner.needs_watch_pool_prime() && !self.has_pending_change() {
                    let prime_deps = runner.watched_deps_vec();
                    let prime_pre = DiskWatchSnapshot::capture_with_budget(
                        &self.main_entry,
                        &prime_deps,
                        self.hash_budget,
                    );
                    let prime_res = runner.run_watch_pool_prime();
                    let prime_facts = runner.last_attempt_facts().clone();
                    self.baseline = WatchBaseline::after_attempt_with_budget(
                        &prime_pre,
                        &prime_facts,
                        &self.main_entry,
                        self.hash_budget,
                    );
                    if let Ok(prime_report) = prime_res {
                        report = prime_report;
                    }
                }
                WatchStepOutcome::Ok(report)
            }
            Err(error) => {
                let superseded = matches!(
                    error,
                    PreviewRunError::TailCommit(_) | PreviewRunError::PageOnlyFreshness(_)
                ) && self.has_pending_change();
                WatchStepOutcome::Error {
                    revision: runner.revision(),
                    error,
                    superseded_by_concurrent_edit: superseded,
                }
            }
        }
    }

    /// Execute one subsequent watch step using pre-attempt input fingerprints.
    pub(crate) fn run_next_step(&mut self, runner: &mut PreviewRunner) -> WatchStepOutcome {
        let deps = runner.watched_deps_vec();
        let pre_inputs =
            DiskWatchSnapshot::capture_with_budget(&self.main_entry, &deps, self.hash_budget);
        if !pre_inputs.main_exists(&self.main_entry) {
            self.baseline =
                WatchBaseline::from_snapshot_with_budget(&pre_inputs, self.hash_budget);
            return WatchStepOutcome::SourceMissing {
                next_revision: runner.revision() + 1,
            };
        }

        let result = runner.render_revision();
        let facts = runner.last_attempt_facts().clone();
        self.baseline = WatchBaseline::after_attempt_with_budget(
            &pre_inputs,
            &facts,
            &self.main_entry,
            self.hash_budget,
        );

        match result {
            Ok(report) => WatchStepOutcome::Ok(report),
            Err(error) => {
                let superseded = matches!(
                    error,
                    PreviewRunError::TailCommit(_) | PreviewRunError::PageOnlyFreshness(_)
                ) && self.has_pending_change();
                WatchStepOutcome::Error {
                    revision: runner.revision(),
                    error,
                    superseded_by_concurrent_edit: superseded,
                }
            }
        }
    }
}

enum WatchWait {
    Changed,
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
#[derive(Default, Debug)]
pub(crate) struct WatchEventState {
    /// Watched paths with an active incomplete write, mapped to the per-path
    /// deadline when coalescing for that path expires.
    incomplete: BTreeMap<PathBuf, Instant>,
    /// Watched paths that received a completion event (`IN_CLOSE_WRITE` or
    /// `IN_MOVED_TO`) and have no newer incomplete event.
    completed: BTreeSet<PathBuf>,
    /// Set on queue overflow or watched-directory removal/move; triggers bounded
    /// snapshot-stability coalescing.
    uncertain: bool,
    uncertain_deadline: Option<Instant>,
    /// Hard total cap for the current coalescing episode so staggered writes
    /// across many paths can never starve rendering indefinitely.
    episode_cap: Option<Instant>,
}

#[cfg(target_os = "linux")]
impl WatchEventState {
    #[cfg(test)]
    pub(crate) fn record_event(
        &mut self,
        path: Option<PathBuf>,
        mask: u32,
        watched: &BTreeSet<PathBuf>,
    ) {
        self.record_event_at(path, mask, watched, Instant::now());
    }

    pub(crate) fn record_event_at(
        &mut self,
        path: Option<PathBuf>,
        mask: u32,
        watched: &BTreeSet<PathBuf>,
        now: Instant,
    ) {
        const UNCERTAIN_MASK: u32 =
            libc::IN_Q_OVERFLOW | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED;
        const COMPLETE_MASK: u32 = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO;
        const INCOMPLETE_MASK: u32 =
            libc::IN_MODIFY | libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_FROM | libc::IN_ATTRIB;

        if mask & UNCERTAIN_MASK != 0 {
            self.uncertain = true;
            let cap = *self
                .episode_cap
                .get_or_insert_with(|| now + Duration::from_millis(MAX_TOTAL_COALESCE_MS));
            self.uncertain_deadline.get_or_insert_with(|| {
                (now + Duration::from_millis(INCOMPLETE_WRITE_COALESCE_MS)).min(cap)
            });
            return;
        }
        let Some(path) = path else {
            return;
        };
        if !watched.contains(&path) {
            return;
        }

        if mask & COMPLETE_MASK != 0 {
            self.incomplete.remove(&path);
            self.completed.insert(path);
        } else if mask & INCOMPLETE_MASK != 0 {
            self.completed.remove(&path);
            self.mark_incomplete_with_grace(
                path,
                Duration::from_millis(INCOMPLETE_WRITE_COALESCE_MS),
                now,
            );
        }

        if !self.needs_coalesce() {
            self.episode_cap = None;
            self.uncertain_deadline = None;
        }
    }

    pub(crate) fn mark_incomplete_with_grace(&mut self, path: PathBuf, grace: Duration, now: Instant) {
        let cap = *self
            .episode_cap
            .get_or_insert_with(|| now + Duration::from_millis(MAX_TOTAL_COALESCE_MS));
        let deadline = (now + grace).min(cap);
        self.incomplete.entry(path).or_insert(deadline);
    }

    pub(crate) fn is_ready_immediately(&self) -> bool {
        !self.uncertain && self.incomplete.is_empty() && !self.completed.is_empty()
    }

    pub(crate) fn has_completed(&self, path: &Path) -> bool {
        if self.completed.is_empty() {
            return false;
        }
        if self.completed.contains(path) {
            return true;
        }
        std::fs::canonicalize(path)
            .ok()
            .is_some_and(|canon| self.completed.contains(&canon))
    }

    pub(crate) fn all_changed_completed(&self, changed: &[PathBuf]) -> bool {
        !self.uncertain
            && self.incomplete.is_empty()
            && !changed.is_empty()
            && changed.iter().all(|path| self.has_completed(path))
    }

    pub(crate) fn needs_coalesce(&self) -> bool {
        self.uncertain || !self.incomplete.is_empty()
    }

    /// Earliest active coalescing deadline (either an individual path deadline,
    /// the uncertain deadline, or the hard episode cap).
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        let mut earliest: Option<Instant> = None;
        for &d in self.incomplete.values() {
            earliest = Some(match earliest {
                Some(cur) => cur.min(d),
                None => d,
            });
        }
        if self.uncertain {
            if let Some(d) = self.uncertain_deadline {
                earliest = Some(match earliest {
                    Some(cur) => cur.min(d),
                    None => d,
                });
            }
        }
        if let (Some(e), Some(cap)) = (earliest, self.episode_cap) {
            Some(e.min(cap))
        } else {
            earliest
        }
    }

    /// Expire any per-path deadlines (or the episode cap) reached by `now`.
    /// Returns `true` when at least one deadline expired and no coalescing
    /// remains pending.
    pub(crate) fn expire_deadlines(&mut self, now: Instant) -> bool {
        let had_coalesce = self.needs_coalesce();
        if !had_coalesce {
            self.episode_cap = None;
            self.uncertain_deadline = None;
            return false;
        }
        if self.episode_cap.is_some_and(|cap| now >= cap) {
            self.incomplete.clear();
            self.uncertain = false;
            self.uncertain_deadline = None;
            self.episode_cap = None;
            return true;
        }
        let expired: Vec<PathBuf> = self
            .incomplete
            .iter()
            .filter_map(|(path, &deadline)| (now >= deadline).then(|| path.clone()))
            .collect();
        for path in expired {
            self.incomplete.remove(&path);
        }
        if self.uncertain && self.uncertain_deadline.is_some_and(|d| now >= d) {
            self.uncertain = false;
            self.uncertain_deadline = None;
        }
        if !self.needs_coalesce() {
            self.episode_cap = None;
            return true;
        }
        false
    }

    fn clear_idle_completed(&mut self) {
        self.completed.clear();
        if !self.needs_coalesce() {
            self.episode_cap = None;
            self.uncertain_deadline = None;
        }
    }
}

#[cfg(target_os = "linux")]
fn build_watched_path_set(main_entry: &Path, deps: &[PathBuf]) -> BTreeSet<PathBuf> {
    let mut set = BTreeSet::new();
    let mut insert_with_canon = |path: &Path| {
        if set.len() < MAX_WATCHED_FILES * 2 {
            set.insert(path.to_path_buf());
        }
        if let Ok(canon) = std::fs::canonicalize(path) {
            if canon != path && set.len() < MAX_WATCHED_FILES * 2 {
                set.insert(canon);
            }
        }
    };
    insert_with_canon(main_entry);
    for dep in deps {
        insert_with_canon(dep);
    }
    set
}

#[cfg(target_os = "linux")]
struct DirectoryWatcher {
    fd: libc::c_int,
    watched_dirs: BTreeSet<PathBuf>,
    wd_to_dir: BTreeMap<libc::c_int, PathBuf>,
}

#[cfg(target_os = "linux")]
impl DirectoryWatcher {
    fn new() -> Self {
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        Self {
            fd,
            watched_dirs: BTreeSet::new(),
            wd_to_dir: BTreeMap::new(),
        }
    }

    fn sync_dirs(&mut self, main_entry: &Path, deps: &[PathBuf]) {
        if self.fd < 0 {
            return;
        }
        let mut dirs = BTreeSet::new();
        let watched = build_watched_path_set(main_entry, deps);
        for path in &watched {
            if let Some(parent) = path.parent() {
                dirs.insert(parent.to_path_buf());
            }
        }
        let mask = libc::IN_CLOSE_WRITE
            | libc::IN_MOVED_TO
            | libc::IN_MOVED_FROM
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
                self.watched_dirs.insert(dir.clone());
                self.wd_to_dir.insert(wd, dir);
            }
        }
    }

    fn drain_events_into(
        &self,
        watched: &BTreeSet<PathBuf>,
        state: &mut WatchEventState,
        now: Instant,
    ) -> bool {
        if self.fd < 0 {
            return false;
        }
        use std::os::unix::ffi::OsStrExt;
        const HEADER_SIZE: usize = std::mem::size_of::<libc::inotify_event>();
        let mut saw_any = false;
        let mut buf = [0u8; 4096];
        for _ in 0..MAX_INOTIFY_DRAIN_READS {
            if stop_requested() {
                break;
            }
            let n = unsafe {
                libc::read(
                    self.fd,
                    buf.as_mut_ptr().cast::<libc::c_void>(),
                    buf.len(),
                )
            };
            if n <= 0 {
                break;
            }
            saw_any = true;
            let total = n as usize;
            let mut offset = 0usize;
            while offset + HEADER_SIZE <= total {
                let ev: libc::inotify_event = unsafe {
                    std::ptr::read_unaligned(buf.as_ptr().add(offset).cast::<libc::inotify_event>())
                };
                offset += HEADER_SIZE;
                let name_len = ev.len as usize;
                if offset + name_len > total {
                    break;
                }
                let name_bytes = &buf[offset..offset + name_len];
                offset += name_len;
                let path = if name_len > 0 {
                    let trimmed_end = name_bytes
                        .iter()
                        .position(|&b| b == 0)
                        .unwrap_or(name_bytes.len());
                    if trimmed_end > 0 {
                        self.wd_to_dir
                            .get(&ev.wd)
                            .map(|dir| dir.join(OsStr::from_bytes(&name_bytes[..trimmed_end])))
                    } else {
                        None
                    }
                } else {
                    None
                };
                state.record_event_at(path, ev.mask, watched, now);
            }
        }
        saw_any
    }

    fn settle_incomplete_or_missing(
        &mut self,
        main_entry: &Path,
        deps: &[PathBuf],
        watched: &BTreeSet<PathBuf>,
        state: &mut WatchEventState,
    ) {
        let missing_deadline = Instant::now() + Duration::from_millis(MISSING_MAIN_GRACE_MS);
        let mut stable_snap: Option<DiskWatchSnapshot> = None;
        while !stop_requested() {
            let now = Instant::now();
            let main_present = DiskStat::capture(main_entry).is_some();
            if main_present {
                let _ = state.expire_deadlines(now);
                if !state.needs_coalesce() {
                    return;
                }
            } else if now >= missing_deadline {
                return;
            }

            let wait_ms = if !main_present {
                let rem = missing_deadline.saturating_duration_since(now).as_millis();
                rem.min(10).max(1) as i32
            } else if let Some(deadline) = state.next_deadline() {
                let rem = deadline.saturating_duration_since(now).as_millis();
                rem.min(WATCH_POLL_MS as u128).max(1) as i32
            } else {
                WATCH_COALESCE_MS as i32
            };

            if self.fd >= 0 {
                let mut pfd = libc::pollfd {
                    fd: self.fd,
                    events: libc::POLLIN,
                    revents: 0,
                };
                let ready = unsafe { libc::poll(&mut pfd, 1, wait_ms) };
                if stop_requested() {
                    return;
                }
                if ready > 0 {
                    let _ = self.drain_events_into(watched, state, Instant::now());
                    stable_snap = None;
                    continue;
                }
            } else {
                std::thread::sleep(Duration::from_millis(wait_ms as u64));
            }

            let now = Instant::now();
            if DiskStat::capture(main_entry).is_some() {
                if state.expire_deadlines(now) || !state.needs_coalesce() {
                    return;
                }
                if state.uncertain {
                    let snap = DiskWatchSnapshot::capture(main_entry, deps);
                    if stable_snap.as_ref() == Some(&snap) {
                        return;
                    }
                    stable_snap = Some(snap);
                }
            }
        }
    }

    fn settle_pending(&mut self, main_entry: &Path, deps: &[PathBuf], baseline: &WatchBaseline) {
        self.sync_dirs(main_entry, deps);
        let watched = build_watched_path_set(main_entry, deps);
        let mut state = WatchEventState::default();
        let now = Instant::now();
        let _ = self.drain_events_into(&watched, &mut state, now);
        match baseline.check_changes_against_completed(main_entry, |p| state.has_completed(p)) {
            BaselineChangeCheck::Unchanged => return,
            BaselineChangeCheck::Ready => {
                let now = Instant::now();
                let _ = self.drain_events_into(&watched, &mut state, now);
                let main_present = DiskStat::capture(main_entry).is_some();
                if !state.needs_coalesce() && main_present {
                    return;
                }
                if !main_present {
                    state.completed.remove(main_entry);
                    state.mark_incomplete_with_grace(
                        main_entry.to_path_buf(),
                        Duration::from_millis(MISSING_MAIN_GRACE_MS),
                        now,
                    );
                }
            }
            BaselineChangeCheck::Uncompleted(paths) => {
                let now = Instant::now();
                let _ = self.drain_events_into(&watched, &mut state, now);
                let main_present = DiskStat::capture(main_entry).is_some();
                if state.all_changed_completed(&paths) && main_present {
                    return;
                }
                let grace = if main_present {
                    Duration::from_millis(INCOMPLETE_WRITE_COALESCE_MS)
                } else {
                    Duration::from_millis(MISSING_MAIN_GRACE_MS)
                };
                for path in paths {
                    if !state.has_completed(&path) {
                        state.mark_incomplete_with_grace(path, grace, now);
                    }
                }
            }
        }
        self.settle_incomplete_or_missing(main_entry, deps, &watched, &mut state);
    }

    fn check_disk_once(
        &mut self,
        main_entry: &Path,
        watched: &BTreeSet<PathBuf>,
        baseline: &WatchBaseline,
        state: &mut WatchEventState,
    ) -> Option<WatchWait> {
        let check = baseline.check_changes_against_completed(main_entry, |p| state.has_completed(p));
        if check == BaselineChangeCheck::Unchanged {
            state.clear_idle_completed();
        }
        let now = Instant::now();
        let _ = self.drain_events_into(watched, state, now);
        match check {
            BaselineChangeCheck::Unchanged => None,
            BaselineChangeCheck::Ready => {
                let main_present = DiskStat::capture(main_entry).is_some();
                if !state.needs_coalesce() && main_present {
                    return Some(WatchWait::Changed);
                }
                if !main_present {
                    state.completed.remove(main_entry);
                    state.mark_incomplete_with_grace(
                        main_entry.to_path_buf(),
                        Duration::from_millis(MISSING_MAIN_GRACE_MS),
                        now,
                    );
                }
                None
            }
            BaselineChangeCheck::Uncompleted(paths) => {
                let main_present = DiskStat::capture(main_entry).is_some();
                if state.all_changed_completed(&paths) && main_present {
                    return Some(WatchWait::Changed);
                }
                if !main_present {
                    state.completed.remove(main_entry);
                    state.mark_incomplete_with_grace(
                        main_entry.to_path_buf(),
                        Duration::from_millis(MISSING_MAIN_GRACE_MS),
                        now,
                    );
                }
                let grace = if main_present {
                    Duration::from_millis(INCOMPLETE_WRITE_COALESCE_MS)
                } else {
                    Duration::from_millis(MISSING_MAIN_GRACE_MS)
                };
                for path in paths {
                    if !state.has_completed(&path) {
                        state.mark_incomplete_with_grace(path, grace, now);
                    }
                }
                None
            }
        }
    }

    fn wait_for_change(
        &mut self,
        main_entry: &Path,
        deps: &[PathBuf],
        baseline: &WatchBaseline,
    ) -> WatchWait {
        self.sync_dirs(main_entry, deps);
        let watched = build_watched_path_set(main_entry, deps);
        let mut state = WatchEventState::default();

        let _ = self.drain_events_into(&watched, &mut state, Instant::now());
        if !state.needs_coalesce() {
            if let Some(wait) = self.check_disk_once(main_entry, &watched, baseline, &mut state) {
                return wait;
            }
        }

        // Check disk periodically even when unrelated directory events keep
        // waking poll. Changes made through mmap may never reach inotify.
        let poll_interval = Duration::from_millis(WATCH_POLL_MS as u64);
        let mut next_disk_check = Instant::now() + poll_interval;
        while !stop_requested() {
            if self.fd < 0 {
                std::thread::sleep(poll_interval);
                if !baseline.matches_current_disk(main_entry) {
                    self.settle_incomplete_or_missing(main_entry, deps, &watched, &mut state);
                    return if stop_requested() {
                        WatchWait::Stopped
                    } else {
                        WatchWait::Changed
                    };
                }
                continue;
            }

            let now = Instant::now();
            if state.expire_deadlines(now) {
                if !baseline.matches_current_disk(main_entry) {
                    if DiskStat::capture(main_entry).is_none() {
                        self.settle_incomplete_or_missing(main_entry, deps, &watched, &mut state);
                    }
                    return if stop_requested() {
                        WatchWait::Stopped
                    } else {
                        WatchWait::Changed
                    };
                }
                state.clear_idle_completed();
                continue;
            }

            if !state.needs_coalesce() && (state.is_ready_immediately() || now >= next_disk_check) {
                if let Some(wait) = self.check_disk_once(main_entry, &watched, baseline, &mut state)
                {
                    return wait;
                }
                next_disk_check = Instant::now() + poll_interval;
                continue;
            }

            let timeout_ms = state
                .next_deadline()
                .unwrap_or(next_disk_check)
                .saturating_duration_since(now)
                .as_nanos()
                .div_ceil(1_000_000)
                .clamp(1, WATCH_POLL_MS as u128) as i32;

            let mut pfd = libc::pollfd {
                fd: self.fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let ready = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
            if stop_requested() {
                return WatchWait::Stopped;
            }
            if ready > 0 {
                let _ = self.drain_events_into(&watched, &mut state, Instant::now());
            }
        }
        WatchWait::Stopped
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

    fn sync_dirs(&mut self, _main_entry: &Path, _deps: &[PathBuf]) {}

    fn settle_pending(&mut self, _main_entry: &Path, _deps: &[PathBuf], _baseline: &WatchBaseline) {
        std::thread::sleep(Duration::from_millis(WATCH_COALESCE_MS));
    }

    fn wait_for_change(
        &mut self,
        main_entry: &Path,
        _deps: &[PathBuf],
        baseline: &WatchBaseline,
    ) -> WatchWait {
        while !stop_requested() {
            if !baseline.matches_current_disk(main_entry) {
                std::thread::sleep(Duration::from_millis(WATCH_COALESCE_MS));
                return WatchWait::Changed;
            }
            std::thread::sleep(Duration::from_millis(WATCH_POLL_MS as u64));
        }
        WatchWait::Stopped
    }
}

fn emit_watch_outcome(outcome: WatchStepOutcome, main_entry: &Path, worker_dead: bool) -> bool {
    match outcome {
        WatchStepOutcome::Ok(report) => {
            println!("{}", report.format_status_line());
            let _ = std::io::stdout().flush();
            false
        }
        WatchStepOutcome::SourceMissing { next_revision } => {
            eprintln!(
                "pdflatex-rs preview: error (prior output preserved): source file missing: {}",
                main_entry.display()
            );
            println!("error rev={next_revision} reason=source-missing preserved=true");
            let _ = std::io::stdout().flush();
            false
        }
        WatchStepOutcome::Error {
            revision,
            error,
            superseded_by_concurrent_edit,
        } => {
            let fatal = error.is_fatal_worker_error() || worker_dead;
            if !superseded_by_concurrent_edit || fatal {
                eprintln!("pdflatex-rs preview: error (prior output preserved): {error}");
                println!(
                    "error rev={revision} reason={} preserved=true",
                    error.reason_code()
                );
                let _ = std::io::stdout().flush();
            }
            fatal
        }
    }
}

/// Top-level CLI entry point invoked by `pdflatex-rs preview ...`.
pub(crate) fn run_preview_cli(args: &[String]) -> ExitCode {
    let options = match parse_preview_args(args) {
        Ok(ParsedCliAction::Help) => {
            println!("{PREVIEW_USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(ParsedCliAction::Run(options)) => options,
        Err(err) => {
            eprintln!("pdflatex-rs preview: {err}");
            return ExitCode::FAILURE;
        }
    };

    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(err) => {
            eprintln!("pdflatex-rs preview: cannot determine current directory: {err}");
            return ExitCode::FAILURE;
        }
    };
    let config = match PreviewConfig::resolve(options, &cwd) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("pdflatex-rs preview: {err}");
            return ExitCode::FAILURE;
        }
    };

    let watch = config.watch;
    let main_entry = config.main_entry_path.clone();
    let mut runner = match PreviewRunner::new(config) {
        Ok(runner) => runner,
        Err(err) => {
            eprintln!("pdflatex-rs preview: {err}");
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
                    eprintln!("pdflatex-rs preview: worker shutdown warning: {err}");
                }
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("pdflatex-rs preview: {err}");
                if let Err(shut_err) = shutdown_res {
                    eprintln!("pdflatex-rs preview: worker shutdown warning: {shut_err}");
                }
                return ExitCode::FAILURE;
            }
        }
    }

    install_stop_signal_handlers();
    let mut watcher = DirectoryWatcher::new();
    watcher.sync_dirs(&main_entry, &runner.watched_deps_vec());
    let mut watch_state = WatchLoopState::new(main_entry.clone());
    let mut exit_code = ExitCode::SUCCESS;

    let initial = watch_state.run_initial(&mut runner);
    if emit_watch_outcome(initial, &main_entry, runner.worker_dead()) {
        let _ = runner.shutdown();
        return ExitCode::FAILURE;
    }

    while !stop_requested() {
        let deps = runner.watched_deps_vec();
        let should_run = if watch_state.has_pending_change() {
            watcher.settle_pending(&main_entry, &deps, watch_state.baseline());
            !stop_requested()
        } else {
            matches!(
                watcher.wait_for_change(&main_entry, &deps, watch_state.baseline()),
                WatchWait::Changed
            )
        };
        if !should_run {
            break;
        }

        let step = watch_state.run_next_step(&mut runner);
        if emit_watch_outcome(step, &main_entry, runner.worker_dead()) {
            exit_code = ExitCode::FAILURE;
            break;
        }
    }

    if let Err(err) = runner.shutdown() {
        eprintln!("pdflatex-rs preview: worker shutdown warning: {err}");
    }
    exit_code
}
