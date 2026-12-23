//! Offscreen viewport capture handling with panic isolation.

use std::panic::AssertUnwindSafe;
use std::sync::mpsc::Sender;

use super::super::{encode_png_rgba, CaptureFrame};
use super::{panic_message, ViewportApp};

impl ViewportApp {
    pub(super) fn handle_capture(
        &mut self,
        width: u32,
        height: u32,
        reply: Sender<Result<CaptureFrame, String>>,
    ) {
        let attempted = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let (requests, dcs) = {
                let Some(engine) = self.engine.as_mut() else {
                    return Err("viewport engine is not ready".to_string());
                };
                let saved_size = engine
                    .renderer
                    .as_ref()
                    .map(|r| (r.config.width, r.config.height));
                match saved_size {
                    Some((sw, sh)) if sw != width || sh != height => {
                        // Re-evaluate camera projections at the capture aspect so
                        // draw-call matrices match the offscreen target.
                        engine.resize(width, height);
                        engine.render();
                        let requests = engine.take_refinement_requests();
                        let dcs = engine.draw_calls().to_vec();
                        engine.resize(sw, sh);
                        (requests, dcs)
                    }
                    _ => {
                        engine.render();
                        (engine.take_refinement_requests(), engine.draw_calls().to_vec())
                    }
                }
            };
            if !requests.is_empty() {
                if let Some(worker) = self.cad_refiner.as_ref() {
                    worker.dispatch(requests);
                }
            }
            let Some(engine) = self.engine.as_mut() else {
                return Err("viewport engine is not ready".to_string());
            };
            let Some(renderer) = engine.renderer.as_mut() else {
                return Err("viewport renderer is not ready".to_string());
            };
            let (w, h, pixels) =
                renderer.render_to_image(&dcs, &engine.world.graph, width, height);
            let png = encode_png_rgba(w, h, &pixels)?;
            Ok(CaptureFrame {
                width: w,
                height: h,
                png,
            })
        }));
        let result = match attempted {
            Ok(result) => result,
            Err(payload) => {
                let message = format!(
                    "viewport capture panicked: {}",
                    panic_message(payload.as_ref())
                );
                self.engine = None;
                self.dirty = true;
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
                Err(message)
            }
        };
        if let Err(err) = &result {
            if let Ok(mut slot) = self.shared.error.lock() {
                *slot = Some(err.clone());
            }
        }
        let _ = reply.send(result);
    }
}
