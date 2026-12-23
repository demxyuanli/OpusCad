//! Session snapshot and timeline data returned to the Agent UI.

use harness_ai::ToolCall;
use serde::{Deserialize, Serialize};

use crate::mode::AgentMode;
use crate::task_state::TaskState;

const DEFAULT_TITLE: &str = "New session";

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct PendingPlan {
    pub checkpoint: String,
    pub plan_id: u64,
    pub content: String,
    #[serde(default)]
    pub reasoning: String,
    pub calls: Vec<ToolCall>,
    #[serde(default)]
    pub tab_id: String,
    #[serde(default)]
    pub document_id: String,
    #[serde(default)]
    pub expected_revision: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct CheckpointInfo {
    pub id: String,
    pub turn: u32,
    pub label: String,
    pub timeline_len: usize,
    pub history_len: usize,
    #[serde(default)]
    pub tab_id: String,
    #[serde(default)]
    pub document_id: String,
    #[serde(default)]
    pub revision_id: u64,
    #[serde(default)]
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct PlanStep {
    pub id: u32,
    pub label: String,
    pub status: String,
    #[serde(default)]
    pub tool: String,
    #[serde(default)]
    pub args: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub impact: String,
    #[serde(default)]
    pub risk: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct TimelineEntry {
    pub id: u64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub status: String,
    pub meta: String,
    pub tool: String,
    pub args: String,
    pub output: String,
    pub duration_ms: u64,
    #[serde(default)]
    pub approval_id: u64,
    #[serde(default)]
    pub risk: String,
    #[serde(default)]
    pub steps: Vec<PlanStep>,
    #[serde(default)]
    pub checkpoint: String,
    #[serde(default)]
    pub document_id: String,
    #[serde(default)]
    pub revision_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<harness_cad::EvidenceBundle>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolDescriptor {
    pub name: String,
    pub namespace: String,
    pub description: String,
    pub approval: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuntimeInfo {
    pub agent: String,
    pub planner: String,
    pub kernel: String,
    pub renderer: String,
    pub sandbox: String,
    pub sessions: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HarnessSnapshot {
    pub session_id: String,
    pub title: String,
    pub prompt_count: u32,
    #[serde(default)]
    pub mode: AgentMode,
    pub timeline: Vec<TimelineEntry>,
    pub tools: Vec<ToolDescriptor>,
    pub runtime: RuntimeInfo,
    pub busy: bool,
    #[serde(default)]
    pub task_state: TaskState,
    #[serde(default)]
    pub pending_plan: Option<PendingPlan>,
    #[serde(default)]
    pub checkpoints: Vec<CheckpointInfo>,
    #[serde(default)]
    pub last_capture: Option<String>,
    #[serde(default)]
    next_id: u64,
}

impl HarnessSnapshot {
    pub fn new() -> Self {
        let mut snapshot = Self {
            session_id: "session-1".to_string(),
            title: DEFAULT_TITLE.to_string(),
            prompt_count: 0,
            mode: AgentMode::Build,
            timeline: Vec::new(),
            tools: tool_descriptors(),
            runtime: RuntimeInfo {
                agent: "local-cad-agent".to_string(),
                planner: "not configured".to_string(),
                kernel: "dogs / OCCT Rust port".to_string(),
                renderer: "rustcoin3d / wgpu 30".to_string(),
                sandbox: "in-process kernel + sandboxed file exchange (approval)".to_string(),
                sessions: "sandbox/sessions/sessions.db (SQLite)".to_string(),
            },
            busy: false,
            task_state: TaskState::Idle,
            pending_plan: None,
            checkpoints: Vec::new(),
            last_capture: None,
            next_id: 1,
        };
        snapshot.push_entry(TimelineEntry {
            kind: "assistant".to_string(),
            title: "OpusCAD CAD Agent".to_string(),
            body: "Ready. I run a configurable model-provider agent loop with streaming tool calls and four work modes: Ask (read-only), Plan (confirm before writes), Build (default), and Inspect (measure and view). Configure an OpenAI-compatible endpoint in Provider settings, or use the local fallback, then describe a CAD model or viewport command.".to_string(),
            status: "info".to_string(),
            meta: "agent harness".to_string(),
            ..Default::default()
        });
        snapshot
    }

    /// Repair derived state after loading a persisted snapshot. Any in-flight
    /// tool, plan, or approval from a previous process is finalized so the
    /// restored session never shows a permanent busy spinner or a clickable
    /// approval that no thread can resolve.
    pub fn normalize(&mut self) {
        let max_id = self.timeline.iter().map(|entry| entry.id).max().unwrap_or(0);
        if self.next_id <= max_id {
            self.next_id = max_id + 1;
        }
        let was_running = self.busy || self.task_state.is_active();
        let mut had_in_flight = false;
        if let Some(plan) = self.pending_plan.take() {
            had_in_flight = true;
            for entry in &mut self.timeline {
                if entry.kind == "plan" && entry.status == "pending" {
                    entry.status = "expired".to_string();
                    for step in &mut entry.steps {
                        if matches!(step.status.as_str(), "running" | "pending") {
                            step.status = "expired".to_string();
                        }
                    }
                    entry.body = format!(
                        "Plan from checkpoint {} expired because the session was interrupted; resend the request.",
                        plan.checkpoint
                    );
                }
            }
        }
        for entry in &mut self.timeline {
            if entry.kind == "tool" {
                if entry.approval_id != 0 && entry.status == "pending" {
                    entry.status = "expired".to_string();
                    entry.meta = "expired".to_string();
                    entry.output =
                        "Approval expired because the session was interrupted before a decision was made."
                            .to_string();
                    entry.approval_id = 0;
                    had_in_flight = true;
                } else if matches!(entry.status.as_str(), "running" | "pending") {
                    entry.status = "interrupted".to_string();
                    entry.meta = "interrupted".to_string();
                    if entry.output.trim().is_empty() || entry.output == "Executing tool..." {
                        entry.output = "Interrupted when the previous session ended.".to_string();
                    }
                    entry.approval_id = 0;
                    had_in_flight = true;
                }
            } else if entry.kind == "plan" && matches!(entry.status.as_str(), "running" | "pending") {
                entry.status = "interrupted".to_string();
                had_in_flight = true;
                for step in &mut entry.steps {
                    if matches!(step.status.as_str(), "running" | "pending") {
                        step.status = "interrupted".to_string();
                    }
                }
            }
        }
        self.busy = false;
        for checkpoint in &mut self.checkpoints {
            if checkpoint.status.is_empty() {
                checkpoint.status = "saved".to_string();
            } else if checkpoint.status == "restoring" {
                checkpoint.status = "failed".to_string();
            }
        }
        if was_running || had_in_flight {
            self.task_state = TaskState::Interrupted;
        } else if self.task_state.is_active() {
            self.task_state = TaskState::Interrupted;
        }
        self.busy = false;
    }

    /// Claim ownership of a new long task. Refuses to overwrite an active or
    /// terminal task until callers explicitly begin the next task.
    pub fn begin_task(&mut self, state: TaskState) -> bool {
        if self.busy || self.task_state.is_active() {
            return false;
        }
        self.busy = true;
        self.task_state = state;
        true
    }

    /// Converge a task to a terminal state. Terminal state wins: once a
    /// watchdog or cancellation path has finalized the task, later late
    /// writers cannot reopen or overwrite it.
    pub fn finish_task(&mut self, terminal: TaskState) -> bool {
        self.busy = false;
        if !terminal.is_terminal() || self.task_state.is_terminal() {
            return false;
        }
        self.task_state = terminal;
        true
    }

    pub fn settle_in_flight(&mut self, status: &str, detail: &str) {
        for entry in &mut self.timeline {
            let in_flight = matches!(entry.kind.as_str(), "tool" | "plan")
                && matches!(entry.status.as_str(), "running" | "pending");
            if in_flight {
                entry.status = status.to_string();
                entry.meta = status.to_string();
                if entry.output.trim().is_empty() || entry.output == "Executing tool..." {
                    entry.output = detail.to_string();
                }
                entry.approval_id = 0;
                for step in &mut entry.steps {
                    if matches!(step.status.as_str(), "running" | "pending") {
                        step.status = status.to_string();
                    }
                }
            }
        }
    }

    pub fn last_plan_summary(&self) -> String {
        let Some(entry) = self
            .timeline
            .iter()
            .rev()
            .find(|item| item.kind == "plan")
        else {
            return String::new();
        };
        let steps: Vec<String> = entry
            .steps
            .iter()
            .map(|step| format!("{} [{}]", step.label, step.status))
            .collect();
        let status = if entry.status == "pending" {
            "awaiting user confirmation".to_string()
        } else {
            entry.status.clone()
        };
        if steps.is_empty() {
            status
        } else {
            format!("{status}: {}", steps.join("; "))
        }
    }

    pub fn push_entry(&mut self, mut entry: TimelineEntry) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        entry.id = id;
        self.timeline.push(entry);
        id
    }

    pub fn update_entry<F>(&mut self, id: u64, update: F)
    where
        F: FnOnce(&mut TimelineEntry),
    {
        if let Some(entry) = self.timeline.iter_mut().find(|item| item.id == id) {
            update(entry);
        }
    }

    pub fn remove_entry(&mut self, id: u64) {
        self.timeline.retain(|item| item.id != id);
    }

    pub fn update_plan(&mut self, plan_id: u64, steps: Vec<PlanStep>) {
        if let Some(entry) = self.timeline.iter_mut().find(|item| item.id == plan_id) {
            entry.status = if steps.iter().any(|step| step.status == "error") {
                "error".to_string()
            } else if steps.iter().any(|step| step.status == "cancelled") {
                "cancelled".to_string()
            } else if steps
                .iter()
                .any(|step| step.status == "running" || step.status == "pending")
            {
                "running".to_string()
            } else {
                "done".to_string()
            };
            entry.steps = steps;
        }
    }

    pub fn set_planner(&mut self, label: &str) {
        self.runtime.planner = label.to_string();
    }

    pub fn set_title_from_prompt(&mut self, prompt: &str) {
        if self.title != DEFAULT_TITLE {
            return;
        }
        let compact = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut title: String = compact.chars().take(42).collect();
        if compact.chars().count() > 42 {
            title.push_str("...");
        }
        if !title.is_empty() {
            self.title = title;
        }
    }

    pub fn upsert_checkpoint(&mut self, info: CheckpointInfo) {
        if let Some(existing) = self
            .checkpoints
            .iter_mut()
            .find(|item| item.id == info.id)
        {
            *existing = info;
        } else {
            self.checkpoints.push(info);
        }
    }

    pub fn find_checkpoint(&self, id: &str) -> Option<CheckpointInfo> {
        self.checkpoints
            .iter()
            .find(|item| item.id.eq_ignore_ascii_case(id))
            .cloned()
    }

    /// Roll back timeline, checkpoint list, and prompt counter to a named checkpoint.
    pub fn rewind_to_checkpoint(&mut self, id: &str) -> Result<CheckpointInfo, String> {
        let checkpoint = self
            .find_checkpoint(id)
            .ok_or_else(|| format!("checkpoint '{id}' was not found"))?;
        let keep_len = checkpoint.timeline_len.min(self.timeline.len());
        self.timeline.truncate(keep_len);
        self.checkpoints
            .retain(|item| item.turn <= checkpoint.turn);
        self.prompt_count = checkpoint.turn.saturating_sub(1);
        self.pending_plan = None;
        self.busy = false;
        Ok(checkpoint)
    }
}

impl Default for HarnessSnapshot {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_clears_ghost_running_approval_and_plan_state() {
        let mut snapshot = HarnessSnapshot::new();
        snapshot.busy = true;
        snapshot.task_state = TaskState::Running;
        snapshot.pending_plan = Some(PendingPlan {
            checkpoint: "CP-01".to_string(),
            plan_id: 2,
            content: "plan".to_string(),
            reasoning: String::new(),
            calls: Vec::new(),
            ..Default::default()
        });
        snapshot.push_entry(TimelineEntry {
            kind: "tool".to_string(),
            status: "running".to_string(),
            meta: "running".to_string(),
            output: "Executing tool...".to_string(),
            ..Default::default()
        });
        snapshot.push_entry(TimelineEntry {
            kind: "tool".to_string(),
            status: "pending".to_string(),
            meta: "awaiting approval".to_string(),
            approval_id: 3,
            ..Default::default()
        });
        snapshot.push_entry(TimelineEntry {
            kind: "plan".to_string(),
            status: "pending".to_string(),
            steps: vec![
                PlanStep {
                    id: 1,
                    label: "one".to_string(),
                    status: "running".to_string(),
                    ..Default::default()
                },
                PlanStep {
                    id: 2,
                    label: "two".to_string(),
                    status: "pending".to_string(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        });
        snapshot.checkpoints.push(CheckpointInfo {
            id: "CP-01".to_string(),
            status: "restoring".to_string(),
            ..Default::default()
        });

        snapshot.normalize();

        assert!(!snapshot.busy);
        assert_eq!(snapshot.task_state, TaskState::Interrupted);
        assert!(snapshot.pending_plan.is_none());
        assert_eq!(snapshot.timeline[1].status, "interrupted");
        assert_eq!(snapshot.timeline[2].status, "expired");
        assert_eq!(snapshot.timeline[2].approval_id, 0);
        assert_eq!(snapshot.timeline[3].status, "expired");
        assert!(snapshot.timeline[3]
            .steps
            .iter()
            .all(|step| step.status == "expired"));
        assert_eq!(snapshot.checkpoints[0].status, "failed");
    }
}

fn tool_descriptors() -> Vec<ToolDescriptor> {
    let tool = |name: &str, namespace: &str, description: &str, approval: &str| ToolDescriptor {
        name: name.to_string(),
        namespace: namespace.to_string(),
        description: description.to_string(),
        approval: approval.to_string(),
    };
    vec![
        tool(
            "geometry.build_box",
            "geometry",
            "Create an axis-aligned B-Rep box with BRepPrimBox.",
            "auto",
        ),
        tool(
            "geometry.build_cylinder",
            "geometry",
            "Create a B-Rep cylinder with BRepPrimCylinder.",
            "auto",
        ),
        tool(
            "geometry.build_sphere",
            "geometry",
            "Create a B-Rep sphere with BRepPrimSphere.",
            "auto",
        ),
        tool(
            "geometry.build_cone",
            "geometry",
            "Create a B-Rep cone or frustum with BRepPrimCone.",
            "auto",
        ),
        tool(
            "geometry.build_torus",
            "geometry",
            "Create a B-Rep torus with BRepPrimTorus.",
            "auto",
        ),
        tool(
            "geometry.build_plate_hole",
            "geometry",
            "Cut a cylindrical through hole from a plate using a boolean cut.",
            "auto",
        ),
        tool(
            "viewport.set_display_mode",
            "viewport",
            "Switch the rustcoin3d renderer display mode.",
            "auto",
        ),
        tool(
            "viewport.reset_camera",
            "viewport",
            "Re-frame the active model in the rustcoin3d viewport.",
            "auto",
        ),
        tool(
            "viewport.load_example",
            "viewport",
            "Load a bundled rustcoin3d example scene.",
            "auto",
        ),
        tool(
            "geometry.boolean",
            "geometry",
            "Apply a B-Rep boolean cut, fuse, or common with a positioned primitive operand.",
            "auto",
        ),
        tool(
            "geometry.transform",
            "geometry",
            "Translate and rotate the active B-Rep model.",
            "auto",
        ),
        tool(
            "file.export",
            "file",
            "Export the active model to STEP, STL, OBJ, or BREP inside the sandbox exports directory.",
            "confirm",
        ),
        tool(
            "file.import",
            "file",
            "Import a STEP or BREP model from the sandbox directory.",
            "confirm",
        ),
        tool(
            "document.history",
            "document",
            "List the active CAD document feature history and undo/redo availability.",
            "auto",
        ),
        tool(
            "document.undo",
            "document",
            "Undo the last CAD document change and restore the previous model.",
            "auto",
        ),
        tool(
            "document.redo",
            "document",
            "Redo the most recently undone CAD document change.",
            "auto",
        ),
        tool(
            "feature.edit",
            "feature",
            "Edit one feature in the CAD document history and replay the feature chain.",
            "auto",
        ),
        tool(
            "project.save",
            "project",
            "Save the active CAD document feature history as a project file inside the sandbox projects directory.",
            "confirm",
        ),
        tool(
            "project.load",
            "project",
            "Load a saved CAD project from the sandbox projects directory and replay its feature history.",
            "confirm",
        ),
        tool(
            "geometry.fillet",
            "geometry",
            "Round selected edges of the active model with a constant radius.",
            "auto",
        ),
        tool(
            "geometry.chamfer",
            "geometry",
            "Bevel selected edges of the active model with a constant distance.",
            "auto",
        ),
        tool(
            "geometry.shell",
            "geometry",
            "Hollow the active solid with a wall thickness and opening faces.",
            "auto",
        ),
        tool(
            "geometry.build_wedge",
            "geometry",
            "Create a right-angular wedge primitive as the first feature.",
            "auto",
        ),
        tool(
            "geometry.extrude",
            "geometry",
            "Extrude a closed 2D sketch profile with optional inner holes into a solid.",
            "auto",
        ),
        tool(
            "geometry.revolve",
            "geometry",
            "Revolve a closed 2D sketch profile with optional inner holes around an origin axis into a solid.",
            "auto",
        ),
        tool(
            "geometry.pattern",
            "geometry",
            "Create a fused linear or circular pattern of the active model.",
            "auto",
        ),
        tool(
            "geometry.mirror",
            "geometry",
            "Mirror the active model across an origin plane.",
            "auto",
        ),
        tool(
            "geometry.sweep",
            "geometry",
            "Sweep transformed copies of the active model and fuse them.",
            "auto",
        ),
        tool(
            "query.measure",
            "query",
            "Measure volume, surface area, centroid, and bounding box of the active model.",
            "auto",
        ),
        tool(
            "query.topology",
            "query",
            "List face and edge indices with lengths and boundary counts for the active model.",
            "auto",
        ),
        tool(
            "query.section",
            "query",
            "Slice the active model with an axis-aligned plane and report section edges and length.",
            "auto",
        ),
        tool(
            "viewport.set_standard_view",
            "viewport",
            "Switch the viewport camera to a standard view preset.",
            "auto",
        ),
        tool(
            "viewport.capture",
            "viewport",
            "Capture the rustcoin3d viewport to a PNG image for visual inspection.",
            "auto",
        ),
        tool(
            "parameter.set",
            "parameter",
            "Add or update a named document parameter expression and replay bound features.",
            "auto",
        ),
        tool(
            "parameter.list",
            "parameter",
            "List document parameters with evaluated values and feature bindings.",
            "auto",
        ),
        tool(
            "parameter.delete",
            "parameter",
            "Delete an unreferenced document parameter.",
            "auto",
        ),
        tool(
            "feature.bind",
            "feature",
            "Bind one feature parameter (scalar, vector component, integer, or revolve axis) to an expression over document parameters.",
            "auto",
        ),
        tool(
            "feature.unbind",
            "feature",
            "Unbind a feature parameter and freeze its current evaluated value.",
            "auto",
        ),
    ]
}
