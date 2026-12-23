//! B-Rep modeling bridge backed by the `dogs` Open CASCADE Technology port.

pub mod document;
pub mod expr;
pub mod feature;
pub mod io;
pub mod model;
pub mod parameters;
pub mod query;
pub mod sketch;
pub mod spec;
pub mod verify;

pub use document::CadDocument;
pub use feature::{
    BooleanOp, BooleanOperand, DocumentHistory, Feature, FeatureEdit, FeatureTarget,
    HistoryFeature, LoftSection, MirrorPlane, Plane, ProjectFile, ProjectInfo, RevolveAxis,
    SketchPlane, LEGACY_PROJECT_EXTENSION, LEGACY_PROJECT_FORMAT, PROJECT_EXTENSION,
    PROJECT_FORMAT, PROJECT_VERSION,
};
pub use parameters::{
    ParameterBinding, ParameterDef, ParameterInfo, AXIS_PARAMETERS, BINDABLE_PARAMETERS,
    CONSTRAINT_BINDABLE_PREFIX, INTEGER_PARAMETERS, MAX_BINDINGS, MAX_PARAMETERS,
    SCALAR_PARAMETERS, VECTOR_PARAMETERS,
};
pub use sketch::{SketchConstraint, MAX_SKETCH_CONSTRAINTS};
pub use query::{measure_shape, section_report, topology_report};
pub use io::{export_shape, import_shape, ExportFormat, ExportInfo, ImportFormat, ImportedShape};
pub use model::{
    build, build_from_shape, tessellate_shape, BuildMeta, CadBuild, CadMesh, CadPartRange,
    CadTessellation,
};
pub use occt_topo::shape::TopoShape;
pub use spec::{CadKind, CadSpec};
pub use verify::{verify_shape, CheckItem, VerificationReport};

pub const ALL_CAD_KINDS: [CadKind; 6] = CadKind::ALL;
