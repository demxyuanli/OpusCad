//! Arithmetic expression parser and evaluator for parametric CAD dimensions.

use std::collections::{BTreeMap, BTreeSet};

pub const MAX_EXPRESSION_LEN: usize = 256;

const CONSTANT_PI: &str = "pi";
const FUNCTIONS: [&str; 11] = [
    "sqrt", "abs", "sin", "cos", "tan", "floor", "ceil", "round", "min", "max", "pow",
];

/// Whether an identifier is reserved for a built-in constant or function.
pub fn is_reserved_identifier(name: &str) -> bool {
    name == CONSTANT_PI || FUNCTIONS.contains(&name)
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Comma,
    End,
}

fn describe(token: &Token) -> String {
    match token {
        Token::Number(value) => format!("number {value}"),
        Token::Ident(name) => format!("identifier '{name}'"),
        Token::Plus => "'+'".to_string(),
        Token::Minus => "'-'".to_string(),
        Token::Star => "'*'".to_string(),
        Token::Slash => "'/'".to_string(),
        Token::Caret => "'^'".to_string(),
        Token::LParen => "'('".to_string(),
        Token::RParen => "')'".to_string(),
        Token::Comma => "','".to_string(),
        Token::End => "end of expression".to_string(),
    }
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        let position = index + 1;
        match ch {
            '+' => {
                tokens.push(Token::Plus);
                index += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                index += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                index += 1;
            }
            '/' => {
                tokens.push(Token::Slash);
                index += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                index += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                index += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                index += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                index += 1;
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = index;
                let mut seen_digit = false;
                while index < chars.len() && chars[index].is_ascii_digit() {
                    index += 1;
                    seen_digit = true;
                }
                if index < chars.len() && chars[index] == '.' {
                    index += 1;
                    while index < chars.len() && chars[index].is_ascii_digit() {
                        index += 1;
                        seen_digit = true;
                    }
                }
                if !seen_digit {
                    return Err(format!(
                        "invalid expression: malformed number at position {position}"
                    ));
                }
                if index < chars.len() && (chars[index] == 'e' || chars[index] == 'E') {
                    let mut lookahead = index + 1;
                    if lookahead < chars.len()
                        && (chars[lookahead] == '+' || chars[lookahead] == '-')
                    {
                        lookahead += 1;
                    }
                    let exponent_start = lookahead;
                    while lookahead < chars.len() && chars[lookahead].is_ascii_digit() {
                        lookahead += 1;
                    }
                    if lookahead > exponent_start {
                        index = lookahead;
                    }
                }
                let text: String = chars[start..index].iter().collect();
                let value: f64 = text.parse().map_err(|_| {
                    format!("invalid expression: malformed number '{text}' at position {position}")
                })?;
                if !value.is_finite() {
                    return Err("expression must evaluate to a finite number".to_string());
                }
                tokens.push(Token::Number(value));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = index;
                while index < chars.len()
                    && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
                {
                    index += 1;
                }
                let name: String = chars[start..index].iter().collect();
                tokens.push(Token::Ident(name));
            }
            other => {
                return Err(format!(
                    "invalid expression: unexpected character '{other}' at position {position}"
                ));
            }
        }
    }
    tokens.push(Token::End);
    Ok(tokens)
}

#[derive(Clone, Debug)]
enum Node {
    Number(f64),
    Var(String),
    Neg(Box<Node>),
    Binary(char, Box<Node>, Box<Node>),
    Call(String, Vec<Node>),
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        self.tokens.get(self.index).unwrap_or(&Token::End)
    }

    fn advance(&mut self) {
        if self.index < self.tokens.len() {
            self.index += 1;
        }
    }

    fn parse_add(&mut self) -> Result<Node, String> {
        let mut node = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Token::Plus => '+',
                Token::Minus => '-',
                _ => return Ok(node),
            };
            self.advance();
            let right = self.parse_mul()?;
            node = Node::Binary(op, Box::new(node), Box::new(right));
        }
    }

    fn parse_mul(&mut self) -> Result<Node, String> {
        let mut node = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Token::Star => '*',
                Token::Slash => '/',
                _ => return Ok(node),
            };
            self.advance();
            let right = self.parse_unary()?;
            node = Node::Binary(op, Box::new(node), Box::new(right));
        }
    }

    fn parse_unary(&mut self) -> Result<Node, String> {
        match self.peek() {
            Token::Plus => {
                self.advance();
                self.parse_unary()
            }
            Token::Minus => {
                self.advance();
                Ok(Node::Neg(Box::new(self.parse_unary()?)))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<Node, String> {
        let base = self.parse_primary()?;
        if self.peek() == &Token::Caret {
            self.advance();
            let exponent = self.parse_unary()?;
            return Ok(Node::Binary('^', Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    fn parse_primary(&mut self) -> Result<Node, String> {
        match self.peek().clone() {
            Token::Number(value) => {
                self.advance();
                Ok(Node::Number(value))
            }
            Token::Ident(name) => {
                self.advance();
                if self.peek() == &Token::LParen {
                    self.advance();
                    let mut args = Vec::new();
                    if self.peek() == &Token::RParen {
                        self.advance();
                    } else {
                        loop {
                            args.push(self.parse_add()?);
                            match self.peek() {
                                Token::Comma => self.advance(),
                                Token::RParen => {
                                    self.advance();
                                    break;
                                }
                                _ => {
                                    return Err(format!(
                                        "invalid expression: expected ',' or ')' in call to '{name}'"
                                    ));
                                }
                            }
                        }
                    }
                    validate_call(&name, args.len())?;
                    Ok(Node::Call(name, args))
                } else if name == CONSTANT_PI {
                    Ok(Node::Number(std::f64::consts::PI))
                } else if FUNCTIONS.contains(&name.as_str()) {
                    Err(format!(
                        "invalid expression: function '{name}' requires parentheses"
                    ))
                } else {
                    Ok(Node::Var(name))
                }
            }
            Token::LParen => {
                self.advance();
                let node = self.parse_add()?;
                if self.peek() != &Token::RParen {
                    return Err("invalid expression: missing closing ')'".to_string());
                }
                self.advance();
                Ok(node)
            }
            Token::End => Err("invalid expression: unexpected end of expression".to_string()),
            other => Err(format!("invalid expression: unexpected {}", describe(&other))),
        }
    }
}

fn validate_call(name: &str, count: usize) -> Result<(), String> {
    if !FUNCTIONS.contains(&name) {
        return Err(format!("unknown function '{name}'"));
    }
    let rule = match name {
        "pow" => count == 2,
        "min" | "max" => count >= 1,
        _ => count == 1,
    };
    if !rule {
        let expected = match name {
            "pow" => "2".to_string(),
            "min" | "max" => "at least 1".to_string(),
            _ => "1".to_string(),
        };
        return Err(format!(
            "function '{name}' expects {expected} argument(s), got {count}"
        ));
    }
    Ok(())
}

fn parse_expression(expression: &str) -> Result<Node, String> {
    let tokens = tokenize(expression)?;
    let mut parser = Parser { tokens, index: 0 };
    let node = parser.parse_add()?;
    if parser.peek() != &Token::End {
        return Err(format!(
            "invalid expression: unexpected {}",
            describe(parser.peek())
        ));
    }
    Ok(node)
}

fn eval(node: &Node, lookup: &mut dyn FnMut(&str) -> Result<f64, String>) -> Result<f64, String> {
    let value = match node {
        Node::Number(value) => *value,
        Node::Var(name) => lookup(name)?,
        Node::Neg(inner) => -eval(inner, lookup)?,
        Node::Binary(op, left, right) => {
            let left = eval(left, lookup)?;
            let right = eval(right, lookup)?;
            match op {
                '+' => left + right,
                '-' => left - right,
                '*' => left * right,
                '/' => {
                    if right == 0.0 {
                        return Err("division by zero".to_string());
                    }
                    left / right
                }
                '^' => left.powf(right),
                _ => return Err("invalid expression operator".to_string()),
            }
        }
        Node::Call(name, args) => {
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                values.push(eval(arg, lookup)?);
            }
            match name.as_str() {
                "sqrt" => values[0].sqrt(),
                "abs" => values[0].abs(),
                "sin" => values[0].sin(),
                "cos" => values[0].cos(),
                "tan" => values[0].tan(),
                "floor" => values[0].floor(),
                "ceil" => values[0].ceil(),
                "round" => values[0].round(),
                "min" => values.iter().copied().fold(f64::INFINITY, f64::min),
                "max" => values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                "pow" => values[0].powf(values[1]),
                other => return Err(format!("unknown function '{other}'")),
            }
        }
    };
    if !value.is_finite() {
        return Err("expression must evaluate to a finite number".to_string());
    }
    Ok(value)
}

fn collect_vars(node: &Node, out: &mut BTreeSet<String>) {
    match node {
        Node::Number(_) => {}
        Node::Var(name) => {
            out.insert(name.clone());
        }
        Node::Neg(inner) => collect_vars(inner, out),
        Node::Binary(_, left, right) => {
            collect_vars(left, out);
            collect_vars(right, out);
        }
        Node::Call(_, args) => {
            for arg in args {
                collect_vars(arg, out);
            }
        }
    }
}

fn checked_expression(expression: &str) -> Result<&str, String> {
    let trimmed = expression.trim();
    if trimmed.is_empty() {
        return Err("expression must not be empty".to_string());
    }
    if trimmed.chars().count() > MAX_EXPRESSION_LEN {
        return Err(format!(
            "expression must be at most {MAX_EXPRESSION_LEN} characters"
        ));
    }
    Ok(trimmed)
}

/// Validate syntax and function usage without evaluating variables.
pub fn validate(expression: &str) -> Result<(), String> {
    let trimmed = checked_expression(expression)?;
    parse_expression(trimmed).map(|_| ())
}

/// List variable identifiers referenced by an expression (built-ins excluded).
pub fn identifiers(expression: &str) -> Result<BTreeSet<String>, String> {
    let trimmed = checked_expression(expression)?;
    let node = parse_expression(trimmed)?;
    let mut out = BTreeSet::new();
    collect_vars(&node, &mut out);
    Ok(out)
}

fn format_scaled_number(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    if value != 0.0 && value.abs() < 1.0e-9 {
        return format!("{value:e}");
    }
    let mut text = format!("{value:.12}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" || text.is_empty() {
        "0".to_string()
    } else {
        text
    }
}

/// Rescale every numeric literal in an expression by `factor`, preserving
/// operators, identifiers, and function calls.
pub fn scale_number_literals(expression: &str, factor: f64) -> Result<String, String> {
    if !(factor.is_finite() && factor > 0.0) {
        return Err(format!("unit scale factor must be positive and finite, got {factor}"));
    }
    let tokens = tokenize(expression)?;
    let mut out = String::new();
    for token in tokens {
        match token {
            Token::End => break,
            Token::Number(value) => out.push_str(&format_scaled_number(value * factor)),
            Token::Ident(name) => out.push_str(&name),
            Token::Plus => out.push('+'),
            Token::Minus => out.push('-'),
            Token::Star => out.push('*'),
            Token::Slash => out.push('/'),
            Token::Caret => out.push('^'),
            Token::LParen => out.push('('),
            Token::RParen => out.push(')'),
            Token::Comma => out.push(','),
        }
    }
    Ok(out)
}

/// Evaluate an expression against named parameter values.
pub fn evaluate(expression: &str, variables: &BTreeMap<String, f64>) -> Result<f64, String> {
    let trimmed = checked_expression(expression)?;
    let node = parse_expression(trimmed)?;
    eval(&node, &mut |name| {
        variables
            .get(name)
            .copied()
            .ok_or_else(|| format!("unknown parameter '{name}'"))
    })
}
