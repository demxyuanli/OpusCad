//! Spec field parsing helpers for local intent parsing.

use harness_cad::{CadKind, CadSpec};

use super::{word_at, Token};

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

pub(crate) fn parse_spec(tokens: &[Token], kind: CadKind) -> CadSpec {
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
