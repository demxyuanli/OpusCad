//! Checkpoint persistence backed by the SQLite session database.

use harness_agent::session_db::{
    self, CheckpointMeta, ACTIVE_SCOPE, CHECKPOINT_STATUS_FAILED, CHECKPOINT_STATUS_RESTORING,
    CHECKPOINT_STATUS_SAVED,
};
use harness_cad::{CadDocument, ProjectFile};
use serde::{Deserialize, Serialize};

use super::ViewportTools;

const CHECKPOINT_FORMAT: &str = "opuscad-checkpoint";
const LEGACY_CHECKPOINT_FORMAT: &str = "3dexplorer-checkpoint";
const CHECKPOINT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct CheckpointFile {
    format: String,
    version: u32,
    checkpoint: String,
    document: Option<ProjectFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    document_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revision_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tab_id: Option<String>,
    #[serde(default)]
    status: String,
}

impl ViewportTools {
    fn validate_checkpoint_id(id: &str) -> Result<(), String> {
        if id.is_empty()
            || id.contains('/')
            || id.contains('\\')
            || id.contains("..")
            || id.contains(':')
        {
            return Err(format!("invalid checkpoint id '{id}'"));
        }
        Ok(())
    }

    fn sessions_dir(&self) -> std::path::PathBuf {
        self.sandbox_root.join("sessions")
    }

    pub(super) fn persist_checkpoint(
        &self,
        id: &str,
        tab_id: u64,
        document: &Option<CadDocument>,
    ) -> Result<(), String> {
        Self::validate_checkpoint_id(id)?;
        let document_id = document
            .as_ref()
            .map(|doc| doc.document_id().to_string());
        let revision_id = document.as_ref().map(|doc| doc.revision_id());
        let file = CheckpointFile {
            format: CHECKPOINT_FORMAT.to_string(),
            version: CHECKPOINT_VERSION,
            checkpoint: id.to_string(),
            document: document.as_ref().map(|doc| doc.to_project()),
            document_id: document_id.clone(),
            revision_id,
            tab_id: Some(tab_id.to_string()),
            status: CHECKPOINT_STATUS_SAVED.to_string(),
        };
        let text = serde_json::to_string_pretty(&file)
            .map_err(|err| format!("failed to encode checkpoint '{id}': {err}"))?;
        let meta = CheckpointMeta {
            tab_id: tab_id.to_string(),
            document_id: document_id.unwrap_or_default(),
            revision_id: revision_id.unwrap_or(0),
            status: CHECKPOINT_STATUS_SAVED.to_string(),
        };
        session_db::save_checkpoint_scoped(&self.sessions_dir(), ACTIVE_SCOPE, id, &meta, &text)
    }

    pub(super) fn load_checkpoint(&self, id: &str) -> Result<Option<CadDocument>, String> {
        Self::validate_checkpoint_id(id)?;
        let Some(text) = session_db::load_checkpoint(&self.sessions_dir(), ACTIVE_SCOPE, id)?
        else {
            return Err(format!("checkpoint '{id}' was not saved"));
        };
        let file: CheckpointFile = serde_json::from_str(&text)
            .map_err(|err| format!("invalid checkpoint '{id}': {err}"))?;
        if file.format != CHECKPOINT_FORMAT && file.format != LEGACY_CHECKPOINT_FORMAT {
            return Err(format!("unsupported checkpoint format: {}", file.format));
        }
        if file.version > CHECKPOINT_VERSION {
            return Err(format!("unsupported checkpoint version: {}", file.version));
        }
        match file.document {
            Some(project) => {
                let mut document = CadDocument::from_project(project, Some(&self.sandbox_root))?;
                document.set_identity(file.document_id, file.revision_id.unwrap_or(0));
                Ok(Some(document))
            }
            None => Ok(None),
        }
    }

    pub(super) fn checkpoint_meta(&self, id: &str) -> Result<Option<CheckpointMeta>, String> {
        Self::validate_checkpoint_id(id)?;
        session_db::load_checkpoint_meta(&self.sessions_dir(), ACTIVE_SCOPE, id)
    }

    pub(super) fn set_checkpoint_status(&self, id: &str, status: &str) -> Result<(), String> {
        Self::validate_checkpoint_id(id)?;
        let normalized = match status {
            CHECKPOINT_STATUS_RESTORING => CHECKPOINT_STATUS_RESTORING,
            CHECKPOINT_STATUS_FAILED => CHECKPOINT_STATUS_FAILED,
            _ => CHECKPOINT_STATUS_SAVED,
        };
        session_db::update_checkpoint_status(&self.sessions_dir(), ACTIVE_SCOPE, id, normalized)
    }
}
