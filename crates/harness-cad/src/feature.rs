//! Parametric feature types, parameter edits, and project file schema.

use occt_topo::bop_builder::BoolOp;
use occt_topo::shape::TopoShape;
use occt_topo::shape_ops::transformed_copy;
use serde::{Deserialize, Serialize};

use crate::model::shape_from_spec;
use crate::parameters::{ParameterBinding, ParameterDef, ParameterInfo};
pub use crate::sketch::{LocalFrame, SketchConstraint, SketchEntity};
use crate::spec::{CadKind, CadSpec};
use crate::unit::Unit;

mod edit;
mod ops;
mod units;

pub use ops::{build_mirror_transform, build_transform, is_identity_transform};
pub(crate) use units::rescale_feature;
pub(crate) use ops::{
    normalize_loft_sections, resolved_frame, resolve_sketch_holes, resolve_sketch_path,
    resolve_sketch_profile, revolve_axis_with_frame, sketch_plane_with_frame, validate_chamfer,
    validate_extrude, validate_fillet, validate_multi_transform, validate_revolve, validate_shell,
    validate_wedge,
};

pub const PROJECT_FORMAT: &str = "opuscad-cad-project";
pub const LEGACY_PROJECT_FORMAT: &str = "3dexplorer-cad-project";
pub const PROJECT_EXTENSION: &str = ".opuscad";
pub const LEGACY_PROJECT_EXTENSION: &str = ".3dxproj";
/// Current project format version (v6 adds explicit unit and revision_id).
pub const PROJECT_VERSION: u32 = 6;
pub const MIN_PROJECT_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanOp {
    Cut,
    Fuse,
    Common,
}

impl BooleanOp {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "cut" | "difference" | "subtract" | "subtraction" => Some(Self::Cut),
            "fuse" | "union" | "join" | "merge" | "combine" => Some(Self::Fuse),
            "common" | "intersect" | "intersection" => Some(Self::Common),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Fuse => "fuse",
            Self::Common => "common",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Cut => "-",
            Self::Fuse => "+",
            Self::Common => "&",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Cut => "Boolean Cut",
            Self::Fuse => "Boolean Fuse",
            Self::Common => "Boolean Common",
        }
    }

    pub fn source(self) -> &'static str {
        match self {
            Self::Cut => "dogs: BOPAlgo_BOP BoolOp::Cut",
            Self::Fuse => "dogs: BOPAlgo_BOP BoolOp::Fuse",
            Self::Common => "dogs: BOPAlgo_BOP BoolOp::Common",
        }
    }

    pub(crate) fn to_occt(self) -> BoolOp {
        match self {
            Self::Cut => BoolOp::Cut,
            Self::Fuse => BoolOp::Fuse,
            Self::Common => BoolOp::Common,
        }
    }
}

/// Coordinate plane through the kernel origin shared by mirror and sketch features.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plane {
    Xy,
    Yz,
    Zx,
}

/// Mirror plane through the kernel origin.
pub type MirrorPlane = Plane;

/// Sketch plane through the kernel origin used by extrude and revolve features.
pub type SketchPlane = Plane;

impl Plane {
    pub const ALL: [Plane; 3] = [Plane::Xy, Plane::Yz, Plane::Zx];

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "xy" | "xoy" | "z" => Some(Self::Xy),
            "yz" | "yoz" | "x" => Some(Self::Yz),
            "zx" | "zox" | "y" => Some(Self::Zx),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Xy => "xy",
            Self::Yz => "yz",
            Self::Zx => "zx",
        }
    }

    pub fn normal(self) -> [f64; 3] {
        match self {
            Self::Xy => [0.0, 0.0, 1.0],
            Self::Yz => [1.0, 0.0, 0.0],
            Self::Zx => [0.0, 1.0, 0.0],
        }
    }

    /// Local sketch axes in order: `(u, v)` maps to these global axes.
    pub fn axes(self) -> (RevolveAxis, RevolveAxis) {
        match self {
            Self::Xy => (RevolveAxis::X, RevolveAxis::Y),
            Self::Yz => (RevolveAxis::Y, RevolveAxis::Z),
            Self::Zx => (RevolveAxis::Z, RevolveAxis::X),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Xy => "XY",
            Self::Yz => "YZ",
            Self::Zx => "ZX",
        }
    }
}

/// Global coordinate axis through the kernel origin used as a revolution axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevolveAxis {
    X,
    Y,
    Z,
}

impl RevolveAxis {
    pub const ALL: [RevolveAxis; 3] = [RevolveAxis::X, RevolveAxis::Y, RevolveAxis::Z];

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "x" | "x_axis" | "xaxis" => Some(Self::X),
            "y" | "y_axis" | "yaxis" => Some(Self::Y),
            "z" | "z_axis" | "zaxis" => Some(Self::Z),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
            Self::Z => "z",
        }
    }

    pub fn direction(self) -> [f64; 3] {
        match self {
            Self::X => [1.0, 0.0, 0.0],
            Self::Y => [0.0, 1.0, 0.0],
            Self::Z => [0.0, 0.0, 1.0],
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }
}

/// One sketch section of a loft feature, offset along the sketch plane normal.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoftSection {
    pub offset: f64,
    pub profile: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<[f64; 2]>>,
}

/// Primitive operand placed in kernel coordinates before a boolean or transform.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BooleanOperand {
    pub spec: CadSpec,
    pub translate: [f64; 3],
    pub rotate_deg: [f64; 3],
}

impl BooleanOperand {
    pub fn shape(&self) -> Result<TopoShape, String> {
        self.spec.validate()?;
        let base = shape_from_spec(&self.spec)?;
        let trsf = build_transform(&self.translate, &self.rotate_deg)?;
        if is_identity_transform(&self.translate, &self.rotate_deg) {
            Ok(base)
        } else {
            transformed_copy(&base, &trsf)
        }
    }

    pub fn describe(&self) -> String {
        let mut text = self.spec.label();
        if self.translate.iter().any(|value| *value != 0.0) {
            text.push_str(&format!(
                " at [{:.2}, {:.2}, {:.2}]",
                self.translate[0], self.translate[1], self.translate[2]
            ));
        }
        if self.rotate_deg.iter().any(|value| *value != 0.0) {
            text.push_str(&format!(
                " rot [{:.1}, {:.1}, {:.1}] deg",
                self.rotate_deg[0], self.rotate_deg[1], self.rotate_deg[2]
            ));
        }
        text
    }
}

/// One recorded modeling operation in the document feature history.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Feature {
    Primitive {
        spec: CadSpec,
    },
    Boolean {
        operation: BooleanOp,
        operand: BooleanOperand,
    },
    Transform {
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    },
    Fillet {
        radius: f64,
        #[serde(default)]
        edges: Vec<usize>,
    },
    Chamfer {
        #[serde(default = "default_chamfer_distance")]
        distance: f64,
        #[serde(default)]
        edges: Vec<usize>,
    },
    Shell {
        #[serde(default = "default_shell_thickness")]
        thickness: f64,
        #[serde(default)]
        opening_faces: Vec<usize>,
    },
    Wedge {
        dx: f64,
        dy: f64,
        dz: f64,
        #[serde(default = "default_wedge_ltx")]
        ltx: f64,
    },
    Pattern {
        count: u32,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    },
    Mirror {
        plane: MirrorPlane,
        #[serde(default)]
        keep_original: bool,
    },
    Sweep {
        steps: u32,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    },
    Extrude {
        plane: Plane,
        profile: Vec<[f64; 2]>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        holes: Vec<Vec<[f64; 2]>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        constraints: Vec<SketchConstraint>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        entities: Vec<SketchEntity>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        hole_entities: Vec<Vec<SketchEntity>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<LocalFrame>,
        #[serde(
            default = "default_sketch_operation",
            skip_serializing_if = "sketch_operation_is_fuse"
        )]
        operation: BooleanOp,
        height: f64,
    },
    Revolve {
        plane: Plane,
        profile: Vec<[f64; 2]>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        holes: Vec<Vec<[f64; 2]>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        constraints: Vec<SketchConstraint>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        entities: Vec<SketchEntity>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        hole_entities: Vec<Vec<SketchEntity>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<LocalFrame>,
        #[serde(
            default = "default_sketch_operation",
            skip_serializing_if = "sketch_operation_is_fuse"
        )]
        operation: BooleanOp,
        axis: RevolveAxis,
        angle_deg: f64,
    },
    Loft {
        plane: Plane,
        sections: Vec<LoftSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<LocalFrame>,
        #[serde(
            default = "default_sketch_operation",
            skip_serializing_if = "sketch_operation_is_fuse"
        )]
        operation: BooleanOp,
        #[serde(default)]
        ruled: bool,
    },
    PathSweep {
        plane: Plane,
        profile: Vec<[f64; 2]>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        holes: Vec<Vec<[f64; 2]>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        constraints: Vec<SketchConstraint>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        entities: Vec<SketchEntity>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        hole_entities: Vec<Vec<SketchEntity>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path_entities: Vec<SketchEntity>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<LocalFrame>,
        path: Vec<[f64; 2]>,
        #[serde(
            default = "default_sketch_operation",
            skip_serializing_if = "sketch_operation_is_fuse"
        )]
        operation: BooleanOp,
        #[serde(default)]
        ruled: bool,
    },
    Import {
        label: String,
        source: String,
        kind: String,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
    },
}

fn default_chamfer_distance() -> f64 {
    0.2
}

fn default_shell_thickness() -> f64 {
    0.2
}

fn default_wedge_ltx() -> f64 {
    2.0
}

fn default_sketch_operation() -> BooleanOp {
    BooleanOp::Fuse
}

fn sketch_operation_is_fuse(operation: &BooleanOp) -> bool {
    *operation == BooleanOp::Fuse
}

impl Feature {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Primitive { .. } => "primitive",
            Self::Boolean { .. } => "boolean",
            Self::Transform { .. } => "transform",
            Self::Fillet { .. } => "fillet",
            Self::Chamfer { .. } => "chamfer",
            Self::Shell { .. } => "shell",
            Self::Wedge { .. } => "wedge",
            Self::Pattern { .. } => "pattern",
            Self::Mirror { .. } => "mirror",
            Self::Sweep { .. } => "sweep",
            Self::Extrude { .. } => "extrude",
            Self::Revolve { .. } => "revolve",
            Self::Loft { .. } => "loft",
            Self::PathSweep { .. } => "path_sweep",
            Self::Import { .. } => "import",
        }
    }

    pub fn editable(&self) -> bool {
        !matches!(self, Self::Import { .. })
    }

    pub fn sketch_constraints(&self) -> Option<&[SketchConstraint]> {
        match self {
            Self::Extrude { constraints, .. }
            | Self::Revolve { constraints, .. }
            | Self::PathSweep { constraints, .. } => Some(constraints),
            _ => None,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Primitive { spec } => format!("Create {}", spec.label()),
            Self::Boolean { operation, operand } => {
                format!("{} {}", operation.title(), operand.describe())
            }
            Self::Transform {
                translate,
                rotate_deg,
            } => {
                let mut parts: Vec<String> = Vec::new();
                if translate.iter().any(|value| *value != 0.0) {
                    parts.push(format!(
                        "translate [{:.2}, {:.2}, {:.2}]",
                        translate[0], translate[1], translate[2]
                    ));
                }
                if rotate_deg.iter().any(|value| *value != 0.0) {
                    parts.push(format!(
                        "rotate [{:.1}, {:.1}, {:.1}] deg",
                        rotate_deg[0], rotate_deg[1], rotate_deg[2]
                    ));
                }
                if parts.is_empty() {
                    "Transform".to_string()
                } else {
                    format!("Transform {}", parts.join(", "))
                }
            }
            Self::Fillet { radius, edges } => {
                format!("Fillet r={:.2} edges {:?}", radius, edges)
            }
            Self::Chamfer { distance, edges } => {
                format!("Chamfer d={:.2} edges {:?}", distance, edges)
            }
            Self::Shell {
                thickness,
                opening_faces,
            } => {
                format!("Shell t={:.2} openings {:?}", thickness, opening_faces)
            }
            Self::Wedge { dx, dy, dz, ltx } => {
                format!("Wedge {dx:.2} x {dy:.2} x {dz:.2} ltx={ltx:.2}")
            }
            Self::Pattern {
                count,
                translate,
                rotate_deg,
            } => {
                format!(
                    "Pattern count={count} translate [{:.2}, {:.2}, {:.2}] rotate [{:.1}, {:.1}, {:.1}]",
                    translate[0], translate[1], translate[2],
                    rotate_deg[0], rotate_deg[1], rotate_deg[2]
                )
            }
            Self::Mirror {
                plane,
                keep_original,
            } => {
                if *keep_original {
                    format!("Mirror across {} (keep original)", plane.title())
                } else {
                    format!("Mirror across {}", plane.title())
                }
            }
            Self::Sweep {
                steps,
                translate,
                rotate_deg,
            } => {
                format!(
                    "Sweep steps={steps} translate [{:.2}, {:.2}, {:.2}] rotate [{:.1}, {:.1}, {:.1}]",
                    translate[0], translate[1], translate[2],
                    rotate_deg[0], rotate_deg[1], rotate_deg[2]
                )
            }
            Self::Extrude {
                plane,
                profile,
                holes,
                constraints,
                operation,
                height,
                ..
            } => {
                let mut text = format!(
                    "Extrude {}-pt profile h={height:.2} on {}",
                    profile.len(),
                    plane.title()
                );
                if !holes.is_empty() {
                    text.push_str(&format!(" with {} hole(s)", holes.len()));
                }
                if !constraints.is_empty() {
                    text.push_str(&format!(" with {} constraint(s)", constraints.len()));
                }
                if *operation != BooleanOp::Fuse {
                    text.push_str(&format!(" ({})", operation.as_str()));
                }
                text
            }
            Self::Revolve {
                plane,
                profile,
                holes,
                constraints,
                operation,
                axis,
                angle_deg,
                ..
            } => {
                let mut text = format!(
                    "Revolve {}-pt profile {angle_deg:.1} deg around {} on {}",
                    profile.len(),
                    axis.title(),
                    plane.title()
                );
                if !holes.is_empty() {
                    text.push_str(&format!(" with {} hole(s)", holes.len()));
                }
                if !constraints.is_empty() {
                    text.push_str(&format!(" with {} constraint(s)", constraints.len()));
                }
                if *operation != BooleanOp::Fuse {
                    text.push_str(&format!(" ({})", operation.as_str()));
                }
                text
            }
            Self::Loft {
                plane,
                sections,
                operation,
                ..
            } => {
                let hole_count: usize = sections.iter().map(|section| section.holes.len()).sum();
                let mut text = format!(
                    "Loft {}-section profile on {}",
                    sections.len(),
                    plane.title()
                );
                if hole_count > 0 {
                    text.push_str(&format!(" with {hole_count} hole(s)"));
                }
                if *operation != BooleanOp::Fuse {
                    text.push_str(&format!(" ({})", operation.as_str()));
                }
                text
            }
            Self::PathSweep {
                plane,
                profile,
                holes,
                constraints,
                path,
                operation,
                ..
            } => {
                let mut text = format!(
                    "PathSweep {}-pt profile along {}-pt path on {}",
                    profile.len(),
                    path.len(),
                    plane.title()
                );
                if !holes.is_empty() {
                    text.push_str(&format!(" with {} hole(s)", holes.len()));
                }
                if !constraints.is_empty() {
                    text.push_str(&format!(" with {} constraint(s)", constraints.len()));
                }
                if *operation != BooleanOp::Fuse {
                    text.push_str(&format!(" ({})", operation.as_str()));
                }
                text
            }
            Self::Import { label, .. } => format!("Import {label}"),
        }
    }
}

/// Editable parameter patch applied to one feature before replaying the history.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FeatureEdit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<BooleanOp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operand_kind: Option<CadKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub major_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minor_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translate: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate_deg: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edges: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_faces: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ltx: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_original: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane: Option<Plane>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holes: Option<Vec<Vec<[f64; 2]>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<RevolveAxis>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraints: Option<Vec<SketchConstraint>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sections: Option<Vec<LoftSection>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ruled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entities: Option<Vec<SketchEntity>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_entities: Option<Vec<Vec<SketchEntity>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_entities: Option<Vec<SketchEntity>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<LocalFrame>,
}

impl FeatureEdit {
    pub fn is_empty(&self) -> bool {
        self.provided_fields().is_empty()
    }

    pub fn has_geometry_edits(&self) -> bool {
        self.provided_fields()
            .into_iter()
            .any(|field| field != "name")
    }

    pub fn provided_fields(&self) -> Vec<&'static str> {
        let mut fields = Vec::new();
        let mut push = |name: &'static str, present: bool| {
            if present {
                fields.push(name);
            }
        };
        push("name", self.name.is_some());
        push("operation", self.operation.is_some());
        push("operand_kind", self.operand_kind.is_some());
        push("width", self.width.is_some());
        push("depth", self.depth.is_some());
        push("height", self.height.is_some());
        push("radius", self.radius.is_some());
        push("top_radius", self.top_radius.is_some());
        push("major_radius", self.major_radius.is_some());
        push("minor_radius", self.minor_radius.is_some());
        push("hole_radius", self.hole_radius.is_some());
        push("translate", self.translate.is_some());
        push("rotate_deg", self.rotate_deg.is_some());
        push("edges", self.edges.is_some());
        push("distance", self.distance.is_some());
        push("thickness", self.thickness.is_some());
        push("opening_faces", self.opening_faces.is_some());
        push("count", self.count.is_some());
        push("steps", self.steps.is_some());
        push("ltx", self.ltx.is_some());
        push("keep_original", self.keep_original.is_some());
        push("plane", self.plane.is_some());
        push("profile", self.profile.is_some());
        push("holes", self.holes.is_some());
        push("axis", self.axis.is_some());
        push("angle_deg", self.angle_deg.is_some());
        push("constraints", self.constraints.is_some());
        push("sections", self.sections.is_some());
        push("path", self.path.is_some());
        push("ruled", self.ruled.is_some());
        push("entities", self.entities.is_some());
        push("hole_entities", self.hole_entities.is_some());
        push("path_entities", self.path_entities.is_some());
        push("frame", self.frame.is_some());
        fields
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct HistoryFeature {
    pub index: usize,
    #[serde(default)]
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub editable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Feature>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct DocumentHistory {
    pub can_undo: bool,
    pub can_redo: bool,
    pub features: Vec<HistoryFeature>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<ParameterInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bindings: Vec<ParameterBinding>,
}

/// Stable identifier target used by feature tools.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeatureTarget {
    Index(usize),
    Id(String),
    Name(String),
}

/// Serializable parametric project document.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectFile {
    pub format: String,
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Unit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision_id: Option<u64>,
    pub deflection: f64,
    pub features: Vec<Feature>,
    #[serde(default)]
    pub feature_ids: Vec<String>,
    #[serde(default)]
    pub feature_names: Vec<Option<String>>,
    #[serde(default)]
    pub next_feature_id: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<ParameterDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bindings: Vec<ParameterBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_cache: Option<ImportCacheMetadata>,
}

/// Portable metadata and optional embedded B-Rep payload for the first imported
/// base shape, so a self-contained project can reopen without the source file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportCacheMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(default)]
    pub source_bytes: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default)]
    pub cache_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_brep: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_brep_sha256: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub path: String,
    pub bytes: u64,
    pub feature_count: usize,
}
