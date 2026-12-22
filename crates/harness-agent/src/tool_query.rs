//! Viewport and read-only query tool dispatch.

use serde_json::Value;

use crate::tool_args::{read_count, read_number, read_string};
use crate::tools::{ToolExecutor, ToolOutcome};

fn fail(message: impl Into<String>) -> Option<ToolOutcome> {
    Some(ToolOutcome {
        ok: false,
        output: message.into(),
        image_data_url: None,
    })
}

fn string_outcome(result: Result<String, String>) -> Option<ToolOutcome> {
    Some(match result {
        Ok(output) => ToolOutcome {
            ok: true,
            output,
            image_data_url: None,
        },
        Err(err) => ToolOutcome {
            ok: false,
            output: err,
            image_data_url: None,
        },
    })
}

pub(crate) fn execute_query_tool(
    canonical: &str,
    args: &Value,
    executor: &mut dyn ToolExecutor,
) -> Option<ToolOutcome> {
    match canonical {
        "viewport_set_display_mode" => {
            let mode = match read_string(args, "mode") {
                Ok(Some(mode)) => mode,
                Ok(None) => return fail("missing required string argument: mode"),
                Err(err) => return fail(err),
            };
            string_outcome(executor.set_display_mode(&mode))
        }
        "viewport_reset_camera" => string_outcome(executor.reset_camera()),
        "viewport_load_example" => {
            let scene = match read_string(args, "scene") {
                Ok(Some(scene)) => scene,
                Ok(None) => return fail("missing required string argument: scene"),
                Err(err) => return fail(err),
            };
            string_outcome(executor.load_example(&scene))
        }
        "viewport_set_standard_view" => {
            let view = match read_string(args, "view") {
                Ok(Some(view)) => view.trim().to_ascii_lowercase(),
                Ok(None) => return fail("missing required string argument: view"),
                Err(err) => return fail(err),
            };
            if !matches!(
                view.as_str(),
                "top" | "bottom" | "front" | "back" | "left" | "right" | "iso"
            ) {
                return fail(format!(
                    "standard view must be top, bottom, front, back, left, right, or iso, got '{view}'"
                ));
            }
            string_outcome(executor.set_standard_view(&view))
        }
        "viewport_capture" => {
            let width = match read_count(args, "width") {
                Ok(Some(value)) => value.clamp(64, 2048),
                Ok(None) => 480,
                Err(err) => return fail(err),
            };
            let height = match read_count(args, "height") {
                Ok(Some(value)) => value.clamp(64, 2048),
                Ok(None) => 360,
                Err(err) => return fail(err),
            };
            let mut outcome = match executor.capture_viewport(width, height) {
                Ok(capture) => ToolOutcome {
                    ok: true,
                    output: capture.output,
                    image_data_url: capture.image_data_url,
                },
                Err(err) => ToolOutcome {
                    ok: false,
                    output: err,
                    image_data_url: None,
                },
            };
            if !outcome.ok {
                outcome.image_data_url = None;
            }
            Some(outcome)
        }
        "query_measure" => string_outcome(executor.measure()),
        "query_topology" => {
            let limit = match read_count(args, "limit") {
                Ok(Some(value)) => (value as usize).clamp(1, 200),
                Ok(None) => 64,
                Err(err) => return fail(err),
            };
            string_outcome(executor.topology(limit))
        }
        "query_section" => {
            let axis = match read_string(args, "axis") {
                Ok(Some(axis)) => axis.trim().to_ascii_lowercase(),
                Ok(None) => return fail("missing required string argument: axis"),
                Err(err) => return fail(err),
            };
            let position = match read_number(args, "position") {
                Ok(Some(value)) => value,
                Ok(None) => return fail("missing required number argument: position"),
                Err(err) => return fail(err),
            };
            string_outcome(executor.section(&axis, position))
        }
        _ => None,
    }
}
