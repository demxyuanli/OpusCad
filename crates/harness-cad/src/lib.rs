//! B-Rep modeling bridge backed by the `dogs` Open CASCADE Technology port.

pub mod document;
pub mod feature;
pub mod io;
pub mod model;
pub mod query;
pub mod spec;
pub mod verify;

pub use document::CadDocument;
pub use feature::{
    BooleanOp, BooleanOperand, DocumentHistory, Feature, FeatureEdit, FeatureTarget,
    HistoryFeature, MirrorPlane, ProjectFile, ProjectInfo, PROJECT_FORMAT, PROJECT_VERSION,
};
pub use query::{measure_shape, section_report, topology_report};
pub use io::{export_shape, import_shape, ExportFormat, ExportInfo, ImportFormat, ImportedShape};
pub use model::{build, build_from_shape, BuildMeta, CadBuild, CadMesh};
pub use spec::{CadKind, CadSpec};
pub use verify::{verify_shape, CheckItem, VerificationReport};

pub const ALL_CAD_KINDS: [CadKind; 6] = CadKind::ALL;
