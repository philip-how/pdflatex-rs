//! Crate-private, opt-in in-memory Poppler rasterization for
//! [`PausedPagePreview`] PDF bytes.
//!
//! This module consumes already-exported one-page preview PDF bytes without
//! touching `Vm`, `CompileAttempt`, continuity state, or publication, and
//! without creating or `fsync`ing temporary files on disk:
//!
//! - on Linux, feeds the validated PDF bytes to `pdftoppm` (`-r <dpi> -f 1 -l 1
//!   -singlefile [-x -y -W -H] -`) over an anonymous, read-only sealed
//!   `memfd_create` descriptor attached to child `stdin`;
//! - on non-Linux hosts, fails closed with [`PreviewRasterError::UnsupportedPlatform`];
//! - reads `stdout` and `stderr` via non-blocking `poll(2)` under a monotonic
//!   wall-clock deadline and strict input/stdout/stderr/pixel allocation caps;
//! - guarantees the child process is killed (`SIGKILL`) and reaped on every
//!   error, timeout, limit violation, or panic;
//! - validates binary P6 PPM headers and exact viewport crop dimensions before
//!   converting RGB triplets to tightly-packed RGBA8888 bytes (`alpha = 255`).
//!
//! Viewports must fit within the conservative bounds of an engine-generated
//! page box. Poppler may silently clamp or ignore invalid crop coordinates.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::preview::PausedPagePreview;

/// Default path to the Poppler `pdftoppm` executable.
pub(crate) const DEFAULT_PDFTOPPM_PATH: &str = "/usr/bin/pdftoppm";

/// Generous headroom for a binary P6 PPM header (including optional comments).
const MAX_P6_HEADER_BYTES: usize = 4096;

/// Requested pixel viewport in rasterized page coordinates (origin top-left).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PixelViewport {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// Region of the single-page preview PDF to rasterize.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreviewRasterRegion {
    /// Rasterize the entire page at the requested DPI.
    FullPage,
    /// Rasterize a viewport within the generated page's conservative bounds.
    /// Fractional pixels at the far edges are excluded. Custom page geometry
    /// requires a full-page request.
    Viewport(PixelViewport),
}

/// Parameters for one preview rasterization call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PreviewRasterRequest {
    pub(crate) dpi: u32,
    pub(crate) region: PreviewRasterRegion,
}

impl PreviewRasterRequest {
    pub(crate) const fn full_page(dpi: u32) -> Self {
        Self {
            dpi,
            region: PreviewRasterRegion::FullPage,
        }
    }

    pub(crate) const fn viewport(dpi: u32, viewport: PixelViewport) -> Self {
        Self {
            dpi,
            region: PreviewRasterRegion::Viewport(viewport),
        }
    }
}

/// Explicit resource and deadline bounds for bounded in-memory rasterization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PreviewRasterLimits {
    /// Maximum input PDF byte length accepted.
    pub(crate) max_pdf_bytes: usize,
    /// Maximum DPI accepted.
    pub(crate) max_dpi: u32,
    /// Maximum output image width in pixels.
    pub(crate) max_width: u32,
    /// Maximum output image height in pixels.
    pub(crate) max_height: u32,
    /// Maximum output pixel count (`width * height`).
    pub(crate) max_pixels: usize,
    /// Maximum bytes accepted from `pdftoppm` stdout (P6 header + RGB payload).
    pub(crate) max_stdout_bytes: usize,
    /// Maximum bytes accepted from `pdftoppm` stderr before killing the child.
    pub(crate) max_stderr_bytes: usize,
    /// Monotonic deadline for observing subprocess completion. On timeout the
    /// child is killed and reaped, which can take additional time.
    pub(crate) timeout: Duration,
}

impl Default for PreviewRasterLimits {
    fn default() -> Self {
        let max_pixels = 16 * 1024 * 1024;
        Self {
            max_pdf_bytes: 32 * 1024 * 1024,
            max_dpi: 600,
            max_width: 8192,
            max_height: 8192,
            max_pixels,
            max_stdout_bytes: max_pixels * 3 + MAX_P6_HEADER_BYTES,
            max_stderr_bytes: 64 * 1024,
            timeout: Duration::from_secs(5),
        }
    }
}

/// Compact lossless pixel storage used by the CLI PNG preview path to avoid
/// redundant RGBA8888 expansion and alpha-channel pipe traffic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PreviewCompactPixels {
    /// Tightly-packed 8-bit grayscale (`width * height` bytes), representing `(g, g, g, 255)`.
    Gray8(Vec<u8>),
    /// Tightly-packed 8-bit RGB (`width * height * 3` bytes), representing `(r, g, b, 255)`.
    /// `known_non_gray` is true when the producer already observed a non-gray pixel.
    Rgb24 { bytes: Vec<u8>, known_non_gray: bool },
}

/// Bounded bitmap produced by [`PopplerPreviewRasterizer`] or
/// [`super::preview_raster_worker::WarmPopplerPreviewRasterizer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviewRasterResult {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) dpi: u32,
    pub(crate) region: PreviewRasterRegion,
    /// Tightly-packed RGBA8888 pixels (`width * height * 4` bytes, alpha = 255),
    /// or empty when `compact` carries the exact pixel payload.
    pub(crate) rgba: Vec<u8>,
    /// Compact lossless pixel storage (`Gray8` or `Rgb24`) when requested by the
    /// CLI PNG encoder.
    pub(crate) compact: Option<PreviewCompactPixels>,
}

impl PreviewRasterResult {
    /// Materialize tightly-packed RGBA8888 pixels (alpha = 255) regardless of
    /// whether this frame is stored compactly or as RGBA8888.
    #[cfg(test)]
    pub(crate) fn to_rgba_vec(&self) -> Vec<u8> {
        match &self.compact {
            None => self.rgba.clone(),
            Some(PreviewCompactPixels::Gray8(gray)) => {
                let mut out = vec![0u8; gray.len() * 4];
                for (&g, dst) in gray.iter().zip(out.chunks_exact_mut(4)) {
                    dst[0] = g;
                    dst[1] = g;
                    dst[2] = g;
                    dst[3] = 255;
                }
                out
            }
            Some(PreviewCompactPixels::Rgb24 { bytes, .. }) => {
                let mut out = vec![0u8; (bytes.len() / 3) * 4];
                for (rgb, dst) in bytes.chunks_exact(3).zip(out.chunks_exact_mut(4)) {
                    dst[0] = rgb[0];
                    dst[1] = rgb[1];
                    dst[2] = rgb[2];
                    dst[3] = 255;
                }
                out
            }
        }
    }
}

/// Typed fail-closed error for in-memory preview rasterization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PreviewRasterError {
    /// Host platform is not supported by this in-memory raster backend.
    UnsupportedPlatform(&'static str),
    /// Input PDF bytes are empty, missing `%PDF-`, or exceed `max_pdf_bytes`.
    InvalidInput(String),
    /// Requested DPI, viewport geometry, or configured limits are invalid.
    InvalidGeometry(String),
    /// Creating, populating, seeking, or sealing the anonymous `memfd` failed.
    Memfd(String),
    /// Spawning or configuring the `pdftoppm` subprocess failed.
    Spawn(String),
    /// Subprocess exceeded the monotonic wall-clock deadline (killed and reaped).
    Timeout { timeout_ms: u64 },
    /// Subprocess stdout exceeded the output byte limit (killed and reaped).
    OutputLimitExceeded { limit: usize },
    /// Subprocess stderr exceeded the stderr byte limit (killed and reaped).
    StderrLimitExceeded { limit: usize },
    /// Subprocess exited with a non-zero exit status or terminating signal.
    ProcessFailed {
        status_code: Option<i32>,
        signal: Option<i32>,
        stderr: String,
    },
    /// Subprocess stdout was not a valid 8-bit binary P6 PPM image.
    MalformedP6(String),
    /// Returned P6 dimensions did not match the requested viewport or limits.
    UnexpectedDimensions {
        expected: Option<(u32, u32)>,
        actual: (u32, u32),
        reason: String,
    },
    /// Pipe I/O or process-wait error.
    Io(String),
    /// Warm Poppler worker startup handshake failed or reported an unsupported version.
    WorkerHandshake(String),
    /// Warm Poppler worker violated binary framing, version, id, length, or closed prematurely.
    WorkerProtocol(String),
    /// Warm Poppler worker returned a well-framed recoverable render failure.
    WorkerRenderFailed(String),
    /// Warm Poppler worker client is closed or poisoned after an earlier fatal failure.
    WorkerUnavailable(String),
}

impl fmt::Display for PreviewRasterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PreviewRasterError::UnsupportedPlatform(reason) => {
                write!(f, "in-memory preview raster unsupported on this platform: {reason}")
            }
            PreviewRasterError::InvalidInput(reason) => {
                write!(f, "invalid preview PDF input: {reason}")
            }
            PreviewRasterError::InvalidGeometry(reason) => {
                write!(f, "invalid preview raster geometry: {reason}")
            }
            PreviewRasterError::Memfd(reason) => {
                write!(f, "anonymous preview memfd failed: {reason}")
            }
            PreviewRasterError::Spawn(reason) => {
                write!(f, "failed to spawn pdftoppm: {reason}")
            }
            PreviewRasterError::Timeout { timeout_ms } => {
                write!(f, "pdftoppm timed out after {timeout_ms} ms")
            }
            PreviewRasterError::OutputLimitExceeded { limit } => {
                write!(f, "pdftoppm stdout exceeded {limit}-byte limit")
            }
            PreviewRasterError::StderrLimitExceeded { limit } => {
                write!(f, "pdftoppm stderr exceeded {limit}-byte limit")
            }
            PreviewRasterError::ProcessFailed {
                status_code,
                signal,
                stderr,
            } => {
                write!(
                    f,
                    "pdftoppm failed (code={status_code:?}, signal={signal:?}): {stderr}"
                )
            }
            PreviewRasterError::MalformedP6(reason) => {
                write!(f, "malformed P6 output from pdftoppm: {reason}")
            }
            PreviewRasterError::UnexpectedDimensions {
                expected,
                actual,
                reason,
            } => {
                write!(
                    f,
                    "unexpected P6 dimensions {:?} (expected {:?}): {reason}",
                    actual, expected
                )
            }
            PreviewRasterError::Io(reason) => {
                write!(f, "preview raster I/O error: {reason}")
            }
            PreviewRasterError::WorkerHandshake(reason) => {
                write!(f, "warm Poppler worker handshake failed: {reason}")
            }
            PreviewRasterError::WorkerProtocol(reason) => {
                write!(f, "warm Poppler worker protocol error: {reason}")
            }
            PreviewRasterError::WorkerRenderFailed(reason) => {
                write!(f, "warm Poppler worker render failed: {reason}")
            }
            PreviewRasterError::WorkerUnavailable(reason) => {
                write!(f, "warm Poppler worker unavailable: {reason}")
            }
        }
    }
}

impl std::error::Error for PreviewRasterError {}

/// Stateless crate-private runner configuration for in-memory Poppler preview
/// rasterization. Holds no VM, session, or continuity state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PopplerPreviewRasterizer {
    pdftoppm_path: PathBuf,
    limits: PreviewRasterLimits,
}

impl Default for PopplerPreviewRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl PopplerPreviewRasterizer {
    pub(crate) fn new() -> Self {
        Self {
            pdftoppm_path: PathBuf::from(DEFAULT_PDFTOPPM_PATH),
            limits: PreviewRasterLimits::default(),
        }
    }

    pub(crate) fn with_limits(limits: PreviewRasterLimits) -> Self {
        Self {
            pdftoppm_path: PathBuf::from(DEFAULT_PDFTOPPM_PATH),
            limits,
        }
    }

    pub(crate) fn with_binary(
        pdftoppm_path: impl Into<PathBuf>,
        limits: PreviewRasterLimits,
    ) -> Self {
        Self {
            pdftoppm_path: pdftoppm_path.into(),
            limits,
        }
    }

    pub(crate) fn pdftoppm_path(&self) -> &Path {
        &self.pdftoppm_path
    }

    pub(crate) fn limits(&self) -> PreviewRasterLimits {
        self.limits
    }

    /// Rasterize an already-exported [`PausedPagePreview`] directly from its
    /// in-memory PDF bytes.
    pub(crate) fn rasterize_preview(
        &self,
        preview: &PausedPagePreview,
        request: PreviewRasterRequest,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        validate_preview_viewport_bounds(preview, request)?;
        self.rasterize_bytes(&preview.bytes, request, false)
    }

    /// Rasterize an already-exported [`PausedPagePreview`] into compact RGB24
    /// pixels directly from `pdftoppm`'s P6 stream without RGBA8888 expansion.
    pub(crate) fn rasterize_preview_compact(
        &self,
        preview: &PausedPagePreview,
        request: PreviewRasterRequest,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        validate_preview_viewport_bounds(preview, request)?;
        self.rasterize_bytes(&preview.bytes, request, true)
    }

    #[cfg(test)]
    pub(super) fn rasterize_pdf_bytes(
        &self,
        pdf_bytes: &[u8],
        request: PreviewRasterRequest,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        self.rasterize_bytes(pdf_bytes, request, false)
    }

    fn rasterize_bytes(
        &self,
        pdf_bytes: &[u8],
        request: PreviewRasterRequest,
        compact: bool,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        let validated = validate_inputs(pdf_bytes, request, self.limits)?;
        let ppm = run_pdftoppm_in_memory(
            &self.pdftoppm_path,
            pdf_bytes,
            request,
            self.limits,
            validated.effective_max_stdout,
            validated.initial_stdout_capacity,
        )?;
        if compact {
            parse_p6_to_compact(ppm, request, self.limits)
        } else {
            parse_p6_to_rgba(&ppm, request, self.limits)
        }
    }
}

pub(super) fn validate_preview_viewport_bounds(
    preview: &PausedPagePreview,
    request: PreviewRasterRequest,
) -> Result<(), PreviewRasterError> {
    if let PreviewRasterRegion::Viewport(viewport) = request.region {
        let [width_bp, height_bp] = preview.viewport_size_bp.ok_or_else(|| {
            PreviewRasterError::InvalidGeometry(
                "viewport requires a generated page box without custom attributes".into(),
            )
        })?;
        let pixels = |points| u64::from(points) * u64::from(request.dpi) / 72;
        if u64::from(viewport.x) + u64::from(viewport.width) > pixels(width_bp)
            || u64::from(viewport.y) + u64::from(viewport.height) > pixels(height_bp)
        {
            return Err(PreviewRasterError::InvalidGeometry(
                "viewport extends outside the conservative page bounds".into(),
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_limits(limits: PreviewRasterLimits) -> Result<u64, PreviewRasterError> {
    if limits.max_pdf_bytes == 0
        || limits.max_dpi == 0
        || limits.max_width == 0
        || limits.max_height == 0
        || limits.max_pixels == 0
        || limits.max_stdout_bytes == 0
        || limits.timeout.is_zero()
    {
        return Err(PreviewRasterError::InvalidGeometry(
            "raster limits and timeout must be non-zero".into(),
        ));
    }
    Ok(limits.timeout.as_millis().min(u64::MAX as u128) as u64)
}

pub(super) fn validate_viewport_geometry(
    vp: PixelViewport,
    max_width: u32,
    max_height: u32,
    max_pixels: usize,
) -> Result<usize, PreviewRasterError> {
    if vp.width == 0 || vp.height == 0 {
        return Err(PreviewRasterError::InvalidGeometry(format!(
            "viewport dimensions {}x{} must be non-zero",
            vp.width, vp.height
        )));
    }
    // Poppler parses crop coordinates as 32-bit signed `int`.
    if i32::try_from(vp.x).is_err()
        || i32::try_from(vp.y).is_err()
        || i32::try_from(vp.width).is_err()
        || i32::try_from(vp.height).is_err()
    {
        return Err(PreviewRasterError::InvalidGeometry(format!(
            "viewport ({}, {}, {}x{}) exceeds i32 coordinate range",
            vp.x, vp.y, vp.width, vp.height
        )));
    }
    let x_end = (vp.x as u64).checked_add(vp.width as u64);
    let y_end = (vp.y as u64).checked_add(vp.height as u64);
    if x_end.is_none_or(|end| end > i32::MAX as u64)
        || y_end.is_none_or(|end| end > i32::MAX as u64)
    {
        return Err(PreviewRasterError::InvalidGeometry(format!(
            "viewport extent ({}+{}, {}+{}) overflows i32 coordinate range",
            vp.x, vp.width, vp.y, vp.height
        )));
    }
    if vp.width > max_width || vp.height > max_height {
        return Err(PreviewRasterError::InvalidGeometry(format!(
            "viewport {}x{} exceeds max dimensions {}x{}",
            vp.width, vp.height, max_width, max_height
        )));
    }
    let pixels = (vp.width as usize)
        .checked_mul(vp.height as usize)
        .ok_or_else(|| {
            PreviewRasterError::InvalidGeometry("viewport pixel count overflow".into())
        })?;
    if pixels > max_pixels {
        return Err(PreviewRasterError::InvalidGeometry(format!(
            "viewport pixel count {pixels} exceeds max_pixels {max_pixels}",
        )));
    }
    let _rgba_bytes = pixels.checked_mul(4).ok_or_else(|| {
        PreviewRasterError::InvalidGeometry("viewport RGBA byte count overflow".into())
    })?;
    Ok(pixels)
}

pub(super) fn validate_request_common(
    pdf_bytes: &[u8],
    request: PreviewRasterRequest,
    max_pdf_bytes: usize,
    max_dpi: u32,
    max_width: u32,
    max_height: u32,
    max_pixels: usize,
) -> Result<Option<usize>, PreviewRasterError> {
    if pdf_bytes.is_empty() {
        return Err(PreviewRasterError::InvalidInput(
            "empty PDF byte buffer".into(),
        ));
    }
    if pdf_bytes.len() > max_pdf_bytes {
        return Err(PreviewRasterError::InvalidInput(format!(
            "PDF size {} exceeds max_pdf_bytes {}",
            pdf_bytes.len(),
            max_pdf_bytes
        )));
    }
    if !pdf_bytes.starts_with(b"%PDF-") {
        return Err(PreviewRasterError::InvalidInput(
            "input bytes do not begin with %PDF- header".into(),
        ));
    }
    if request.dpi == 0 || request.dpi > max_dpi {
        return Err(PreviewRasterError::InvalidGeometry(format!(
            "DPI {} outside allowed range 1..={}",
            request.dpi, max_dpi
        )));
    }

    match request.region {
        PreviewRasterRegion::FullPage => Ok(None),
        PreviewRasterRegion::Viewport(vp) => {
            validate_viewport_geometry(vp, max_width, max_height, max_pixels).map(Some)
        }
    }
}

pub(super) fn validate_output_dimensions(
    width: u32,
    height: u32,
    request: PreviewRasterRequest,
    max_width: u32,
    max_height: u32,
    max_pixels: usize,
) -> Result<usize, PreviewRasterError> {
    match request.region {
        PreviewRasterRegion::Viewport(vp) => {
            if width != vp.width || height != vp.height {
                return Err(PreviewRasterError::UnexpectedDimensions {
                    expected: Some((vp.width, vp.height)),
                    actual: (width, height),
                    reason: "Poppler crop output dimensions did not match requested viewport"
                        .into(),
                });
            }
        }
        PreviewRasterRegion::FullPage => {
            if width > max_width || height > max_height {
                return Err(PreviewRasterError::UnexpectedDimensions {
                    expected: None,
                    actual: (width, height),
                    reason: format!(
                        "full-page dimensions exceed configured max {max_width}x{max_height}",
                    ),
                });
            }
        }
    }

    let pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| PreviewRasterError::UnexpectedDimensions {
            expected: match request.region {
                PreviewRasterRegion::FullPage => None,
                PreviewRasterRegion::Viewport(vp) => Some((vp.width, vp.height)),
            },
            actual: (width, height),
            reason: "pixel count overflow".into(),
        })?;
    if pixels > max_pixels {
        return Err(PreviewRasterError::UnexpectedDimensions {
            expected: match request.region {
                PreviewRasterRegion::FullPage => None,
                PreviewRasterRegion::Viewport(vp) => Some((vp.width, vp.height)),
            },
            actual: (width, height),
            reason: format!("pixel count {pixels} exceeds configured max_pixels {max_pixels}"),
        });
    }
    Ok(pixels)
}

struct ValidatedRequest {
    effective_max_stdout: usize,
    initial_stdout_capacity: usize,
}

fn validate_inputs(
    pdf_bytes: &[u8],
    request: PreviewRasterRequest,
    limits: PreviewRasterLimits,
) -> Result<ValidatedRequest, PreviewRasterError> {
    let _ = validate_limits(limits)?;
    let viewport_pixels = validate_request_common(
        pdf_bytes,
        request,
        limits.max_pdf_bytes,
        limits.max_dpi,
        limits.max_width,
        limits.max_height,
        limits.max_pixels,
    )?;

    match viewport_pixels {
        None => {
            let max_pixels_by_dims =
                (limits.max_width as usize).saturating_mul(limits.max_height as usize);
            let effective_max_pixels = limits.max_pixels.min(max_pixels_by_dims);
            let max_from_pixels = effective_max_pixels
                .saturating_mul(3)
                .saturating_add(MAX_P6_HEADER_BYTES);
            let effective_max_stdout = limits.max_stdout_bytes.min(max_from_pixels);
            Ok(ValidatedRequest {
                effective_max_stdout,
                initial_stdout_capacity: (64 * 1024).min(effective_max_stdout),
            })
        }
        Some(pixels) => {
            let rgb_bytes = pixels.checked_mul(3).ok_or_else(|| {
                PreviewRasterError::InvalidGeometry("viewport RGB byte count overflow".into())
            })?;
            if rgb_bytes > limits.max_stdout_bytes {
                return Err(PreviewRasterError::InvalidGeometry(format!(
                    "viewport RGB payload {rgb_bytes} exceeds max_stdout_bytes {}",
                    limits.max_stdout_bytes
                )));
            }
            let effective_max_stdout = rgb_bytes
                .saturating_add(MAX_P6_HEADER_BYTES)
                .min(limits.max_stdout_bytes);
            let initial_stdout_capacity = rgb_bytes
                .saturating_add(64)
                .min(effective_max_stdout);
            Ok(ValidatedRequest {
                effective_max_stdout,
                initial_stdout_capacity,
            })
        }
    }
}

fn parse_p6_header(
    ppm: &[u8],
    request: PreviewRasterRequest,
    limits: PreviewRasterLimits,
) -> Result<(u32, u32, usize, usize), PreviewRasterError> {
    if ppm.len() < 3 || &ppm[..2] != b"P6" {
        return Err(PreviewRasterError::MalformedP6(
            "stream does not start with P6 magic".into(),
        ));
    }
    let mut pos = 2usize;
    if !is_pnm_ws(ppm[pos]) && ppm[pos] != b'#' {
        return Err(PreviewRasterError::MalformedP6(
            "missing whitespace or comment after P6 magic".into(),
        ));
    }

    let width = read_pnm_u32(ppm, &mut pos, "width")?;
    let height = read_pnm_u32(ppm, &mut pos, "height")?;
    let maxval = read_pnm_u32(ppm, &mut pos, "maxval")?;

    if maxval != 255 {
        return Err(PreviewRasterError::MalformedP6(format!(
            "unsupported P6 maxval {maxval} (expected 255)"
        )));
    }
    if pos >= ppm.len() || !is_pnm_ws(ppm[pos]) {
        return Err(PreviewRasterError::MalformedP6(
            "missing single whitespace separator after P6 maxval".into(),
        ));
    }
    pos += 1;

    if width == 0 || height == 0 {
        return Err(PreviewRasterError::MalformedP6(format!(
            "zero P6 image dimension {width}x{height}"
        )));
    }

    let pixels = validate_output_dimensions(
        width,
        height,
        request,
        limits.max_width,
        limits.max_height,
        limits.max_pixels,
    )?;
    let expected_rgb = pixels
        .checked_mul(3)
        .ok_or_else(|| PreviewRasterError::MalformedP6("P6 RGB byte count overflow".into()))?;
    let payload_len = ppm.len() - pos;
    if payload_len != expected_rgb {
        return Err(PreviewRasterError::MalformedP6(format!(
            "P6 payload length {payload_len} does not match expected {expected_rgb} for {width}x{height}"
        )));
    }
    Ok((width, height, pixels, pos))
}

pub(crate) fn parse_p6_to_rgba(
    ppm: &[u8],
    request: PreviewRasterRequest,
    limits: PreviewRasterLimits,
) -> Result<PreviewRasterResult, PreviewRasterError> {
    let (width, height, pixels, pos) = parse_p6_header(ppm, request, limits)?;
    let expected_rgba = pixels
        .checked_mul(4)
        .ok_or_else(|| PreviewRasterError::MalformedP6("P6 RGBA byte count overflow".into()))?;

    let payload = &ppm[pos..];
    let mut rgba = vec![0u8; expected_rgba];
    for (rgb, dst) in payload.chunks_exact(3).zip(rgba.chunks_exact_mut(4)) {
        dst[0] = rgb[0];
        dst[1] = rgb[1];
        dst[2] = rgb[2];
        dst[3] = 255;
    }

    Ok(PreviewRasterResult {
        width,
        height,
        dpi: request.dpi,
        region: request.region,
        rgba,
        compact: None,
    })
}

pub(crate) fn parse_p6_to_compact(
    mut ppm: Vec<u8>,
    request: PreviewRasterRequest,
    limits: PreviewRasterLimits,
) -> Result<PreviewRasterResult, PreviewRasterError> {
    let (width, height, _pixels, pos) = parse_p6_header(&ppm, request, limits)?;
    let payload_len = ppm.len() - pos;
    ppm.copy_within(pos.., 0);
    ppm.truncate(payload_len);
    Ok(PreviewRasterResult {
        width,
        height,
        dpi: request.dpi,
        region: request.region,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Rgb24 {
            bytes: ppm,
            known_non_gray: false,
        }),
    })
}

fn is_pnm_ws(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c)
}

fn skip_pnm_ws_and_comments(data: &[u8], pos: &mut usize) {
    while *pos < data.len() {
        let byte = data[*pos];
        if is_pnm_ws(byte) {
            *pos += 1;
        } else if byte == b'#' {
            *pos += 1;
            while *pos < data.len() && data[*pos] != b'\n' && data[*pos] != b'\r' {
                *pos += 1;
            }
        } else {
            break;
        }
    }
}

fn read_pnm_u32(
    data: &[u8],
    pos: &mut usize,
    field: &'static str,
) -> Result<u32, PreviewRasterError> {
    skip_pnm_ws_and_comments(data, pos);
    let start = *pos;
    let mut value = 0u32;
    while *pos < data.len() && data[*pos].is_ascii_digit() {
        let digit = (data[*pos] - b'0') as u32;
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(digit))
            .ok_or_else(|| {
                PreviewRasterError::MalformedP6(format!("P6 {field} integer overflow"))
            })?;
        *pos += 1;
    }
    if *pos == start {
        return Err(PreviewRasterError::MalformedP6(format!(
            "missing P6 {field} integer"
        )));
    }
    if *pos < data.len() && !is_pnm_ws(data[*pos]) && data[*pos] != b'#' {
        return Err(PreviewRasterError::MalformedP6(format!(
            "unexpected trailing character after P6 {field}"
        )));
    }
    Ok(value)
}

#[cfg(not(target_os = "linux"))]
fn run_pdftoppm_in_memory(
    _pdftoppm_path: &Path,
    _pdf_bytes: &[u8],
    _request: PreviewRasterRequest,
    _limits: PreviewRasterLimits,
    _effective_max_stdout: usize,
    _initial_stdout_capacity: usize,
) -> Result<Vec<u8>, PreviewRasterError> {
    Err(PreviewRasterError::UnsupportedPlatform(
        "in-memory Poppler preview rasterization requires Linux memfd",
    ))
}

#[cfg(target_os = "linux")]
pub(super) struct ChildGuard {
    child: Option<std::process::Child>,
}

#[cfg(target_os = "linux")]
impl ChildGuard {
    pub(super) fn new(child: std::process::Child) -> Self {
        Self { child: Some(child) }
    }

    pub(super) fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(std::process::Child::id)
    }

    pub(super) fn take_stdin(&mut self) -> Option<std::process::ChildStdin> {
        self.child.as_mut().and_then(|child| child.stdin.take())
    }

    pub(super) fn take_stdout(&mut self) -> Option<std::process::ChildStdout> {
        self.child.as_mut().and_then(|child| child.stdout.take())
    }

    pub(super) fn take_stderr(&mut self) -> Option<std::process::ChildStderr> {
        self.child.as_mut().and_then(|child| child.stderr.take())
    }

    pub(super) fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        match self.child.as_mut() {
            Some(child) => {
                if let Some(status) = child.try_wait()? {
                    self.child = None;
                    Ok(Some(status))
                } else {
                    Ok(None)
                }
            }
            None => Ok(None),
        }
    }

    pub(super) fn kill_and_reap(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for ChildGuard {
    fn drop(&mut self) {
        self.kill_and_reap();
    }
}

#[cfg(target_os = "linux")]
pub(super) fn set_pipe_capacity(fd: std::os::fd::RawFd, bytes: libc::c_int) {
    // Best-effort pipe enlargement; kernel enforces /proc/sys/fs/pipe-max-size
    // and ignores/rejects unsupported requests without harming correctness.
    let _ = unsafe { libc::fcntl(fd, libc::F_SETPIPE_SZ, bytes) };
}

#[cfg(target_os = "linux")]
pub(super) fn set_nonblocking(fd: std::os::fd::RawFd) -> Result<(), PreviewRasterError> {
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(PreviewRasterError::Io(format!(
            "fcntl(F_GETFL) failed: {}",
            std::io::Error::last_os_error()
        )));
    }
    if unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(PreviewRasterError::Io(format!(
            "fcntl(F_SETFL, O_NONBLOCK) failed: {}",
            std::io::Error::last_os_error()
        )));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub(super) enum DrainOutcome {
    Blocked,
    Eof,
    LimitExceeded,
    DeadlineExceeded,
}

#[cfg(target_os = "linux")]
pub(super) fn drain_pipe(
    fd: std::os::fd::RawFd,
    buf: &mut Vec<u8>,
    max_bytes: usize,
    deadline: std::time::Instant,
    scratch: &mut [u8],
) -> Result<DrainOutcome, PreviewRasterError> {
    loop {
        if std::time::Instant::now() >= deadline {
            return Ok(DrainOutcome::DeadlineExceeded);
        }
        let n = unsafe {
            libc::read(
                fd,
                scratch.as_mut_ptr().cast::<libc::c_void>(),
                scratch.len(),
            )
        };
        if n > 0 {
            let n = n as usize;
            if buf.len().saturating_add(n) > max_bytes {
                return Ok(DrainOutcome::LimitExceeded);
            }
            buf.extend_from_slice(&scratch[..n]);
            continue;
        }
        if n == 0 {
            return Ok(DrainOutcome::Eof);
        }
        let err = std::io::Error::last_os_error();
        match err.kind() {
            std::io::ErrorKind::WouldBlock => return Ok(DrainOutcome::Blocked),
            std::io::ErrorKind::Interrupted => continue,
            _ => {
                return Err(PreviewRasterError::Io(format!(
                    "nonblocking pipe read failed: {err}"
                )))
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub(super) fn wait_child_exit_before_deadline(
    guard: &mut ChildGuard,
    deadline: std::time::Instant,
    timeout_ms: u64,
    label: &str,
) -> Result<std::process::ExitStatus, PreviewRasterError> {
    let mut backoff_us = 100u64;
    loop {
        if std::time::Instant::now() >= deadline {
            guard.kill_and_reap();
            return Err(PreviewRasterError::Timeout { timeout_ms });
        }
        let result = guard.try_wait();
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            guard.kill_and_reap();
            return Err(PreviewRasterError::Timeout { timeout_ms });
        }
        match result {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                let sleep_dur = Duration::from_micros(backoff_us).min(remaining);
                std::thread::sleep(sleep_dur);
                backoff_us = (backoff_us.saturating_mul(2)).min(5_000);
            }
            Err(err) => {
                guard.kill_and_reap();
                return Err(PreviewRasterError::Io(format!(
                    "waiting for {label} failed: {err}"
                )));
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn run_pdftoppm_in_memory(
    pdftoppm_path: &Path,
    pdf_bytes: &[u8],
    request: PreviewRasterRequest,
    limits: PreviewRasterLimits,
    effective_max_stdout: usize,
    initial_stdout_capacity: usize,
) -> Result<Vec<u8>, PreviewRasterError> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    fn create_pdf_memfd(pdf_bytes: &[u8]) -> Result<OwnedFd, PreviewRasterError> {
        let name = b"lrs-preview-pdf\0";
        let raw_fd = unsafe {
            libc::memfd_create(
                name.as_ptr().cast::<libc::c_char>(),
                libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING,
            )
        };
        if raw_fd < 0 {
            return Err(PreviewRasterError::Memfd(format!(
                "memfd_create failed: {}",
                std::io::Error::last_os_error()
            )));
        }
        let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };

        let mut offset = 0usize;
        while offset < pdf_bytes.len() {
            let chunk = &pdf_bytes[offset..];
            let written = unsafe {
                libc::write(
                    fd.as_raw_fd(),
                    chunk.as_ptr().cast::<libc::c_void>(),
                    chunk.len(),
                )
            };
            if written < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(PreviewRasterError::Memfd(format!(
                    "write to memfd failed: {err}"
                )));
            }
            if written == 0 {
                return Err(PreviewRasterError::Memfd(
                    "zero-byte write while populating memfd".into(),
                ));
            }
            offset += written as usize;
        }

        let pos = unsafe { libc::lseek(fd.as_raw_fd(), 0, libc::SEEK_SET) };
        if pos != 0 {
            return Err(PreviewRasterError::Memfd(format!(
                "lseek(0) on memfd failed: {}",
                std::io::Error::last_os_error()
            )));
        }

        let seals = libc::F_SEAL_SHRINK
            | libc::F_SEAL_GROW
            | libc::F_SEAL_WRITE
            | libc::F_SEAL_SEAL;
        if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_ADD_SEALS, seals) } < 0 {
            return Err(PreviewRasterError::Memfd(format!(
                "fcntl(F_ADD_SEALS) on memfd failed: {}",
                std::io::Error::last_os_error()
            )));
        }

        Ok(fd)
    }

    let timeout_ms = limits.timeout.as_millis().min(u64::MAX as u128) as u64;
    let deadline = Instant::now().checked_add(limits.timeout).ok_or_else(|| {
        PreviewRasterError::InvalidGeometry("raster timeout exceeds clock range".into())
    })?;

    let stdin_fd = create_pdf_memfd(pdf_bytes)?;

    let dpi_arg = request.dpi.to_string();
    let mut cmd = Command::new(pdftoppm_path);
    cmd.args(["-r", &dpi_arg, "-f", "1", "-l", "1", "-singlefile"]);
    if let PreviewRasterRegion::Viewport(vp) = request.region {
        let x_arg = vp.x.to_string();
        let y_arg = vp.y.to_string();
        let w_arg = vp.width.to_string();
        let h_arg = vp.height.to_string();
        cmd.args(["-x", &x_arg, "-y", &y_arg, "-W", &w_arg, "-H", &h_arg]);
    }
    cmd.arg("-")
        .stdin(Stdio::from(stdin_fd))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|err| PreviewRasterError::Spawn(format!("{}: {err}", pdftoppm_path.display())))?;
    let mut guard = ChildGuard::new(child);

    let stdout_pipe = guard
        .take_stdout()
        .ok_or_else(|| PreviewRasterError::Spawn("missing child stdout pipe".into()))?;
    let stderr_pipe = guard
        .take_stderr()
        .ok_or_else(|| PreviewRasterError::Spawn("missing child stderr pipe".into()))?;

    set_nonblocking(stdout_pipe.as_raw_fd())?;
    set_pipe_capacity(stdout_pipe.as_raw_fd(), 1024 * 1024);
    set_nonblocking(stderr_pipe.as_raw_fd())?;

    let mut stdout_open = Some(stdout_pipe);
    let mut stderr_open = Some(stderr_pipe);
    let mut stdout_buf = Vec::with_capacity(initial_stdout_capacity);
    let mut stderr_buf = Vec::new();
    let mut scratch = [0u8; 64 * 1024];

    while stdout_open.is_some() || stderr_open.is_some() {
        let now = Instant::now();
        if now >= deadline {
            drop(stdout_open);
            drop(stderr_open);
            guard.kill_and_reap();
            return Err(PreviewRasterError::Timeout { timeout_ms });
        }
        let remaining = deadline.duration_since(now);
        let poll_ms = remaining
            .as_millis()
            .clamp(1, i32::MAX as u128) as libc::c_int;

        let mut pollfds = [
            libc::pollfd {
                fd: -1,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: -1,
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let mut nfds = 0usize;
        let mut stdout_idx = None;
        let mut stderr_idx = None;
        if let Some(ref pipe) = stdout_open {
            pollfds[nfds].fd = pipe.as_raw_fd();
            stdout_idx = Some(nfds);
            nfds += 1;
        }
        if let Some(ref pipe) = stderr_open {
            pollfds[nfds].fd = pipe.as_raw_fd();
            stderr_idx = Some(nfds);
            nfds += 1;
        }

        let ready = unsafe { libc::poll(pollfds.as_mut_ptr(), nfds as libc::nfds_t, poll_ms) };
        if ready < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            drop(stdout_open);
            drop(stderr_open);
            guard.kill_and_reap();
            return Err(PreviewRasterError::Io(format!("poll(2) failed: {err}")));
        }
        if ready == 0 {
            continue;
        }

        if let Some(idx) = stdout_idx {
            let revents = pollfds[idx].revents;
            if revents & libc::POLLNVAL != 0 {
                drop(stdout_open);
                drop(stderr_open);
                guard.kill_and_reap();
                return Err(PreviewRasterError::Io(
                    "poll(2) reported POLLNVAL on child stdout".into(),
                ));
            }
            if revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
                let fd = stdout_open.as_ref().expect("stdout open").as_raw_fd();
                match drain_pipe(
                    fd,
                    &mut stdout_buf,
                    effective_max_stdout,
                    deadline,
                    &mut scratch,
                )? {
                    DrainOutcome::Blocked => {}
                    DrainOutcome::Eof => {
                        stdout_open = None;
                    }
                    DrainOutcome::LimitExceeded => {
                        drop(stdout_open);
                        drop(stderr_open);
                        guard.kill_and_reap();
                        return Err(PreviewRasterError::OutputLimitExceeded {
                            limit: effective_max_stdout,
                        });
                    }
                    DrainOutcome::DeadlineExceeded => {
                        drop(stdout_open);
                        drop(stderr_open);
                        guard.kill_and_reap();
                        return Err(PreviewRasterError::Timeout { timeout_ms });
                    }
                }
            }
        }

        if let Some(idx) = stderr_idx {
            let revents = pollfds[idx].revents;
            if revents & libc::POLLNVAL != 0 {
                drop(stdout_open);
                drop(stderr_open);
                guard.kill_and_reap();
                return Err(PreviewRasterError::Io(
                    "poll(2) reported POLLNVAL on child stderr".into(),
                ));
            }
            if revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
                let fd = stderr_open.as_ref().expect("stderr open").as_raw_fd();
                match drain_pipe(
                    fd,
                    &mut stderr_buf,
                    limits.max_stderr_bytes,
                    deadline,
                    &mut scratch,
                )? {
                    DrainOutcome::Blocked => {}
                    DrainOutcome::Eof => {
                        stderr_open = None;
                    }
                    DrainOutcome::LimitExceeded => {
                        drop(stdout_open);
                        drop(stderr_open);
                        guard.kill_and_reap();
                        return Err(PreviewRasterError::StderrLimitExceeded {
                            limit: limits.max_stderr_bytes,
                        });
                    }
                    DrainOutcome::DeadlineExceeded => {
                        drop(stdout_open);
                        drop(stderr_open);
                        guard.kill_and_reap();
                        return Err(PreviewRasterError::Timeout { timeout_ms });
                    }
                }
            }
        }
    }

    // Both pipes are closed. Observe exit within the same deadline, even if
    // the last backoff slept past it.
    let status = wait_child_exit_before_deadline(&mut guard, deadline, timeout_ms, "pdftoppm")?;

    if !status.success() {
        return Err(PreviewRasterError::ProcessFailed {
            status_code: status.code(),
            signal: status.signal(),
            stderr: String::from_utf8_lossy(&stderr_buf).trim().to_string(),
        });
    }

    Ok(stdout_buf)
}
