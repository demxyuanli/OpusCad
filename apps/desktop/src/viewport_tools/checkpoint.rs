//! Checkpoint file persistence for the viewport tool executor.

use std::path::PathBuf;

use harness_cad::{CadDocument, ProjectFile};
use serde::{Deserialize, Serialize};

use super::ViewportTools;

const CHECKPOINT_FORMAT: &str = "3dexplorer-checkpoint";
const CHECKPOINT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct CheckpointFile {
    format: String,
    version: u32,
    checkpoint: String,
    document: Option<ProjectFile>,
}

impl ViewportTools {
    pub(super) fn checkpoint_path(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty()
            || id.contains('/')
            || id.contains('\\')
            || id.contains("..")
            || id.contains(':')
        {
            return Err(format!("invalid checkpoint id '{id}'"));
        }
        Ok(self
            .sandbox_root
            .join("sessions")
            .join("checkpoints")
            .join(format!("{id}.json")))
    }

    pub(super) fn persist_checkpoint(&self, id: &str, document: &Option<CadDocument>) -> Result<(), String> {
        let path = self.checkpoint_path(id)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create checkpoint directory: {err}"))?;
        }
        let file = CheckpointFile {
            format: CHECKPOINT_FORMAT.to_string(),
            version: CHECKPOINT_VERSION,
            checkpoint: id.to_string(),
            document: document.as_ref().map(|doc| doc.to_project()),
        };
        let text = serde_json::to_string_pretty(&file)
            .map_err(|err| format!("failed to encode checkpoint '{id}': {err}"))?;
        std::fs::write(&path, text)
            .map_err(|err| format!("failed to write checkpoint '{id}': {err}"))
    }

    pub(super) fn load_checkpoint(&self, id: &str) -> Result<Option<CadDocument>, String> {
        let path = self.checkpoint_path(id)?;
        if !path.is_file() {
            return Err(format!("checkpoint '{id}' was not saved"));
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|err| format!("failed to read checkpoint '{id}': {err}"))?;
        let file: CheckpointFile = serde_json::from_str(&text)
            .map_err(|err| format!("invalid checkpoint '{id}': {err}"))?;
        if file.format != CHECKPOINT_FORMAT {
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
