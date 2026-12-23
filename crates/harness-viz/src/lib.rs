pub mod cad;
mod cad_refine;
pub mod display;
mod platform;
pub mod scenes;
pub mod viewport;

pub use cad::CadStatus;
pub use cad_refine::{RefinementMetricsSnapshot, MAX_PENDING_REFINEMENTS};
pub use display::{display_mode_name, parse_display_mode, DISPLAY_MODES};
pub use scenes::SceneId;
pub use viewport::{
    encode_png_rgba, CaptureFrame, PublishedRevision, ViewportHost, ViewportRect, ViewportStatus,
    RENDERER_NAME,
};

pub const ALL_SCENES: [SceneId; 3] = SceneId::ALL;
