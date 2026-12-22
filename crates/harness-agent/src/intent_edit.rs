//! Local intent parsing for feature edits and project save/load commands.

use harness_cad::{BooleanOp, FeatureEdit};

use crate::intent::{
    detect_boolean_op, detect_kind, detect_operand_kind, key_field, parse_vec3_after,
    strip_quotes, word_at, Field, Token,
};

fn is_plain_project_word(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub(crate) fn detect_project_save(words: &[String]) -> Option<String> {
    let has = |word: &str| words.iter().any(|item| item == word);
    if !has("project") || !(has("save") || has("store")) {
        return None;
    }
    if let Some(position) = words.iter().position(|word| word == "as") {
        if let Some(name) = words.get(position + 1) {
            if is_plain_project_word(name) && name != "project" {
                return Some(name.clone());
            }
        }
    }
    if let Some(position) = words.iter().position(|word| word == "project") {
        if let Some(name) = words.get(position + 1) {
            if is_plain_project_word(name) && !matches!(name.as_str(), "as" | "to") {
                return Some(name.clone());
            }
        }
    }
    Some("project".to_string())
}

pub(crate) fn detect_project_load(prompt: &str, words: &[String]) -> Option<String> {
    let has = |word: &str| words.iter().any(|item| item == word);
    if !has("project") || !(has("load") || has("open") || has("read")) {
        return None;
    }
    let lower = prompt.to_ascii_lowercase();
    let index = lower.find("project")?;
    let mut rest = strip_quotes(prompt[index + "project".len()..].trim());
    for prefix in ["from", "file", "as", "to"] {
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
    let token = rest.split_whitespace().next().unwrap_or(rest);
    let token = strip_quotes(token);
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

fn set_edit_field(edit: &mut FeatureEdit, field: Field, value: f64) {
    match field {
        Field::Width => edit.width = Some(value),
        Field::Depth => edit.depth = Some(value),
        Field::Height => edit.height = Some(value),
        Field::Radius => edit.radius = Some(value),
        Field::TopRadius => edit.top_radius = Some(value),
        Field::MajorRadius => edit.major_radius = Some(value),
        Field::MinorRadius => edit.minor_radius = Some(value),
        Field::HoleRadius => edit.hole_radius = Some(value),
        Field::Deflection => {}
    }
}

fn collect_edge_indices(tokens: &[Token]) -> Vec<usize> {
    let mut edges = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        if let Token::Word(word) = &tokens[index] {
            if word == "edge" || word == "edges" {
                let mut cursor = index + 1;
                while let Some(Token::Number(value)) = tokens.get(cursor) {
                    if *value >= 0.0 && value.fract() == 0.0 && *value <= usize::MAX as f64 {
                        edges.push(*value as usize);
                        cursor += 1;
                    } else {
                        break;
                    }
                }
                index = cursor;
                continue;
            }
        }
        index += 1;
    }
    edges
}

pub(crate) fn detect_fillet(tokens: &[Token], words: &[String]) -> Option<(f64, Vec<usize>)> {
    if !words.iter().any(|word| word == "fillet") {
        return None;
    }
    let radius_position = tokens.iter().position(|token| {
        matches!(token, Token::Word(word) if word == "radius" || word == "r")
    })?;
    let radius = match tokens.get(radius_position + 1) {
        Some(Token::Number(value)) if value.is_finite() => *value,
        _ => return None,
    };
    let mut edges = collect_edge_indices(tokens);
    if edges.is_empty() {
        edges.push(0);
    }
    Some((radius, edges))
}

pub(crate) fn detect_feature_edit(
    tokens: &[Token],
    words: &[String],
) -> Option<(usize, FeatureEdit)> {
    let has_verb = words.iter().any(|word| {
        matches!(
            word.as_str(),
            "edit" | "modify" | "change" | "update" | "set"
        )
    });
    if !has_verb || !words.iter().any(|word| word == "feature") {
        return None;
    }
    let feature_pos = tokens.iter().position(
        |token| matches!(token, Token::Word(word) if word == "feature"),
    )?;
    let index_pos = feature_pos + 1;
    let index_value = match tokens.get(index_pos)? {
        Token::Number(value) => *value,
        _ => return None,
    };
    if !index_value.is_finite() || index_value < 1.0 || index_value.fract() != 0.0 {
        return None;
    }
    let index = index_value as usize;
    let tail_tokens = &tokens[index_pos + 1..];
    let tail_words: Vec<String> = tail_tokens
        .iter()
        .filter_map(|token| match token {
            Token::Word(word) => Some(word.clone()),
            Token::Number(_) => None,
        })
        .collect();

    let mut edit = FeatureEdit {
        operation: detect_boolean_op(&tail_words).and_then(BooleanOp::parse),
        operand_kind: detect_operand_kind(&tail_words).or_else(|| detect_kind(&tail_words)),
        ..Default::default()
    };

    let mut i = 0;
    while i < tail_tokens.len() {
        let Some(word) = word_at(tail_tokens, i) else {
            i += 1;
            continue;
        };
        let Some((field, needs_radius)) = key_field(&word) else {
            i += 1;
            continue;
        };
        let mut extra = 0usize;
        if needs_radius {
            match word_at(tail_tokens, i + 1) {
                Some(next) if next == "radius" => {
                    if matches!(tail_tokens.get(i + 2), Some(Token::Number(_))) {
                        extra = 1;
                    } else {
                        i += 1;
                        continue;
                    }
                }
                _ => {}
            }
        }
        let number_index = i + 1 + extra;
        let Some(Token::Number(value)) = tail_tokens.get(number_index) else {
            i += 1;
            continue;
        };
        set_edit_field(&mut edit, field, *value);
        i = number_index + 1;
    }

    edit.translate = parse_vec3_after(tail_tokens, &["offset", "move", "at", "translate"]);
    edit.rotate_deg = parse_vec3_after(tail_tokens, &["rotate", "rotation"]);
    let edges = collect_edge_indices(tail_tokens);
    if !edges.is_empty() {
        edit.edges = Some(edges);
    }
    Some((index, edit))
}
