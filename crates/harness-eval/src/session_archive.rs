//! Deterministic scenarios for SQLite session storage, archive rows, and checkpoint restore.

use std::fs;
use std::path::Path;

use harness_agent::session_db::{self, ACTIVE_SCOPE};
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
            ..Default::default()
        },
        CheckpointInfo {
            id: "CP-02".to_string(),
            turn: 2,
            label: "Filleted box".to_string(),
            timeline_len: 4,
            history_len: 2,
            ..Default::default()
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

fn verify_archive_roundtrip(run: &ScenarioRun<'_>) -> Result<(), String> {
    let sessions_dir = run.executor.sandbox_root().join("sessions");
    let snapshot = sample_snapshot();
    let messages = sample_messages();
    let workspace = r#"{"format":"opuscad-document-workspace","version":1,"tabs":[]}"#;
    let cp1 = r#"{"checkpoint":"CP-01","marker":"one"}"#;
    let cp2 = r#"{"checkpoint":"CP-02","marker":"two"}"#;

    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01", cp1)?;
    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-02", cp2)?;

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
    let db_file = session_db::db_path(&sessions_dir);
    if !db_file.is_file() {
        return Err(format!(
            "session database '{}' was not created",
            db_file.display()
        ));
    }
    if session_db::load_checkpoint(&sessions_dir, &summary.id, "CP-01")?.as_deref() != Some(cp1)
        || session_db::load_checkpoint(&sessions_dir, &summary.id, "CP-02")?.as_deref()
            != Some(cp2)
    {
        return Err("archived checkpoints were not copied into the archive scope".to_string());
    }

    session_db::save_active_workspace(&sessions_dir, workspace)?;
    if session_db::load_active_workspace(&sessions_dir)?.as_deref() != Some(workspace) {
        return Err("active workspace snapshot did not round-trip".to_string());
    }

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
    if !history.directory.ends_with("sessions.db") {
        return Err(format!(
            "unexpected history directory '{}'",
            history.directory
        ));
    }

    let archived = restore_archived(&sessions_dir, &summary.id)?;
    if archived.snapshot.title != snapshot.title
        || archived.snapshot.prompt_count != snapshot.prompt_count
        || archived.messages.len() != messages.len()
        || archived.workspace.as_deref() != Some(workspace)
        || !archived.authoritative_checkpoints
    {
        return Err(format!(
            "unexpected restored archive payload for '{}'",
            summary.id
        ));
    }

    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01", "changed")?;
    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-02", "changed")?;
    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-03", "stale")?;

    let mut restore = prepare_checkpoint_restore(&sessions_dir, &summary.id)?;
    restore.apply()?;
    restore.commit();
    if session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01")?.as_deref() != Some(cp1)
        || session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-02")?.as_deref()
            != Some(cp2)
    {
        return Err("checkpoint restore did not replace active checkpoints".to_string());
    }
    if session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-03")?.is_some() {
        return Err("stale checkpoint CP-03 was not removed".to_string());
    }

    delete_archived(&sessions_dir, &summary.id)?;
    if !session_db::list_checkpoints(&sessions_dir, &summary.id)?.is_empty() {
        return Err(format!(
            "archived checkpoints for '{}' still exist after delete",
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
    let messages = sample_messages();
    let mut snapshot = sample_snapshot();
    snapshot.checkpoints = vec![CheckpointInfo {
        id: "CP-01".to_string(),
        turn: 1,
        label: "Initial box".to_string(),
        timeline_len: 2,
        history_len: 1,
        ..Default::default()
    }];
    let cp1_new = r#"{"checkpoint":"CP-01","version":"new"}"#;
    let cp1_old = r#"{"checkpoint":"CP-01","version":"old"}"#;
    let cp2_old = r#"{"checkpoint":"CP-02","version":"old"}"#;
    let cp99_old = r#"{"checkpoint":"CP-99","version":"old"}"#;

    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01", cp1_new)?;
    let summary = archive_session(&sessions_dir, &snapshot, &messages, None)?;

    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01", cp1_old)?;
    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-02", cp2_old)?;
    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-99", cp99_old)?;

    let mut restore = prepare_checkpoint_restore(&sessions_dir, &summary.id)?;
    restore.apply()?;
    if session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01")?.as_deref()
        != Some(cp1_new)
    {
        return Err("checkpoint restore did not apply the archived checkpoint".to_string());
    }
    if session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-02")?.is_some()
        || session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-99")?.is_some()
    {
        return Err("checkpoint restore kept stale checkpoints".to_string());
    }

    restore.rollback();
    if session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01")?.as_deref()
        != Some(cp1_old)
        || session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-02")?.as_deref()
            != Some(cp2_old)
        || session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-99")?.as_deref()
            != Some(cp99_old)
    {
        return Err("checkpoint rollback did not restore prior active checkpoints".to_string());
    }

    let mut restore = prepare_checkpoint_restore(&sessions_dir, &summary.id)?;
    restore.apply()?;
    restore.commit();
    if session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01")?.as_deref()
        != Some(cp1_new)
    {
        return Err("committed checkpoint restore was not persisted".to_string());
    }
    if session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-02")?.is_some()
        || session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-99")?.is_some()
    {
        return Err("committed checkpoint restore kept stale checkpoints".to_string());
    }
    Ok(())
}

fn verify_archive_legacy_guards(run: &ScenarioRun<'_>) -> Result<(), String> {
    let sessions_dir = run.executor.sandbox_root().join("sessions");
    let snapshot = sample_snapshot();
    let messages = sample_messages();

    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01", r#"{"keep":"active"}"#)?;
    session_db::save_active_workspace(&sessions_dir, r#"{"active":true}"#)?;
    session_db::save_active_session(&sessions_dir, &snapshot, &messages)?;
    if !harness_agent::persistence::delete_session(&sessions_dir)? {
        return Err("active session deletion reported no change".to_string());
    }
    if harness_agent::persistence::load_session(&sessions_dir)?.is_some() {
        return Err("active session still loads after deletion".to_string());
    }
    if session_db::load_active_workspace(&sessions_dir)?.as_deref() != Some(r#"{"active":true}"#)
        || session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01")?.is_none()
    {
        return Err("active session deletion removed workspace or checkpoints".to_string());
    }
    if harness_agent::persistence::delete_session(&sessions_dir)? {
        return Err("deleting an absent active session reported a change".to_string());
    }

    let legacy_dir = run.executor.sandbox_root().join("sessions-legacy");
    let legacy_snapshot = snapshot.clone();
    harness_agent::persistence::write_session_file(
        &legacy_dir.join("session.json"),
        &legacy_snapshot,
        &messages,
    )?;
    let legacy_workspace = r#"{"format":"3dexplorer-document-workspace","version":1,"tabs":[]}"#;
    write_text(&legacy_dir.join("workspace.json"), legacy_workspace)?;
    write_text(
        &legacy_dir.join("checkpoints").join("CP-01.json"),
        r#"{"checkpoint":"CP-01","legacy":true}"#,
    )?;

    let flat_path = legacy_dir.join("archive").join("legacy-test.json");
    harness_agent::persistence::write_session_file(&flat_path, &snapshot, &messages)?;

    let mut dir_snapshot = snapshot.clone();
    dir_snapshot.title = "Legacy Dir".to_string();
    let dir_id = "20260101-000000-legacy-dir";
    let dir_path = legacy_dir.join("archive").join(dir_id);
    harness_agent::persistence::write_session_file(
        &dir_path.join("session.json"),
        &dir_snapshot,
        &messages,
    )?;
    write_text(&dir_path.join("workspace.json"), r#"{"dir":true}"#)?;
    write_text(
        &dir_path.join("checkpoints").join("CP-02.json"),
        r#"{"checkpoint":"CP-02","legacy":true}"#,
    )?;

    let loaded = harness_agent::persistence::load_session(&legacy_dir)?
        .ok_or_else(|| "legacy active session was not migrated".to_string())?;
    if loaded.0.title != snapshot.title || loaded.1.len() != messages.len() {
        return Err("legacy active session migration lost data".to_string());
    }
    if session_db::load_active_workspace(&legacy_dir)?.as_deref() != Some(legacy_workspace) {
        return Err("legacy workspace was not migrated".to_string());
    }
    if session_db::load_checkpoint(&legacy_dir, ACTIVE_SCOPE, "CP-01")?.as_deref()
        != Some(r#"{"checkpoint":"CP-01","legacy":true}"#)
    {
        return Err("legacy checkpoint was not migrated".to_string());
    }
    if legacy_dir.join("session.json").exists()
        || legacy_dir.join("workspace.json").exists()
        || legacy_dir.join("archive").exists()
        || legacy_dir.join("checkpoints").exists()
    {
        return Err("legacy JSON files were not cleaned up after migration".to_string());
    }

    let legacy_history = list_history(&legacy_dir, &snapshot)?;
    if legacy_history.archived.len() != 2
        || !legacy_history.archived.iter().any(|item| item.id == "legacy-test")
        || !legacy_history.archived.iter().any(|item| item.id == dir_id)
    {
        return Err(format!(
            "legacy archives were not migrated: {:?}",
            legacy_history.archived
        ));
    }
    let legacy_search = session_db::search_sessions(&legacy_dir, "Archive Bench")?;
    if legacy_search.len() != 2
        || !legacy_search.iter().any(|hit| !hit.archived)
        || !legacy_search
            .iter()
            .any(|hit| hit.archived && hit.id == "legacy-test")
    {
        return Err(format!(
            "legacy sessions were not indexed for search: {legacy_search:?}"
        ));
    }
    let legacy = restore_archived(&legacy_dir, "legacy-test")?;
    if legacy.workspace.is_some()
        || legacy.authoritative_checkpoints
        || legacy.snapshot.title != snapshot.title
        || legacy.messages.len() != messages.len()
    {
        return Err("unexpected legacy flat archive restore result".to_string());
    }
    let directory = restore_archived(&legacy_dir, dir_id)?;
    if directory.workspace.as_deref() != Some(r#"{"dir":true}"#)
        || !directory.authoritative_checkpoints
        || directory.snapshot.title != "Legacy Dir"
        || session_db::load_checkpoint(&legacy_dir, dir_id, "CP-02")?.is_none()
    {
        return Err("unexpected legacy directory archive restore result".to_string());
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
    if let Err(err) = prepare_checkpoint_restore(&sessions_dir, "missing") {
        if !err.contains("was not found") {
            return Err(format!("unexpected missing archive restore error: {err}"));
        }
    } else {
        return Err("prepare_checkpoint_restore accepted a missing archive".to_string());
    }

    let first = archive_session(&sessions_dir, &snapshot, &messages, Some("workspace-a"))?;
    let second = archive_session(&sessions_dir, &snapshot, &messages, Some("workspace-b"))?;
    if first.id == second.id {
        return Err(format!("archive ids collided: '{}'", first.id));
    }
    if restore_archived(&sessions_dir, &first.id)?.workspace.as_deref() != Some("workspace-a")
        || restore_archived(&sessions_dir, &second.id)?.workspace.as_deref() != Some("workspace-b")
    {
        return Err("archive workspace snapshots were mixed up".to_string());
    }
    if list_history(&sessions_dir, &snapshot)?.archived.len() != 2 {
        return Err("archived session list contained unexpected entries".to_string());
    }
    match restore_archived(&sessions_dir, "session-1") {
        Err(err) if err.contains("was not found") => {}
        Err(err) => return Err(format!("unexpected active row archive error: {err}")),
        Ok(_) => return Err("restore_archived accepted an active session row".to_string()),
    }

    let removed = clear_archived(&sessions_dir)?;
    if removed != 2 {
        return Err(format!(
            "clear_archived removed {removed} entries instead of 2"
        ));
    }
    if !list_history(&sessions_dir, &snapshot)?.archived.is_empty() {
        return Err("archive list was not empty after clear".to_string());
    }
    Ok(())
}

fn verify_search_index_and_backup(run: &ScenarioRun<'_>) -> Result<(), String> {
    let sessions_dir = run.executor.sandbox_root().join("sessions");
    let snapshot = sample_snapshot();
    let messages = sample_messages();
    session_db::save_active_session(&sessions_dir, &snapshot, &messages)?;

    let indexed = session_db::list_session_checkpoints(&sessions_dir, &snapshot.session_id)?;
    if indexed.len() != 2
        || indexed[0].id != "CP-01"
        || indexed[0].turn != 1
        || indexed[1].id != "CP-02"
        || indexed[1].label != "Filleted box"
        || indexed[1].timeline_len != 4
    {
        return Err(format!("unexpected checkpoint index: {indexed:?}"));
    }

    let hits = session_db::search_sessions(&sessions_dir, "verified the model")?;
    if hits.len() != 1
        || hits[0].id != snapshot.session_id
        || hits[0].archived
        || !hits[0].snippet.contains("verified")
    {
        return Err(format!("unexpected full-text search hits: {hits:?}"));
    }
    let short_hits = session_db::search_sessions(&sessions_dir, "ve")?;
    if short_hits.len() != 1 || short_hits[0].id != snapshot.session_id {
        return Err(format!("short query fallback failed: {short_hits:?}"));
    }
    if !session_db::search_sessions(&sessions_dir, "   ")?.is_empty() {
        return Err("blank search query returned results".to_string());
    }

    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01", r#"{"cp":1}"#)?;
    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-02", r#"{"cp":2}"#)?;
    let mut archived_snapshot = sample_snapshot();
    archived_snapshot.title = "Chamfer Archive".to_string();
    let archived_messages = vec![ChatMessage::user("Chamfer the top edge units")];
    let summary = archive_session(&sessions_dir, &archived_snapshot, &archived_messages, None)?;

    let archived_hits = session_db::search_sessions(&sessions_dir, "Chamfer")?;
    if archived_hits.len() != 1 || archived_hits[0].id != summary.id || !archived_hits[0].archived {
        return Err(format!(
            "archived session was not searchable: {archived_hits:?}"
        ));
    }
    let history = list_history(&sessions_dir, &snapshot)?;
    if history.archived.len() != 1 || history.archived[0].checkpoint_count != 2 {
        return Err(format!(
            "history summary did not expose checkpoint index counts: {:?}",
            history.archived
        ));
    }

    let backup_path = run
        .executor
        .sandbox_root()
        .join("exports")
        .join("session-backup-test.db");
    let backup = session_db::backup_database(&sessions_dir, &backup_path)?;
    if !backup_path.is_file()
        || backup.bytes == 0
        || backup.sessions != 2
        || backup.archived != 1
        || backup.checkpoints != 4
    {
        return Err(format!("unexpected backup summary: {backup:?}"));
    }
    if session_db::backup_database(&sessions_dir, &backup_path).is_ok() {
        return Err("backup overwrote an existing target".to_string());
    }

    delete_archived(&sessions_dir, &summary.id)?;
    if !session_db::search_sessions(&sessions_dir, "Chamfer")?.is_empty() {
        return Err("deleted archive remained in the search index".to_string());
    }
    if !session_db::list_session_checkpoints(&sessions_dir, &summary.id)?.is_empty() {
        return Err("deleted archive kept checkpoint index rows".to_string());
    }
    harness_agent::persistence::delete_session(&sessions_dir)?;
    if !session_db::search_sessions(&sessions_dir, "Archive Bench")?.is_empty() {
        return Err("deleted active session remained in the search index".to_string());
    }
    Ok(())
}

fn verify_backup_restore_lifecycle(run: &ScenarioRun<'_>) -> Result<(), String> {
    let sessions_dir = run.executor.sandbox_root().join("sessions");
    let exports_dir = run.executor.sandbox_root().join("exports");
    let snapshot = sample_snapshot();
    let messages = sample_messages();
    let workspace = r#"{"format":"opuscad-document-workspace","version":1,"marker":"original"}"#;
    let mutated_workspace =
        r#"{"format":"opuscad-document-workspace","version":1,"marker":"mutated"}"#;
    let cp1 = r#"{"checkpoint":"CP-01","version":1}"#;

    session_db::save_active_session(&sessions_dir, &snapshot, &messages)?;
    session_db::save_active_workspace(&sessions_dir, workspace)?;
    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01", cp1)?;

    let backup_path = exports_dir.join("session-backup-test.db");
    let backup = session_db::backup_database(&sessions_dir, &backup_path)?;
    if backup.sessions != 1 || backup.archived != 0 || backup.checkpoints != 1 || backup.bytes == 0 {
        return Err(format!("unexpected backup summary: {backup:?}"));
    }

    let listed = session_db::list_backups(&exports_dir)?;
    if listed.len() != 1
        || listed[0].file != "session-backup-test.db"
        || listed[0].relative_path != "exports/session-backup-test.db"
        || !listed[0].valid
        || listed[0].schema_version != session_db::SCHEMA_VERSION
        || listed[0].sessions != 1
        || listed[0].archived != 0
        || listed[0].checkpoints != 1
    {
        return Err(format!("unexpected backup listing: {listed:?}"));
    }

    let mut mutated_snapshot = sample_snapshot();
    mutated_snapshot.title = "Mutated Later".to_string();
    archive_session(&sessions_dir, &mutated_snapshot, &messages, None)?;
    harness_agent::persistence::delete_session(&sessions_dir)?;
    session_db::save_active_workspace(&sessions_dir, mutated_workspace)?;
    session_db::save_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-99", r#"{"cp":99}"#)?;
    write_text(
        &exports_dir.join("session-backup-bad.db"),
        "this is not a sqlite session backup",
    )?;

    let listed = session_db::list_backups(&exports_dir)?;
    let invalid = listed
        .iter()
        .find(|item| item.file == "session-backup-bad.db")
        .ok_or_else(|| "invalid backup was not listed".to_string())?;
    if invalid.valid || invalid.error.is_none() {
        return Err(format!("invalid backup was not flagged: {invalid:?}"));
    }

    let preview = session_db::preview_backup_active_workspace(&exports_dir, "session-backup-test.db")?
        .ok_or_else(|| "backup preview did not return the active workspace".to_string())?;
    if preview != workspace {
        return Err(format!("unexpected previewed workspace: {preview}"));
    }
    if session_db::preview_backup_active_workspace(&exports_dir, "session-backup-bad.db").is_ok() {
        return Err("preview accepted a corrupt backup".to_string());
    }

    for bad in ["../evil.db", "a/b.db", "other.db", ""] {
        match session_db::restore_backup(&sessions_dir, &exports_dir, bad) {
            Err(err) if err.contains("invalid backup file name") || err.contains("must start") => {}
            Err(err) => return Err(format!("unexpected invalid backup name error: {err}")),
            Ok(_) => return Err(format!("restore accepted invalid backup name '{bad}'")),
        }
    }
    match session_db::restore_backup(&sessions_dir, &exports_dir, "session-backup-missing.db") {
        Err(err) if err.contains("was not found") => {}
        Err(err) => return Err(format!("unexpected missing backup error: {err}")),
        Ok(_) => return Err("restore accepted a missing backup".to_string()),
    }
    let before_invalid = session_db::list_backups(&exports_dir)?.len();
    if session_db::restore_backup(&sessions_dir, &exports_dir, "session-backup-bad.db").is_ok() {
        return Err("restore accepted a corrupt backup".to_string());
    }
    if session_db::list_backups(&exports_dir)?.len() != before_invalid {
        return Err("failed restore left a safety backup behind".to_string());
    }

    let outcome = session_db::restore_backup(&sessions_dir, &exports_dir, "session-backup-test.db")?;
    if outcome.backup_file != "session-backup-test.db"
        || outcome.schema_version != session_db::SCHEMA_VERSION
        || outcome.sessions != 1
        || outcome.archived != 0
        || outcome.checkpoints != 1
    {
        return Err(format!("unexpected restore outcome: {outcome:?}"));
    }
    let safety = outcome
        .safety_file
        .clone()
        .ok_or_else(|| "restore did not create a pre-restore safety backup".to_string())?;
    if !safety.starts_with("session-pre-restore-") || !exports_dir.join(&safety).is_file() {
        return Err(format!("invalid safety backup '{safety}'"));
    }
    if session_db::load_active_workspace(&sessions_dir)?.as_deref() != Some(workspace) {
        return Err("restore did not bring back the original workspace".to_string());
    }
    if session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-01")?.as_deref() != Some(cp1)
        || session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-99")?.is_some()
    {
        return Err("restore did not bring back the original checkpoints".to_string());
    }
    let loaded = harness_agent::persistence::load_session(&sessions_dir)?
        .ok_or_else(|| "restored active session was not present".to_string())?;
    if loaded.0.title != snapshot.title || loaded.1.len() != messages.len() {
        return Err("restore did not bring back the active session".to_string());
    }
    if !list_history(&sessions_dir, &snapshot)?.archived.is_empty() {
        return Err("restore kept mutated archived sessions".to_string());
    }
    let hits = session_db::search_sessions(&sessions_dir, "verified the model")?;
    if hits.len() != 1 || hits[0].id != snapshot.session_id || hits[0].archived {
        return Err(format!("search index did not survive restore: {hits:?}"));
    }

    session_db::rollback_to_safety(&sessions_dir, &exports_dir, &safety)?;
    if session_db::load_active_workspace(&sessions_dir)?.as_deref() != Some(mutated_workspace) {
        return Err("rollback did not restore the mutated workspace".to_string());
    }
    if session_db::load_checkpoint(&sessions_dir, ACTIVE_SCOPE, "CP-99")?.is_none() {
        return Err("rollback did not restore the mutated checkpoints".to_string());
    }
    if harness_agent::persistence::load_session(&sessions_dir)?.is_some() {
        return Err("rollback unexpectedly restored the active session".to_string());
    }
    let history = list_history(&sessions_dir, &snapshot)?;
    if history.archived.len() != 1 {
        return Err(format!(
            "rollback did not restore the archived session: {:?}",
            history.archived
        ));
    }

    session_db::delete_backup(&exports_dir, "session-backup-test.db")?;
    if exports_dir.join("session-backup-test.db").exists() {
        return Err("deleted backup file still exists".to_string());
    }
    match session_db::delete_backup(&exports_dir, "session-backup-test.db") {
        Err(err) if err.contains("was not found") => {}
        Err(err) => return Err(format!("unexpected missing delete error: {err}")),
        Ok(_) => return Err("delete accepted a missing backup".to_string()),
    }
    if session_db::delete_backup(&exports_dir, "../evil.db").is_ok() {
        return Err("delete accepted a path traversal name".to_string());
    }
    session_db::delete_backup(&exports_dir, "session-backup-bad.db")?;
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
            title: "Archive a SQLite session with workspace and checkpoints, then restore and delete it",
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
            title: "Restore archived SQLite checkpoints atomically and roll back to prior checkpoints",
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
            title: "Migrate legacy JSON sessions, reject invalid ids, and clear archived rows",
            prompts: vec!["Build a box"],
            provider: archive_provider(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_archive_legacy_guards,
        },
        Scenario {
            id: "session_search_index_backup",
            title: "Search indexed sessions, verify checkpoint metadata, and back up the database",
            prompts: vec!["Build a box"],
            provider: archive_provider(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_search_index_and_backup,
        },
        Scenario {
            id: "session_backup_restore_lifecycle",
            title: "List, validate, restore, roll back, and delete SQLite session backups",
            prompts: vec!["Build a box"],
            provider: archive_provider(),
            approval: ApprovalPolicy::ApproveAll,
            faults: Vec::new(),
            preload: None,
            recovery: false,
            verify: verify_backup_restore_lifecycle,
        },
    ]
}
