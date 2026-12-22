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
            let Some(engine) = self.engine.as_mut() else {
                return Err("viewport engine is not ready".to_string());
            };
            engine.render();
            let dcs = engine.draw_calls().to_vec();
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
