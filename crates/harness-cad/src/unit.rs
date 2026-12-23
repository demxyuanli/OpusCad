//! Explicit document length units and kernel-tolerance conversion.

use serde::{Deserialize, Serialize};

/// Exact conversion factor between the two supported document length units.
pub const MILLIMETERS_PER_INCH: f64 = 25.4;
/// Linear kernel tolerance/deflection baseline expressed in millimetres.
pub const KERNEL_TOLERANCE_MM: f64 = 1.0e-6;

/// Product v1 supports only millimetres and inches. Serialization is strict
/// (`"mm"` or `"inch"`); unknown or differently cased values are rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Unit {
    #[serde(rename = "mm")]
    Millimeter,
    #[serde(rename = "inch")]
    Inch,
}

impl Default for Unit {
    fn default() -> Self {
        Self::Millimeter
    }
}

impl Unit {
    pub const ALL: [Unit; 2] = [Unit::Millimeter, Unit::Inch];

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "mm" => Ok(Self::Millimeter),
            "inch" => Ok(Self::Inch),
            other => Err(format!(
                "unsupported unit '{other}'; supported units are 'mm' and 'inch'"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Millimeter => "mm",
            Self::Inch => "inch",
        }
    }

    /// Length of one document unit in millimetres.
    pub fn to_mm_factor(self) -> f64 {
        match self {
            Self::Millimeter => 1.0,
            Self::Inch => MILLIMETERS_PER_INCH,
        }
    }

    /// Multiplier converting a numeric length from `from` into `self`.
    pub fn scale_from(self, from: Unit) -> f64 {
        from.to_mm_factor() / self.to_mm_factor()
    }

    pub fn from_mm(self, millimetres: f64) -> f64 {
        millimetres / self.to_mm_factor()
    }

    pub fn to_mm(self, value: f64) -> f64 {
        value * self.to_mm_factor()
    }

    /// Convert a tolerance authored in the millimetre kernel baseline into the
    /// document unit.
    pub fn tolerance_from_mm(self, tolerance_mm: f64) -> f64 {
        self.from_mm(tolerance_mm)
    }

    /// Convert a document-unit tolerance back into millimetres for kernel checks.
    pub fn tolerance_to_mm(self, tolerance: f64) -> f64 {
        self.to_mm(tolerance)
    }

    pub fn kernel_tolerance(self) -> f64 {
        self.tolerance_from_mm(KERNEL_TOLERANCE_MM)
    }
}
