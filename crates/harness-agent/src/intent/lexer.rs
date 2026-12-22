//! Tokenizer and numeric vector helpers for deterministic intent parsing.

#[derive(Clone, Debug)]
pub(crate) enum Token {
    Word(String),
    Number(f64),
}

pub(super) fn lex(prompt: &str) -> Vec<Token> {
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

pub(super) fn strip_transform_tokens(tokens: &[Token]) -> Vec<Token> {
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
