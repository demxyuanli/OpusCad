//! Bounded, coalescing application-side worker for B-Rep refinement requests.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use rc3d_core::geometry_spec::{GeometrySpecRequestDocument, GeometrySpecResponseDocument};

use crate::cad::{refine_cad_spec, CadRefinementBase};

pub const MAX_PENDING_REFINEMENTS: usize = 4;

#[derive(Debug, Default)]
pub(crate) struct RefinementMetrics {
    pub queue_len: AtomicU64,
    pub accepted: AtomicU64,
    pub merged: AtomicU64,
    pub dropped_stale: AtomicU64,
    pub dropped_full: AtomicU64,
    pub completed: AtomicU64,
    pub failed: AtomicU64,
    pub cancelled: AtomicU64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RefinementMetricsSnapshot {
    pub queue_len: u64,
    pub accepted: u64,
    pub merged: u64,
    pub dropped_stale: u64,
    pub dropped_full: u64,
    pub completed: u64,
    pub failed: u64,
    pub cancelled: u64,
}

impl RefinementMetrics {
    pub fn snapshot(&self) -> RefinementMetricsSnapshot {
        RefinementMetricsSnapshot {
            queue_len: self.queue_len.load(Ordering::Relaxed),
            accepted: self.accepted.load(Ordering::Relaxed),
            merged: self.merged.load(Ordering::Relaxed),
            dropped_stale: self.dropped_stale.load(Ordering::Relaxed),
            dropped_full: self.dropped_full.load(Ordering::Relaxed),
            completed: self.completed.load(Ordering::Relaxed),
            failed: self.failed.load(Ordering::Relaxed),
            cancelled: self.cancelled.load(Ordering::Relaxed),
        }
    }

    fn publish_queue_len(&self, queue: &VecDeque<GeometrySpecRequestDocument>) {
        self.queue_len
            .store(queue.len() as u64, Ordering::Relaxed);
    }
}

struct QueueState {
    pending: VecDeque<GeometrySpecRequestDocument>,
    shutdown: bool,
}

pub(crate) struct CadRefinementWorker {
    shared: Arc<(Mutex<QueueState>, Condvar)>,
    metrics: Arc<RefinementMetrics>,
    join: Option<JoinHandle<()>>,
}

impl CadRefinementWorker {
    pub(crate) fn spawn(
        base: CadRefinementBase,
        metrics: Arc<RefinementMetrics>,
        on_response: impl Fn(GeometrySpecResponseDocument) + Send + 'static,
    ) -> Result<Self, String> {
        let shared = Arc::new((
            Mutex::new(QueueState {
                pending: VecDeque::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);
        let worker_metrics = Arc::clone(&metrics);
        let join = thread::Builder::new()
            .name("harness-viz-cad-refine".to_string())
            .spawn(move || {
                loop {
                    let document = {
                        let (lock, wake) = &*worker_shared;
                        let mut state = match lock.lock() {
                            Ok(state) => state,
                            Err(_) => return,
                        };
                        while state.pending.is_empty() && !state.shutdown {
                            state = match wake.wait(state) {
                                Ok(state) => state,
                                Err(_) => return,
                            };
                        }
                        if state.shutdown {
                            let cancelled = state.pending.len() as u64;
                            state.pending.clear();
                            worker_metrics.queue_len.store(0, Ordering::Relaxed);
                            worker_metrics
                                .cancelled
                                .fetch_add(cancelled, Ordering::Relaxed);
                            return;
                        }
                        let document = state.pending.pop_front();
                        worker_metrics.publish_queue_len(&state.pending);
                        document
                    };
                    let Some(document) = document else {
                        continue;
                    };
                    let shutdown = {
                        let (lock, _) = &*worker_shared;
                        lock.lock().map(|state| state.shutdown).unwrap_or(true)
                    };
                    if shutdown {
                        worker_metrics.cancelled.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    match refine_cad_spec(&base, &document.request) {
                        Ok(spec) => {
                            worker_metrics.completed.fetch_add(1, Ordering::Relaxed);
                            on_response(GeometrySpecResponseDocument {
                                request_id: document.request_id,
                                spec,
                            });
                        }
                        Err(err) => {
                            worker_metrics.failed.fetch_add(1, Ordering::Relaxed);
                            eprintln!(
                                "CAD refinement failed for request {}: {err}",
                                document.request_id
                            );
                        }
                    }
                }
            })
            .map_err(|err| format!("failed to spawn CAD refinement worker: {err}"))?;
        Ok(Self {
            shared,
            metrics,
            join: Some(join),
        })
    }

    pub(crate) fn dispatch(&self, documents: Vec<GeometrySpecRequestDocument>) {
        if documents.is_empty() {
            return;
        }
        let (lock, wake) = &*self.shared;
        let mut state = match lock.lock() {
            Ok(state) => state,
            Err(_) => return,
        };
        if state.shutdown {
            return;
        }
        for document in documents {
            if state.shutdown {
                break;
            }
            enqueue_request(&mut state.pending, &self.metrics, document);
        }
        self.metrics.publish_queue_len(&state.pending);
        drop(state);
        wake.notify_all();
    }
}

fn enqueue_request(
    pending: &mut VecDeque<GeometrySpecRequestDocument>,
    metrics: &RefinementMetrics,
    document: GeometrySpecRequestDocument,
) {
    let view_key = document.request.view_key();
    let policy_key = document.request.policy_key();
    let duplicate = pending.iter().position(|queued| {
        queued.spec_id == document.spec_id
            && queued.request.view_key() == view_key
            && queued.request.policy_key() == policy_key
    });
    if let Some(index) = duplicate {
        pending[index] = document;
        metrics.merged.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let previous_len = pending.len();
    pending.retain(|queued| queued.spec_id != document.spec_id);
    let stale = previous_len - pending.len();
    if stale > 0 {
        metrics
            .dropped_stale
            .fetch_add(stale as u64, Ordering::Relaxed);
    }
    if pending.len() >= MAX_PENDING_REFINEMENTS {
        pending.pop_front();
        metrics.dropped_full.fetch_add(1, Ordering::Relaxed);
    }
    pending.push_back(document);
    metrics.accepted.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc3d_core::geometry_spec::GeometrySpecRequest;

    fn request(request_id: u64, spec_id: u64, viewport: (f32, f32)) -> GeometrySpecRequestDocument {
        let mut request = GeometrySpecRequest::default();
        request.viewport = viewport;
        GeometrySpecRequestDocument::new(request_id, spec_id, request)
    }

    #[test]
    fn queue_is_bounded_coalesces_same_view_and_drops_stale_views() {
        let metrics = RefinementMetrics::default();
        let mut pending = VecDeque::new();
        enqueue_request(&mut pending, &metrics, request(1, 7, (1280.0, 720.0)));
        enqueue_request(&mut pending, &metrics, request(2, 7, (1280.0, 720.0)));
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].request_id, 2);
        assert_eq!(metrics.merged.load(Ordering::Relaxed), 1);
        enqueue_request(&mut pending, &metrics, request(3, 7, (640.0, 480.0)));
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].request_id, 3);
        assert_eq!(metrics.dropped_stale.load(Ordering::Relaxed), 1);
        for index in 0..12u64 {
            enqueue_request(
                &mut pending,
                &metrics,
                request(100 + index, 100 + index, (1280.0, 720.0)),
            );
            assert!(pending.len() <= MAX_PENDING_REFINEMENTS);
        }
        assert_eq!(
            metrics.dropped_full.load(Ordering::Relaxed),
            12 - MAX_PENDING_REFINEMENTS as u64 + 1
        );
    }
}

impl Drop for CadRefinementWorker {
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        if let Ok(mut state) = lock.lock() {
            state.shutdown = true;
            let cancelled = state.pending.len() as u64;
            state.pending.clear();
            self.metrics.queue_len.store(0, Ordering::Relaxed);
            self.metrics
                .cancelled
                .fetch_add(cancelled, Ordering::Relaxed);
        }
        wake.notify_all();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}
