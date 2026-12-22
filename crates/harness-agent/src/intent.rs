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

mod intro;
mod lexer;
mod spec;

pub(crate) use lexer::{parse_vec3_after, strip_quotes, word_at, Token};
use intro::build_intro;
use lexer::{lex, strip_transform_tokens};
pub(crate) use spec::{key_field, Field};
use spec::parse_spec;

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
