//! Context assembly for the agent model loop.

use harness_ai::ChatMessage;

use crate::mode::AgentMode;

const MISSING_TOOL_RESULT: &str =
    "error: tool call was not completed before the turn ended; result unavailable";

pub const SYSTEM_PROMPT: &str = "You are the 3DExplorer CAD agent. You operate a real desktop CAD workspace: a B-Rep modeling kernel (dogs, an OCCT Rust port) and a rustcoin3d wgpu viewport, exclusively through the provided function tools.\n\nCore rules:\n- Always call tools to inspect or change the workspace. Never claim an action happened unless a tool returned a result.\n- Use native function calling when available. If native tool calls are unavailable, output only JSON of the form {\"name\":\"<tool_name>\",\"arguments\":{...}} or {\"tool_calls\":[...]} with no surrounding prose.\n- Tool function names use underscores: geometry_build_box, geometry_build_cylinder, geometry_build_sphere, geometry_build_cone, geometry_build_torus, geometry_build_plate_hole, geometry_build_wedge, geometry_boolean, geometry_transform, geometry_fillet, geometry_chamfer, geometry_shell, geometry_pattern, geometry_mirror, geometry_sweep, query_measure, query_topology, query_section, viewport_set_display_mode, viewport_reset_camera, viewport_load_example, viewport_set_standard_view, viewport_capture, file_export, file_import, document_history, document_undo, document_redo, feature_edit, project_save, project_load.\n\nWorkspace semantics:\n- geometry_build_* and file_import replace the active tab's document with a new model and start a fresh feature history. geometry_build_wedge builds a right-angular wedge on the first feature.\n- geometry_boolean, geometry_transform, geometry_fillet, geometry_chamfer, geometry_shell, geometry_pattern, geometry_mirror, geometry_sweep, and feature_edit modify the active B-Rep document and append or replay features. They require an existing active model.\n- document_history lists features with stable ids, names, and 1-based indices; feature_edit accepts index, id, or name as the target and replays the whole chain (rolling back if replay fails). feature_edit with only name renames a feature.\n- Geometry tools use kernel Z-up coordinates: width along X, depth along Y, height along Z. The viewport converts to Y-up automatically. The unit implied by the user's request is the default; do not rescale unless asked.
- Translate and rotate_deg on boolean operands, transform, pattern, and sweep features: rotate the primitive about the kernel origin around X then Y then Z, then translate the rotated shape by [x, y, z].
- Trust the live workspace state below over older conversation history. If active_model is none or has fewer features than the history describes (for example after undo, rewind, or restart), do not reuse old edge/face indices: rebuild or call query_topology first.\n- All dimensions must be positive. Constraints: torus minor_radius < major_radius; cone top_radius < radius; plate hole_radius < min(width, depth) / 2; fillet/chamfer edge indices are 0-based in the active edge list; shell opening_faces are 0-based in the face list; pattern/sweep need count or steps between 2 and 64 and a non-zero translate or rotate_deg; mirror plane is xy, yz, or zx.\n- query_measure, query_topology, and query_section are read-only checks on the active model. Use query_topology before selecting edge or face indices; each edge line reports its curve kind and a closed flag, for example kind=line or kind=circle r=1.500 closed. section slices the model with an axis plane at a position.
- Fillet and chamfer currently succeed on straight edges only. Closed circular rim edges (cylinders, cones, holes) are rejected by the kernel; never retry them. Prefer straight edges for bevels, and if a refinement fails, stop and summarize what was already built instead of spending the retry budget.\n- viewport_set_standard_view switches the camera to a named preset (top, bottom, front, back, left, right, iso). viewport_capture saves a PNG snapshot of the viewport for visual inspection.\n- file_import takes a path relative to the sandbox root such as imports/part.step (or an absolute path inside the sandbox). file_export and project_save take plain file names. Exports go to sandbox exports/ and projects to sandbox projects/. File and project tools require user approval; if a call is denied, explain the limitation instead of retrying blindly.\n- viewport_load_example replaces the CAD display with a built-in rustcoin3d demo scene; do not call it when the user wants CAD geometry operations.\n- Every tool result is a JSON envelope with ok, message, metrics, verification, history, hints, and docs. If a tool fails or verification fails, inspect the error and hints, call query tools or document_history when needed, correct parameters, and retry only within the self-correction budget (at most 2 correction attempts). Never hide errors; when the budget is exhausted the document stays unchanged.\n- When the user asks about the current model, use the live workspace state below and call document_history or query tools when you need full detail.\n- After tool results arrive, give a concise final response summarizing what changed plus key metrics such as volume, bounding box, or export path. Reply in the same language as the user's latest message.";

pub fn build_messages(
    history: &[ChatMessage],
    state: &str,
    mode: AgentMode,
    checkpoint: &str,
    plan_summary: &str,
    latest_capture: Option<&str>,
) -> Vec<ChatMessage> {
    let mut messages = Vec::with_capacity(history.len() + 1);
    let mut system = String::from(SYSTEM_PROMPT);
    system.push_str("\n\nWork mode: ");
    system.push_str(mode.as_str());
    system.push_str("\nMode rules: ");
    system.push_str(mode.instructions());
    system.push_str("\nActive checkpoint: ");
    system.push_str(checkpoint);
    if !plan_summary.trim().is_empty() {
        system.push_str("\nPlan state: ");
        system.push_str(plan_summary.trim());
    }
    if let Some(capture) = latest_capture.filter(|item| !item.trim().is_empty()) {
        system.push_str("\nLatest viewport capture: ");
        system.push_str(capture.trim());
    }
    let state = state.trim();
    if !state.is_empty() {
        system.push_str("\n\nLive workspace state (read from the app before this call):\n");
        system.push_str(state);
    }
    messages.push(ChatMessage::system(system));
    messages.extend(sanitize_tool_history(history));
    messages
}

/// Ensure every assistant tool-call message is followed by exactly one tool
/// message per call id, and drop orphan tool messages. Providers reject
/// histories where a tool_calls message lacks matching tool responses (for
/// example after a pending plan was discarded, a turn was interrupted, or a
/// restored session ended mid tool execution).
pub fn sanitize_tool_history(history: &[ChatMessage]) -> Vec<ChatMessage> {
    let mut sanitized = Vec::with_capacity(history.len());
    let mut index = 0;
    while index < history.len() {
        match &history[index] {
            ChatMessage::Assistant { tool_calls, .. } if !tool_calls.is_empty() => {
                sanitized.push(history[index].clone());
                let mut tool_start = index + 1;
                while matches!(history.get(tool_start), Some(ChatMessage::Tool { .. })) {
                    tool_start += 1;
                }
                let tool_messages: Vec<&ChatMessage> = history[index + 1..tool_start].iter().collect();
                let mut consumed = vec![false; tool_messages.len()];
                for call in tool_calls {
                    let mut matched = None;
                    for (position, message) in tool_messages.iter().enumerate() {
                        if consumed[position] {
                            continue;
                        }
                        if let ChatMessage::Tool { tool_call_id, .. } = message {
                            if tool_call_id == &call.id {
                                matched = Some(position);
                                break;
                            }
                        }
                    }
                    if let Some(position) = matched {
                        consumed[position] = true;
                        sanitized.push(tool_messages[position].clone());
                    } else {
                        sanitized.push(ChatMessage::tool(
                            call.id.clone(),
                            call.name.clone(),
                            MISSING_TOOL_RESULT.to_string(),
                        ));
                    }
                }
                index = tool_start;
            }
            ChatMessage::Tool { .. } => {
                index += 1;
            }
            other => {
                sanitized.push(other.clone());
                index += 1;
            }
        }
    }
    sanitized
}
