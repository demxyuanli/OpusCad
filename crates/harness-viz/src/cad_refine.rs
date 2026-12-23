//! Application-side worker thread for dogs B-Rep refinement requests.

use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use rc3d_core::geometry_spec::{GeometrySpecRequestDocument, GeometrySpecResponseDocument};

use crate::cad::{refine_cad_spec, CadRefinementBase};

pub(crate) struct CadRefinementWorker {
    requests: Option<Sender<GeometrySpecRequestDocument>>,
    join: Option<JoinHandle<()>>,
}

impl CadRefinementWorker {
    pub(crate) fn spawn(
        base: CadRefinementBase,
        on_response: impl Fn(GeometrySpecResponseDocument) + Send + 'static,
    ) -> Result<Self, String> {
        let (requests, receiver) = mpsc::channel::<GeometrySpecRequestDocument>();
        let join = thread::Builder::new()
            .name("harness-viz-cad-refine".to_string())
            .spawn(move || {
                while let Ok(document) = receiver.recv() {
                    match refine_cad_spec(&base, &document.request) {
                        Ok(spec) => on_response(GeometrySpecResponseDocument {
                            request_id: document.request_id,
                            spec,
                        }),
                        Err(err) => {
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
            requests: Some(requests),
            join: Some(join),
        })
    }

    pub(crate) fn dispatch(&self, documents: Vec<GeometrySpecRequestDocument>) {
        let Some(requests) = self.requests.as_ref() else {
            return;
        };
        for document in documents {
            if requests.send(document).is_err() {
                break;
            }
        }
    }
}

impl Drop for CadRefinementWorker {
    fn drop(&mut self) {
        self.requests.take();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}
