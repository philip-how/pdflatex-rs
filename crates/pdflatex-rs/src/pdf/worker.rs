//! Job-local workers for compression of owned PDF stream inputs. Object
//! numbers, PDF write order, file access and diagnostics belong to the VM.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle};

use super::object::SharedStreamBody;

const MIN_ASYNC_STREAM_BYTES: usize = 2048;
const MAX_IN_FLIGHT_BYTES: usize = 64 * 1024 * 1024;
const MAX_QUEUED_JOBS: usize = 16;
const MAX_WORKERS: usize = 3;

#[derive(Debug, Default)]
pub(crate) struct DeferredBody {
    value: OnceLock<Result<SharedStreamBody, String>>,
    completing: Mutex<()>,
    ready: Condvar,
}

impl DeferredBody {
    pub(crate) fn as_stream(&self) -> Result<&SharedStreamBody, String> {
        let value = match self.value.get() {
            Some(value) => value,
            None => {
                let mut lock = self.completing.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if let Some(value) = self.value.get() {
                        break value;
                    }
                    lock = self.ready.wait(lock).unwrap_or_else(|e| e.into_inner());
                }
            }
        };
        value.as_ref().map_err(Clone::clone)
    }

    /// Non-blocking payload length check when the worker has already finished.
    pub(crate) fn try_payload_len(&self) -> Option<usize> {
        self.value
            .get()
            .and_then(|res| res.as_ref().ok().map(|s| s.payload_len()))
    }

    /// Shared immutable payload handle once completed (zero payload copy).
    pub(crate) fn payload_arc(&self) -> Option<Arc<[u8]>> {
        self.as_stream().ok().map(|s| s.payload_arc())
    }

    #[cfg(test)]
    pub(crate) fn to_vec(&self) -> Result<Vec<u8>, String> {
        self.as_stream().map(SharedStreamBody::to_vec)
    }

    fn complete(&self, result: Result<SharedStreamBody, String>) {
        let _lock = self.completing.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.value.set(result);
        self.ready.notify_all();
    }
}

pub(crate) fn build_stream_shared(
    data: Cow<'_, [u8]>,
    header: &[u8],
    level: i32,
) -> Result<SharedStreamBody, String> {
    if level <= 0 {
        let payload: Arc<[u8]> = Arc::from(data.into_owned());
        return Ok(SharedStreamBody::new(header, "", payload));
    }
    let compressed = super::deflate_bytes(&data, level)?;
    drop(data);
    let payload: Arc<[u8]> = Arc::from(compressed);
    Ok(SharedStreamBody::new(
        header,
        "/Filter /FlateDecode",
        payload,
    ))
}

#[cfg(test)]
pub(crate) fn build_stream(data: &[u8], header: &[u8], level: i32) -> Result<Vec<u8>, String> {
    build_stream_shared(Cow::Borrowed(data), header, level).map(|s| s.to_vec())
}

struct Job {
    input: Vec<u8>,
    header: Vec<u8>,
    level: i32,
    bytes: usize,
    body: Arc<DeferredBody>,
    cache_store: Option<(
        super::font::PdfCompressionCacheHandle,
        super::font::DeflateStreamCacheKey,
    )>,
    #[cfg(test)]
    test_panic: bool,
}

#[derive(Default)]
struct Queue {
    pending: VecDeque<Job>,
    in_flight_bytes: usize,
    workers: Vec<JoinHandle<()>>,
    live_workers: usize,
    idle_workers: usize,
    closing: bool,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    available: Condvar,
}

struct JobGuard<'a> {
    shared: &'a Shared,
    body: Arc<DeferredBody>,
    bytes: usize,
    completed: bool,
}

impl Drop for JobGuard<'_> {
    fn drop(&mut self) {
        if !self.completed && Arc::strong_count(&self.body) > 1 {
            self.body
                .complete(Err("PDF stream compression panicked".into()));
        }
        let mut queue = self
            .shared
            .queue
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        queue.in_flight_bytes = queue.in_flight_bytes.saturating_sub(self.bytes);
    }
}

struct WorkerGuard<'a> {
    shared: &'a Shared,
    exited_normally: bool,
}

impl Drop for WorkerGuard<'_> {
    fn drop(&mut self) {
        if self.exited_normally {
            return;
        }
        let mut queue = self
            .shared
            .queue
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        queue.live_workers = queue.live_workers.saturating_sub(1);
        if queue.live_workers == 0 {
            while let Some(job) = queue.pending.pop_front() {
                queue.in_flight_bytes = queue.in_flight_bytes.saturating_sub(job.bytes);
                if Arc::strong_count(&job.body) > 1 {
                    job.body.complete(Err(
                        "PDF stream compression worker terminated unexpectedly".into(),
                    ));
                }
            }
        }
    }
}

impl Shared {
    fn run(&self, job: Job) {
        let Job {
            input,
            header,
            level,
            bytes,
            body,
            cache_store,
            #[cfg(test)]
            test_panic,
        } = job;
        let mut guard = JobGuard {
            shared: self,
            body,
            bytes,
            completed: false,
        };
        // A dropped object store has no consumer for this stream. Snapshot
        // and preview clones keep their own references to the result.
        if Arc::strong_count(&guard.body) > 1 {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                #[cfg(test)]
                if test_panic {
                    panic!("injected PDF worker panic");
                }
                if level <= 0 {
                    let payload: Arc<[u8]> = Arc::from(input);
                    return Ok(SharedStreamBody::new(&header, "", payload));
                }
                let compressed = super::deflate_bytes(&input, level)?;
                drop(input);
                let payload: Arc<[u8]> = Arc::from(compressed);
                if let Some((cache, key)) = cache_store {
                    if super::font::deflate_payload_fits_cache(payload.len()) {
                        if let Ok(mut guard) = cache.lock() {
                            guard.insert_deflate_stream(key, Arc::clone(&payload));
                        }
                    }
                }
                Ok(SharedStreamBody::new(
                    &header,
                    "/Filter /FlateDecode",
                    payload,
                ))
            }))
            .unwrap_or_else(|_| Err("PDF stream compression panicked".into()));
            guard.body.complete(result);
            guard.completed = true;
        } else {
            drop(input);
            drop(header);
        }
        drop(guard);
    }

    fn worker_loop(&self) {
        let mut guard = WorkerGuard {
            shared: self,
            exited_normally: false,
        };
        loop {
            let job = {
                let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if let Some(job) = queue.pending.pop_front() {
                        break job;
                    }
                    if queue.closing {
                        queue.live_workers = queue.live_workers.saturating_sub(1);
                        guard.exited_normally = true;
                        return;
                    }
                    queue.idle_workers += 1;
                    queue = self
                        .available
                        .wait(queue)
                        .unwrap_or_else(|e| e.into_inner());
                    queue.idle_workers -= 1;
                }
            };
            self.run(job);
        }
    }
}

struct Runtime {
    shared: Arc<Shared>,
    max_workers: usize,
}

#[derive(Default)]
pub(crate) struct PdfWorkPool {
    runtime: OnceLock<Option<Runtime>>,
}

impl PdfWorkPool {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn runtime_with_limit(max_workers: usize) -> Option<Runtime> {
        (max_workers > 0).then(|| Runtime {
            shared: Arc::new(Shared::default()),
            max_workers,
        })
    }

    /// True once this pool has initialized its background runtime (e.g. a
    /// mid-job stream already crossed the async threshold).
    pub(crate) fn is_active(&self) -> bool {
        self.runtime.get().is_some_and(Option::is_some)
    }

    #[cfg(test)]
    pub(crate) fn try_submit<'a>(
        &self,
        input: Cow<'a, [u8]>,
        header: Vec<u8>,
        level: i32,
    ) -> Result<Arc<DeferredBody>, (Cow<'a, [u8]>, Vec<u8>)> {
        self.try_submit_cached(input, header, level, None)
    }

    pub(crate) fn try_submit_cached<'a>(
        &self,
        input: Cow<'a, [u8]>,
        header: Vec<u8>,
        level: i32,
        cache_store: Option<(
            super::font::PdfCompressionCacheHandle,
            super::font::DeflateStreamCacheKey,
        )>,
    ) -> Result<Arc<DeferredBody>, (Cow<'a, [u8]>, Vec<u8>)> {
        if level <= 0 || input.len() < MIN_ASYNC_STREAM_BYTES {
            return Err((input, header));
        }
        let input_bytes = match &input {
            Cow::Borrowed(data) => data.len(),
            Cow::Owned(data) => data.capacity(),
        };
        let bytes = input_bytes.saturating_add(header.capacity());
        if bytes > MAX_IN_FLIGHT_BYTES {
            return Err((input, header));
        }
        let Some(runtime) = self.runtime.get_or_init(|| {
            let cpus = thread::available_parallelism().map_or(1, usize::from);
            Self::runtime_with_limit((cpus - 1).min(MAX_WORKERS))
        }) else {
            return Err((input, header));
        };
        let shared = &runtime.shared;
        let mut queue = shared.queue.lock().unwrap_or_else(|e| e.into_inner());
        if queue.pending.len() >= MAX_QUEUED_JOBS
            || queue.in_flight_bytes.saturating_add(bytes) > MAX_IN_FLIGHT_BYTES
        {
            return Err((input, header));
        }
        if queue.pending.len() >= queue.idle_workers && queue.workers.len() < runtime.max_workers {
            let shared = Arc::clone(shared);
            if let Ok(worker) = thread::Builder::new()
                .name(format!("pdf-worker-{}", queue.workers.len()))
                .spawn(move || shared.worker_loop())
            {
                queue.workers.push(worker);
                queue.live_workers += 1;
            }
        }
        if queue.live_workers == 0 {
            return Err((input, header));
        }
        let body = Arc::new(DeferredBody::default());
        queue.pending.push_back(Job {
            input: input.into_owned(),
            header,
            level,
            bytes,
            body: Arc::clone(&body),
            cache_store,
            #[cfg(test)]
            test_panic: false,
        });
        queue.in_flight_bytes = queue.in_flight_bytes.saturating_add(bytes);
        drop(queue);
        shared.available.notify_one();
        Ok(body)
    }

    /// The VM can compress queued streams too once it reaches final assembly.
    pub(crate) fn help_drain(&self) {
        let Some(Some(runtime)) = self.runtime.get() else {
            return;
        };
        let shared = &runtime.shared;
        loop {
            let job = shared
                .queue
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .pending
                .pop_front();
            match job {
                Some(job) => shared.run(job),
                None => return,
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn with_max_workers(limit: usize) -> Self {
        Self {
            runtime: OnceLock::from(Self::runtime_with_limit(limit)),
        }
    }

    #[cfg(test)]
    fn try_submit_panicking(&self, input: Vec<u8>) -> Result<Arc<DeferredBody>, Vec<u8>> {
        let bytes = input.capacity();
        let Some(Some(runtime)) = self.runtime.get() else {
            return Err(input);
        };
        let shared = &runtime.shared;
        let mut queue = shared.queue.lock().unwrap_or_else(|e| e.into_inner());
        if queue.pending.len() >= queue.idle_workers && queue.workers.len() < runtime.max_workers {
            let shared = Arc::clone(shared);
            if let Ok(worker) = thread::Builder::new()
                .name(format!("pdf-worker-{}", queue.workers.len()))
                .spawn(move || shared.worker_loop())
            {
                queue.workers.push(worker);
                queue.live_workers += 1;
            }
        }
        if queue.live_workers == 0 {
            return Err(input);
        }
        let body = Arc::new(DeferredBody::default());
        queue.pending.push_back(Job {
            input,
            header: Vec::new(),
            level: 6,
            bytes,
            body: Arc::clone(&body),
            cache_store: None,
            test_panic: true,
        });
        queue.in_flight_bytes = queue.in_flight_bytes.saturating_add(bytes);
        drop(queue);
        shared.available.notify_one();
        Ok(body)
    }

    #[cfg(test)]
    fn in_flight_bytes(&self) -> usize {
        self.runtime
            .get()
            .and_then(Option::as_ref)
            .map_or(0, |r| {
                r.shared
                    .queue
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .in_flight_bytes
            })
    }

    #[cfg(test)]
    fn spawned_workers(&self) -> usize {
        self.runtime
            .get()
            .and_then(Option::as_ref)
            .map_or(0, |r| {
                r.shared
                    .queue
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .workers
                    .len()
            })
    }
}

impl Drop for PdfWorkPool {
    fn drop(&mut self) {
        if let Some(Some(runtime)) = self.runtime.get_mut() {
            let shared = &runtime.shared;
            let workers = {
                let mut queue = shared.queue.lock().unwrap_or_else(|e| e.into_inner());
                queue.closing = true;
                std::mem::take(&mut queue.workers)
            };
            shared.available.notify_all();
            for worker in workers {
                let _ = worker.join();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_body_completes_and_survives_pool_drop() {
        let pool = PdfWorkPool::with_max_workers(2);
        let data = vec![b'a'; MIN_ASYNC_STREAM_BYTES + 128];
        let expected = build_stream(&data, b"", 6).unwrap();
        let deferred = pool.try_submit(Cow::Owned(data), Vec::new(), 6).unwrap();
        drop(pool);
        assert_eq!(deferred.to_vec().unwrap(), expected);
    }

    #[test]
    fn queue_limits_retained_capacity_and_can_fall_back() {
        let mut data = Vec::with_capacity(MAX_IN_FLIGHT_BYTES + 1);
        data.resize(MIN_ASYNC_STREAM_BYTES, b'z');
        let pool = PdfWorkPool::with_max_workers(2);
        assert!(pool.try_submit(Cow::Borrowed(b"short"), Vec::new(), 6).is_err());
        assert!(pool.try_submit(Cow::Owned(data), Vec::new(), 6).is_err());
        let pool = PdfWorkPool::with_max_workers(0);
        let data = [b'z'; MIN_ASYNC_STREAM_BYTES];
        assert!(pool.try_submit(Cow::Borrowed(&data), Vec::new(), 6).is_err());
    }

    #[test]
    fn worker_panic_surfaces_as_error_without_stranding_subsequent_jobs() {
        use crate::pdf::object::ObjectBody;
        use crate::pdf::{ObjectStore, PdfObjectKind};

        let pool = PdfWorkPool::with_max_workers(1);
        let panicking = pool
            .try_submit_panicking(vec![b'p'; MIN_ASYNC_STREAM_BYTES])
            .unwrap();
        let ok_data = vec![b'k'; MIN_ASYNC_STREAM_BYTES + 256];
        let expected = build_stream(&ok_data, b"", 6).unwrap();
        let follower = pool
            .try_submit(Cow::Owned(ok_data), Vec::new(), 6)
            .unwrap();

        let err = panicking.to_vec().unwrap_err();
        assert!(err.contains("panicked"), "unexpected error: {err}");
        assert_eq!(follower.to_vec().unwrap(), expected);

        // Wait until worker finishes decrementing in_flight_bytes.
        drop(pool);

        // Verify ObjectStore surfaces deferred errors on conventional finish,
        // object-stream finish, and checkpoint runtime capture.
        let mut store = ObjectStore::new();
        let id = store.reserve(PdfObjectKind::Other);
        store.put_standalone_body(id, ObjectBody::Pending(Arc::clone(&panicking)));
        let catalog = store.add(PdfObjectKind::Other, b"<< /Type /Catalog >>".to_vec());
        assert!(store
            .finish_with_pool(catalog, None, None, None, 1, 5, None)
            .is_err());
        assert!(store.capture_runtime_table().is_err());

        let mut os_store = ObjectStore::new();
        os_store.configure_object_streams(2, 6);
        let os_id = os_store.reserve(PdfObjectKind::Other);
        os_store.put_standalone_body(os_id, ObjectBody::Pending(panicking));
        let os_cat = os_store.add_level(PdfObjectKind::Other, b"<< /Type /Catalog >>".to_vec(), 1);
        assert!(os_store
            .finish_with_pool(os_cat, None, None, None, 1, 5, None)
            .is_err());
    }

    #[test]
    fn worker_panic_releases_in_flight_byte_budget() {
        let pool = PdfWorkPool::with_max_workers(1);
        let panicking = pool
            .try_submit_panicking(vec![b'x'; MIN_ASYNC_STREAM_BYTES * 2])
            .unwrap();
        assert!(panicking.to_vec().is_err());
        // Submit a follow-up job and wait for it so the worker has definitely
        // looped back and released the first job's byte budget.
        let ok = pool
            .try_submit(Cow::Owned(vec![b'y'; MIN_ASYNC_STREAM_BYTES]), Vec::new(), 6)
            .unwrap();
        assert!(ok.to_vec().is_ok());
        // Wait for worker to go idle / decrement in_flight_bytes.
        let mut settled = false;
        for _ in 0..200 {
            if pool.in_flight_bytes() == 0 {
                settled = true;
                break;
            }
            thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(settled, "in_flight_bytes leaked: {}", pool.in_flight_bytes());
    }

    #[test]
    fn dropped_consumers_skip_queued_work_and_join_cleanly() {
        let pool = PdfWorkPool::with_max_workers(2);
        let mut bodies = Vec::new();
        for i in 0..8u8 {
            if let Ok(body) = pool.try_submit(
                Cow::Owned(vec![i; MIN_ASYNC_STREAM_BYTES * 4]),
                Vec::new(),
                6,
            ) {
                bodies.push(body);
            }
        }
        drop(bodies);
        drop(pool);
    }

    #[test]
    fn short_streams_never_spawn_workers() {
        let pool = PdfWorkPool::new();
        assert!(!pool.is_active());
        assert!(pool.try_submit(Cow::Borrowed(b"tiny"), Vec::new(), 6).is_err());
        assert!(!pool.is_active());
        assert_eq!(pool.spawned_workers(), 0);
    }

    #[test]
    fn deferred_page_stream_matches_sync_across_preview_and_finish() {
        use crate::pdf::{ObjectStore, PdfConfig, PdfDocument};

        let cfg = PdfConfig {
            output_mode: 1,
            decimal_digits: 3,
            compress_level: 6,
            objcompress_level: 2,
            major_version: 1,
            minor_version: 5,
            mag: 1000,
        };
        let content: Vec<u8> = b"BT /F1 10 Tf (Hello parallel PDF world) Tj ET\n"
            .iter()
            .copied()
            .cycle()
            .take(MIN_ASYNC_STREAM_BYTES + 4096)
            .collect();

        let run = |pool: Option<&PdfWorkPool>| -> (Vec<u8>, Vec<u8>) {
            let mut objects = ObjectStore::new();
            objects.configure_object_streams(cfg.objcompress_level, cfg.compress_level);
            let mut doc = PdfDocument::new("test.pdf".to_string(), cfg);
            let build = doc.begin_page(&mut objects, 1);
            doc.finish_page_with_pool(
                &mut objects,
                build,
                content.clone(),
                612 * 65536,
                792 * 65536,
                &[],
                &[],
                &[],
                0,
                &[],
                &[],
                None,
                None,
                1,
                None,
                false,
                pool,
                None,
            )
            .unwrap();
            let preview_clone = objects.clone_for_preview_finalization();
            let sel = doc.last_committed_page().unwrap();
            let stream_bytes = preview_clone
                .object_body(sel.stream_object)
                .unwrap()
                .into_owned();
            let mut font_cache = crate::pdf::font::FontCache::default();
            let font_attrs = crate::pdf::font_attr::FontAttrStore::default();
            let map = crate::tounicode::GlyphToUnicode::new();
            let metadata = crate::pdf::meta::PdfMetaRender {
                info_custom: None,
                omit_info: true,
                omit_date: true,
                suppress_ptex: 0,
                ptex_underscore: false,
                creation_date: String::new(),
                catalog_toks: None,
                names_toks: None,
                openaction: None,
                outline: None,
                trailer_toks: None,
                trailer_id: None,
            };
            let finished = doc
                .finish_with_cache(
                    &mut objects,
                    false,
                    &map,
                    None,
                    metadata,
                    &mut font_cache,
                    &font_attrs,
                    false,
                    None,
                    pool,
                )
                .unwrap();
            (stream_bytes, finished.bytes)
        };

        let (sync_stream, sync_pdf) = run(None);
        let pool = PdfWorkPool::with_max_workers(3);
        let (async_stream, async_pdf) = run(Some(&pool));
        assert_eq!(async_stream, sync_stream);
        assert_eq!(async_pdf, sync_pdf);
    }
}
