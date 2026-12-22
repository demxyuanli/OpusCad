use serde::{Deserialize, Serialize};

/// Parametric CAD model kinds built on the `dogs` B-Rep kernel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CadKind {
    Box,
    Cylinder,
    Sphere,
    Cone,
    Torus,
    PlateHole,
}

impl CadKind {
    pub const ALL: [CadKind; 6] = [
        CadKind::Box,
        CadKind::Cylinder,
        CadKind::Sphere,
        CadKind::Cone,
        CadKind::Torus,
        CadKind::PlateHole,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            CadKind::Box => "box",
            CadKind::Cylinder => "cylinder",
            CadKind::Sphere => "sphere",
            CadKind::Cone => "cone",
            CadKind::Torus => "torus",
            CadKind::PlateHole => "plate_hole",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|kind| kind.as_str() == value)
    }

    pub fn title(self) -> &'static str {
        match self {
            CadKind::Box => "CAD Box",
            CadKind::Cylinder => "CAD Cylinder",
            CadKind::Sphere => "CAD Sphere",
            CadKind::Cone => "CAD Cone",
            CadKind::Torus => "CAD Torus",
            CadKind::PlateHole => "CAD Plate with Hole",
        }
    }

    pub fn source(self) -> &'static str {
        match self {
            CadKind::Box => "dogs: BRepPrimBox::make_box",
            CadKind::Cylinder => "dogs: BRepPrimCylinder::make_cylinder",
            CadKind::Sphere => "dogs: BRepPrimSphere::make_sphere",
            CadKind::Cone => "dogs: BRepPrimCone::make_cone_radii",
            CadKind::Torus => "dogs: BRepPrimTorus::make_torus",
            CadKind::PlateHole => "dogs: BRepPrimBox - BRepPrimCylinder (BoolOp::Cut)",
        }
    }
}

/// Flat parameter set shared by every CAD kind.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CadSpec {
    pub kind: CadKind,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub radius: f64,
    pub top_radius: f64,
    pub major_radius: f64,
    pub minor_radius: f64,
    pub hole_radius: f64,
    pub deflection: f64,
}

impl CadSpec {
    pub fn for_kind(kind: CadKind) -> Self {
        let base = Self {
            kind,
            width: 4.0,
            depth: 3.0,
            height: 2.0,
            radius: 1.5,
            top_radius: 0.6,
            major_radius: 1.6,
            minor_radius: 0.6,
            hole_radius: 0.8,
            deflection: 0.05,
        };
        match kind {
            CadKind::Box => base,
            CadKind::Cylinder => Self {
                height: 3.0,
                ..base
            },
            CadKind::Sphere => base,
            CadKind::Cone => Self {
                radius: 1.6,
                top_radius: 0.6,
                height: 3.0,
                ..base
            },
            CadKind::Torus => base,
            CadKind::PlateHole => Self {
                width: 4.0,
                depth: 3.0,
                height: 1.0,
                hole_radius: 0.8,
                ..base
            },
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let positive = |name: &str, value: f64| -> Result<(), String> {
            if value.is_finite() && value > 0.0 {
                Ok(())
            } else {
                Err(format!("parameter {name} must be positive, got {value}"))
            }
        };
        if !(self.deflection.is_finite() && self.deflection > 0.0 && self.deflection <= 1.0) {
            return Err(format!(
                "parameter deflection must be in (0, 1], got {}",
                self.deflection
            ));
        }
        match self.kind {
            CadKind::Box => {
                positive("width", self.width)?;
                positive("depth", self.depth)?;
                positive("height", self.height)?;
            }
            CadKind::Cylinder => {
                positive("radius", self.radius)?;
                positive("height", self.height)?;
            }
            CadKind::Sphere => {
                positive("radius", self.radius)?;
            }
            CadKind::Cone => {
                positive("radius", self.radius)?;
                positive("height", self.height)?;
                if !(self.top_radius.is_finite() && self.top_radius >= 0.0) {
                    return Err(format!(
                        "parameter top_radius must be non-negative, got {}",
                        self.top_radius
                    ));
                }
                if self.top_radius >= self.radius {
                    return Err("parameter top_radius must be smaller than radius".to_string());
                }
            }
            CadKind::Torus => {
                positive("major_radius", self.major_radius)?;
                positive("minor_radius", self.minor_radius)?;
                if self.minor_radius >= self.major_radius {
                    return Err(
                        "parameter minor_radius must be smaller than major_radius".to_string(),
                    );
                }
            }
            CadKind::PlateHole => {
                positive("width", self.width)?;
                positive("depth", self.depth)?;
                positive("height", self.height)?;
                positive("hole_radius", self.hole_radius)?;
                let limit = self.width.min(self.depth) * 0.5;
                if self.hole_radius >= limit {
                    return Err(format!(
                        "parameter hole_radius must be smaller than {limit:.3}"
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn label(&self) -> String {
        match self.kind {
            CadKind::Box => format!(
                "Box {:.2} x {:.2} x {:.2}",
                self.width, self.depth, self.height
            ),
            CadKind::Cylinder => {
                format!("Cylinder r={:.2} h={:.2}", self.radius, self.height)
            }
            CadKind::Sphere => format!("Sphere r={:.2}", self.radius),
            CadKind::Cone => format!(
                "Cone r1={:.2} r2={:.2} h={:.2}",
                self.radius, self.top_radius, self.height
            ),
            CadKind::Torus => format!(
                "Torus R={:.2} r={:.2}",
                self.major_radius, self.minor_radius
            ),
            CadKind::PlateHole => format!(
                "Plate {:.2} x {:.2} x {:.2}, hole r={:.2}",
                self.width, self.depth, self.height, self.hole_radius
            ),
        }
    }
}
