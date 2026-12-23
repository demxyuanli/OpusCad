//! Document-level evidence cache and session database persistence.

use harness_cad::{
    CadBuild, EvidenceBundle, EvidenceTarget, IntentSpec, Measurement, SelectionTarget,
    EVIDENCE_SOURCE_RECOMPUTED,
};
use harness_agent::session_db;

use super::{DocumentState, WorkspaceStorage};

fn cache_key(tab_id: u64) -> String {
    tab_id.to_string()
}

pub fn evidence_target_from_selection(target: &SelectionTarget) -> EvidenceTarget {
    EvidenceTarget {
        kind: target.kind.clone(),
        selection_id: target.selection_id.clone(),
        node_id: target.node_id.clone(),
        face_id: target.face_id,
        feature_id: target.feature_id.clone().unwrap_or_default(),
        point: Some(target.point),
        normal: Some(target.normal),
        document_id: target.document_id.clone(),
        revision_id: target.revision_id,
    }
}

impl DocumentState {
    fn evidence_storage(&self) -> Option<&WorkspaceStorage> {
        self.storage.as_ref()
    }

    /// Install or clear the engineering-intent specification used to evaluate
    /// every subsequent evidence bundle. Returns the configured task name.
    pub fn set_active_intent_spec(&self, spec: Option<IntentSpec>) -> Result<Option<String>, String> {
        if let Some(spec) = spec.as_ref() {
            spec.validate()?;
        }
        let task = spec.as_ref().map(|value| value.task.clone());
        let mut guard = self
            .intent
            .lock()
            .map_err(|_| "intent specification lock poisoned".to_string())?;
        *guard = spec;
        self.clear_evidence_cache();
        Ok(task)
    }

    pub fn active_intent_spec(&self) -> Option<IntentSpec> {
        self.intent.lock().ok().and_then(|guard| guard.clone())
    }

    /// Evaluate the configured intent against the active document revision
    /// without persisting or mutating any evidence record.
    pub fn evaluate_active_intent(&self) -> Result<Option<harness_cad::IntentEvaluation>, String> {
        let Some(spec) = self.active_intent_spec() else {
            return Ok(None);
        };
        let document = self
            .current()?
            .ok_or_else(|| "no active CAD model to evaluate".to_string())?;
        let build = document.to_build()?;
        Ok(Some(spec.evaluate_build(&build)))
    }

    fn build_evidence(
        &self,
        build: &CadBuild,
        session_id: &str,
        tab_id: &str,
        source: &str,
        target: Option<&EvidenceTarget>,
        extra_measurements: &[Measurement],
    ) -> EvidenceBundle {
        let spec = self.active_intent_spec();
        let mut bundle =
            EvidenceBundle::from_build_with_intent(build, spec.as_ref(), session_id, tab_id, source)
                .with_target(target.cloned());
        bundle.measurements.extend(extra_measurements.iter().cloned());
        bundle
    }

    fn evidence_matches_intent(&self, bundle: &EvidenceBundle) -> bool {
        match self.active_intent_spec() {
            None => true,
            Some(spec) => bundle
                .intent
                .as_ref()
                .and_then(|report| report.task.as_deref())
                == Some(spec.task.as_str()),
        }
    }

    pub(super) fn clear_evidence_cache(&self) {
        if let Ok(mut cache) = self.evidence.lock() {
            cache.clear();
        }
    }

    pub(super) fn remove_tab_evidence(&self, tab_id: u64) {
        if let Ok(mut cache) = self.evidence.lock() {
            cache.remove(&cache_key(tab_id));
        }
    }

    pub(super) fn remember_evidence(&self, bundle: &EvidenceBundle) {
        let Ok(tab_id) = bundle.tab_id.parse::<u64>() else {
            return;
        };
        if let Ok(mut cache) = self.evidence.lock() {
            cache.insert(cache_key(tab_id), bundle.clone());
        }
    }

    /// Persist evidence for a candidate revision before it is presented and
    /// committed. The caller discards the row if presentation or commit fails.
    pub(super) fn persist_commit_evidence(
        &self,
        build: &CadBuild,
        tab_id: u64,
        source: &str,
        target: Option<&EvidenceTarget>,
        extra_measurements: &[Measurement],
    ) -> Result<Option<EvidenceBundle>, String> {
        let Some(storage) = self.evidence_storage() else {
            return Ok(None);
        };
        let session_id = session_db::active_session_id(&storage.sessions_dir).unwrap_or_default();
        let bundle = self.build_evidence(
            build,
            &session_id,
            &tab_id.to_string(),
            source,
            target,
            extra_measurements,
        );
        session_db::save_evidence_bundle(&storage.sessions_dir, &bundle)?;
        Ok(Some(bundle))
    }

    pub(super) fn discard_evidence(&self, bundle: Option<&EvidenceBundle>) {
        let Some(bundle) = bundle else {
            return;
        };
        let Some(storage) = self.evidence_storage() else {
            return;
        };
        if let Err(err) = session_db::delete_evidence_bundle(&storage.sessions_dir, &bundle.id) {
            eprintln!("failed to discard evidence '{}': {err}", bundle.id);
        }
    }

    /// Attach a selected B-Rep face target and its measured face metrics to the
    /// active revision evidence bundle without advancing the revision.
    pub fn record_face_target(
        &self,
        target: &SelectionTarget,
        measurements: Vec<Measurement>,
    ) -> Result<Option<EvidenceBundle>, String> {
        let Some(mut bundle) = self.active_evidence()? else {
            return Ok(None);
        };
        bundle.target = Some(evidence_target_from_selection(target));
        bundle.measurements.retain(|item| !item.name.starts_with("face_"));
        bundle.measurements.extend(measurements);
        if let Some(storage) = self.evidence_storage() {
            session_db::save_evidence_with_conn(&storage.sessions_dir, &bundle, true)?;
        }
        self.remember_evidence(&bundle);
        Ok(Some(bundle))
    }

    /// Evidence bound to the active tab, document, and revision. Stored
    /// evidence wins; otherwise it is recomputed, tagged `recomputed`, and
    /// appended to history without overwriting earlier records.
    pub fn active_evidence(&self) -> Result<Option<EvidenceBundle>, String> {
        let (tab_id, document) = {
            let workspace = self.lock()?;
            let tab = workspace.active_tab()?;
            (tab.id, tab.current.clone())
        };
        let Some(document) = document else {
            return Ok(None);
        };
        let document_id = document.document_id().to_string();
        let revision_id = document.revision_id();
        if let Ok(cache) = self.evidence.lock() {
            if let Some(cached) = cache.get(&cache_key(tab_id)) {
                if cached.same_scope(&tab_id.to_string(), &document_id, revision_id)
                    && self.evidence_matches_intent(cached)
                {
                    return Ok(Some(cached.clone()));
                }
            }
        }
        let Some(storage) = self.evidence_storage() else {
            let build = document.to_build()?;
            let bundle = self.build_evidence(
                &build,
                "",
                &tab_id.to_string(),
                EVIDENCE_SOURCE_RECOMPUTED,
                None,
                &[],
            );
            return Ok(Some(bundle));
        };
        let session_id = session_db::active_session_id(&storage.sessions_dir).unwrap_or_default();
        if !session_id.is_empty() {
            if let Some(stored) = session_db::find_evidence_for_revision(
                &storage.sessions_dir,
                &session_id,
                &tab_id.to_string(),
                &document_id,
                revision_id,
            )? {
                if self.evidence_matches_intent(&stored) {
                    self.remember_evidence(&stored);
                    return Ok(Some(stored));
                }
                let history = session_db::list_evidence_for_revision(
                    &storage.sessions_dir,
                    &session_id,
                    &tab_id.to_string(),
                    &document_id,
                    revision_id,
                )?;
                if let Some(matched) = history
                    .into_iter()
                    .rev()
                    .find(|bundle| self.evidence_matches_intent(bundle))
                {
                    self.remember_evidence(&matched);
                    return Ok(Some(matched));
                }
            }
        }
        let build = document.to_build()?;
        let bundle = self.build_evidence(
            &build,
            &session_id,
            &tab_id.to_string(),
            EVIDENCE_SOURCE_RECOMPUTED,
            None,
            &[],
        );
        if let Err(err) = session_db::save_evidence_bundle(&storage.sessions_dir, &bundle) {
            eprintln!("failed to persist recomputed evidence: {err}");
        }
        self.remember_evidence(&bundle);
        Ok(Some(bundle))
    }
}
