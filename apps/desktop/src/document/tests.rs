use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use harness_cad::{
    BooleanOp, BooleanOperand, CadKind, CadSpec, IntentSpec, EVIDENCE_SOURCE_RECOMPUTED,
};
use harness_agent::session_db;

fn mounting_plate(positions: &[[f64; 2]]) -> CadDocument {
    let mut spec = CadSpec::for_kind(CadKind::Box);
    spec.width = 120.0;
    spec.depth = 80.0;
    spec.height = 10.0;
    spec.deflection = 0.2;
    let mut document = CadDocument::from_spec(spec).expect("plate");
    document
        .apply_fillet(3.0, &[0, 2, 4, 6])
        .expect("fillet vertical corners");
    for point in positions {
        let mut cylinder = CadSpec::for_kind(CadKind::Cylinder);
        cylinder.radius = 4.0;
        cylinder.height = 30.0;
        document
            .apply_boolean(
                BooleanOp::Cut,
                &BooleanOperand {
                    spec: cylinder,
                    translate: [point[0], point[1], -10.0],
                    rotate_deg: [0.0, 0.0, 0.0],
                },
            )
            .expect("cut hole");
    }
    document
}

fn box_document(width: f64) -> CadDocument {
    let mut spec = CadSpec::for_kind(CadKind::Box);
    spec.width = width;
    CadDocument::from_spec(spec).expect("valid box spec")
}

fn volume_of(document: &CadDocument) -> f64 {
    document.to_build().expect("valid build").volume
}

fn current_volume(state: &DocumentState) -> f64 {
    volume_of(&state.current().expect("workspace").expect("document"))
}

fn temp_sessions_dir(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "opuscad-document-{label}-{}-{stamp}",
        std::process::id()
    ))
}

#[test]
fn commit_transaction_advances_revision_and_rejects_stale_expected() {
    let state = DocumentState::new();
    let build = state
        .commit_transaction(box_document(2.0), |_| Ok(()))
        .expect("initial commit");
    assert_eq!(build.revision_id, 1);
    let identity = state.active_identity().expect("identity").expect("document");
    assert_eq!(identity.1, 1);

    let mut stale = state.current().expect("current").expect("document");
    stale.prepare_revision();
    let err = state.commit_at(stale, 0).expect_err("stale revision must fail");
    assert!(err.starts_with(STALE_REVISION));

    let next = state.current().expect("current").expect("document");
    let build = state
        .commit_transaction(next, |_| Ok(()))
        .expect("second commit");
    assert_eq!(build.revision_id, 2);
    assert_eq!(
        state.current().expect("current").expect("document").revision_id(),
        2
    );
}

#[test]
fn operation_lock_is_released_when_no_mutation_runs() {
    let state = DocumentState::new();
    {
        let _guard = state.lock_operation();
        assert!(state.begin_operation().is_err());
    }
    assert!(state.begin_operation().is_ok());
}

#[test]
fn failed_present_keeps_previous_revision_and_document() {
    let state = DocumentState::new();
    state
        .commit_transaction(box_document(3.0), |_| Ok(()))
        .expect("initial commit");
    let candidate = state.current().expect("current").expect("document");
    let err = state
        .commit_transaction(candidate, |_| Err("viewport publish failed".to_string()))
        .expect_err("present must fail");
    assert_eq!(err, "viewport publish failed");
    let current = state.current().expect("current").expect("document");
    assert_eq!(current.revision_id(), 1);
    assert!((volume_of(&current) - 18.0).abs() < 1e-6);
    assert!(state.begin_operation().is_ok());
}

#[test]
fn undo_restores_document_with_a_new_revision() {
    let state = DocumentState::new();
    state
        .commit_transaction(box_document(4.0), |_| Ok(()))
        .expect("commit first");
    state
        .commit_transaction(box_document(7.0), |_| Ok(()))
        .expect("commit second");
    let build = state
        .step_with(HistoryDirection::Undo, |_| Ok(()))
        .expect("undo");
    assert_eq!(build.revision_id, 3);
    assert_eq!(
        state.current().expect("current").expect("document").revision_id(),
        3
    );
}

#[test]
fn restore_checkpoint_rolls_back_workspace_when_present_fails() {
    let state = DocumentState::new();
    let first = box_document(4.0);
    state.commit(first.clone()).expect("commit first");
    state
        .set_checkpoint("CP-01", Some(first))
        .expect("save checkpoint");
    state.commit(box_document(7.0)).expect("commit second");
    assert!((current_volume(&state) - 42.0).abs() < 1e-6);
    assert!(state.history().expect("history").can_undo);

    let err = state
        .restore_checkpoint_with("CP-01", |_| Err("viewport publish failed".to_string()))
        .expect_err("restore must fail");
    assert_eq!(err, "viewport publish failed");
    assert!((current_volume(&state) - 42.0).abs() < 1e-6);
    let history = state.history().expect("history");
    assert!(history.can_undo);
    assert!(!history.can_redo);
}

#[test]
fn restore_checkpoint_commits_only_after_present_succeeds() {
    let state = DocumentState::new();
    let first = box_document(4.0);
    state.commit(first.clone()).expect("commit first");
    state
        .set_checkpoint("CP-01", Some(first))
        .expect("save checkpoint");
    state.commit(box_document(7.0)).expect("commit second");

    let mut presented_volume = None;
    state
        .restore_checkpoint_with("CP-01", |restored| {
            presented_volume = restored.as_ref().map(volume_of);
            Ok(())
        })
        .expect("restore succeeds");
    assert!((presented_volume.expect("presented document") - 24.0).abs() < 1e-6);
    assert!((current_volume(&state) - 24.0).abs() < 1e-6);
    let history = state.history().expect("history");
    assert!(!history.can_undo);
    assert!(!history.can_redo);
}

#[test]
fn edits_undo_and_redo_append_scoped_evidence_bundles() {
    let sessions_dir = temp_sessions_dir("evidence");
    let import_root = sessions_dir.join("imports");
    let state = DocumentState::load_or_new(sessions_dir.clone(), import_root);
    let tab_id = state.active_tab_id().expect("tab id").to_string();
    state
        .commit_transaction(box_document(2.0), |_| Ok(()))
        .expect("initial commit");
    let first = state.active_evidence().expect("evidence").expect("bundle");
    assert_eq!(first.source, "stored");
    assert_eq!(first.revision_id, 1);
    assert_eq!(first.tab_id, tab_id);
    assert!(first.geometry.passed);
    assert_eq!(first.unit, "mm");

    state
        .commit_transaction(box_document(3.0), |_| Ok(()))
        .expect("second commit");
    state
        .step_with(HistoryDirection::Undo, |_| Ok(()))
        .expect("undo");
    let undo_evidence = state.active_evidence().expect("evidence").expect("bundle");
    assert_eq!(undo_evidence.revision_id, 3);
    assert_eq!(undo_evidence.source, "stored");
    state
        .step_with(HistoryDirection::Redo, |_| Ok(()))
        .expect("redo");
    let redo_evidence = state.active_evidence().expect("evidence").expect("bundle");
    assert_eq!(redo_evidence.revision_id, 4);
    assert_eq!(redo_evidence.source, "stored");

    let session_id = session_db::active_session_id(&sessions_dir).unwrap_or_default();
    let document_id = undo_evidence.document_id.clone();
    let stored = session_db::list_evidence_for_revision(
        &sessions_dir,
        &session_id,
        &tab_id,
        &document_id,
        3,
    )
    .expect("list evidence");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].id, undo_evidence.id);
    let _ = std::fs::remove_dir_all(&sessions_dir);
}

#[test]
fn reopened_project_tags_recomputed_evidence_without_overwrite() {
    let sessions_dir = temp_sessions_dir("recomputed");
    let import_root = sessions_dir.join("imports");
    let state = DocumentState::load_or_new(sessions_dir.clone(), import_root);
    state
        .commit_transaction_with_source(box_document(2.0), EVIDENCE_SOURCE_RECOMPUTED, |_| Ok(()))
        .expect("recomputed commit");
    let bundle = state.active_evidence().expect("evidence").expect("bundle");
    assert_eq!(bundle.source, "recomputed");
    assert_eq!(bundle.revision_id, 1);
    let project = sessions_dir.join("box.opuscad");
    let document = state.current().expect("current").expect("document");
    document.save_project(&project).expect("save project");

    let reopened = DocumentState::new();
    reopened
        .commit_transaction_with_source(
            CadDocument::load_project(&project, None).expect("load project"),
            EVIDENCE_SOURCE_RECOMPUTED,
            |_| Ok(()),
        )
        .expect("reopen commit");
    let recomputed = reopened.active_evidence().expect("evidence").expect("bundle");
    assert_eq!(recomputed.source, "recomputed");
    assert_ne!(recomputed.document_id, bundle.document_id);
    let _ = std::fs::remove_dir_all(&sessions_dir);
}

#[test]
fn intent_evidence_passes_north_star_and_rejects_geometrically_valid_counterexample() {
    let sessions_dir = temp_sessions_dir("intent");
    let import_root = sessions_dir.join("imports");
    let state = DocumentState::load_or_new(sessions_dir.clone(), import_root);
    let spec = IntentSpec::north_star().expect("north star spec");
    assert_eq!(
        state
            .set_active_intent_spec(Some(spec))
            .expect("configure intent")
            .as_deref(),
        Some("north-star-mounting-plate")
    );
    let positions = [[20.0, 20.0], [100.0, 20.0], [20.0, 60.0], [100.0, 60.0]];
    state
        .commit_transaction(mounting_plate(&positions), |_| Ok(()))
        .expect("commit correct plate");
    let correct = state.active_evidence().expect("evidence").expect("bundle");
    assert!(correct.geometry.passed);
    let intent = correct.intent.as_ref().expect("intent report");
    assert!(intent.configured);
    assert!(intent.passed, "assertions: {:?}", intent.assertions);
    assert_eq!(intent.task.as_deref(), Some("north-star-mounting-plate"));
    assert!(correct.measurements.iter().any(|item| item.name == "hole_count" && item.value == 4.0));
    assert_eq!(correct.revision_id, 1);
    assert_eq!(correct.source, "stored");

    let shifted = [[30.0, 20.0], [100.0, 20.0], [20.0, 60.0], [100.0, 60.0]];
    state
        .commit_transaction(mounting_plate(&shifted), |_| Ok(()))
        .expect("commit counterexample");
    let wrong = state.active_evidence().expect("evidence").expect("bundle");
    assert_eq!(wrong.revision_id, 2);
    assert!(wrong.geometry.passed);
    let wrong_intent = wrong.intent.as_ref().expect("intent report");
    assert!(wrong_intent.configured);
    assert!(!wrong_intent.passed);
    assert!(wrong_intent
        .assertions
        .iter()
        .any(|item| item.kind == "hole_positions" && !item.passed));

    let session_id = session_db::active_session_id(&sessions_dir).unwrap_or_default();
    let stored = session_db::list_evidence_for_revision(
        &sessions_dir,
        &session_id,
        &wrong.tab_id,
        &wrong.document_id,
        2,
    )
    .expect("list evidence");
    assert!(stored.iter().any(|bundle| {
        bundle.intent.as_ref().map(|report| report.configured && !report.passed) == Some(true)
    }));
    let _ = std::fs::remove_dir_all(&sessions_dir);
}

#[test]
fn stale_edit_conflict_converges_after_reload_and_recommit() {
    let state = DocumentState::new();
    state
        .commit_transaction(box_document(2.0), |_| Ok(()))
        .expect("initial commit");
    let mut first = state.current().expect("current").expect("document");
    first.prepare_revision();
    let mut second = state.current().expect("current").expect("document");
    second.prepare_revision();
    state
        .commit_at(first, 1)
        .expect("first concurrent edit commits at revision 2");
    let conflict = state
        .commit_at(second, 1)
        .expect_err("second concurrent edit must fail closed");
    assert!(conflict.starts_with(STALE_REVISION));
    assert!(conflict.contains("doc-"));
    assert!((current_volume(&state) - 18.0).abs() < 1e-6);
    assert!(state.begin_operation().is_ok());

    let mut reloaded = state.current().expect("current").expect("document");
    reloaded.prepare_revision();
    state
        .commit_at(reloaded, 2)
        .expect("recovery after re-reading current revision commits");
    let identity = state.active_identity().expect("identity").expect("doc");
    assert_eq!(identity.1, 3);
    assert_eq!(
        state.current().expect("current").expect("document").revision_id(),
        3
    );
    assert!(state.begin_operation().is_ok());
}
