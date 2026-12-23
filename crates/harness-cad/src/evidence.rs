//! Document-level verification evidence bound to a document revision.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::model::CadBuild;
use crate::verify::VerificationReport;

pub const EVIDENCE_SOURCE_STORED: &str = "stored";
pub const EVIDENCE_SOURCE_RECOMPUTED: &str = "recomputed";
pub const EVIDENCE_FORMAT_VERSION: u32 = 1;

static NEXT_EVIDENCE_SERIAL: AtomicU64 = AtomicU64::new(1);

fn next_evidence_id(document_id: &str, revision_id: u64) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let serial = NEXT_EVIDENCE_SERIAL.fetch_add(1, Ordering::Relaxed);
    format!("ev-{document_id}-{revision_id}-{nanos:x}-{serial:x}")
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn normalize_evidence_source(source: &str) -> String {
    if source.trim().eq_ignore_ascii_case(EVIDENCE_SOURCE_STORED) {
        EVIDENCE_SOURCE_STORED.to_string()
    } else {
        EVIDENCE_SOURCE_RECOMPUTED.to_string()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct AssertionResult {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub expected: String,
    pub actual: String,
    pub passed: bool,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual_value: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tolerance: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct IntentReport {
    pub configured: bool,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    pub assertions: Vec<AssertionResult>,
}

impl IntentReport {
    pub fn not_configured() -> Self {
        Self {
            configured: false,
            passed: false,
            task: None,
            assertions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Measurement {
    pub name: String,
    pub value: f64,
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tolerance: Option<f64>,
    pub method: String,
}

/// The topology entity a face-level action was scoped to.
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct EvidenceTarget {
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub selection_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub node_id: String,
    pub face_id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub feature_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub document_id: String,
    pub revision_id: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct EvidenceBundle {
    pub format_version: u32,
    pub id: String,
    pub session_id: String,
    pub tab_id: String,
    pub document_id: String,
    pub revision_id: u64,
    pub unit: String,
    pub source: String,
    pub geometry: VerificationReport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<IntentReport>,
    pub measurements: Vec<Measurement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<EvidenceTarget>,
    pub model_version: String,
    pub tool_versions: Vec<String>,
    pub kernel_version: String,
    pub created_at: u64,
}

impl EvidenceBundle {
    pub fn from_build(
        build: &CadBuild,
        session_id: &str,
        tab_id: &str,
        source: &str,
    ) -> Self {
        let intent = Some(IntentReport::not_configured());
        let measurements = crate::intent::default_measurements(build);
        Self::from_build_parts(
            build,
            session_id,
            tab_id,
            source,
            intent,
            measurements,
        )
    }

    pub fn from_build_with_intent(
        build: &CadBuild,
        spec: Option<&crate::intent::IntentSpec>,
        session_id: &str,
        tab_id: &str,
        source: &str,
    ) -> Self {
        let (intent, measurements) = match spec {
            Some(spec) => {
                let evaluation = spec.evaluate_build(build);
                (Some(evaluation.report), evaluation.measurements)
            }
            None => (
                Some(IntentReport::not_configured()),
                crate::intent::default_measurements(build),
            ),
        };
        Self::from_build_parts(build, session_id, tab_id, source, intent, measurements)
    }

    fn from_build_parts(
        build: &CadBuild,
        session_id: &str,
        tab_id: &str,
        source: &str,
        intent: Option<IntentReport>,
        measurements: Vec<Measurement>,
    ) -> Self {
        let unit = build.unit.as_str().to_string();
        Self {
            format_version: EVIDENCE_FORMAT_VERSION,
            id: next_evidence_id(&build.document_id, build.revision_id),
            session_id: session_id.to_string(),
            tab_id: tab_id.to_string(),
            document_id: build.document_id.clone(),
            revision_id: build.revision_id,
            unit,
            source: normalize_evidence_source(source),
            geometry: build.verification.clone(),
            intent,
            measurements,
            target: None,
            model_version: format!("harness-cad {}", env!("CARGO_PKG_VERSION")),
            tool_versions: vec![format!("harness-cad {}", env!("CARGO_PKG_VERSION"))],
            kernel_version: "dogs/occt-rust".to_string(),
            created_at: now_ms(),
        }
    }

    pub fn from_document(
        document: &crate::document::CadDocument,
        session_id: &str,
        tab_id: &str,
        source: &str,
    ) -> Result<Self, String> {
        let build = document.to_build()?;
        Ok(Self::from_build(&build, session_id, tab_id, source))
    }

    pub fn with_target(mut self, target: Option<EvidenceTarget>) -> Self {
        self.target = target;
        self
    }

    pub fn same_scope(&self, tab_id: &str, document_id: &str, revision_id: u64) -> bool {
        self.tab_id == tab_id && self.document_id == document_id && self.revision_id == revision_id
    }

    pub fn intent_configured(&self) -> bool {
        self.intent.as_ref().map(|report| report.configured).unwrap_or(false)
    }
}
