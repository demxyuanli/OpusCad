//! Checkpoint persistence backed by the SQLite session database.

use harness_agent::session_db::{self, ACTIVE_SCOPE};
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
        document: &Option<CadDocument>,
    ) -> Result<(), String> {
        Self::validate_checkpoint_id(id)?;
        let file = CheckpointFile {
            format: CHECKPOINT_FORMAT.to_string(),
            version: CHECKPOINT_VERSION,
            checkpoint: id.to_string(),
            document: document.as_ref().map(|doc| doc.to_project()),
        };
        let text = serde_json::to_string_pretty(&file)
            .map_err(|err| format!("failed to encode checkpoint '{id}': {err}"))?;
        session_db::save_checkpoint(&self.sessions_dir(), ACTIVE_SCOPE, id, &text)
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
                let document = CadDocument::from_project(project, Some(&self.sandbox_root))?;
                Ok(Some(document))
            }
            None => Ok(None),
        }
    }
}
