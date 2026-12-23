//! EvidenceBundle persistence keyed by session, tab, document, and revision.

use std::path::Path;

use harness_cad::{EvidenceBundle, EvidenceTarget};
use rusqlite::{params, Connection, OptionalExtension};

use super::{meta_get_conn, open, META_ACTIVE_SESSION};

const EVIDENCE_COLUMNS: &str = "id, session_id, tab_id, document_id, revision_id, unit, source, \
    geometry_json, intent_json, measurements_json, target_json, model_version, tool_versions_json, \
    kernel_version, created_at";

struct StoredEvidenceRow {
    id: String,
    session_id: String,
    tab_id: String,
    document_id: String,
    revision_id: i64,
    unit: String,
    source: String,
    geometry_json: String,
    intent_json: Option<String>,
    measurements_json: String,
    target_json: Option<String>,
    model_version: String,
    tool_versions_json: String,
    kernel_version: String,
    created_at: i64,
}

impl StoredEvidenceRow {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            session_id: row.get(1)?,
            tab_id: row.get(2)?,
            document_id: row.get(3)?,
            revision_id: row.get(4)?,
            unit: row.get(5)?,
            source: row.get(6)?,
            geometry_json: row.get(7)?,
            intent_json: row.get(8)?,
            measurements_json: row.get(9)?,
            target_json: row.get(10)?,
            model_version: row.get(11)?,
            tool_versions_json: row.get(12)?,
            kernel_version: row.get(13)?,
            created_at: row.get(14)?,
        })
    }

    fn into_bundle(self) -> Result<EvidenceBundle, String> {
        let geometry = serde_json::from_str(&self.geometry_json)
            .map_err(|err| format!("invalid stored geometry evidence: {err}"))?;
        let intent = match self.intent_json {
            Some(text) if !text.trim().is_empty() => Some(
                serde_json::from_str(&text)
                    .map_err(|err| format!("invalid stored intent evidence: {err}"))?,
            ),
            _ => None,
        };
        let measurements = serde_json::from_str(&self.measurements_json)
            .map_err(|err| format!("invalid stored measurements evidence: {err}"))?;
        let target: Option<EvidenceTarget> = match self.target_json {
            Some(text) if !text.trim().is_empty() => Some(
                serde_json::from_str(&text)
                    .map_err(|err| format!("invalid stored target evidence: {err}"))?,
            ),
            _ => None,
        };
        let tool_versions = serde_json::from_str(&self.tool_versions_json)
            .map_err(|err| format!("invalid stored tool versions evidence: {err}"))?;
        Ok(EvidenceBundle {
            format_version: harness_cad::EVIDENCE_FORMAT_VERSION,
            id: self.id,
            session_id: self.session_id,
            tab_id: self.tab_id,
            document_id: self.document_id,
            revision_id: self.revision_id.max(0) as u64,
            unit: self.unit,
            source: self.source,
            geometry,
            intent,
            measurements,
            target,
            model_version: self.model_version,
            tool_versions,
            kernel_version: self.kernel_version,
            created_at: self.created_at.max(0) as u64,
        })
    }
}

fn insert_evidence(conn: &Connection, bundle: &EvidenceBundle) -> Result<(), String> {
    let geometry = serde_json::to_string(&bundle.geometry)
        .map_err(|err| format!("failed to encode geometry evidence: {err}"))?;
    let intent = match &bundle.intent {
        Some(report) => Some(
            serde_json::to_string(report)
                .map_err(|err| format!("failed to encode intent evidence: {err}"))?,
        ),
        None => None,
    };
    let measurements = serde_json::to_string(&bundle.measurements)
        .map_err(|err| format!("failed to encode measurement evidence: {err}"))?;
    let target = match &bundle.target {
        Some(target) => Some(
            serde_json::to_string(target)
                .map_err(|err| format!("failed to encode target evidence: {err}"))?,
        ),
        None => None,
    };
    let tool_versions = serde_json::to_string(&bundle.tool_versions)
        .map_err(|err| format!("failed to encode tool versions: {err}"))?;
    conn.execute(
        "INSERT INTO evidence_bundles (
            id, session_id, tab_id, document_id, revision_id, unit, source,
            geometry_json, intent_json, measurements_json, target_json, model_version,
            tool_versions_json, kernel_version, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            bundle.id,
            bundle.session_id,
            bundle.tab_id,
            bundle.document_id,
            bundle.revision_id as i64,
            bundle.unit,
            bundle.source,
            geometry,
            intent,
            measurements,
            target,
            bundle.model_version,
            tool_versions,
            bundle.kernel_version,
            bundle.created_at as i64,
        ],
    )
    .map_err(|err| format!("failed to store evidence '{}': {err}", bundle.id))?;
    Ok(())
}

pub(super) fn active_session_id_conn(conn: &Connection) -> Result<String, String> {
    if let Some(id) = meta_get_conn(conn, META_ACTIVE_SESSION)? {
        return Ok(id);
    }
    let fallback: Option<String> = conn
        .query_row(
            "SELECT id FROM sessions WHERE archived_at IS NULL
             ORDER BY updated_at DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| format!("failed to resolve active session id: {err}"))?;
    Ok(fallback.unwrap_or_default())
}

fn query_evidence(
    conn: &Connection,
    sql: &str,
    params_for_query: impl rusqlite::Params,
) -> Result<Vec<EvidenceBundle>, String> {
    let mut stmt = conn
        .prepare(sql)
        .map_err(|err| format!("failed to prepare evidence query: {err}"))?;
    let rows = stmt
        .query_map(params_for_query, StoredEvidenceRow::from_row)
        .map_err(|err| format!("failed to read evidence bundles: {err}"))?;
    let mut out = Vec::new();
    for row in rows {
        let stored = row.map_err(|err| format!("failed to read evidence row: {err}"))?;
        out.push(stored.into_bundle()?);
    }
    Ok(out)
}

pub fn save_evidence_bundle(sessions_dir: &Path, bundle: &EvidenceBundle) -> Result<(), String> {
    if bundle.id.trim().is_empty() {
        return Err("evidence bundle id is empty".to_string());
    }
    let conn = open(sessions_dir)?;
    insert_evidence(&conn, bundle)
}

pub fn save_evidence_with_conn(
    sessions_dir: &Path,
    bundle: &EvidenceBundle,
    replace_same_revision: bool,
) -> Result<(), String> {
    if bundle.id.trim().is_empty() {
        return Err("evidence bundle id is empty".to_string());
    }
    let conn = open(sessions_dir)?;
    if replace_same_revision {
        conn.execute(
            "DELETE FROM evidence_bundles
             WHERE session_id = ?1 AND tab_id = ?2 AND document_id = ?3 AND revision_id = ?4
               AND source = ?5",
            params![
                bundle.session_id,
                bundle.tab_id,
                bundle.document_id,
                bundle.revision_id as i64,
                bundle.source,
            ],
        )
        .map_err(|err| format!("failed to replace stored evidence: {err}"))?;
    }
    insert_evidence(&conn, bundle)
}

pub fn delete_evidence_bundle(sessions_dir: &Path, id: &str) -> Result<(), String> {
    let conn = open(sessions_dir)?;
    conn.execute("DELETE FROM evidence_bundles WHERE id = ?1", params![id])
        .map_err(|err| format!("failed to remove evidence '{id}': {err}"))?;
    Ok(())
}

pub fn active_session_id(sessions_dir: &Path) -> Result<String, String> {
    let conn = open(sessions_dir)?;
    active_session_id_conn(&conn)
}

pub fn find_evidence_for_revision(
    sessions_dir: &Path,
    session_id: &str,
    tab_id: &str,
    document_id: &str,
    revision_id: u64,
) -> Result<Option<EvidenceBundle>, String> {
    let conn = open(sessions_dir)?;
    let sql = format!(
        "SELECT {EVIDENCE_COLUMNS} FROM evidence_bundles
         WHERE session_id = ?1 AND tab_id = ?2 AND document_id = ?3 AND revision_id = ?4
         ORDER BY CASE WHEN source = 'stored' THEN 0 ELSE 1 END, created_at DESC, rowid DESC
         LIMIT 1"
    );
    let mut rows = query_evidence(
        &conn,
        &sql,
        params![session_id, tab_id, document_id, revision_id as i64],
    )?;
    Ok(rows.pop())
}

pub fn list_evidence_for_revision(
    sessions_dir: &Path,
    session_id: &str,
    tab_id: &str,
    document_id: &str,
    revision_id: u64,
) -> Result<Vec<EvidenceBundle>, String> {
    let conn = open(sessions_dir)?;
    let sql = format!(
        "SELECT {EVIDENCE_COLUMNS} FROM evidence_bundles
         WHERE session_id = ?1 AND tab_id = ?2 AND document_id = ?3 AND revision_id = ?4
         ORDER BY created_at ASC, rowid ASC"
    );
    query_evidence(
        &conn,
        &sql,
        params![session_id, tab_id, document_id, revision_id as i64],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_db::save_evidence_bundle;
    use harness_cad::{IntentReport, Measurement, VerificationReport};

    fn temp_sessions_dir(label: &str) -> std::path::PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "opuscad-evidence-{label}-{}-{stamp}",
            std::process::id()
        ))
    }

    fn bundle(id: &str, tab_id: &str, source: &str, created_at: u64) -> EvidenceBundle {
        EvidenceBundle {
            format_version: harness_cad::EVIDENCE_FORMAT_VERSION,
            id: id.to_string(),
            session_id: "session-1".to_string(),
            tab_id: tab_id.to_string(),
            document_id: "doc-1".to_string(),
            revision_id: 2,
            unit: "mm".to_string(),
            source: source.to_string(),
            geometry: VerificationReport::default(),
            intent: Some(IntentReport::not_configured()),
            measurements: vec![Measurement {
                name: "volume".to_string(),
                value: 42.0,
                unit: "mm".to_string(),
                expected: None,
                tolerance: None,
                method: "test".to_string(),
            }],
            target: None,
            model_version: "test".to_string(),
            tool_versions: vec!["test".to_string()],
            kernel_version: "dogs".to_string(),
            created_at,
        }
    }

    #[test]
    fn evidence_is_scoped_and_stored_beats_recomputed() {
        let dir = temp_sessions_dir("scope");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        save_evidence_bundle(&dir, &bundle("ev-recomputed", "1", "recomputed", 10))
            .expect("save recomputed");
        save_evidence_bundle(&dir, &bundle("ev-stored", "1", "stored", 20))
            .expect("save stored");
        let found = find_evidence_for_revision(&dir, "session-1", "1", "doc-1", 2)
            .expect("find evidence")
            .expect("evidence exists");
        assert_eq!(found.id, "ev-stored");
        assert_eq!(found.source, "stored");
        let other_tab = find_evidence_for_revision(&dir, "session-1", "2", "doc-1", 2)
            .expect("query other tab");
        assert!(other_tab.is_none());
        let other_revision = find_evidence_for_revision(&dir, "session-1", "1", "doc-1", 3)
            .expect("query other revision");
        assert!(other_revision.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn evidence_appends_without_overwriting_history() {
        let dir = temp_sessions_dir("history");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        save_evidence_bundle(&dir, &bundle("ev-1", "1", "stored", 10)).expect("save first");
        save_evidence_bundle(&dir, &bundle("ev-2", "1", "stored", 30)).expect("save second");
        save_evidence_bundle(&dir, &bundle("ev-3", "1", "recomputed", 20))
            .expect("save recomputed");
        let rows = list_evidence_for_revision(&dir, "session-1", "1", "doc-1", 2)
            .expect("list evidence");
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().any(|row| row.id == "ev-1"));
        let found = find_evidence_for_revision(&dir, "session-1", "1", "doc-1", 2)
            .expect("find latest stored")
            .expect("evidence exists");
        assert_eq!(found.id, "ev-2");
        delete_evidence_bundle(&dir, "ev-2").expect("delete evidence");
        let remaining = find_evidence_for_revision(&dir, "session-1", "1", "doc-1", 2)
            .expect("find after delete")
            .expect("evidence exists");
        assert_eq!(remaining.id, "ev-1");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
