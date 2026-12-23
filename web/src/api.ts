import { invoke } from "@tauri-apps/api/core";

import type { CadSpecInput } from "./cad";
import type {
  BenchmarkReport,
  ConversationExport,
  DocumentHistory,
  DocumentWorkspace,
  ExportFileResult,
  FeatureEditInput,
  FeatureEditResponse,
  HarnessSnapshot,
  ImportModelResponse,
  IntentReport,
  ParameterUpdateResponse,
  ProviderConfigInput,
  EgressManifest,
  ProviderProbe,
  PublicProviderConfig,
  RectInput,
  SandboxListing,
  SessionBackup,
  SessionBackupInfo,
  SessionBackupRestore,
  SessionHistory,
  SessionSearchHit,
  ViewportStatus,
} from "./types";

export function getViewportStatus(): Promise<ViewportStatus> {
  return invoke<ViewportStatus>("get_viewport_status");
}

export function setViewportRect(rect: RectInput): Promise<void> {
  return invoke<void>("set_viewport_rect", { rect });
}

export function setScene(scene: string): Promise<void> {
  return invoke<void>("set_scene", { scene });
}

export function setCadShape(spec: CadSpecInput): Promise<void> {
  return invoke<void>("set_cad_shape", { spec });
}

export function setDisplayMode(mode: string): Promise<void> {
  return invoke<void>("set_display_mode", { mode });
}

export function resetCamera(): Promise<void> {
  return invoke<void>("reset_camera");
}

export function clearViewportSelection(): Promise<void> {
  return invoke<void>("clear_viewport_selection");
}

export function getDocumentWorkspace(): Promise<DocumentWorkspace> {
  return invoke<DocumentWorkspace>("get_document_workspace");
}

export function createDocumentTab(): Promise<DocumentWorkspace> {
  return invoke<DocumentWorkspace>("create_document_tab");
}

export function activateDocumentTab(id: number): Promise<DocumentWorkspace> {
  return invoke<DocumentWorkspace>("activate_document_tab", { id });
}

export function closeDocumentTab(id: number): Promise<DocumentWorkspace> {
  return invoke<DocumentWorkspace>("close_document_tab", { id });
}

export function getDocumentHistory(): Promise<DocumentHistory> {
  return invoke<DocumentHistory>("get_document_history");
}

export function undoDocument(): Promise<DocumentHistory> {
  return invoke<DocumentHistory>("undo_document");
}

export function redoDocument(): Promise<DocumentHistory> {
  return invoke<DocumentHistory>("redo_document");
}

export function editDocumentFeature(
  index: number,
  edit: FeatureEditInput,
): Promise<FeatureEditResponse> {
  return invoke<FeatureEditResponse>("edit_document_feature", { index, edit });
}

export function previewDocumentFeature(
  index: number,
  edit: FeatureEditInput,
): Promise<FeatureEditResponse> {
  return invoke<FeatureEditResponse>("preview_document_feature", { index, edit });
}

export function getDocumentSection(axis: string, position: number): Promise<string> {
  return invoke<string>("get_document_section", { axis, position });
}

export function setStandardView(view: string): Promise<void> {
  return invoke<void>("set_standard_view", { view });
}

export function setDocumentParameter(
  name: string,
  expression: string,
): Promise<ParameterUpdateResponse> {
  return invoke<ParameterUpdateResponse>("set_document_parameter", { name, expression });
}

export function removeDocumentParameter(name: string): Promise<ParameterUpdateResponse> {
  return invoke<ParameterUpdateResponse>("remove_document_parameter", { name });
}

export function bindDocumentFeatureParameter(
  index: number,
  parameter: string,
  expression: string,
): Promise<ParameterUpdateResponse> {
  return invoke<ParameterUpdateResponse>("bind_document_feature_parameter", {
    index,
    parameter,
    expression,
  });
}

export function unbindDocumentFeatureParameter(
  index: number,
  parameter: string,
): Promise<ParameterUpdateResponse> {
  return invoke<ParameterUpdateResponse>("unbind_document_feature_parameter", {
    index,
    parameter,
  });
}

export function convertDocumentUnit(unit: string): Promise<ParameterUpdateResponse> {
  return invoke<ParameterUpdateResponse>("convert_document_unit", { unit });
}

export function configureDocumentIntent(task: string | null): Promise<string | null> {
  return invoke<string | null>("configure_document_intent", { task });
}

export function evaluateDocumentIntent(): Promise<IntentReport | null> {
  return invoke<IntentReport | null>("evaluate_document_intent");
}

export function exportEvidenceReport(): Promise<string> {
  return invoke<string>("export_evidence_report");
}

export function saveProjectFile(
  name: string,
  overwrite = false,
): Promise<SandboxListing> {
  return invoke<SandboxListing>("save_project_file", { name, overwrite });
}

export function loadProjectFile(name: string): Promise<DocumentHistory> {
  return invoke<DocumentHistory>("load_project_file", { name });
}

export function newDocument(): Promise<DocumentWorkspace> {
  return invoke<DocumentWorkspace>("new_document");
}

export function importModelFile(input: {
  name: string;
  target: "current" | "new_tab";
  unit?: string;
  overwrite?: boolean;
  deflection?: number;
}): Promise<ImportModelResponse> {
  return invoke<ImportModelResponse>("import_model_file", {
    name: input.name,
    target: input.target,
    unit: input.unit,
    overwrite: Boolean(input.overwrite),
    deflection: input.deflection,
  });
}

export function exportModelFile(input: {
  format: string;
  name: string;
  overwrite?: boolean;
}): Promise<ExportFileResult> {
  return invoke<ExportFileResult>("export_model_file", {
    format: input.format,
    name: input.name,
    overwrite: Boolean(input.overwrite),
  });
}

export function getEgressManifest(prompt: string): Promise<EgressManifest> {
  return invoke<EgressManifest>("get_egress_manifest", { prompt });
}

export function getHarnessState(): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("get_harness_state");
}

export function submitPrompt(prompt: string): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("submit_prompt", { prompt });
}

export function retryLastTurn(): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("retry_last_turn");
}

export function cancelAgentTurn(): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("cancel_agent_turn");
}

export function newSession(): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("new_session");
}

export function deleteActiveSession(): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("delete_active_session");
}

export function setAgentMode(mode: string): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("set_agent_mode", { mode });
}

export function confirmPlan(): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("confirm_plan_command");
}

export function rejectPlan(): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("reject_plan_command");
}

export function rewindCheckpoint(checkpointId: string): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("rewind_checkpoint", { checkpointId });
}

export function getProviderConfig(): Promise<PublicProviderConfig> {
  return invoke<PublicProviderConfig>("get_provider_config");
}

export function configureProvider(input: ProviderConfigInput): Promise<PublicProviderConfig> {
  return invoke<PublicProviderConfig>("configure_provider", { input });
}

export function testProvider(input: ProviderConfigInput): Promise<ProviderProbe> {
  return invoke<ProviderProbe>("test_provider", { input });
}

export function confirmToolCall(
  approvalId: number,
  approved: boolean,
  reason?: string,
): Promise<boolean> {
  return invoke<boolean>("confirm_tool_call", {
    input: { approval_id: approvalId, approved, reason: reason ?? null },
  });
}

export function exportConversationMarkdown(): Promise<ConversationExport> {
  return invoke<ConversationExport>("export_conversation_markdown");
}

export function listSessionHistory(): Promise<SessionHistory> {
  return invoke<SessionHistory>("list_session_history");
}

export function searchSessionHistory(query: string): Promise<SessionSearchHit[]> {
  return invoke<SessionSearchHit[]>("search_session_history", { query });
}

export function backupSessionDatabase(): Promise<SessionBackup> {
  return invoke<SessionBackup>("backup_session_database");
}

export function listSessionBackups(): Promise<SessionBackupInfo[]> {
  return invoke<SessionBackupInfo[]>("list_session_backups");
}

export function restoreSessionBackup(file: string): Promise<SessionBackupRestore> {
  return invoke<SessionBackupRestore>("restore_session_backup", { file });
}

export function deleteSessionBackup(file: string): Promise<SessionBackupInfo[]> {
  return invoke<SessionBackupInfo[]>("delete_session_backup", { file });
}

export function archiveCurrentSession(): Promise<SessionHistory> {
  return invoke<SessionHistory>("archive_current_session");
}

export function restoreArchivedSession(id: string): Promise<HarnessSnapshot> {
  return invoke<HarnessSnapshot>("restore_archived_session", { id });
}

export function deleteArchivedSession(id: string): Promise<SessionHistory> {
  return invoke<SessionHistory>("delete_archived_session", { id });
}

export function clearArchivedSessions(): Promise<SessionHistory> {
  return invoke<SessionHistory>("clear_archived_sessions");
}

export function listSandboxFiles(): Promise<SandboxListing> {
  return invoke<SandboxListing>("list_sandbox_files");
}

export function deleteSandboxFile(dir: string, name: string): Promise<SandboxListing> {
  return invoke<SandboxListing>("delete_sandbox_file", { dir, name });
}

export function pickImportFile(): Promise<SandboxListing | null> {
  return invoke<SandboxListing | null>("pick_import_file");
}

export function openSandboxFolder(dir: string): Promise<void> {
  return invoke<void>("open_sandbox_folder", { dir });
}

export function cancelImport(): Promise<import("./types").ImportTaskState> {
  return invoke<import("./types").ImportTaskState>("cancel_import");
}

export function runEvaluation(): Promise<BenchmarkReport> {
  return invoke<BenchmarkReport>("run_evaluation");
}

export function saveEvaluationReport(name: string, report: BenchmarkReport): Promise<string> {
  return invoke<string>("save_eval_report", { name, report });
}
