//! Offline fallback provider that turns local intent parsing into stream deltas.

use harness_ai::{ChatMessage, ChatRequest, ChatResponse, ModelProvider, StreamDelta, ToolCall};
use harness_cad::CadSpec;
use serde_json::{json, Value};

use crate::envelope::{output_message, output_ok};
use crate::intent::{self, Action};

pub struct LocalProvider;

impl LocalProvider {
    pub fn new() -> Self {
        Self
    }
}

impl ModelProvider for LocalProvider {
    fn describe(&self) -> String {
        "local deterministic fallback".to_string()
    }

    fn chat_stream(
        &self,
        request: &ChatRequest,
        on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>,
    ) -> Result<ChatResponse, String> {
        let Some(user_index) = request
            .messages
            .iter()
            .rposition(|message| matches!(message, ChatMessage::User { .. }))
        else {
            let text = "No user prompt was provided.".to_string();
            stream_text(&text, on_delta)?;
            return Ok(ChatResponse {
                content: text,
                finish_reason: Some("stop".to_string()),
                ..Default::default()
            });
        };
        let user_text = match &request.messages[user_index] {
            ChatMessage::User { content } => content.clone(),
            _ => String::new(),
        };
        let tool_outputs: Vec<&str> = request.messages[user_index + 1..]
            .iter()
            .filter_map(|message| match message {
                ChatMessage::Tool { content, .. } => Some(content.as_str()),
                _ => None,
            })
            .collect();
        if !tool_outputs.is_empty() {
            let text = summarize_tools(&tool_outputs);
            stream_text(&text, on_delta)?;
            return Ok(ChatResponse {
                content: text,
                finish_reason: Some("stop".to_string()),
                ..Default::default()
            });
        }

        let parsed = intent::parse(&user_text);
        stream_text(&parsed.intro, on_delta)?;
        let mut response = ChatResponse {
            content: parsed.intro.clone(),
            ..Default::default()
        };
        let turn = request.messages.len();
        for (index, action) in parsed.actions.iter().enumerate() {
            let Some((name, args)) = action_to_tool(action) else {
                continue;
            };
            let arguments = serialize_args(&args)?;
            let id = format!("local_call_{turn}_{index}");
            let tool_call = ToolCall {
                id: id.clone(),
                name: name.to_string(),
                arguments: arguments.clone(),
                index,
            };
            on_delta(StreamDelta::ToolCall {
                index,
                id: Some(id),
                name: Some(name.to_string()),
                arguments: Some(arguments),
            })?;
            response.tool_calls.push(tool_call);
        }
        response.finish_reason = Some(if response.tool_calls.is_empty() {
            "stop".to_string()
        } else {
            "tool_calls".to_string()
        });
        Ok(response)
    }
}

fn action_to_tool(action: &Action) -> Option<(&'static str, Value)> {
    match action {
        Action::Build(spec) => Some((build_tool_name(spec), build_args(spec))),
        Action::Boolean {
            operation,
            operand,
            translate,
            rotate_deg,
        } => {
            let mut args = build_args(operand);
            if let Some(map) = args.as_object_mut() {
                map.insert("operation".to_string(), json!(operation));
                map.insert("operand_kind".to_string(), json!(operand_kind(operand)));
                map.insert("translate".to_string(), json!(translate));
                map.insert("rotate_deg".to_string(), json!(rotate_deg));
            }
            Some(("geometry_boolean", args))
        }
        Action::Export { format, filename } => Some((
            "file_export",
            json!({ "format": format, "filename": filename }),
        )),
        Action::Import { path, format } => {
            let mut args = json!({ "path": path });
            if let (Some(map), Some(format)) = (args.as_object_mut(), format) {
                map.insert("format".to_string(), json!(format));
            }
            Some(("file_import", args))
        }
        Action::SetDisplayMode(mode) => Some((
            "viewport_set_display_mode",
            json!({ "mode": mode }),
        )),
        Action::ResetCamera => Some(("viewport_reset_camera", json!({}))),
        Action::LoadExample(scene) => Some((
            "viewport_load_example",
            json!({ "scene": scene }),
        )),
        Action::EditFeature { index, edit } => {
            let mut args = serde_json::to_value(edit).ok()?;
            if let Some(map) = args.as_object_mut() {
                map.insert("index".to_string(), json!(index));
            }
            Some(("feature_edit", args))
        }
        Action::Fillet { radius, edges } => Some((
            "geometry_fillet",
            json!({ "radius": radius, "edges": edges }),
        )),
        Action::Transform {
            translate,
            rotate_deg,
        } => Some((
            "geometry_transform",
            json!({ "translate": translate, "rotate_deg": rotate_deg }),
        )),
        Action::SaveProject { filename } => Some((
            "project_save",
            json!({ "filename": filename }),
        )),
        Action::LoadProject { path } => Some((
            "project_load",
            json!({ "filename": path }),
        )),
        Action::Undo => Some(("document_undo", json!({}))),
        Action::Redo => Some(("document_redo", json!({}))),
        Action::History => Some(("document_history", json!({}))),
        Action::Explain => None,
    }
}

fn operand_kind(spec: &CadSpec) -> &'static str {
    match spec.kind {
        harness_cad::CadKind::Box => "box",
        harness_cad::CadKind::Cylinder => "cylinder",
        harness_cad::CadKind::Sphere => "sphere",
        harness_cad::CadKind::Cone => "cone",
        harness_cad::CadKind::Torus => "torus",
        harness_cad::CadKind::PlateHole => "plate_hole",
    }
}

fn build_tool_name(spec: &CadSpec) -> &'static str {
    match spec.kind {
        harness_cad::CadKind::Box => "geometry_build_box",
        harness_cad::CadKind::Cylinder => "geometry_build_cylinder",
        harness_cad::CadKind::Sphere => "geometry_build_sphere",
        harness_cad::CadKind::Cone => "geometry_build_cone",
        harness_cad::CadKind::Torus => "geometry_build_torus",
        harness_cad::CadKind::PlateHole => "geometry_build_plate_hole",
    }
}

fn build_args(spec: &CadSpec) -> Value {
    match spec.kind {
        harness_cad::CadKind::Box => json!({
            "width": spec.width,
            "depth": spec.depth,
            "height": spec.height,
            "deflection": spec.deflection,
        }),
        harness_cad::CadKind::Cylinder => json!({
            "radius": spec.radius,
            "height": spec.height,
            "deflection": spec.deflection,
        }),
        harness_cad::CadKind::Sphere => json!({
            "radius": spec.radius,
            "deflection": spec.deflection,
        }),
        harness_cad::CadKind::Cone => json!({
            "radius": spec.radius,
            "top_radius": spec.top_radius,
            "height": spec.height,
            "deflection": spec.deflection,
        }),
        harness_cad::CadKind::Torus => json!({
            "major_radius": spec.major_radius,
            "minor_radius": spec.minor_radius,
            "deflection": spec.deflection,
        }),
        harness_cad::CadKind::PlateHole => json!({
            "width": spec.width,
            "depth": spec.depth,
            "height": spec.height,
            "hole_radius": spec.hole_radius,
            "deflection": spec.deflection,
        }),
    }
}

fn serialize_args(args: &Value) -> Result<String, String> {
    serde_json::to_string(args).map_err(|err| format!("failed to encode tool arguments: {err}"))
}

fn stream_text(text: &str, on_delta: &mut dyn FnMut(StreamDelta) -> Result<(), String>) -> Result<(), String> {
    let mut chunk = String::new();
    for piece in text.split_inclusive(' ') {
        chunk.push_str(piece);
        if chunk.chars().count() >= 18 || chunk.ends_with(' ') && chunk.chars().count() >= 8 {
            on_delta(StreamDelta::Text(std::mem::take(&mut chunk)))?;
        }
    }
    if !chunk.is_empty() {
        on_delta(StreamDelta::Text(chunk))?;
    }
    Ok(())
}

fn summarize_tools(outputs: &[&str]) -> String {
    let mut errors: Vec<String> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    for output in outputs {
        if !output_ok(output) {
            let text = output_message(output);
            errors.push(text);
            continue;
        }
        let message = output_message(output);
        let mut lines = message.lines();
        let Some(first) = lines.next() else {
            continue;
        };
        if first.starts_with("shape:") {
            let second = lines.next().unwrap_or("");
            if second.is_empty() {
                parts.push(first.to_string());
            } else {
                parts.push(format!("{first} ({second})"));
            }
        } else {
            parts.push(first.to_string());
        }
    }
    if !errors.is_empty() {
        return format!("I could not complete the request. {}", errors.join(" "));
    }
    if parts.is_empty() {
        "Done.".to_string()
    } else {
        format!("Done. {}", parts.join(" "))
    }
}
