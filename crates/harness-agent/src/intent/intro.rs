//! Human-readable intro sentence builder for parsed intent actions.

use super::Action;

pub(super) fn build_intro(actions: &[Action]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for action in actions {
        let sentence = match action {
            Action::Build(spec) => format!(
                "Understood. I will build the {} with the dogs B-Rep kernel, tessellate it, and present the mesh in the rustcoin3d viewport.",
                spec.label()
            ),
            Action::Boolean {
                operation,
                operand,
                translate,
                rotate_deg,
            } => format!(
                "Understood. I will apply a boolean {operation} against {} positioned at [{:.2}, {:.2}, {:.2}] with rotation [{:.1}, {:.1}, {:.1}] deg.",
                operand.label(),
                translate[0],
                translate[1],
                translate[2],
                rotate_deg[0],
                rotate_deg[1],
                rotate_deg[2]
            ),
            Action::Export { format, filename } => format!(
                "Understood. I will export the active model as {format} into the sandbox exports directory as '{filename}.{format}'. This needs your approval."
            ),
            Action::Import { path, .. } => format!(
                "Understood. I will import '{path}' from the sandbox directory into the viewport. This needs your approval."
            ),
            Action::EditFeature { index, .. } => format!(
                "Understood. I will edit feature {index} and replay the feature history."
            ),
            Action::Fillet { radius, edges } => format!(
                "Understood. I will fillet edges {:?} of the active model with radius {:.2} and replay the feature history.",
                edges, radius
            ),
            Action::Transform {
                translate,
                rotate_deg,
            } => format!(
                "Understood. I will translate the active model by [{:.2}, {:.2}, {:.2}] and rotate it by [{:.1}, {:.1}, {:.1}] deg.",
                translate[0],
                translate[1],
                translate[2],
                rotate_deg[0],
                rotate_deg[1],
                rotate_deg[2]
            ),
            Action::SaveProject { filename } => format!(
                "Understood. I will save the current CAD project as '{filename}.opuscad' in the sandbox projects directory. This needs your approval."
            ),
            Action::LoadProject { path } => format!(
                "Understood. I will load project '{path}' from the sandbox projects directory and replay its feature history. This needs your approval."
            ),
            Action::SetDisplayMode(mode) => {
                format!("I will switch the viewport display mode to {mode}.")
            }
            Action::ResetCamera => "I will reset the viewport camera framing.".to_string(),
            Action::LoadExample(scene) => {
                format!("I will load the rustcoin3d example scene '{scene}'.")
            }
            Action::Undo => "I will undo the last CAD document change.".to_string(),
            Action::Redo => "I will redo the last undone CAD document change.".to_string(),
            Action::History => "I will list the active CAD document feature history.".to_string(),
            Action::Explain => "I can model CAD primitives with the dogs OCCT kernel and control the rustcoin3d viewport. Try prompts such as 'Create a box 4 x 3 x 2', 'Cut a cylinder radius 0.8 height 4 offset 2 1.5 0', 'Fillet edge 0 radius 0.2', 'Edit feature 1 height 5', 'Save project as demo', 'Load project demo', 'Export STEP as model', 'Show history', 'Undo', 'Redo', 'Switch to wireframe', 'Reset camera', or 'Show the PBR sphere showcase'.".to_string(),
        };
        parts.push(sentence);
    }
    parts.join(" ")
}
