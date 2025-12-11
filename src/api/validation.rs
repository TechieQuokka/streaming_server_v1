//! Input validation and sanitization for API requests.
//!
//! This module provides validation and sanitization utilities for:
//! - Search query sanitization (FTS5 safe)
//! - Pagination limits enforcement
//! - Tag validation and normalization
//! - General input validation

/// Maximum allowed page size for pagination.
pub const MAX_PAGE_LIMIT: u32 = 100;

/// Default page size if not specified.
pub const DEFAULT_PAGE_LIMIT: u32 = 20;

/// Minimum page number.
pub const MIN_PAGE: u32 = 1;

/// Maximum search query length.
pub const MAX_SEARCH_QUERY_LENGTH: usize = 200;

/// Maximum search results limit.
pub const MAX_SEARCH_LIMIT: u32 = 50;

/// Maximum tag length.
pub const MAX_TAG_LENGTH: usize = 50;

/// Maximum number of tags per video.
pub const MAX_TAGS_PER_VIDEO: usize = 20;

/// Maximum title length.
pub const MAX_TITLE_LENGTH: usize = 200;

/// Maximum description length.
pub const MAX_DESCRIPTION_LENGTH: usize = 5000;

/// Sanitize a search query for FTS5.
///
/// FTS5 special characters that need escaping:
/// - Quotes: " (used for phrase queries)
/// - Asterisk: * (used for prefix queries)
/// - Caret: ^ (used for initial token match)
/// - Minus: - (used for NOT queries at start)
/// - OR, AND, NOT keywords
///
/// This function:
/// 1. Trims whitespace
/// 2. Escapes special FTS5 characters
/// 3. Limits query length
/// 4. Adds prefix matching for partial word search
pub fn sanitize_fts5_query(query: &str) -> String {
    let trimmed = query.trim();

    if trimmed.is_empty() {
        return String::new();
    }

    // Truncate to max length
    let truncated: String = trimmed.chars().take(MAX_SEARCH_QUERY_LENGTH).collect();

    // Split into tokens and process each
    let tokens: Vec<String> = truncated
        .split_whitespace()
        .filter(|s| !s.is_empty())
        .map(|token| {
            // Escape double quotes by doubling them
            let escaped = token.replace('"', "\"\"");

            // Check if it's an FTS5 operator keyword
            let upper = escaped.to_uppercase();
            if upper == "AND" || upper == "OR" || upper == "NOT" || upper == "NEAR" {
                // Quote the keyword to treat as literal
                format!("\"{}\"", escaped)
            } else if escaped.starts_with('-') || escaped.starts_with('^') {
                // Quote tokens starting with special prefix characters
                format!("\"{}\"", escaped)
            } else {
                // Add prefix matching for non-operator tokens
                format!("\"{}\"*", escaped)
            }
        })
        .collect();

    tokens.join(" ")
}

/// Sanitize a search query for basic text matching (non-FTS5).
///
/// This is used for simpler LIKE-based searches where FTS5 syntax isn't needed.
pub fn sanitize_like_query(query: &str) -> String {
    let trimmed = query.trim();

    if trimmed.is_empty() {
        return String::new();
    }

    // Truncate to max length and escape SQL LIKE special characters
    trimmed
        .chars()
        .take(MAX_SEARCH_QUERY_LENGTH)
        .map(|c| match c {
            '%' => "\\%".to_string(),
            '_' => "\\_".to_string(),
            '\\' => "\\\\".to_string(),
            _ => c.to_string(),
        })
        .collect()
}

/// Validate and normalize pagination parameters.
///
/// Returns (page, limit) with enforced constraints.
pub fn validate_pagination(page: u32, limit: u32) -> (u32, u32) {
    let validated_page = if page < MIN_PAGE { MIN_PAGE } else { page };
    let validated_limit = limit.min(MAX_PAGE_LIMIT).max(1);
    (validated_page, validated_limit)
}

/// Validate and normalize search limit.
pub fn validate_search_limit(limit: u32) -> u32 {
    limit.min(MAX_SEARCH_LIMIT).max(1)
}

/// Validate and normalize a tag.
///
/// - Trims whitespace
/// - Converts to lowercase
/// - Removes special characters
/// - Truncates to max length
pub fn normalize_tag(tag: &str) -> Option<String> {
    let trimmed = tag.trim();

    if trimmed.is_empty() {
        return None;
    }

    // Keep only alphanumeric, hyphens, and underscores
    let normalized: String = trimmed
        .chars()
        .take(MAX_TAG_LENGTH)
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .collect::<String>()
        .to_lowercase()
        .trim()
        .to_string();

    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

/// Validate and normalize a list of tags.
///
/// - Normalizes each tag
/// - Removes duplicates
/// - Limits total number of tags
pub fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();

    tags.into_iter()
        .filter_map(|t| normalize_tag(&t))
        .filter(|t| seen.insert(t.clone()))
        .take(MAX_TAGS_PER_VIDEO)
        .collect()
}

/// Validate a video title.
pub fn validate_title(title: &str) -> Result<String, &'static str> {
    let trimmed = title.trim();

    if trimmed.is_empty() {
        return Err("Title cannot be empty");
    }

    if trimmed.len() > MAX_TITLE_LENGTH {
        return Err("Title exceeds maximum length");
    }

    Ok(trimmed.to_string())
}

/// Validate a video description.
pub fn validate_description(description: Option<&str>) -> Result<Option<String>, &'static str> {
    match description {
        None => Ok(None),
        Some(desc) => {
            let trimmed = desc.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else if trimmed.len() > MAX_DESCRIPTION_LENGTH {
                Err("Description exceeds maximum length")
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
    }
}

/// Validate a video ID format (ULID).
pub fn validate_video_id(id: &str) -> bool {
    // ULID is 26 characters, alphanumeric (Crockford Base32)
    id.len() == 26 && id.chars().all(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_fts5_query_basic() {
        assert_eq!(sanitize_fts5_query("hello"), "\"hello\"*");
        assert_eq!(sanitize_fts5_query("hello world"), "\"hello\"* \"world\"*");
    }

    #[test]
    fn test_sanitize_fts5_query_empty() {
        assert_eq!(sanitize_fts5_query(""), "");
        assert_eq!(sanitize_fts5_query("   "), "");
    }

    #[test]
    fn test_sanitize_fts5_query_operators() {
        assert_eq!(sanitize_fts5_query("AND"), "\"AND\"");
        assert_eq!(sanitize_fts5_query("hello OR world"), "\"hello\"* \"OR\" \"world\"*");
    }

    #[test]
    fn test_sanitize_fts5_query_special_chars() {
        assert_eq!(sanitize_fts5_query("-test"), "\"-test\"");
        assert_eq!(sanitize_fts5_query("^test"), "\"^test\"");
    }

    #[test]
    fn test_sanitize_fts5_query_quotes() {
        assert_eq!(sanitize_fts5_query("hello\"world"), "\"hello\"\"world\"*");
    }

    #[test]
    fn test_validate_pagination() {
        assert_eq!(validate_pagination(0, 10), (1, 10));
        assert_eq!(validate_pagination(1, 0), (1, 1));
        assert_eq!(validate_pagination(1, 200), (1, 100));
        assert_eq!(validate_pagination(5, 50), (5, 50));
    }

    #[test]
    fn test_normalize_tag() {
        assert_eq!(normalize_tag("Hello World"), Some("hello world".to_string()));
        assert_eq!(normalize_tag("  ACTION  "), Some("action".to_string()));
        assert_eq!(normalize_tag("test-tag_123"), Some("test-tag_123".to_string()));
        assert_eq!(normalize_tag(""), None);
        assert_eq!(normalize_tag("   "), None);
        assert_eq!(normalize_tag("!!!"), None);
    }

    #[test]
    fn test_normalize_tags() {
        let tags = vec![
            "Action".to_string(),
            "  action  ".to_string(), // duplicate after normalization
            "Comedy".to_string(),
        ];
        let result = normalize_tags(tags);
        assert_eq!(result, vec!["action", "comedy"]);
    }

    #[test]
    fn test_validate_title() {
        assert!(validate_title("Test Video").is_ok());
        assert!(validate_title("").is_err());
        assert!(validate_title("   ").is_err());

        let long_title = "a".repeat(201);
        assert!(validate_title(&long_title).is_err());
    }

    #[test]
    fn test_validate_video_id() {
        assert!(validate_video_id("01HXYZ12345678901234567890"));
        assert!(!validate_video_id("too-short"));
        assert!(!validate_video_id("01HXYZ1234567890123456789!")); // invalid char
    }
}
