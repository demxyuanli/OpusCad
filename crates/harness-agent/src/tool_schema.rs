//! Runtime validation of tool arguments against the registered JSON Schema.

use serde_json::Value;

const MAX_DEPTH: usize = 12;

/// Validate arguments before they reach the executor. Unknown schema keywords
/// are ignored so plugin manifests remain usable; numeric strings are accepted
/// because the argument readers deliberately support them.
pub fn validate_arguments(tool: &str, schema: &Value, args: &Value) -> Result<(), String> {
    let mut path = String::new();
    validate(schema, args, &mut path, 0)
        .map_err(|err| format!("invalid_arguments for {tool}: {err}"))
}

fn at(path: &str) -> String {
    if path.is_empty() {
        "arguments".to_string()
    } else {
        format!("arguments{path}")
    }
}

fn validate(
    schema: &Value,
    value: &Value,
    path: &mut String,
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!("{}: schema nesting is too deep", at(path)));
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("object") => validate_object(schema, value, path, depth)?,
        Some("array") => validate_array(schema, value, path, depth)?,
        Some("string") => validate_string(schema, value, path)?,
        Some("number") => validate_numeric(schema, value, path, false)?,
        Some("integer") => validate_numeric(schema, value, path, true)?,
        Some("boolean") => {
            if !value.is_boolean() {
                return Err(format!("{}: expected a boolean", at(path)));
            }
        }
        _ => {}
    }
    if let Some(allowed) = schema.get("enum").and_then(Value::as_array) {
        if !allowed.iter().any(|item| item == value) {
            let values = allowed
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!(
                "{}: expected one of [{values}], got {value}",
                at(path)
            ));
        }
    }
    Ok(())
}

fn validate_object(
    schema: &Value,
    value: &Value,
    path: &mut String,
    depth: usize,
) -> Result<(), String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("{}: expected an object", at(path)))?;
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for name in required.iter().filter_map(Value::as_str) {
            if !object.contains_key(name) {
                return Err(format!("{}: missing required field '{name}'", at(path)));
            }
        }
    }
    let properties = schema.get("properties").and_then(Value::as_object);
    if schema.get("additionalProperties").and_then(Value::as_bool) == Some(false) {
        if let Some(properties) = properties {
            for key in object.keys() {
                if !properties.contains_key(key) {
                    return Err(format!("{}: unknown field '{key}'", at(path)));
                }
            }
        }
    }
    if let Some(properties) = properties {
        for (key, child_schema) in properties {
            if let Some(child) = object.get(key) {
                let base = path.len();
                path.push('.');
                path.push_str(key);
                let result = validate(child_schema, child, path, depth + 1);
                path.truncate(base);
                result?;
            }
        }
    }
    Ok(())
}

fn validate_array(
    schema: &Value,
    value: &Value,
    path: &mut String,
    depth: usize,
) -> Result<(), String> {
    let array = value
        .as_array()
        .ok_or_else(|| format!("{}: expected an array", at(path)))?;
    if let Some(min) = schema.get("minItems").and_then(Value::as_u64) {
        if array.len() < min as usize {
            return Err(format!("{}: expected at least {min} items", at(path)));
        }
    }
    if let Some(max) = schema.get("maxItems").and_then(Value::as_u64) {
        if array.len() > max as usize {
            return Err(format!("{}: expected at most {max} items", at(path)));
        }
    }
    if let Some(items) = schema.get("items") {
        for (index, child) in array.iter().enumerate() {
            let base = path.len();
            path.push_str(&format!("[{index}]"));
            let result = validate(items, child, path, depth + 1);
            path.truncate(base);
            result?;
        }
    }
    Ok(())
}

fn validate_string(schema: &Value, value: &Value, path: &mut String) -> Result<(), String> {
    let text = value
        .as_str()
        .ok_or_else(|| format!("{}: expected a string", at(path)))?;
    let length = text.chars().count();
    if let Some(min) = schema.get("minLength").and_then(Value::as_u64) {
        if length < min as usize {
            return Err(format!("{}: expected at least {min} characters", at(path)));
        }
    }
    if let Some(max) = schema.get("maxLength").and_then(Value::as_u64) {
        if length > max as usize {
            return Err(format!("{}: expected at most {max} characters", at(path)));
        }
    }
    Ok(())
}

fn validate_numeric(
    schema: &Value,
    value: &Value,
    path: &mut String,
    integer: bool,
) -> Result<(), String> {
    let kind = if integer { "integer" } else { "number" };
    let number = match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
    .filter(|number| number.is_finite())
    .ok_or_else(|| format!("{}: expected a finite {kind}", at(path)))?;
    if integer && (number - number.round()).abs() > 1e-9 {
        return Err(format!("{}: expected an integer, got {number}", at(path)));
    }
    if let Some(min) = schema.get("minimum").and_then(Value::as_f64) {
        if number < min {
            return Err(format!("{}: must be >= {min}, got {number}", at(path)));
        }
    }
    if let Some(max) = schema.get("maximum").and_then(Value::as_f64) {
        if number > max {
            return Err(format!("{}: must be <= {max}, got {number}", at(path)));
        }
    }
    if let Some(min) = schema.get("exclusiveMinimum").and_then(Value::as_f64) {
        if number <= min {
            return Err(format!("{}: must be > {min}, got {number}", at(path)));
        }
    }
    if let Some(max) = schema.get("exclusiveMaximum").and_then(Value::as_f64) {
        if number >= max {
            return Err(format!("{}: must be < {max}, got {number}", at(path)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "width": { "type": "number", "exclusiveMinimum": 0 },
                "count": { "type": "integer", "minimum": 2, "maximum": 64 },
                "mode": { "type": "string", "enum": ["a", "b"] },
                "points": {
                    "type": "array",
                    "minItems": 2,
                    "maxItems": 3,
                    "items": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 2,
                        "maxItems": 2,
                    },
                },
            },
            "required": ["width"],
            "additionalProperties": false,
        })
    }

    fn error(args: Value) -> String {
        validate_arguments("demo", &schema(), &args).expect_err("arguments must be rejected")
    }

    #[test]
    fn accepts_valid_arguments_and_numeric_strings() {
        validate_arguments("demo", &schema(), &json!({ "width": "4" })).unwrap();
        validate_arguments(
            "demo",
            &schema(),
            &json!({ "width": 4, "count": 3, "mode": "a", "points": [[0, 1], [2, 3]] }),
        )
        .unwrap();
    }

    #[test]
    fn rejects_missing_required_and_unknown_fields() {
        assert!(error(json!({})).contains("missing required field 'width'"));
        assert!(error(json!({ "width": 4, "extra": 1 })).contains("unknown field 'extra'"));
    }

    #[test]
    fn rejects_wrong_types_enum_and_ranges() {
        assert!(error(json!({ "width": "abc" })).contains("arguments.width"));
        assert!(error(json!({ "width": 4, "count": 1 })).contains("must be >= 2"));
        assert!(error(json!({ "width": 4, "count": 2.5 })).contains("expected an integer"));
        assert!(error(json!({ "width": 4, "mode": "c" })).contains("expected one of"));
        assert!(error(json!({ "width": 0 })).contains("must be > 0"));
        assert!(error(json!({ "width": 4, "points": [[0, 1]] })).contains("at least 2 items"));
        assert!(error(json!({ "width": 4, "points": [[0], [1, 2]] }))
            .contains("arguments.points[0]"));
    }

    #[test]
    fn ignores_unknown_schema_keywords_and_lenient_plugin_schemas() {
        let lenient = json!({
            "type": "object",
            "properties": { "message": { "type": "string" } },
            "required": ["message"],
        });
        validate_arguments("plugin", &lenient, &json!({ "message": "hi", "extra": 2 })).unwrap();
        assert!(error(json!({})).starts_with("invalid_arguments for demo"));
    }
}
