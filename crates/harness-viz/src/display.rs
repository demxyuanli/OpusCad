use rc3d_core::DisplayMode;

pub const DISPLAY_MODES: [DisplayMode; 6] = [
    DisplayMode::ShadedWithEdges,
    DisplayMode::Shaded,
    DisplayMode::Wireframe,
    DisplayMode::HiddenLine,
    DisplayMode::Flat,
    DisplayMode::FlatWithEdge,
];

pub fn display_mode_name(mode: DisplayMode) -> &'static str {
    match mode {
        DisplayMode::ShadedWithEdges => "shaded_with_edges",
        DisplayMode::Shaded => "shaded",
        DisplayMode::Wireframe => "wireframe",
        DisplayMode::HiddenLine => "hidden_line",
        DisplayMode::Flat => "flat",
        DisplayMode::FlatWithEdge => "flat_with_edge",
    }
}

pub fn parse_display_mode(value: &str) -> Option<DisplayMode> {
    DISPLAY_MODES
        .iter()
        .copied()
        .find(|mode| display_mode_name(*mode) == value)
}
