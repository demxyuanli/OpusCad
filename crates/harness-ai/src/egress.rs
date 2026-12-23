//! Data-egress policy, redaction rules, and request scope manifests.

use serde::{Deserialize, Serialize};

use crate::message::ChatMessage;

pub const EGRESS_FORMAT_VERSION: u32 = 1;

/// User-configurable scope of CAD context allowed to leave the machine.
/// Defaults are conservative: document summary and selection are shared, while
/// screenshots and sandbox file listings stay local until explicitly enabled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EgressPolicy {
    pub include_document_summary: bool,
    pub include_feature_list: bool,
    pub include_parameters: bool,
    pub include_file_list: bool,
    pub include_screenshots: bool,
    pub include_selection: bool,
    pub redact_paths: bool,
    pub redact_emails: bool,
}

impl Default for EgressPolicy {
    fn default() -> Self {
        Self {
            include_document_summary: true,
            include_feature_list: true,
            include_parameters: true,
            include_file_list: false,
            include_screenshots: false,
            include_selection: true,
            redact_paths: true,
            redact_emails: true,
        }
    }
}

impl EgressPolicy {
    pub fn redaction_rules(&self) -> Vec<String> {
        let mut rules = vec!["api_keys".to_string(), "bearer_tokens".to_string()];
        if self.redact_paths {
            rules.push("absolute_paths".to_string());
        }
        if self.redact_emails {
            rules.push("emails".to_string());
        }
        rules
    }

    /// Redact credentials and policy-controlled sensitive tokens from text.
    pub fn redact(&self, text: &str) -> String {
        if text.is_empty() {
            return String::new();
        }
        let mut out = String::with_capacity(text.len());
        let mut pending_space = String::new();
        let mut previous_bearer = false;
        for part in split_whitespace_keep(text) {
            if part.chars().all(char::is_whitespace) {
                pending_space.push_str(part);
                continue;
            }
            out.push_str(&pending_space);
            pending_space.clear();
            let redacted = self.redact_word(part, previous_bearer);
            previous_bearer = part.trim_matches(|c: char| !c.is_ascii_alphanumeric()) == "Bearer";
            out.push_str(&redacted);
        }
        out.push_str(&pending_space);
        out
    }

    fn redact_word(&self, word: &str, previous_bearer: bool) -> String {
        let lower = word.to_ascii_lowercase();
        let trimmed = lower.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-');
        if previous_bearer && trimmed.len() >= 12 {
            return mask_word(word, "<secret>");
        }
        if let Some(masked) = mask_assignment(word, &lower) {
            return masked;
        }
        if looks_like_secret_token(trimmed) {
            return mask_word(word, "<secret>");
        }
        if self.redact_emails && looks_like_email(word) {
            return mask_word(word, "<email>");
        }
        if self.redact_paths && looks_like_absolute_path(word) {
            return mask_word(word, "<path>");
        }
        word.to_string()
    }

    /// Strip screenshot payloads when screenshots are disabled and redact text
    /// content across every outbound message right before a model request.
    pub fn apply_to_messages(&self, messages: &mut Vec<ChatMessage>) {
        if !self.include_screenshots {
            messages.retain(|message| !matches!(message, ChatMessage::UserImage { .. }));
        }
        for message in messages.iter_mut() {
            match message {
                ChatMessage::System { content } => *content = self.redact(content),
                ChatMessage::User { content } => *content = self.redact(content),
                ChatMessage::UserImage { content, .. } => *content = self.redact(content),
                ChatMessage::Assistant { content, .. } => *content = self.redact(content),
                ChatMessage::Tool { content, .. } => *content = self.redact(content),
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EgressSection {
    pub id: String,
    pub label: String,
    pub included: bool,
    pub item_count: usize,
    pub items: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EgressManifest {
    pub format_version: u32,
    pub generated_at: u64,
    pub provider_mode: String,
    pub endpoint: String,
    pub network: bool,
    pub policy: EgressPolicy,
    pub redaction_rules: Vec<String>,
    pub sections: Vec<EgressSection>,
    pub total_items: usize,
}

fn split_whitespace_keep(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut in_space = None::<bool>;
    for (index, ch) in text.char_indices() {
        let is_space = ch.is_whitespace();
        match in_space {
            None => {
                in_space = Some(is_space);
                start = index;
            }
            Some(current) if current != is_space => {
                parts.push(&text[start..index]);
                start = index;
                in_space = Some(is_space);
            }
            _ => {}
        }
    }
    if start < text.len() {
        parts.push(&text[start..]);
    }
    parts
}

fn mask_word(word: &str, replacement: &str) -> String {
    let mut out = String::new();
    let mut replaced = false;
    for ch in word.chars() {
        if !replaced
            && !ch.is_whitespace()
            && (ch.is_ascii_alphanumeric()
                || matches!(
                    ch,
                    '"' | '\'' | '/' | '\\' | ':' | '-' | '_' | '.' | '@'
                ))
        {
            out.push_str(replacement);
            replaced = true;
        } else {
            out.push(ch);
        }
    }
    if replaced {
        out
    } else {
        replacement.to_string()
    }
}

fn mask_assignment(word: &str, lower: &str) -> Option<String> {
    let keys = [
        "api_key",
        "apikey",
        "authorization",
        "password",
        "secret",
        "access_token",
        "refresh_token",
    ];
    if !keys.iter().any(|key| lower.contains(key)) {
        return None;
    }
    let delimiter = word.find('=').or_else(|| word.find(':'))?;
    if word[delimiter + 1..].trim().is_empty() {
        return None;
    }
    let mut out = String::new();
    out.push_str(&word[..=delimiter]);
    out.push_str("<secret>");
    Some(out)
}

fn looks_like_secret_token(token: &str) -> bool {
    let prefixes = [
        "sk-", "sk_", "pk-", "ghp_", "gho_", "xoxb-", "xoxp-", "akia", "aiza", "eyj",
    ];
    prefixes.iter().any(|prefix| token.starts_with(prefix))
}

fn looks_like_email(word: &str) -> bool {
    let trimmed = word.trim_matches(|c: char| "\"'()[]{}<>,;:.".contains(c));
    let Some((local, domain)) = trimmed.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

fn looks_like_absolute_path(word: &str) -> bool {
    let probe = word.trim_start_matches(|c: char| "\"'()[]{},;".contains(c));
    if probe.starts_with("</")
        && probe.ends_with('>')
        && probe[2..probe.len() - 1]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return false;
    }
    let trimmed = word.trim_matches(|c: char| "\"'()[]{}<>,;".contains(c));
    if trimmed.starts_with("//") || trimmed.starts_with("\\\\") {
        return true;
    }
    if trimmed.starts_with('/')
        && trimmed.len() > 1
        && trimmed[1..].chars().any(|c| c.is_ascii_alphabetic())
    {
        return true;
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::ChatMessage;

    #[test]
    fn redaction_masks_secrets_emails_and_absolute_paths() {
        let policy = EgressPolicy::default();
        let text = "key sk-1234567890abcdef api_key=topsecret Authorization: Bearer abcdefghijklmnop user@example.com C:\\Users\\me\\part.step";
        let masked = policy.redact(text);
        assert!(!masked.contains("sk-1234567890abcdef"));
        assert!(!masked.contains("topsecret"));
        assert!(!masked.contains("abcdefghijklmnop"));
        assert!(!masked.contains("user@example.com"));
        assert!(!masked.contains("C:\\Users\\me"));
        assert!(masked.contains("<secret>"));
        assert!(masked.contains("<email>"));
        assert!(masked.contains("<path>"));
    }

    #[test]
    fn disabled_screenshots_never_enter_outbound_messages() {
        let mut messages = vec![
            ChatMessage::system("state"),
            ChatMessage::user("build box"),
            ChatMessage::user_image("capture", "data:image/png;base64,AAAA"),
        ];
        EgressPolicy::default().apply_to_messages(&mut messages);
        assert!(!messages
            .iter()
            .any(|message| matches!(message, ChatMessage::UserImage { .. })));

        let mut allowed = vec![ChatMessage::user_image("capture", "data:image/png;base64,AAAA")];
        let mut policy = EgressPolicy::default();
        policy.include_screenshots = true;
        policy.apply_to_messages(&mut allowed);
        assert_eq!(allowed.len(), 1);
    }
}
