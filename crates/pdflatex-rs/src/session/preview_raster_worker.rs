//! Crate-private, opt-in warm out-of-process Poppler preview raster backend for
//! [`PausedPagePreview`] PDF bytes.
//!
//! Supported scope:
//! - Linux hosts with an explicitly selected local Poppler worker
//!   executable built against Poppler `25.03.0` (`libpoppler-cpp.so.2`),
//!   verified via exact runtime-vs-header version equality and the `LRSH` v1
//!   startup handshake (`SUPPORTED_POPPLER_VERSION`).
//! - Standalone native helper source and manual build recipe live in
//!   `scripts/preview-worker/`. No external native library is linked into
//!   `pdflatex-rs`, and there is no `build.rs`, default dependency, built-in worker
//!   deployment, or automatic fallback to the single-shot `pdftoppm` backend.
//!
//! Safety and lifecycle contract:
//! - Each [`WarmPopplerPreviewRasterizer`] owns at most one child process and
//!   serves one serial request at a time (`&mut self`).
//! - Reuses production [`PausedPagePreview`] input and conservative MediaBox
//!   viewport bounds without touching `Vm`, `CompileAttempt`, continuity state,
//!   or TeX staging/publication.
//! - Uses one monotonic deadline per startup/request/shutdown, non-blocking
//!   `poll(2)` I/O, bounded `stderr` capture, and full pre-allocation header
//!   validation (magic, protocol version, `request_id`, status, dimensions,
//!   pixel cap, and exact payload length).
//! - Viewport requests match `pdftoppm` bit-for-bit; full-page requests use
//!   `poppler-cpp`'s native fractional-pixel rounding (which can differ by 1 px
//!   on fractional page edges from `pdftoppm`'s `ceil`, with identical pixels
//!   across the overlapping region).
//! - Protocol negotiation: default `LRSH` v1 hello flags stay strictly `0x0001`
//!   so older clients remain compatible with newer workers. This client sets
//!   the per-child environment markers
//!   `PDFLATEX_RS_WORKER_ADVERTISE_COMPACT_PIXELS=1` and
//!   `PDFLATEX_RS_WORKER_ADVERTISE_GRAY_HINT=1` on spawn (ignored by older
//!   workers/wrappers), sends `REQ_FLAG_COMPACT_PIXELS` (`0x0002`) only when
//!   the worker advertises `HELLO_FLAG_COMPACT_PIXELS` (`0x0002`), sends
//!   `REQ_FLAG_GRAYSCALE_HINT` (`0x0004`) only when the worker advertises
//!   `HELLO_FLAG_GRAY_HINT` (`0x0004`) and the exported page is provably
//!   monochrome, and accepts `Status::OkGray8` (`0x0100`) / `Status::OkRgb24`
//!   (`0x0200`) strictly in response to opted-in compact requests.
//! - Kills (`SIGKILL`), reaps, and marks the client unusable on any framing
//!   violation, timeout, limit violation, unexpected EOF, dimension mismatch,
//!   or I/O error; subsequent requests fail closed with
//!   [`PreviewRasterError::WorkerUnavailable`] (no unsafe automatic reuse).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::preview::PausedPagePreview;
use super::preview_raster::{
    PopplerPreviewRasterizer, PreviewRasterError, PreviewRasterLimits, PreviewRasterRequest,
    PreviewRasterResult, validate_limits, validate_preview_viewport_bounds,
};

/// Wire protocol version spoken by [`WarmPopplerPreviewRasterizer`].
pub(crate) const WORKER_PROTO_VERSION: u16 = 1;

/// Supported Poppler runtime version pin `(major, minor, micro)` on Linux.
pub(crate) const SUPPORTED_POPPLER_VERSION: (u16, u16, u16) = (25, 3, 0);

#[cfg(target_os = "linux")]
mod wire {
    pub(super) const HELLO_MAGIC: [u8; 4] = *b"LRSH";
    pub(super) const REQ_MAGIC: [u8; 4] = *b"LRSQ";
    pub(super) const RESP_MAGIC: [u8; 4] = *b"LRSR";

    pub(super) const HELLO_HEADER_BYTES: usize = 16;
    pub(super) const REQ_HEADER_BYTES: usize = 36;
    pub(super) const RESP_HEADER_BYTES: usize = 24;

    pub(super) const HELLO_FLAG_CAN_RENDER: u32 = 0x0001;
    pub(super) const HELLO_FLAG_COMPACT_PIXELS: u32 = 0x0002;
    pub(super) const HELLO_FLAG_GRAY_HINT: u32 = 0x0004;
    pub(super) const HELLO_KNOWN_FLAGS: u32 =
        HELLO_FLAG_CAN_RENDER | HELLO_FLAG_COMPACT_PIXELS | HELLO_FLAG_GRAY_HINT;
    pub(super) const REQ_FLAG_VIEWPORT: u16 = 0x0001;
    pub(super) const REQ_FLAG_COMPACT_PIXELS: u16 = 0x0002;
    pub(super) const REQ_FLAG_GRAYSCALE_HINT: u16 = 0x0004;
    pub(super) const ENV_ADVERTISE_COMPACT_PIXELS: &str =
        "PDFLATEX_RS_WORKER_ADVERTISE_COMPACT_PIXELS";
    pub(super) const ENV_ADVERTISE_GRAY_HINT: &str = "PDFLATEX_RS_WORKER_ADVERTISE_GRAY_HINT";

    pub(super) const WORKER_MAX_PDF_BYTES: usize = 32 * 1024 * 1024;
    pub(super) const WORKER_MAX_DPI: u32 = 600;
    pub(super) const WORKER_MAX_WIDTH: u32 = 8192;
    pub(super) const WORKER_MAX_HEIGHT: u32 = 8192;
    pub(super) const WORKER_MAX_PIXELS: usize = 16 * 1024 * 1024;
    pub(super) const WORKER_MAX_RGBA_BYTES: usize = WORKER_MAX_PIXELS * 4;
    pub(super) const WORKER_MAX_ERR_MSG_BYTES: usize = 4096;

    pub(super) const STATUS_OK: u16 = 0;
    pub(super) const STATUS_INVALID_PROTOCOL: u16 = 1;
    pub(super) const STATUS_INVALID_INPUT: u16 = 2;
    pub(super) const STATUS_INVALID_GEOMETRY: u16 = 3;
    pub(super) const STATUS_RENDER_FAILED: u16 = 4;
    pub(super) const STATUS_INTERNAL_ERROR: u16 = 5;
    pub(super) const STATUS_OK_GRAY8: u16 = 0x0100;
    pub(super) const STATUS_OK_RGB24: u16 = 0x0200;

    pub(super) fn get_u16_le(src: &[u8]) -> u16 {
        u16::from_le_bytes([src[0], src[1]])
    }

    pub(super) fn get_u32_le(src: &[u8]) -> u32 {
        u32::from_le_bytes([src[0], src[1], src[2], src[3]])
    }
}

/// Explicit crate-private preview raster backend selector. No automatic
/// fallback occurs between variants.
pub(crate) enum PreviewRasterBackend {
    SingleShot(PopplerPreviewRasterizer),
    WarmWorker(WarmPopplerPreviewRasterizer),
}

impl PreviewRasterBackend {
    pub(crate) fn is_usable(&self) -> bool {
        match self {
            PreviewRasterBackend::SingleShot(_) => true,
            PreviewRasterBackend::WarmWorker(worker) => worker.is_alive(),
        }
    }

    pub(crate) fn rasterize_preview(
        &mut self,
        preview: &PausedPagePreview,
        request: PreviewRasterRequest,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        match self {
            PreviewRasterBackend::SingleShot(rasterizer) => {
                rasterizer.rasterize_preview(preview, request)
            }
            PreviewRasterBackend::WarmWorker(worker) => worker.rasterize_preview(preview, request),
        }
    }

    pub(crate) fn rasterize_preview_compact(
        &mut self,
        preview: &PausedPagePreview,
        request: PreviewRasterRequest,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        match self {
            PreviewRasterBackend::SingleShot(rasterizer) => {
                rasterizer.rasterize_preview_compact(preview, request)
            }
            PreviewRasterBackend::WarmWorker(worker) => {
                worker.rasterize_preview_compact(preview, request)
            }
        }
    }
}

struct CachedPreviewFrame {
    /// Exact complete standalone one-page preview PDF bytes (no unchecked digest).
    pdf_bytes: Box<[u8]>,
    /// 1-based physical page number of the exported committed page.
    page_number: usize,
    /// Conservative MediaBox extent validated against viewport requests.
    viewport_size_bp: Option<[u32; 2]>,
    /// Exact rasterization parameters (DPI and full-page or pixel viewport).
    request: PreviewRasterRequest,
    /// Shared immutable RGBA8888 bitmap (avoids cloning pixels on hit and miss).
    raster: Arc<PreviewRasterResult>,
}

/// Crate-private, opt-in one-entry last-frame cache bound to one owned
/// [`PreviewRasterBackend`] instance.
///
/// Owning the backend ensures renderer or configuration replacement requires a
/// new cache instance and cannot leak pixels from a previous backend.
pub(crate) struct CachedPreviewRasterBackend {
    backend: PreviewRasterBackend,
    last_frame: Option<CachedPreviewFrame>,
    prefer_compact: bool,
}

impl CachedPreviewRasterBackend {
    pub(crate) fn new(backend: PreviewRasterBackend) -> Self {
        Self {
            backend,
            last_frame: None,
            prefer_compact: false,
        }
    }

    /// Opt in to compact lossless `Gray8`/`Rgb24` pixel frames when supported
    /// by the underlying raster backend (falling back automatically to RGBA8888
    /// for older v1 workers).
    pub(crate) fn new_compact(backend: PreviewRasterBackend) -> Self {
        Self {
            backend,
            last_frame: None,
            prefer_compact: true,
        }
    }

    pub(crate) fn backend(&self) -> &PreviewRasterBackend {
        &self.backend
    }

    pub(crate) fn has_cached_frame(&self) -> bool {
        self.last_frame.is_some()
    }

    pub(crate) fn clear_cache(&mut self) {
        self.last_frame = None;
    }

    /// Clear any cached frame and, if backed by a warm worker, shut it down cleanly.
    pub(crate) fn shutdown_worker(&mut self) -> Result<(), PreviewRasterError> {
        self.last_frame = None;
        match &mut self.backend {
            PreviewRasterBackend::SingleShot(_) => Ok(()),
            PreviewRasterBackend::WarmWorker(worker) => worker.shutdown(),
        }
    }

    /// Drop any cached frame and return the owned [`PreviewRasterBackend`].
    pub(crate) fn into_inner(self) -> PreviewRasterBackend {
        self.backend
    }

    /// Rasterize an already-exported [`PausedPagePreview`], reusing the single
    /// cached RGBA frame only when the exact complete PDF bytes, physical page,
    /// page bounds, and raster request match identically and the owned backend
    /// is verified healthy and ready.
    ///
    /// Returns `(raster, cache_hit)`.
    pub(crate) fn rasterize_preview(
        &mut self,
        preview: &PausedPagePreview,
        request: PreviewRasterRequest,
    ) -> Result<(Arc<PreviewRasterResult>, bool), PreviewRasterError> {
        let key_matches = self.last_frame.as_ref().is_some_and(|entry| {
            entry.page_number == preview.page_number
                && entry.request == request
                && entry.viewport_size_bp == preview.viewport_size_bp
                && entry.pdf_bytes.as_ref() == preview.bytes.as_slice()
        });

        if key_matches {
            match &mut self.backend {
                PreviewRasterBackend::WarmWorker(worker) => {
                    if let Err(err) = worker.check_ready_for_cache_hit() {
                        self.last_frame = None;
                        return Err(err);
                    }
                    validate_preview_viewport_bounds(preview, request)?;
                }
                PreviewRasterBackend::SingleShot(rasterizer) => {
                    validate_preview_viewport_bounds(preview, request)?;
                    #[cfg(not(target_os = "linux"))]
                    {
                        let _ = rasterizer;
                        self.last_frame = None;
                        return Err(PreviewRasterError::UnsupportedPlatform(
                            "in-memory Poppler preview rasterization requires Linux memfd",
                        ));
                    }
                    #[cfg(target_os = "linux")]
                    {
                        validate_limits(rasterizer.limits())?;
                    }
                }
            }
            let entry = self.last_frame.as_ref().expect("matched cached entry");
            return Ok((Arc::clone(&entry.raster), true));
        }

        let render_res = if self.prefer_compact {
            self.backend.rasterize_preview_compact(preview, request)
        } else {
            self.backend.rasterize_preview(preview, request)
        };
        match render_res {
            Ok(result) => {
                let raster = Arc::new(result);
                self.last_frame = Some(CachedPreviewFrame {
                    pdf_bytes: Box::from(preview.bytes.as_slice()),
                    page_number: preview.page_number,
                    viewport_size_bp: preview.viewport_size_bp,
                    request,
                    raster: Arc::clone(&raster),
                });
                Ok((raster, false))
            }
            Err(err) => {
                if !self.backend.is_usable() {
                    self.last_frame = None;
                }
                Err(err)
            }
        }
    }
}

/// Bounded reusable client owning one warm out-of-process Poppler worker child.
pub(crate) struct WarmPopplerPreviewRasterizer {
    worker_path: PathBuf,
    limits: PreviewRasterLimits,
    poppler_version: (u16, u16, u16),
    requests_sent: u64,
    #[cfg(target_os = "linux")]
    state: linux_impl::WorkerState,
}

impl WarmPopplerPreviewRasterizer {
    /// Start one local Poppler worker executable and verify its startup `LRSH`
    /// handshake within `limits.timeout`.
    pub(crate) fn start(
        worker_path: impl Into<PathBuf>,
        limits: PreviewRasterLimits,
    ) -> Result<Self, PreviewRasterError> {
        Self::start_inner(worker_path.into(), &[], limits)
    }

    #[cfg(test)]
    pub(super) fn start_with_args(
        worker_path: impl Into<PathBuf>,
        args: &[&str],
        limits: PreviewRasterLimits,
    ) -> Result<Self, PreviewRasterError> {
        Self::start_inner(worker_path.into(), args, limits)
    }

    fn start_inner(
        worker_path: PathBuf,
        args: &[&str],
        limits: PreviewRasterLimits,
    ) -> Result<Self, PreviewRasterError> {
        let timeout_ms = validate_limits(limits)?;
        if worker_path.as_os_str().is_empty() {
            return Err(PreviewRasterError::Spawn(
                "warm Poppler worker executable path must not be empty".into(),
            ));
        }

        #[cfg(not(target_os = "linux"))]
        {
            let _ = (args, timeout_ms);
            Err(PreviewRasterError::UnsupportedPlatform(
                "warm Poppler preview worker requires Linux",
            ))
        }

        #[cfg(target_os = "linux")]
        {
            let (live, poppler_version) =
                linux_impl::spawn_and_handshake(&worker_path, args, limits, timeout_ms)?;
            Ok(Self {
                worker_path,
                limits,
                poppler_version,
                requests_sent: 0,
                state: linux_impl::WorkerState::Ready(live),
            })
        }
    }

    pub(crate) fn worker_path(&self) -> &Path {
        &self.worker_path
    }

    pub(crate) fn limits(&self) -> PreviewRasterLimits {
        self.limits
    }

    pub(crate) fn poppler_version(&self) -> (u16, u16, u16) {
        self.poppler_version
    }

    pub(crate) fn requests_sent(&self) -> u64 {
        self.requests_sent
    }

    pub(crate) fn is_alive(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            matches!(self.state, linux_impl::WorkerState::Ready(_))
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }

    pub(crate) fn worker_pid(&self) -> Option<u32> {
        #[cfg(target_os = "linux")]
        {
            match &self.state {
                linux_impl::WorkerState::Ready(live) => live.pid(),
                linux_impl::WorkerState::Closed | linux_impl::WorkerState::Failed(_) => None,
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }

    /// Rasterize an already-exported [`PausedPagePreview`] through the warm
    /// worker, enforcing the same conservative MediaBox viewport bounds as the
    /// single-shot backend before sending any bytes to the child.
    pub(crate) fn rasterize_preview(
        &mut self,
        preview: &PausedPagePreview,
        request: PreviewRasterRequest,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        self.ensure_ready()?;
        validate_preview_viewport_bounds(preview, request)?;
        self.rasterize_bytes(&preview.bytes, request, false, preview.monochrome_only)
    }

    /// Rasterize into compact `Gray8`/`Rgb24` pixels when the worker advertised
    /// `HELLO_FLAG_COMPACT_PIXELS`, otherwise fall back cleanly to v1 RGBA8888.
    pub(crate) fn rasterize_preview_compact(
        &mut self,
        preview: &PausedPagePreview,
        request: PreviewRasterRequest,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        self.ensure_ready()?;
        validate_preview_viewport_bounds(preview, request)?;
        self.rasterize_bytes(&preview.bytes, request, true, preview.monochrome_only)
    }

    #[cfg(test)]
    pub(super) fn rasterize_pdf_bytes(
        &mut self,
        pdf_bytes: &[u8],
        request: PreviewRasterRequest,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        self.ensure_ready()?;
        self.rasterize_bytes(pdf_bytes, request, false, false)
    }

    #[cfg(test)]
    pub(super) fn rasterize_pdf_bytes_compact(
        &mut self,
        pdf_bytes: &[u8],
        request: PreviewRasterRequest,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        self.ensure_ready()?;
        self.rasterize_bytes(pdf_bytes, request, true, false)
    }

    #[cfg(test)]
    pub(super) fn supports_compact_pixels(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            matches!(&self.state, linux_impl::WorkerState::Ready(live) if live.supports_compact_pixels())
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }

    #[cfg(test)]
    pub(super) fn supports_gray_hint(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            matches!(&self.state, linux_impl::WorkerState::Ready(live) if live.supports_gray_hint())
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }

    /// Gracefully close the worker stdin pipe and wait for clean exit within
    /// `limits.timeout`, killing and reaping on timeout or non-zero exit.
    pub(crate) fn shutdown(&mut self) -> Result<(), PreviewRasterError> {
        #[cfg(not(target_os = "linux"))]
        {
            Err(PreviewRasterError::UnsupportedPlatform(
                "warm Poppler preview worker requires Linux",
            ))
        }

        #[cfg(target_os = "linux")]
        {
            linux_impl::shutdown_worker(&mut self.state, self.limits)
        }
    }

    fn ensure_ready(&self) -> Result<(), PreviewRasterError> {
        #[cfg(not(target_os = "linux"))]
        {
            Err(PreviewRasterError::UnsupportedPlatform(
                "warm Poppler preview worker requires Linux",
            ))
        }

        #[cfg(target_os = "linux")]
        {
            match &self.state {
                linux_impl::WorkerState::Ready(_) => Ok(()),
                linux_impl::WorkerState::Closed => Err(PreviewRasterError::WorkerUnavailable(
                    "warm Poppler worker has been shut down".into(),
                )),
                linux_impl::WorkerState::Failed(reason) => {
                    Err(PreviewRasterError::WorkerUnavailable(format!(
                        "warm Poppler worker is unusable after earlier failure: {reason}"
                    )))
                }
            }
        }
    }

    pub(super) fn check_ready_for_cache_hit(&mut self) -> Result<(), PreviewRasterError> {
        #[cfg(not(target_os = "linux"))]
        {
            Err(PreviewRasterError::UnsupportedPlatform(
                "warm Poppler preview worker requires Linux",
            ))
        }

        #[cfg(target_os = "linux")]
        {
            linux_impl::check_ready_for_cache_hit(&mut self.state, self.limits)
        }
    }

    fn rasterize_bytes(
        &mut self,
        pdf_bytes: &[u8],
        request: PreviewRasterRequest,
        allow_compact: bool,
        allow_gray_hint: bool,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (pdf_bytes, request, allow_compact, allow_gray_hint);
            Err(PreviewRasterError::UnsupportedPlatform(
                "warm Poppler preview worker requires Linux",
            ))
        }

        #[cfg(target_os = "linux")]
        {
            linux_impl::rasterize_bytes(
                &mut self.state,
                &mut self.requests_sent,
                self.limits,
                pdf_bytes,
                request,
                allow_compact,
                allow_gray_hint,
            )
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for WarmPopplerPreviewRasterizer {
    fn drop(&mut self) {
        if let linux_impl::WorkerState::Ready(mut live) =
            std::mem::replace(&mut self.state, linux_impl::WorkerState::Closed)
        {
            live.kill_and_reap();
        }
    }
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use std::os::fd::AsRawFd;
    use std::os::unix::process::ExitStatusExt;
    use std::path::Path;
    use std::process::{ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
    use std::time::Instant;

    use super::super::preview_raster::{
        ChildGuard, DrainOutcome, PreviewCompactPixels, PreviewRasterError, PreviewRasterLimits,
        PreviewRasterRegion, PreviewRasterRequest, PreviewRasterResult, drain_pipe,
        set_nonblocking, set_pipe_capacity, validate_limits, validate_output_dimensions,
        validate_request_common, wait_child_exit_before_deadline,
    };
    use super::wire::*;
    use super::{SUPPORTED_POPPLER_VERSION, WORKER_PROTO_VERSION};

    pub(super) enum WorkerState {
        Ready(LiveWorker),
        Closed,
        Failed(String),
    }

    pub(super) struct LiveWorker {
        stdin: Option<ChildStdin>,
        stdout: Option<ChildStdout>,
        stderr: Option<ChildStderr>,
        guard: ChildGuard,
        next_request_id: u32,
        supports_compact_pixels: bool,
        supports_gray_hint: bool,
    }

    impl LiveWorker {
        pub(super) fn pid(&self) -> Option<u32> {
            self.guard.pid()
        }

        #[cfg(test)]
        pub(super) fn supports_compact_pixels(&self) -> bool {
            self.supports_compact_pixels
        }

        #[cfg(test)]
        pub(super) fn supports_gray_hint(&self) -> bool {
            self.supports_gray_hint
        }

        pub(super) fn kill_and_reap(&mut self) {
            self.stdin = None;
            self.stdout = None;
            self.stderr = None;
            self.guard.kill_and_reap();
        }
    }

    fn poison(state: &mut WorkerState, err: PreviewRasterError) -> PreviewRasterError {
        let reason = err.to_string();
        if let WorkerState::Ready(mut live) =
            std::mem::replace(state, WorkerState::Failed(reason.clone()))
        {
            live.kill_and_reap();
        }
        err
    }

    fn remaining_poll_ms(deadline: Instant) -> Option<libc::c_int> {
        let now = Instant::now();
        if now >= deadline {
            return None;
        }
        let rem = deadline.duration_since(now);
        Some(rem.as_millis().clamp(1, i32::MAX as u128) as libc::c_int)
    }

    fn drain_worker_stderr(
        live: &mut LiveWorker,
        stderr_buf: &mut Vec<u8>,
        max_stderr_bytes: usize,
        deadline: Instant,
        timeout_ms: u64,
    ) -> Result<(), PreviewRasterError> {
        let Some(ref pipe) = live.stderr else {
            return Ok(());
        };
        let mut scratch = [0u8; 4096];
        match drain_pipe(
            pipe.as_raw_fd(),
            stderr_buf,
            max_stderr_bytes,
            deadline,
            &mut scratch,
        )? {
            DrainOutcome::Blocked => Ok(()),
            DrainOutcome::Eof => {
                live.stderr = None;
                Ok(())
            }
            DrainOutcome::LimitExceeded => Err(PreviewRasterError::StderrLimitExceeded {
                limit: max_stderr_bytes,
            }),
            DrainOutcome::DeadlineExceeded => Err(PreviewRasterError::Timeout { timeout_ms }),
        }
    }

    fn format_stderr_suffix(stderr_buf: &[u8]) -> String {
        let trimmed = String::from_utf8_lossy(stderr_buf).trim().to_string();
        if trimmed.is_empty() {
            String::new()
        } else {
            format!(" [stderr: {trimmed}]")
        }
    }

    fn drain_stderr_best_effort(
        live: &mut LiveWorker,
        stderr_buf: &mut Vec<u8>,
        max_stderr_bytes: usize,
        deadline: Instant,
        timeout_ms: u64,
    ) {
        let _ = drain_worker_stderr(live, stderr_buf, max_stderr_bytes, deadline, timeout_ms);
    }

    fn check_idle_before_request(
        live: &mut LiveWorker,
        stderr_buf: &mut Vec<u8>,
        max_stderr_bytes: usize,
        deadline: Instant,
        timeout_ms: u64,
    ) -> Result<(), PreviewRasterError> {
        drain_worker_stderr(live, stderr_buf, max_stderr_bytes, deadline, timeout_ms)?;

        let stdout_fd = live
            .stdout
            .as_ref()
            .ok_or_else(|| PreviewRasterError::WorkerProtocol("worker stdout closed".into()))?
            .as_raw_fd();

        loop {
            if Instant::now() >= deadline {
                return Err(PreviewRasterError::Timeout { timeout_ms });
            }
            let mut pfd = libc::pollfd {
                fd: stdout_fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let ready = unsafe { libc::poll(&mut pfd, 1, 0) };
            if ready < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(PreviewRasterError::Io(format!(
                    "poll(2) idle check failed: {err}"
                )));
            }
            if ready == 0 {
                return Ok(());
            }
            drain_stderr_best_effort(live, stderr_buf, max_stderr_bytes, deadline, timeout_ms);
            let suffix = format_stderr_suffix(stderr_buf);
            if pfd.revents & libc::POLLNVAL != 0 {
                return Err(PreviewRasterError::Io(
                    "poll(2) reported POLLNVAL on worker stdout".into(),
                ));
            }
            if pfd.revents & libc::POLLIN != 0 {
                return Err(PreviewRasterError::WorkerProtocol(format!(
                    "worker emitted unsolicited stdout bytes before request{suffix}"
                )));
            }
            return Err(PreviewRasterError::WorkerProtocol(format!(
                "worker closed stdout pipe before request{suffix}"
            )));
        }
    }

    fn write_request_deadline(
        live: &mut LiveWorker,
        header: &[u8; REQ_HEADER_BYTES],
        pdf_bytes: &[u8],
        stderr_buf: &mut Vec<u8>,
        max_stderr_bytes: usize,
        deadline: Instant,
        timeout_ms: u64,
    ) -> Result<(), PreviewRasterError> {
        let stdin_fd = live
            .stdin
            .as_ref()
            .ok_or_else(|| PreviewRasterError::WorkerProtocol("worker stdin closed".into()))?
            .as_raw_fd();

        let mut o1 = 0usize;
        let mut o2 = 0usize;
        while o1 < header.len() || o2 < pdf_bytes.len() {
            if Instant::now() >= deadline {
                return Err(PreviewRasterError::Timeout { timeout_ms });
            }

            let mut iov = [
                libc::iovec {
                    iov_base: std::ptr::null_mut(),
                    iov_len: 0,
                },
                libc::iovec {
                    iov_base: std::ptr::null_mut(),
                    iov_len: 0,
                },
            ];
            let mut iovcnt = 0usize;
            if o1 < header.len() {
                iov[iovcnt] = libc::iovec {
                    iov_base: header[o1..].as_ptr().cast_mut().cast::<libc::c_void>(),
                    iov_len: header.len() - o1,
                };
                iovcnt += 1;
            }
            if o2 < pdf_bytes.len() {
                iov[iovcnt] = libc::iovec {
                    iov_base: pdf_bytes[o2..].as_ptr().cast_mut().cast::<libc::c_void>(),
                    iov_len: pdf_bytes.len() - o2,
                };
                iovcnt += 1;
            }

            let written = unsafe { libc::writev(stdin_fd, iov.as_ptr(), iovcnt as libc::c_int) };
            if written > 0 {
                let mut w = written as usize;
                if o1 < header.len() {
                    let rem1 = header.len() - o1;
                    if w <= rem1 {
                        o1 += w;
                        continue;
                    }
                    o1 = header.len();
                    w -= rem1;
                }
                o2 += w;
                continue;
            }
            if written == 0 {
                return Err(PreviewRasterError::WorkerProtocol(
                    "zero-byte write to worker stdin".into(),
                ));
            }

            let err = std::io::Error::last_os_error();
            match err.kind() {
                std::io::ErrorKind::Interrupted => continue,
                std::io::ErrorKind::WouldBlock => {
                    let Some(poll_ms) = remaining_poll_ms(deadline) else {
                        return Err(PreviewRasterError::Timeout { timeout_ms });
                    };
                    let mut pollfds = [
                        libc::pollfd {
                            fd: stdin_fd,
                            events: libc::POLLOUT,
                            revents: 0,
                        },
                        libc::pollfd {
                            fd: -1,
                            events: libc::POLLIN,
                            revents: 0,
                        },
                    ];
                    let mut nfds = 1usize;
                    if let Some(ref stderr_pipe) = live.stderr {
                        pollfds[1].fd = stderr_pipe.as_raw_fd();
                        nfds = 2;
                    }
                    let ready =
                        unsafe { libc::poll(pollfds.as_mut_ptr(), nfds as libc::nfds_t, poll_ms) };
                    if ready < 0 {
                        let poll_err = std::io::Error::last_os_error();
                        if poll_err.kind() == std::io::ErrorKind::Interrupted {
                            continue;
                        }
                        return Err(PreviewRasterError::Io(format!(
                            "poll(POLLOUT) on worker stdin failed: {poll_err}"
                        )));
                    }
                    if ready == 0 {
                        continue;
                    }
                    if nfds == 2 {
                        let rev = pollfds[1].revents;
                        if rev & libc::POLLNVAL != 0 {
                            return Err(PreviewRasterError::Io(
                                "poll(2) reported POLLNVAL on worker stderr".into(),
                            ));
                        }
                        if rev & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
                            drain_worker_stderr(
                                live,
                                stderr_buf,
                                max_stderr_bytes,
                                deadline,
                                timeout_ms,
                            )?;
                        }
                    }
                    let in_rev = pollfds[0].revents;
                    if in_rev & libc::POLLNVAL != 0 {
                        return Err(PreviewRasterError::Io(
                            "poll(2) reported POLLNVAL on worker stdin".into(),
                        ));
                    }
                    if in_rev & (libc::POLLERR | libc::POLLHUP) != 0 {
                        drain_stderr_best_effort(
                            live,
                            stderr_buf,
                            max_stderr_bytes,
                            deadline,
                            timeout_ms,
                        );
                        let suffix = format_stderr_suffix(stderr_buf);
                        return Err(PreviewRasterError::WorkerProtocol(format!(
                            "worker closed stdin pipe while writing request{suffix}"
                        )));
                    }
                }
                std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset => {
                    drain_stderr_best_effort(
                        live,
                        stderr_buf,
                        max_stderr_bytes,
                        deadline,
                        timeout_ms,
                    );
                    let suffix = format_stderr_suffix(stderr_buf);
                    return Err(PreviewRasterError::WorkerProtocol(format!(
                        "worker closed stdin pipe while writing request ({err}){suffix}"
                    )));
                }
                _ => {
                    return Err(PreviewRasterError::Io(format!(
                        "writing request to worker stdin failed: {err}"
                    )));
                }
            }
        }
        Ok(())
    }

    enum ReadExactErr {
        Eof { read: usize, expected: usize },
        Raster(PreviewRasterError),
    }

    fn read_exact_deadline(
        live: &mut LiveWorker,
        dst: &mut [u8],
        stderr_buf: &mut Vec<u8>,
        max_stderr_bytes: usize,
        deadline: Instant,
        timeout_ms: u64,
    ) -> Result<(), ReadExactErr> {
        if dst.is_empty() {
            return Ok(());
        }
        let stdout_fd = live
            .stdout
            .as_ref()
            .ok_or_else(|| {
                ReadExactErr::Raster(PreviewRasterError::WorkerProtocol(
                    "worker stdout closed".into(),
                ))
            })?
            .as_raw_fd();

        let mut off = 0usize;
        while off < dst.len() {
            if Instant::now() >= deadline {
                return Err(ReadExactErr::Raster(PreviewRasterError::Timeout {
                    timeout_ms,
                }));
            }
            let n = unsafe {
                libc::read(
                    stdout_fd,
                    dst[off..].as_mut_ptr().cast::<libc::c_void>(),
                    dst.len() - off,
                )
            };
            if n > 0 {
                off += n as usize;
                continue;
            }
            if n == 0 {
                drain_stderr_best_effort(live, stderr_buf, max_stderr_bytes, deadline, timeout_ms);
                return Err(ReadExactErr::Eof {
                    read: off,
                    expected: dst.len(),
                });
            }
            let err = std::io::Error::last_os_error();
            match err.kind() {
                std::io::ErrorKind::Interrupted => continue,
                std::io::ErrorKind::WouldBlock => {
                    let Some(poll_ms) = remaining_poll_ms(deadline) else {
                        return Err(ReadExactErr::Raster(PreviewRasterError::Timeout {
                            timeout_ms,
                        }));
                    };
                    let mut pollfds = [
                        libc::pollfd {
                            fd: stdout_fd,
                            events: libc::POLLIN,
                            revents: 0,
                        },
                        libc::pollfd {
                            fd: -1,
                            events: libc::POLLIN,
                            revents: 0,
                        },
                    ];
                    let mut nfds = 1usize;
                    if let Some(ref stderr_pipe) = live.stderr {
                        pollfds[1].fd = stderr_pipe.as_raw_fd();
                        nfds = 2;
                    }
                    let ready =
                        unsafe { libc::poll(pollfds.as_mut_ptr(), nfds as libc::nfds_t, poll_ms) };
                    if ready < 0 {
                        let poll_err = std::io::Error::last_os_error();
                        if poll_err.kind() == std::io::ErrorKind::Interrupted {
                            continue;
                        }
                        return Err(ReadExactErr::Raster(PreviewRasterError::Io(format!(
                            "poll(POLLIN) on worker stdout failed: {poll_err}"
                        ))));
                    }
                    if ready == 0 {
                        continue;
                    }
                    if nfds == 2 {
                        let rev = pollfds[1].revents;
                        if rev & libc::POLLNVAL != 0 {
                            return Err(ReadExactErr::Raster(PreviewRasterError::Io(
                                "poll(2) reported POLLNVAL on worker stderr".into(),
                            )));
                        }
                        if rev & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
                            drain_worker_stderr(
                                live,
                                stderr_buf,
                                max_stderr_bytes,
                                deadline,
                                timeout_ms,
                            )
                            .map_err(ReadExactErr::Raster)?;
                        }
                    }
                    if pollfds[0].revents & libc::POLLNVAL != 0 {
                        return Err(ReadExactErr::Raster(PreviewRasterError::Io(
                            "poll(2) reported POLLNVAL on worker stdout".into(),
                        )));
                    }
                }
                _ => {
                    return Err(ReadExactErr::Raster(PreviewRasterError::Io(format!(
                        "reading response from worker stdout failed: {err}"
                    ))));
                }
            }
        }
        Ok(())
    }

    pub(super) fn spawn_and_handshake(
        worker_path: &Path,
        args: &[&str],
        limits: PreviewRasterLimits,
        timeout_ms: u64,
    ) -> Result<(LiveWorker, (u16, u16, u16)), PreviewRasterError> {
        let deadline = Instant::now().checked_add(limits.timeout).ok_or_else(|| {
            PreviewRasterError::InvalidGeometry("raster timeout exceeds clock range".into())
        })?;

        let mut cmd = Command::new(worker_path);
        cmd.args(args)
            .env(ENV_ADVERTISE_COMPACT_PIXELS, "1")
            .env(ENV_ADVERTISE_GRAY_HINT, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let child = cmd.spawn().map_err(|err| {
            PreviewRasterError::Spawn(format!("{}: {err}", worker_path.display()))
        })?;
        let mut guard = ChildGuard::new(child);
        let stdin = guard
            .take_stdin()
            .ok_or_else(|| PreviewRasterError::Spawn("missing worker stdin pipe".into()))?;
        let stdout = guard
            .take_stdout()
            .ok_or_else(|| PreviewRasterError::Spawn("missing worker stdout pipe".into()))?;
        let stderr = guard
            .take_stderr()
            .ok_or_else(|| PreviewRasterError::Spawn("missing worker stderr pipe".into()))?;

        set_nonblocking(stdin.as_raw_fd())?;
        set_pipe_capacity(stdin.as_raw_fd(), 256 * 1024);
        set_nonblocking(stdout.as_raw_fd())?;
        set_pipe_capacity(stdout.as_raw_fd(), 1024 * 1024);
        set_nonblocking(stderr.as_raw_fd())?;

        let mut live = LiveWorker {
            stdin: Some(stdin),
            stdout: Some(stdout),
            stderr: Some(stderr),
            guard,
            next_request_id: 1,
            supports_compact_pixels: false,
            supports_gray_hint: false,
        };

        let mut stderr_buf = Vec::new();
        let mut hello_raw = [0u8; HELLO_HEADER_BYTES];
        match read_exact_deadline(
            &mut live,
            &mut hello_raw,
            &mut stderr_buf,
            limits.max_stderr_bytes,
            deadline,
            timeout_ms,
        ) {
            Ok(()) => {}
            Err(ReadExactErr::Raster(err)) => {
                live.kill_and_reap();
                return Err(err);
            }
            Err(ReadExactErr::Eof { read, expected }) => {
                live.kill_and_reap();
                let suffix = format_stderr_suffix(&stderr_buf);
                return Err(PreviewRasterError::WorkerHandshake(format!(
                    "worker closed stdout before completing handshake ({read}/{expected} bytes){suffix}"
                )));
            }
        }

        if Instant::now() >= deadline {
            live.kill_and_reap();
            return Err(PreviewRasterError::Timeout { timeout_ms });
        }

        if hello_raw[0..4] != HELLO_MAGIC {
            live.kill_and_reap();
            return Err(PreviewRasterError::WorkerHandshake(
                "invalid worker handshake magic".into(),
            ));
        }
        let proto_version = get_u16_le(&hello_raw[4..6]);
        if proto_version != WORKER_PROTO_VERSION {
            live.kill_and_reap();
            return Err(PreviewRasterError::WorkerHandshake(format!(
                "unsupported worker protocol version {proto_version} (expected {WORKER_PROTO_VERSION})"
            )));
        }
        let poppler_version = (
            get_u16_le(&hello_raw[6..8]),
            get_u16_le(&hello_raw[8..10]),
            get_u16_le(&hello_raw[10..12]),
        );
        let flags = get_u32_le(&hello_raw[12..16]);
        if (flags & HELLO_FLAG_CAN_RENDER) == 0 {
            live.kill_and_reap();
            return Err(PreviewRasterError::WorkerHandshake(
                "worker reports can_render=false".into(),
            ));
        }
        if (flags & !HELLO_KNOWN_FLAGS) != 0 {
            live.kill_and_reap();
            return Err(PreviewRasterError::WorkerHandshake(format!(
                "worker reported unknown handshake flags 0x{flags:08x}"
            )));
        }
        live.supports_compact_pixels = (flags & HELLO_FLAG_COMPACT_PIXELS) != 0;
        live.supports_gray_hint = (flags & HELLO_FLAG_GRAY_HINT) != 0;
        if poppler_version != SUPPORTED_POPPLER_VERSION {
            live.kill_and_reap();
            return Err(PreviewRasterError::WorkerHandshake(format!(
                "unsupported worker Poppler version {}.{}.{} (supported: {}.{}.{})",
                poppler_version.0,
                poppler_version.1,
                poppler_version.2,
                SUPPORTED_POPPLER_VERSION.0,
                SUPPORTED_POPPLER_VERSION.1,
                SUPPORTED_POPPLER_VERSION.2,
            )));
        }

        Ok((live, poppler_version))
    }

    pub(super) fn check_ready_for_cache_hit(
        state: &mut WorkerState,
        limits: PreviewRasterLimits,
    ) -> Result<(), PreviewRasterError> {
        let timeout_ms = validate_limits(limits)?;
        let deadline = Instant::now().checked_add(limits.timeout).ok_or_else(|| {
            PreviewRasterError::InvalidGeometry("raster timeout exceeds clock range".into())
        })?;

        match state {
            WorkerState::Ready(live) => {
                if live.next_request_id == 0 {
                    return Err(PreviewRasterError::WorkerUnavailable(
                        "warm Poppler worker request_id space exhausted".into(),
                    ));
                }
            }
            WorkerState::Closed => {
                return Err(PreviewRasterError::WorkerUnavailable(
                    "warm Poppler worker has been shut down".into(),
                ));
            }
            WorkerState::Failed(reason) => {
                return Err(PreviewRasterError::WorkerUnavailable(format!(
                    "warm Poppler worker is unusable after earlier failure: {reason}"
                )));
            }
        }

        let mut stderr_buf = Vec::new();
        let err = {
            let WorkerState::Ready(live) = state else {
                unreachable!("state checked Ready");
            };
            match live.guard.try_wait() {
                Ok(Some(status)) => {
                    drain_stderr_best_effort(
                        live,
                        &mut stderr_buf,
                        limits.max_stderr_bytes,
                        deadline,
                        timeout_ms,
                    );
                    Some(PreviewRasterError::ProcessFailed {
                        status_code: status.code(),
                        signal: status.signal(),
                        stderr: String::from_utf8_lossy(&stderr_buf).trim().to_string(),
                    })
                }
                Ok(None) => check_idle_before_request(
                    live,
                    &mut stderr_buf,
                    limits.max_stderr_bytes,
                    deadline,
                    timeout_ms,
                )
                .err(),
                Err(io_err) => Some(PreviewRasterError::Io(format!(
                    "waitpid(WNOHANG) on warm Poppler worker failed: {io_err}"
                ))),
            }
        };

        if let Some(err) = err {
            return Err(poison(state, err));
        }
        Ok(())
    }

    pub(super) fn rasterize_bytes(
        state: &mut WorkerState,
        requests_sent: &mut u64,
        limits: PreviewRasterLimits,
        pdf_bytes: &[u8],
        request: PreviewRasterRequest,
        allow_compact: bool,
        allow_gray_hint: bool,
    ) -> Result<PreviewRasterResult, PreviewRasterError> {
        let timeout_ms = validate_limits(limits)?;

        let effective_max_pdf = limits.max_pdf_bytes.min(WORKER_MAX_PDF_BYTES);
        let effective_max_dpi = limits.max_dpi.min(WORKER_MAX_DPI);
        let effective_max_width = limits.max_width.min(WORKER_MAX_WIDTH);
        let effective_max_height = limits.max_height.min(WORKER_MAX_HEIGHT);
        let max_pixels_by_dims =
            (effective_max_width as usize).saturating_mul(effective_max_height as usize);
        let effective_max_pixels = limits
            .max_pixels
            .min(max_pixels_by_dims)
            .min(WORKER_MAX_PIXELS);
        let effective_max_rgba = effective_max_pixels
            .saturating_mul(4)
            .min(WORKER_MAX_RGBA_BYTES);

        // Validate caller inputs before touching the worker stream so invalid
        // caller requests never disturb a healthy warm child.
        validate_request_common(
            pdf_bytes,
            request,
            effective_max_pdf,
            effective_max_dpi,
            effective_max_width,
            effective_max_height,
            effective_max_pixels,
        )?;
        let pdf_len_u32 = u32::try_from(pdf_bytes.len()).map_err(|_| {
            PreviewRasterError::InvalidInput("PDF length exceeds protocol u32 range".into())
        })?;

        let deadline = Instant::now().checked_add(limits.timeout).ok_or_else(|| {
            PreviewRasterError::InvalidGeometry("raster timeout exceeds clock range".into())
        })?;

        let (req_id, request_compact, request_gray_hint) = match state {
            WorkerState::Ready(live) => {
                if live.next_request_id == 0 {
                    return Err(PreviewRasterError::WorkerUnavailable(
                        "warm Poppler worker request_id space exhausted".into(),
                    ));
                }
                let id = live.next_request_id;
                live.next_request_id = id.checked_add(1).unwrap_or(0);
                (
                    id,
                    allow_compact && live.supports_compact_pixels,
                    allow_gray_hint && live.supports_gray_hint,
                )
            }
            WorkerState::Closed => {
                return Err(PreviewRasterError::WorkerUnavailable(
                    "warm Poppler worker has been shut down".into(),
                ));
            }
            WorkerState::Failed(reason) => {
                return Err(PreviewRasterError::WorkerUnavailable(format!(
                    "warm Poppler worker is unusable after earlier failure: {reason}"
                )));
            }
        };

        let mut req_raw = [0u8; REQ_HEADER_BYTES];
        let (mut flags, x, y, width, height) = match request.region {
            PreviewRasterRegion::FullPage => (0u16, 0u32, 0u32, 0u32, 0u32),
            PreviewRasterRegion::Viewport(vp) => {
                (REQ_FLAG_VIEWPORT, vp.x, vp.y, vp.width, vp.height)
            }
        };
        if request_compact {
            flags |= REQ_FLAG_COMPACT_PIXELS;
        }
        if request_gray_hint {
            flags |= REQ_FLAG_GRAYSCALE_HINT;
        }
        req_raw[0..4].copy_from_slice(&REQ_MAGIC);
        req_raw[4..6].copy_from_slice(&WORKER_PROTO_VERSION.to_le_bytes());
        req_raw[6..8].copy_from_slice(&flags.to_le_bytes());
        req_raw[8..12].copy_from_slice(&req_id.to_le_bytes());
        req_raw[12..16].copy_from_slice(&request.dpi.to_le_bytes());
        req_raw[16..20].copy_from_slice(&x.to_le_bytes());
        req_raw[20..24].copy_from_slice(&y.to_le_bytes());
        req_raw[24..28].copy_from_slice(&width.to_le_bytes());
        req_raw[28..32].copy_from_slice(&height.to_le_bytes());
        req_raw[32..36].copy_from_slice(&pdf_len_u32.to_le_bytes());

        let mut stderr_buf = Vec::new();
        let mut resp_raw = [0u8; RESP_HEADER_BYTES];
        {
            let WorkerState::Ready(live) = state else {
                unreachable!("state checked above");
            };
            if let Err(err) = check_idle_before_request(
                live,
                &mut stderr_buf,
                limits.max_stderr_bytes,
                deadline,
                timeout_ms,
            ) {
                return Err(poison(state, err));
            }
            *requests_sent = requests_sent.saturating_add(1);
            if let Err(err) = write_request_deadline(
                live,
                &req_raw,
                pdf_bytes,
                &mut stderr_buf,
                limits.max_stderr_bytes,
                deadline,
                timeout_ms,
            ) {
                return Err(poison(state, err));
            }
            match read_exact_deadline(
                live,
                &mut resp_raw,
                &mut stderr_buf,
                limits.max_stderr_bytes,
                deadline,
                timeout_ms,
            ) {
                Ok(()) => {}
                Err(ReadExactErr::Raster(err)) => return Err(poison(state, err)),
                Err(ReadExactErr::Eof { read, expected }) => {
                    let suffix = format_stderr_suffix(&stderr_buf);
                    return Err(poison(
                        state,
                        PreviewRasterError::WorkerProtocol(format!(
                            "worker closed stdout while reading response header ({read}/{expected} bytes){suffix}"
                        )),
                    ));
                }
            }
        }

        // Full response header validation before any payload allocation.
        if resp_raw[0..4] != RESP_MAGIC {
            return Err(poison(
                state,
                PreviewRasterError::WorkerProtocol("invalid response header magic".into()),
            ));
        }
        let resp_proto = get_u16_le(&resp_raw[4..6]);
        if resp_proto != WORKER_PROTO_VERSION {
            return Err(poison(
                state,
                PreviewRasterError::WorkerProtocol(format!(
                    "unexpected response protocol version {resp_proto} (expected {WORKER_PROTO_VERSION})"
                )),
            ));
        }
        let resp_status = get_u16_le(&resp_raw[6..8]);
        let resp_req_id = get_u32_le(&resp_raw[8..12]);
        let resp_width = get_u32_le(&resp_raw[12..16]);
        let resp_height = get_u32_le(&resp_raw[16..20]);
        let resp_payload_len = get_u32_le(&resp_raw[20..24]) as usize;

        if resp_req_id != req_id {
            return Err(poison(
                state,
                PreviewRasterError::WorkerProtocol(format!(
                    "response request_id {resp_req_id} did not match expected {req_id}"
                )),
            ));
        }

        let is_ok_status = match resp_status {
            STATUS_OK => true,
            STATUS_OK_GRAY8 | STATUS_OK_RGB24 => {
                if !request_compact {
                    return Err(poison(
                        state,
                        PreviewRasterError::WorkerProtocol(format!(
                            "worker sent unsolicited compact pixel status 0x{resp_status:04x}"
                        )),
                    ));
                }
                true
            }
            _ => false,
        };

        if !is_ok_status {
            if resp_status > STATUS_INTERNAL_ERROR {
                return Err(poison(
                    state,
                    PreviewRasterError::WorkerProtocol(format!(
                        "unknown worker response status {resp_status}"
                    )),
                ));
            }
            if resp_width != 0 || resp_height != 0 {
                return Err(poison(
                    state,
                    PreviewRasterError::WorkerProtocol(format!(
                        "error response carried non-zero dimensions {resp_width}x{resp_height}"
                    )),
                ));
            }
            if resp_payload_len > WORKER_MAX_ERR_MSG_BYTES {
                return Err(poison(
                    state,
                    PreviewRasterError::OutputLimitExceeded {
                        limit: WORKER_MAX_ERR_MSG_BYTES,
                    },
                ));
            }

            let mut msg_buf = vec![0u8; resp_payload_len];
            {
                let WorkerState::Ready(live) = state else {
                    unreachable!("state still Ready");
                };
                match read_exact_deadline(
                    live,
                    &mut msg_buf,
                    &mut stderr_buf,
                    limits.max_stderr_bytes,
                    deadline,
                    timeout_ms,
                ) {
                    Ok(()) => {}
                    Err(ReadExactErr::Raster(err)) => return Err(poison(state, err)),
                    Err(ReadExactErr::Eof { read, expected }) => {
                        let suffix = format_stderr_suffix(&stderr_buf);
                        return Err(poison(
                            state,
                            PreviewRasterError::WorkerProtocol(format!(
                                "worker closed stdout while reading error message ({read}/{expected} bytes){suffix}"
                            )),
                        ));
                    }
                }
            }
            if Instant::now() >= deadline {
                return Err(poison(state, PreviewRasterError::Timeout { timeout_ms }));
            }

            let msg = String::from_utf8_lossy(&msg_buf).into_owned();
            return match resp_status {
                STATUS_INVALID_INPUT => Err(PreviewRasterError::InvalidInput(msg)),
                STATUS_INVALID_GEOMETRY => Err(PreviewRasterError::InvalidGeometry(msg)),
                STATUS_RENDER_FAILED => Err(PreviewRasterError::WorkerRenderFailed(msg)),
                STATUS_INVALID_PROTOCOL => {
                    Err(poison(state, PreviewRasterError::WorkerProtocol(msg)))
                }
                STATUS_INTERNAL_ERROR => Err(poison(
                    state,
                    PreviewRasterError::WorkerProtocol(format!("worker internal error: {msg}")),
                )),
                _ => unreachable!("status checked <= STATUS_INTERNAL_ERROR"),
            };
        }

        // OK status: validate length, non-zero dims, viewport/limit dims, and
        // exact pixel byte length BEFORE allocating the pixel buffer.
        let (bytes_per_pixel, max_payload_bytes, format_label) = match resp_status {
            STATUS_OK => (4usize, effective_max_rgba, "RGBA"),
            STATUS_OK_RGB24 => (
                3usize,
                effective_max_pixels
                    .saturating_mul(3)
                    .min(WORKER_MAX_PIXELS * 3),
                "RGB24",
            ),
            STATUS_OK_GRAY8 => (1usize, effective_max_pixels.min(WORKER_MAX_PIXELS), "Gray8"),
            _ => unreachable!("checked is_ok_status above"),
        };
        if resp_payload_len > max_payload_bytes {
            return Err(poison(
                state,
                PreviewRasterError::OutputLimitExceeded {
                    limit: max_payload_bytes,
                },
            ));
        }
        if resp_width == 0 || resp_height == 0 {
            return Err(poison(
                state,
                PreviewRasterError::WorkerProtocol(format!(
                    "zero image dimension {resp_width}x{resp_height} in worker response"
                )),
            ));
        }
        let pixels = match validate_output_dimensions(
            resp_width,
            resp_height,
            request,
            effective_max_width,
            effective_max_height,
            effective_max_pixels,
        ) {
            Ok(pixels) => pixels,
            Err(err) => return Err(poison(state, err)),
        };
        let Some(expected_bytes) = pixels.checked_mul(bytes_per_pixel) else {
            return Err(poison(
                state,
                PreviewRasterError::WorkerProtocol(format!("{format_label} byte count overflow")),
            ));
        };
        if resp_payload_len != expected_bytes {
            return Err(poison(
                state,
                PreviewRasterError::WorkerProtocol(format!(
                    "worker {format_label} payload length {resp_payload_len} does not match expected {expected_bytes} for {resp_width}x{resp_height}"
                )),
            ));
        }

        let mut payload = vec![0u8; expected_bytes];
        {
            let WorkerState::Ready(live) = state else {
                unreachable!("state still Ready");
            };
            match read_exact_deadline(
                live,
                &mut payload,
                &mut stderr_buf,
                limits.max_stderr_bytes,
                deadline,
                timeout_ms,
            ) {
                Ok(()) => {}
                Err(ReadExactErr::Raster(err)) => return Err(poison(state, err)),
                Err(ReadExactErr::Eof { read, expected }) => {
                    let suffix = format_stderr_suffix(&stderr_buf);
                    return Err(poison(
                        state,
                        PreviewRasterError::WorkerProtocol(format!(
                            "worker closed stdout mid-payload ({read}/{expected} bytes){suffix}"
                        )),
                    ));
                }
            }
        }
        if Instant::now() >= deadline {
            return Err(poison(state, PreviewRasterError::Timeout { timeout_ms }));
        }

        let (rgba, compact) = match resp_status {
            STATUS_OK => (payload, None),
            STATUS_OK_GRAY8 => (Vec::new(), Some(PreviewCompactPixels::Gray8(payload))),
            STATUS_OK_RGB24 => (
                Vec::new(),
                Some(PreviewCompactPixels::Rgb24 {
                    bytes: payload,
                    known_non_gray: true,
                }),
            ),
            _ => unreachable!("checked is_ok_status above"),
        };

        Ok(PreviewRasterResult {
            width: resp_width,
            height: resp_height,
            dpi: request.dpi,
            region: request.region,
            rgba,
            compact,
        })
    }

    pub(super) fn shutdown_worker(
        state: &mut WorkerState,
        limits: PreviewRasterLimits,
    ) -> Result<(), PreviewRasterError> {
        let timeout_ms = validate_limits(limits)?;
        match state {
            WorkerState::Closed => return Ok(()),
            WorkerState::Failed(reason) => {
                return Err(PreviewRasterError::WorkerUnavailable(format!(
                    "warm Poppler worker is unusable after earlier failure: {reason}"
                )));
            }
            WorkerState::Ready(_) => {}
        }

        let deadline = Instant::now().checked_add(limits.timeout).ok_or_else(|| {
            PreviewRasterError::InvalidGeometry("raster timeout exceeds clock range".into())
        })?;

        let WorkerState::Ready(mut live) = std::mem::replace(state, WorkerState::Closed) else {
            unreachable!("state checked Ready");
        };

        // Closing stdin signals clean EOF to the worker request loop.
        live.stdin = None;

        let status = match wait_child_exit_before_deadline(
            &mut live.guard,
            deadline,
            timeout_ms,
            "warm Poppler worker",
        ) {
            Ok(status) => status,
            Err(err) => {
                live.kill_and_reap();
                *state = WorkerState::Failed(err.to_string());
                return Err(err);
            }
        };

        let mut stderr_buf = Vec::new();
        drain_stderr_best_effort(
            &mut live,
            &mut stderr_buf,
            limits.max_stderr_bytes,
            deadline,
            timeout_ms,
        );
        live.stdout = None;
        live.stderr = None;

        if !status.success() {
            let err = PreviewRasterError::ProcessFailed {
                status_code: status.code(),
                signal: status.signal(),
                stderr: String::from_utf8_lossy(&stderr_buf).trim().to_string(),
            };
            *state = WorkerState::Failed(err.to_string());
            return Err(err);
        }

        Ok(())
    }
}
