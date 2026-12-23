//! B-Rep modeling bridge backed by the `dogs` Open CASCADE Technology port.

pub mod budget;
pub mod document;
pub mod evidence;
pub mod expr;
pub mod feature;
pub mod intent;
pub mod io;
pub mod model;
pub mod parameters;
pub mod query;
pub mod selection;
pub mod sketch;
pub mod spec;
pub mod unit;
pub mod verify;
pub mod worker;

pub use budget::ResourceBudget;
pub use document::CadDocument;
pub use evidence::{
    normalize_evidence_source, AssertionResult, EvidenceBundle, EvidenceTarget, IntentReport,
    Measurement, EVIDENCE_FORMAT_VERSION, EVIDENCE_SOURCE_RECOMPUTED, EVIDENCE_SOURCE_STORED,
};
pub use selection::{
    face_mesh_metrics, raycast_build_faces, resolve_face_selection, FaceHit, SelectionTarget,
};
pub use intent::{
    analyze_build_geometry, default_measurements, GeometryMeasurements, HoleMeasurement,
    IntentAssertion, IntentEvaluation, IntentSpec, INTENT_SPEC_FORMAT, INTENT_SPEC_VERSION,
};
pub use feature::{
    BooleanOp, BooleanOperand, DocumentHistory, Feature, FeatureEdit, FeatureTarget,
    HistoryFeature, ImportCacheMetadata, LocalFrame, LoftSection, MirrorPlane, Plane, ProjectFile,
    ProjectInfo, RevolveAxis, SketchEntity, SketchPlane, LEGACY_PROJECT_EXTENSION,
    LEGACY_PROJECT_FORMAT, PROJECT_EXTENSION, PROJECT_FORMAT, PROJECT_VERSION,
};
pub use parameters::{
    ParameterBinding, ParameterDef, ParameterInfo, AXIS_PARAMETERS, BINDABLE_PARAMETERS,
    CONSTRAINT_BINDABLE_PREFIX, INTEGER_PARAMETERS, MAX_BINDINGS, MAX_PARAMETERS,
    SCALAR_PARAMETERS, VECTOR_PARAMETERS,
};
pub use sketch::{
    sketch_entities_to_path, sketch_entities_to_profile, SketchConstraint,
    MAX_SKETCH_CONSTRAINTS,
};
pub use query::{
    face_measurements, face_report, measure_shape, section_report, shape_measurements,
    topology_report,
};
pub use io::{
    deserialize_shape_brep, export_shape, import_shape, import_shape_in_unit,
    serialize_shape_brep, sha256_file_hex,
    sha256_hex, ExportFormat, ExportInfo, ImportFormat, ImportedShape,
};
pub use model::{
    build, build_from_shape, tessellate_shape, tessellate_shape_with_budget, BuildMeta, CadBuild,
    CadMesh, CadPartRange, CadTessellation,
};
pub use occt_topo::shape::TopoShape;
pub use spec::{CadKind, CadSpec};
pub use unit::{Unit, KERNEL_TOLERANCE_MM, MILLIMETERS_PER_INCH};
pub use verify::{verify_shape, CheckItem, VerificationReport};

pub const ALL_CAD_KINDS: [CadKind; 6] = CadKind::ALL;
