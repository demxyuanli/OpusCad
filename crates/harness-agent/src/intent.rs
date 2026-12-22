//! Deterministic prompt parser for the local CAD agent loop.

use harness_cad::{CadKind, CadSpec, FeatureEdit};

use crate::intent_edit::{
    detect_feature_edit, detect_fillet, detect_project_load, detect_project_save,
};

#[derive(Clone, Debug)]
pub enum Action {
    Build(CadSpec),
    Boolean {
        operation: String,
        operand: CadSpec,
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    },
    Fillet {
        radius: f64,
        edges: Vec<usize>,
    },
    Transform {
        translate: [f64; 3],
        rotate_deg: [f64; 3],
    },
    Export {
        format: String,
        filename: String,
    },
    Import {
        path: String,
        format: Option<String>,
    },
    EditFeature {
        index: usize,
        edit: FeatureEdit,
    },
    SaveProject {
        filename: String,
    },
    LoadProject {
        path: String,
    },
    SetDisplayMode(String),
    ResetCamera,
    LoadExample(String),
    Undo,
    Redo,
    History,
    Explain,
}

#[derive(Clone, Debug)]
pub struct Intent {
    pub actions: Vec<Action>,
    pub intro: String,
}

#[derive(Clone, Debug)]
pub(crate) enum Token {
    Word(String),
    Number(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Width,
    Depth,
    Height,
    Radius,
    TopRadius,
    MajorRadius,
    MinorRadius,
    HoleRadius,
    Deflection,
}

impl Field {
    const COUNT: usize = 9;

    fn index(self) -> usize {
        match self {
            Field::Width => 0,
            Field::Depth => 1,
            Field::Height => 2,
            Field::Radius => 3,
            Field::TopRadius => 4,
            Field::MajorRadius => 5,
            Field::MinorRadius => 6,
            Field::HoleRadius => 7,
            Field::Deflection => 8,
        }
    }
}

pub fn parse(prompt: &str) -> Intent {
    let tokens = lex(prompt);
    let words: Vec<String> = tokens
        .iter()
        .filter_map(|token| match token {
            Token::Word(word) => Some(word.clone()),
            Token::Number(_) => None,
        })
        .collect();
    let mut actions: Vec<Action> = Vec::new();

    let example_scene = detect_example(&words);
    let save_project = detect_project_save(&words);
    let load_project = detect_project_load(prompt, &words);
    let feature_edit = detect_feature_edit(&tokens, &words);
    let fillet = detect_fillet(&tokens, &words);
    let structural = save_project.is_some()
        || load_project.is_some()
        || feature_edit.is_some()
        || fillet.is_some();

    if let Some(filename) = save_project {
        actions.push(Action::SaveProject { filename });
    }
    if let Some(path) = load_project {
        actions.push(Action::LoadProject { path });
    }
    if let Some((index, edit)) = feature_edit {
        actions.push(Action::EditFeature { index, edit });
    }
    if let Some((radius, edges)) = fillet {
        actions.push(Action::Fillet { radius, edges });
    }

    if !structural {
        let mut kind: Option<CadKind> = None;
        if example_scene.is_none() || has_build_verb(&words) {
            kind = detect_kind(&words);
        }

        let boolean_op = detect_boolean_op(&words);
        let import = detect_import(prompt, &words);
        let export = detect_export(&words);

        if let Some((path, format)) = import {
            actions.push(Action::Import { path, format });
        } else if let Some(op) = boolean_op {
            let operand_kind = detect_operand_kind(&words).or(kind);
            if let Some(kind) = operand_kind.filter(|kind| *kind != CadKind::PlateHole) {
                let spec_tokens = strip_transform_tokens(&tokens);
                let spec = parse_spec(&spec_tokens, kind);
                let translate = parse_vec3_after(&tokens, &["offset", "move", "at", "translate"])
                    .unwrap_or([0.0; 3]);
                let rotate_deg =
                    parse_vec3_after(&tokens, &["rotate", "rotation"]).unwrap_or([0.0; 3]);
                actions.push(Action::Boolean {
                    operation: op.to_string(),
                    operand: spec,
                    translate,
                    rotate_deg,
                });
            }
        } else if let Some(kind) = kind {
            let spec = parse_spec(&tokens, kind);
            actions.push(Action::Build(spec));
        } else {
            let translate =
                parse_vec3_after(&tokens, &["translate", "move"]).unwrap_or([0.0; 3]);
            let rotate_deg =
                parse_vec3_after(&tokens, &["rotate", "rotation"]).unwrap_or([0.0; 3]);
            if !is_zero_vec3(&translate) || !is_zero_vec3(&rotate_deg) {
                actions.push(Action::Transform {
                    translate,
                    rotate_deg,
                });
            }
        }

        if let Some((format, filename)) = export {
            actions.push(Action::Export { format, filename });
        }
    }

    if let Some(scene) = example_scene {
        actions.push(Action::LoadExample(scene.to_string()));
    }

    if let Some(mode) = detect_display_mode(&words) {
        actions.push(Action::SetDisplayMode(mode.to_string()));
    }

    if detect_reset_camera(&words) {
        actions.push(Action::ResetCamera);
    }

    let has_word = |word: &str| words.iter().any(|item| item == word);
    if has_word("undo") {
        actions.push(Action::Undo);
    }
    if has_word("redo") {
        actions.push(Action::Redo);
    }
    if has_word("history") {
        actions.push(Action::History);
    }

    if actions.is_empty() {
        actions.push(Action::Explain);
    }

    let intro = build_intro(&actions);
    Intent { actions, intro }
}

fn lex(prompt: &str) -> Vec<Token> {
    let chars: Vec<char> = prompt.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next_is_digit = chars
            .get(i + 1)
            .map(|next| next.is_ascii_digit())
            .unwrap_or(false);
        if c.is_ascii_digit() || ((c == '.' || c == '-') && next_is_digit) {
            let start = i;
            if c == '-' {
                i += 1;
            }
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            if let Ok(value) = text.parse::<f64>() {
                let prev_bad = start > 0 && is_word_alpha(chars[start - 1]);
                let next_bad = i < chars.len()
                    && is_word_alpha(chars[i])
                    && !is_unit_alpha(chars[i]);
                if !prev_bad && !next_bad && value.is_finite() {
                    tokens.push(Token::Number(value));
                }
            }
        } else if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect::<String>().to_ascii_lowercase();
            tokens.push(Token::Word(word));
        } else {
            i += 1;
        }
    }
    tokens
}

fn is_word_alpha(c: char) -> bool {
    c.is_ascii_alphabetic() && c != 'x' && c != 'X'
}

fn is_unit_alpha(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'm' | 'c' | 'i' | 'n' | 'f' | 't')
}

pub(crate) fn word_at(tokens: &[Token], index: usize) -> Option<String> {
    match tokens.get(index) {
        Some(Token::Word(word)) => Some(word.clone()),
        _ => None,
    }
}

fn has_build_verb(words: &[String]) -> bool {
    const VERBS: [&str; 8] = [
        "create", "build", "make", "model", "generate", "construct", "design", "add",
    ];
    words.iter().any(|word| VERBS.contains(&word.as_str()))
}

pub(crate) fn detect_kind(words: &[String]) -> Option<CadKind> {
    let has = |word: &str| words.iter().any(|item| item == word);
    if has("plate") || has("holed") || (has("hole") && !has("cylinder")) {
        return Some(CadKind::PlateHole);
    }
    if has("cylinder") || has("cyl") {
        return Some(CadKind::Cylinder);
    }
    if has("sphere") || has("ball") {
        return Some(CadKind::Sphere);
    }
    if has("cone") || has("frustum") {
        return Some(CadKind::Cone);
    }
    if has("torus") || has("donut") || has("ring") {
        return Some(CadKind::Torus);
    }
    if has("box") || has("cube") || has("block") {
        return Some(CadKind::Box);
    }
    None
}

pub(crate) fn detect_boolean_op(words: &[String]) -> Option<&'static str> {
    let has = |word: &str| words.iter().any(|item| item == word);
    if has("cut") || has("subtract") || has("difference") || has("carve") {
        return Some("cut");
    }
    if has("fuse") || has("union") || has("join") || has("merge") || has("combine") {
        return Some("fuse");
    }
    if has("intersect") || has("intersection") || has("common") {
        return Some("common");
    }
    None
}

fn detect_export(words: &[String]) -> Option<(String, String)> {
    let has = |word: &str| words.iter().any(|item| item == word);
    if !has("export") && !has("save") {
        return None;
    }
    let format = if has("step") || has("stp") {
        "step"
    } else if has("stl") {
        "stl"
    } else if has("obj") {
        "obj"
    } else if has("brep") {
        "brep"
    } else {
        return None;
    };
    let mut filename = "model".to_string();
    if let Some(pos) = words.iter().position(|word| word == "as") {
        if let Some(name) = words.get(pos + 1) {
            let plain = name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let reserved = matches!(
                name.as_str(),
                "step" | "stp" | "stl" | "obj" | "brep" | "file"
            );
            if plain && !reserved {
                filename = name.clone();
            }
        }
    }
    Some((format.to_string(), filename))
}

fn detect_import(prompt: &str, words: &[String]) -> Option<(String, Option<String>)> {
    let has = |word: &str| words.iter().any(|item| item == word);
    let mentions_import = has("import");
    let mentions_file = has("step") || has("stp") || has("brep");
    let mentions_load = has("load") && mentions_file && !has("example") && !has("scene");
    if !mentions_import && !mentions_load {
        return None;
    }
    let lower = prompt.to_ascii_lowercase();
    let keyword = if mentions_import { "import" } else { "load" };
    let index = lower.find(keyword)?;
    let mut rest = prompt[index + keyword.len()..].trim();
    rest = strip_quotes(rest);
    for prefix in ["from", "file", "step", "stp", "brep"] {
        let lower_rest = rest.to_ascii_lowercase();
        if lower_rest.starts_with(prefix) {
            let after = &rest[prefix.len()..];
            if after.starts_with([' ', '\t', ':']) {
                rest = strip_quotes(after.trim_matches([' ', '\t', ':']));
            }
        }
    }
    let rest = strip_quotes(rest);
    if rest.is_empty() {
        return None;
    }
    let format = if lower.contains(".brep") {
        Some("brep".to_string())
    } else if lower.contains(".step") || lower.contains(".stp") {
        Some("step".to_string())
    } else if has("brep") {
        Some("brep".to_string())
    } else if has("step") || has("stp") {
        Some("step".to_string())
    } else {
        None
    };
    Some((rest.to_string(), format))
}

pub(crate) fn detect_operand_kind(words: &[String]) -> Option<CadKind> {
    const KEYWORDS: [&str; 13] = [
        "cut",
        "subtract",
        "difference",
        "carve",
        "fuse",
        "union",
        "join",
        "merge",
        "combine",
        "intersect",
        "intersection",
        "common",
        "with",
    ];
    let index = words
        .iter()
        .position(|word| KEYWORDS.contains(&word.as_str()))?;
    detect_kind(&words[index + 1..])
}

fn strip_transform_tokens(tokens: &[Token]) -> Vec<Token> {
    const KEYWORDS: [&str; 6] = ["offset", "move", "at", "translate", "rotate", "rotation"];
    let mut out = Vec::with_capacity(tokens.len());
    let mut index = 0;
    while index < tokens.len() {
        match &tokens[index] {
            Token::Word(word) if KEYWORDS.contains(&word.as_str()) => {
                let mut cursor = index + 1;
                let mut numbers = 0;
                while numbers < 3 {
                    match tokens.get(cursor) {
                        Some(Token::Number(_)) => {
                            cursor += 1;
                            numbers += 1;
                        }
                        _ => break,
                    }
                }
                if numbers == 3 {
                    index = cursor;
                    continue;
                }
                out.push(tokens[index].clone());
                index += 1;
            }
            token => {
                out.push(token.clone());
                index += 1;
            }
        }
    }
    out
}

pub(crate) fn strip_quotes(text: &str) -> &str {
    text.trim_matches(|c| c == '"' || c == '\'' || c == '`').trim()
}

pub(crate) fn parse_vec3_after(tokens: &[Token], keywords: &[&str]) -> Option<[f64; 3]> {
    for (index, token) in tokens.iter().enumerate() {
        let Token::Word(word) = token else {
            continue;
        };
        if !keywords.contains(&word.as_str()) {
            continue;
        }
        let mut values = [0.0f64; 3];
        let mut count = 0;
        let mut cursor = index + 1;
        while let Some(Token::Word(filler)) = tokens.get(cursor) {
            if matches!(
                filler.as_str(),
                "by" | "the" | "active" | "shape" | "it" | "to"
            ) {
                cursor += 1;
            } else {
                break;
            }
        }
        while count < 3 {
            match tokens.get(cursor) {
                Some(Token::Number(value)) => {
                    values[count] = *value;
                    count += 1;
                    cursor += 1;
                }
                _ => break,
            }
        }
        if count == 3 {
            return Some(values);
        }
    }
    None
}

fn is_zero_vec3(values: &[f64; 3]) -> bool {
    values.iter().all(|value| *value == 0.0)
}

fn detect_example(words: &[String]) -> Option<&'static str> {
    let has = |word: &str| words.iter().any(|item| item == word);
    let mentions_example = has("example")
        || has("pbr")
        || has("showcase")
        || has("hello")
        || has("rotating")
        || (has("show") && has("scene"));
    if !mentions_example {
        return None;
    }
    if has("hello") {
        return Some("hello_scene");
    }
    if has("rotating") || has("rotate") || has("animation") {
        return Some("rotating_cube");
    }
    Some("pbr_showcase")
}

fn detect_display_mode(words: &[String]) -> Option<&'static str> {
    let has = |word: &str| words.iter().any(|item| item == word);
    let has_edges = has("edge") || has("edges") || has("wire");
    if has("wireframe") || (has("wire") && has("frame")) {
        return Some("wireframe");
    }
    if has("hidden") && has("line") {
        return Some("hidden_line");
    }
    if has("flat") && has_edges {
        return Some("flat_with_edge");
    }
    if has("flat") {
        return Some("flat");
    }
    if has("shaded") && has_edges {
        return Some("shaded_with_edges");
    }
    if has("shaded") {
        return Some("shaded");
    }
    None
}

fn detect_reset_camera(words: &[String]) -> bool {
    let has = |word: &str| words.iter().any(|item| item == word);
    (has("reset") && (has("camera") || has("view"))) || has("fit") || has("reframe")
}

fn parse_spec(tokens: &[Token], kind: CadKind) -> CadSpec {
    let mut spec = CadSpec::for_kind(kind);
    let mut explicit = [false; Field::COUNT];
    let mut used = vec![false; tokens.len()];
    assign_keys(tokens, &mut used, &mut spec, &mut explicit);

    let mut free_numbers: Vec<f64> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if !used[index] {
            if let Token::Number(value) = token {
                free_numbers.push(*value);
            }
        }
    }

    let fields: &[Field] = match kind {
        CadKind::Box => &[Field::Width, Field::Depth, Field::Height],
        CadKind::Cylinder => &[Field::Radius, Field::Height],
        CadKind::Sphere => &[Field::Radius],
        CadKind::Cone => &[Field::Radius, Field::TopRadius, Field::Height],
        CadKind::Torus => &[Field::MajorRadius, Field::MinorRadius],
        CadKind::PlateHole => &[Field::Width, Field::Depth, Field::Height, Field::HoleRadius],
    };
    for value in free_numbers {
        if let Some(field) = fields
            .iter()
            .copied()
            .find(|field| !explicit[field.index()])
        {
            set_field(&mut spec, field, value);
            explicit[field.index()] = true;
        }
    }
    spec
}

fn assign_keys(
    tokens: &[Token],
    used: &mut [bool],
    spec: &mut CadSpec,
    explicit: &mut [bool; Field::COUNT],
) {
    let mut i = 0;
    while i < tokens.len() {
        let Some(word) = word_at(tokens, i) else {
            i += 1;
            continue;
        };
        let (field, extra_words) = match key_field(&word) {
            Some((field, needs_radius)) => {
                let next_word = word_at(tokens, i + 1);
                if needs_radius
                    && next_word.as_deref() == Some("radius")
                    && !matches!(tokens.get(i + 2), Some(Token::Number(_)))
                {
                    i += 1;
                    continue;
                }
                let extra = if needs_radius
                    && next_word.as_deref() == Some("radius")
                {
                    1
                } else {
                    0
                };
                (field, extra)
            }
            None => {
                i += 1;
                continue;
            }
        };
        let number_index = i + 1 + extra_words;
        let Some(Token::Number(value)) = tokens.get(number_index) else {
            i += 1;
            continue;
        };
        if used[i] || used[number_index] {
            i += 1;
            continue;
        }
        if extra_words == 1 && used[i + 1] {
            i += 1;
            continue;
        }
        set_field(spec, field, *value);
        explicit[field.index()] = true;
        for slot in used.iter_mut().take(number_index + 1).skip(i) {
            *slot = true;
        }
        i = number_index + 1;
    }
}

/// Returns the field and whether the word may be followed by "radius".
pub(crate) fn key_field(word: &str) -> Option<(Field, bool)> {
    let field = match word {
        "width" | "w" => (Field::Width, false),
        "depth" | "d" => (Field::Depth, false),
        "height" | "h" => (Field::Height, false),
        "radius" | "r" => (Field::Radius, false),
        "top_radius" | "topradius" | "top" => (Field::TopRadius, true),
        "major_radius" | "majorradius" | "major" => (Field::MajorRadius, true),
        "minor_radius" | "minorradius" | "minor" => (Field::MinorRadius, true),
        "hole_radius" | "holeradius" | "hole" => (Field::HoleRadius, true),
        "base_radius" | "baseradius" => (Field::Radius, false),
        "base" => (Field::Radius, true),
        "deflection" | "def" | "tolerance" => (Field::Deflection, false),
        _ => return None,
    };
    Some(field)
}

fn set_field(spec: &mut CadSpec, field: Field, value: f64) {
    match field {
        Field::Width => spec.width = value,
        Field::Depth => spec.depth = value,
        Field::Height => spec.height = value,
        Field::Radius => spec.radius = value,
        Field::TopRadius => spec.top_radius = value,
        Field::MajorRadius => spec.major_radius = value,
        Field::MinorRadius => spec.minor_radius = value,
        Field::HoleRadius => spec.hole_radius = value,
        Field::Deflection => spec.deflection = value,
    }
}

fn build_intro(actions: &[Action]) -> String {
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
                "Understood. I will save the current CAD project as '{filename}.3dxproj' in the sandbox projects directory. This needs your approval."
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
