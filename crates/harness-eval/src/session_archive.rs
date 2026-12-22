//! Deterministic scenarios for archived session storage and checkpoint restore rollback.

use std::fs;
use std::path::Path;

use harness_agent::session_store::{
    archive_session, clear_archived, delete_archived, list_history, prepare_checkpoint_restore,
    restore_archived, valid_id,
};
use harness_agent::{AgentMode, CheckpointInfo, HarnessSnapshot, TimelineEntry};
use harness_ai::ChatMessage;
use serde_json::json;

use crate::executor::ApprovalPolicy;
use crate::provider::{RecoveryStep, ScenarioProvider};
use crate::scenarios::{Scenario, ScenarioRun};

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create '{}': {err}", parent.display()))?;
    }
    fs::write(path, text).map_err(|err| format!("failed to write '{}': {err}", path.display()))
}

fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path)
        .map_err(|err| format!("failed to read '{}': {err}", path.display()))
}

fn expect_text(path: &Path, expected: &str) -> Result<(), String> {
    let actual = read_text(path)?;
    if actual != expected {
        return Err(format!(
            "'{}' contained '{}' instead of '{}'",
            path.display(),
            actual,
            expected
        ));
    }
    Ok(())
}

fn sample_snapshot() -> HarnessSnapshot {
    let mut snapshot = HarnessSnapshot::new();
    snapshot.title = "Archive Bench".to_string();
    snapshot.prompt_count = 3;
    snapshot.mode = AgentMode::Build;
    snapshot.checkpoints = vec![
        CheckpointInfo {
            id: "CP-01".to_string(),
            turn: 1,
            label: "Initial box".to_string(),
            timeline_len: 2,
            history_len: 1,
        },
        CheckpointInfo {
            id: "CP-02".to_string(),
            turn: 2,
            label: "Filleted box".to_string(),
            timeline_len: 4,
            history_len: 2,
        },
    ];
    snapshot.timeline.push(TimelineEntry {
        kind: "assistant".to_string(),
        title: "Assistant".to_string(),
        body: "Built and verified the model.".to_string(),
        status: "done".to_string(),
        ..Default::default()
    });
    snapshot.timeline.push(TimelineEntry {
        kind: "tool".to_string(),
        title: "geometry_build_box".to_string(),
        body: "verified".to_string(),
        status: "done".to_string(),
        tool: "geometry_build_box".to_string(),
        ..Default::default()
    });
    snapshot
}

fn sample_messages() -> Vec<ChatMessage> {
    vec![
        ChatMessage::user("Build a box 4 x 3 x 2"),
        ChatMessage::assistant("Built and verified the box.", Vec::new()),
    ]
}

struct DeleteBlocker {
    #[cfg(windows)]
    _handle: fs::File,
    #[cfg(unix)]
    dir: std::path::PathBuf,
    #[cfg(unix)]
    prior_mode: Option<u32>,
}

#[cfg(windows)]
fn block_delete(path: &Path) -> Result<DeleteBlocker, String> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    let handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(|err| format!("failed to lock '{}': {err}", path.display()))?;
    Ok(DeleteBlocker { _handle: handle })
}

#[cfg(windows)]
fn block_read(path: &Path) -> Result<DeleteBlocker, String> {
    use std::os::windows::fs::OpenOptionsExt;
    let handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .map_err(|err| format!("failed to lock '{}': {err}", path.display()))?;
    Ok(DeleteBlocker { _handle: handle })
}

#[cfg(unix)]
fn block_delete(path: &Path) -> Result<DeleteBlocker, String> {
    use std::os::unix::fs::PermissionsExt;
    let dir = path
        .parent()
        .ok_or_else(|| format!("path '{}' has no parent directory", path.display()))?
        .to_path_buf();
    let metadata = fs::metadata(&dir)
        .map_err(|err| format!("failed to read permissions of '{}': {err}", dir.display()))?;
    let prior_mode = metadata.permissions().mode();
    let mut permissions = metadata.permissions();
    permissions.set_mode(0o555);
    fs::set_permissions(&dir, permissions)
        .map_err(|err| format!("failed to mark '{}' read-only: {err}", dir.display()))?;
    Ok(DeleteBlocker {
        dir,
        prior_mode: Some(prior_mode),
    })
}

#[cfg(not(any(windows, unix)))]
fn block_delete(path: &Path) -> Result<DeleteBlocker, String> {
    Err(format!(
        "delete blocking is unsupported for '{}' on this platform",
        path.display()
    ))
}

impl Drop for DeleteBlocker {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Some(mode) = self.prior_mode {
                let mut permissions = match fs::metadata(&self.dir) {
                    Ok(metadata) => metadata.permissions(),
                    Err(_) => return,
                };
                permissions.set_mode(mode);
                let _ = fs::set_permissions(&self.dir, permissions);
            }
        }
        #[cfg(windows)]
        {
            let _ = &self._handle;
        }
    }
}

fn verify_archive_roundtrip(run: &ScenarioRun<'_>) -> Result<(), String> {
    let sessions_dir = run.executor.sandbox_root().join("sessions");
    let snapshot = sample_snapshot();
    let messages = sample_messages();
    let workspace = r#"{"format":"3dexplorer-document-workspace","version":1,"tabs":[]}"#;
    let cp1 = r#"{"checkpoint":"CP-01","marker":"one"}"#;
    let cp2 = r#"{"checkpoint":"CP-02","marker":"two"}"#;

    write_text(&sessions_dir.join("checkpoints").join("CP-01.json"), cp1)?;
    write_text(&sessions_dir.join("checkpoints").join("CP-02.json"), cp2)?;

    let summary = archive_session(&sessions_dir, &snapshot, &messages, Some(workspace))?;
    if !valid_id(&summary.id) {
        return Err(format!("invalid archive id '{}'", summary.id));
    }
    if summary.title != "Archive Bench"
        || summary.mode != "build"
        || summary.prompt_count != 3
        || summary.timeline_len != snapshot.timeline.len()
        || summary.message_count != messages.len()
    {
        return Err(format!("unexpected archive summary: {summary:?}"));
    }
    if summary.updated_ms == 0 {
        return Err("archive summary timestamp was zero".to_string());
    }
    let entry_dir = sessions_dir.join("archive").join(&summary.id);
    for relative in [
        "session.json",
        "workspace.json",
        "checkpoints/CP-01.json",
        "checkpoints/CP-02.json",
    ] {
        let path = entry_dir.join(relative);
        if !path.is_file() {
            return Err(format!("archived file '{relative}' is missing"));
        }
    }
    expect_text(&entry_dir.join("workspace.json"), workspace)?;
    expect_text(&entry_dir.join("checkpoints").join("CP-01.json"), cp1)?;
    expect_text(&entry_dir.join("checkpoints").join("CP-02.json"), cp2)?;

    let history = list_history(&sessions_dir, &snapshot)?;
    if history.active_title != "Archive Bench" || history.active_mode != "build" {
        return Err(format!("unexpected active metadata: {history:?}"));
    }
    if history.archived.len() != 1 || history.archived[0].id != summary.id {
        return Err(format!(
            "expected one archived entry '{}', got {:?}",
            summary.id, history.archived
        ));
    }

    let archived = restore_archived(&sessions_dir, &summary.id)?;
    if archived.snapshot.title != snapshot.title
        || archived.snapshot.prompt_count != snapshot.prompt_count
        || archived.messages.len() != messages.len()
        || archived.workspace.as_deref() != Some(workspace)
        || !archived.authoritative_checkpoints
        || archived.checkpoint_dir.is_none()
    {
        return Err(format!(
            "unexpected restored archive payload for '{}'",
            summary.id
        ));
    }

    let active_checkpoints = sessions_dir.join("checkpoints");
    write_text(&active_checkpoints.join("CP-01.json"), "changed")?;
    write_text(&active_checkpoints.join("CP-02.json"), "changed")?;
    write_text(&active_checkpoints.join("CP-03.json"), "stale")?;
    write_text(&active_checkpoints.join("keep.txt"), "keep")?;

    let mut restore =
        prepare_checkpoint_restore(&sessions_dir, archived.checkpoint_dir.as_deref())?;
    restore.apply()?;
    restore.commit();
    expect_text(&active_checkpoints.join("CP-01.json"), cp1)?;
    expect_text(&active_checkpoints.join("CP-02.json"), cp2)?;
    if active_checkpoints.join("CP-03.json").exists() {
        return Err("stale checkpoint CP-03.json was not removed".to_string());
    }
    expect_text(&active_checkpoints.join("keep.txt"), "keep")?;

    delete_archived(&sessions_dir, &summary.id)?;
    if entry_dir.exists() {
        return Err(format!(
            "archive entry '{}' still exists after delete",
            summary.id
        ));
    }
    if !list_history(&sessions_dir, &snapshot)?.archived.is_empty() {
        return Err("archive list was not empty after delete".to_string());
    }
    Ok(())
}

fn verify_checkpoint_restore_rollback(run: &ScenarioRun<'_>) -> Result<(), String> {
    let sessions_dir = run.executor.sandbox_root().join("sessions");
    let active = sessions_dir.join("checkpoints");
    let archive_checkpoints = sessions_dir.join("archive-src-checkpoints");
    let cp1_old = r#"{"checkpoint":"CP-01","version":"old"}"#;
    let cp1_new = r#"{"checkpoint":"CP-01","version":"new"}"#;
    let cp2_old = r#"{"checkpoint":"CP-02","version":"old"}"#;
    let cp99_old = r#"{"checkpoint":"CP-99","version":"old"}"#;

    write_text(&active.join("CP-01.json"), cp1_old)?;
    write_text(&active.join("CP-02.json"), cp2_old)?;
    write_text(&active.join("CP-99.json"), cp99_old)?;
    write_text(&active.join("keep.txt"), "keep")?;
    write_text(&archive_checkpoints.join("CP-01.json"), cp1_new)?;

    let mut restore =
        prepare_checkpoint_restore(&sessions_dir, Some(&archive_checkpoints))?;
    let blocker = block_delete(&active.join("CP-99.json"))?;
    let err = match restore.apply() {
        Ok(()) => return Err("checkpoint restore should fail while CP-99 cannot be removed".into()),
        Err(err) => err,
    };
    if !err.starts_with("failed to remove stale checkpoint") {
        return Err(format!("unexpected restore failure: {err}"));
    }
    expect_text(&active.join("CP-01.json"), cp1_old)?;
    expect_text(&active.join("CP-02.json"), cp2_old)?;
    expect_text(&active.join("CP-99.json"), cp99_old)?;
    expect_text(&active.join("keep.txt"), "keep")?;
    drop(blocker);

    #[cfg(windows)]
    {
        let locked = block_read(&active.join("CP-99.json"))?;
        let err = match prepare_checkpoint_restore(&sessions_dir, Some(&archive_checkpoints)) {
            Ok(_) => return Err("backup should fail while CP-99 cannot be read".into()),
            Err(err) => err,
        };
        if !err.starts_with("failed to back up stale checkpoint") {
            return Err(format!("unexpected backup failure: {err}"));
        }
        drop(locked);
        expect_text(&active.join("CP-01.json"), cp1_old)?;
        expect_text(&active.join("CP-02.json"), cp2_old)?;
        expect_text(&active.join("CP-99.json"), cp99_old)?;
    }

    let mut restore =
        prepare_checkpoint_restore(&sessions_dir, Some(&archive_checkpoints))?;
    restore.apply()?;
    restore.commit();
    expect_text(&active.join("CP-01.json"), cp1_new)?;
    if active.join("CP-02.json").exists() || active.join("CP-99.json").exists() {
        return Err("stale checkpoints were not removed after the lock was released".to_string());
    }
    expect_text(&active.join("keep.txt"), "keep")?;
    Ok(())
}

fn verify_archive_legacy_guards(run: &ScenarioRun<'_>) -> Result<(), String> {
    let sessions_dir = run.executor.sandbox_root().join("sessions");
    let snapshot = sample_snapshot();
    let messages = sample_messages();
    let legacy_path = sessions_dir
        .join("archive")
        .join("legacy-test.json");

    harness_agent::persistence::write_session_file(&legacy_path, &snapshot, &messages)?;
    let history = list_history(&sessions_dir, &snapshot)?;
    if history.archived.len() != 1 || history.archived[0].id != "legacy-test" {
        return Err(format!("legacy archive was not listed: {:?}", history.archived));
    }
    let legacy = restore_archived(&sessions_dir, "legacy-test")?;
    if legacy.workspace.is_some()
        || legacy.checkpoint_dir.is_some()
        || legacy.authoritative_checkpoints
        || legacy.snapshot.title != snapshot.title
        || legacy.messages.len() != messages.len()
    {
        return Err("unexpected legacy archive restore result".to_string());
    }

    if !valid_id("CP-01_x") || valid_id("") || valid_id("../legacy-test") || valid_id("a b") {
        return Err("valid_id accepted or rejected an unexpected identifier".to_string());
    }
    if valid_id(&"a".repeat(121)) {
        return Err("valid_id accepted an overlong identifier".to_string());
    }
    for bad in ["../legacy-test", "a/b", ".."] {
        if let Err(err) = restore_archived(&sessions_dir, bad) {
            if !err.contains("invalid archived session id") {
                return Err(format!("unexpected invalid id error: {err}"));
            }
        } else {
            return Err(format!("restore_archived accepted invalid id '{bad}'"));
        }
    }
    if let Err(err) = delete_archived(&sessions_dir, "../legacy-test") {
        if !err.contains("invalid archived session id") {
            return Err(format!("unexpected invalid delete error: {err}"));
        }
    } else {
        return Err("delete_archived accepted an invalid id".to_string());
    }
    match restore_archived(&sessions_dir, "missing") {
        Err(err) if err.contains("was not found") => {}
        Err(err) => return Err(format!("unexpected missing archive error: {err}")),
        Ok(_) => return Err("restore_archived accepted a missing archive".to_string()),
    }

    let first = archive_session(&sessions_dir, &snapshot, &messages, Some("workspace-a"))?;
    let second = archive_session(&sessions_dir, &snapshot, &messages, Some("workspace-b"))?;
    if first.id == second.id {
        return Err(format!("archive ids collided: '{}'", first.id));
    }
    let archive_dir = sessions_dir.join("archive");
    expect_text(
        &archive_dir.join(&first.id).join("workspace.json"),
        "workspace-a",
    )?;
    expect_text(
        &archive_dir.join(&second.id).join("workspace.json"),
        "workspace-b",
    )?;
    if list_history(&sessions_dir, &snapshot)?.archived.len() != 3 {
        return Err("expected three archived sessions after two archives".to_string());
    }

    let corrupt_dir = archive_dir.join("corrupt");
    write_text(&corrupt_dir.join("session.json"), "{ not valid json")?;
    fs::create_dir_all(archive_dir.join("empty-dir"))
        .map_err(|err| format!("failed to create empty archive dir: {err}"))?;
    if list_history(&sessions_dir, &snapshot)?.archived.len() != 3 {
        return Err("corrupt or incomplete archives were listed".to_string());
    }
    match restore_archived(&sessions_dir, "corrupt") {
        Err(err) if err.contains("invalid session file") => {}
        Err(err) => return Err(format!("unexpected corrupt archive error: {err}")),
        Ok(_) => return Err("corrupt archive was restored".to_string()),
    }

    let removed = clear_archived(&sessions_dir)?;
    if removed != 4 {
        return Err(format!("clear_archived removed {removed} entries instead of 4"));
    }
    if !list_history(&sessions_dir, &snapshot)?.archived.is_empty() {
        return Err("archive list was not empty after clear".to_string());
    }
    let _ = fs::remove_dir_all(archive_dir.join("empty-dir"));
    Ok(())
}

fn archive_provider() -> ScenarioProvider {
    ScenarioProvider::Scripted(vec![vec![RecoveryStep::new(
        "geometry_build_box",
        json!({ "width": 4.0, "depth": 3.0, "height": 2.0 }),
    )]])
}

/// Session archive and checkpoint restore scenarios appended to the benchmark.
pub(crate) fn session_archive_scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            id: "session_archive_roundtrip",
            title: "Archive a session with workspace and checkpoints, then restore and delete it",
            prompts: vec!["Build a box"],
            provider: archive_provider(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_archive_roundtrip,
        },
        Scenario {
            id: "session_checkpoint_restore_rollback",
            title: "Roll back a checkpoint restore after a stale checkpoint cannot be deleted",
            prompts: vec!["Build a box"],
            provider: archive_provider(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_checkpoint_restore_rollback,
        },
        Scenario {
            id: "session_archive_legacy_guards",
            title: "Keep legacy archives compatible, reject invalid ids, and clear archives",
            prompts: vec!["Build a box"],
            provider: archive_provider(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_archive_legacy_guards,
        },
    ]
}
