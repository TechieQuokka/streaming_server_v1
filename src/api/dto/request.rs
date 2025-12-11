//! Request DTOs for API endpoints.

use serde::Deserialize;

use crate::api::validation::{
    normalize_tag, normalize_tags, validate_description, validate_pagination, validate_search_limit,
    validate_title, DEFAULT_PAGE_LIMIT, MIN_PAGE,
};
use crate::models::{SortField, SortOrder, VideoStatus};

/// Request DTO for video upload.
#[derive(Debug, Deserialize)]
pub struct UploadVideoRequest {
    pub title: String,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
}

impl UploadVideoRequest {
    /// Validate and normalize the request.
    pub fn validate(self) -> Result<ValidatedUploadRequest, &'static str> {
        let title = validate_title(&self.title)?;
        let description = validate_description(self.description.as_deref())?;
        let tags = self.tags.map(normalize_tags).unwrap_or_default();

        Ok(ValidatedUploadRequest {
            title,
            description,
            tags,
        })
    }
}

/// Validated upload request with normalized data.
#[derive(Debug)]
pub struct ValidatedUploadRequest {
    pub title: String,
    pub description: Option<String>,
    pub tags: Vec<String>,
}

/// Request DTO for updating video metadata.
#[derive(Debug, Deserialize)]
pub struct UpdateVideoRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
}

impl UpdateVideoRequest {
    /// Validate and normalize the request.
    pub fn validate(self) -> Result<ValidatedUpdateRequest, &'static str> {
        let title = match self.title {
            Some(t) => Some(validate_title(&t)?),
            None => None,
        };

        let description = match self.description {
            Some(d) => Some(validate_description(Some(&d))?),
            None => None,
        };

        let tags = self.tags.map(normalize_tags);

        Ok(ValidatedUpdateRequest {
            title,
            description,
            tags,
        })
    }
}

/// Validated update request with normalized data.
#[derive(Debug)]
pub struct ValidatedUpdateRequest {
    pub title: Option<String>,
    pub description: Option<Option<String>>,
    pub tags: Option<Vec<String>>,
}

/// Query parameters for listing videos.
#[derive(Debug, Deserialize)]
pub struct ListVideosQuery {
    #[serde(default = "default_page")]
    pub page: u32,

    #[serde(default = "default_limit")]
    pub limit: u32,

    #[serde(default)]
    pub sort: SortField,

    #[serde(default)]
    pub order: SortOrder,

    /// Filter by tag.
    pub tag: Option<String>,

    /// Filter by video status.
    pub status: Option<VideoStatus>,
}

impl ListVideosQuery {
    /// Get validated pagination parameters.
    pub fn validated_pagination(&self) -> (u32, u32) {
        validate_pagination(self.page, self.limit)
    }

    /// Get normalized tag filter.
    pub fn normalized_tag(&self) -> Option<String> {
        self.tag.as_ref().and_then(|t| normalize_tag(t))
    }
}

/// Query parameters for search.
#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,

    #[serde(default = "default_search_limit")]
    pub limit: u32,
}

impl SearchQuery {
    /// Get validated search limit.
    pub fn validated_limit(&self) -> u32 {
        validate_search_limit(self.limit)
    }
}

/// Request DTO for creating/renaming a tag.
#[derive(Debug, Deserialize)]
pub struct CreateTagRequest {
    pub name: String,
}

impl CreateTagRequest {
    /// Validate and normalize the tag name.
    pub fn validate(self) -> Result<String, &'static str> {
        normalize_tag(&self.name).ok_or("Invalid tag name")
    }
}

/// Request DTO for renaming a tag.
#[derive(Debug, Deserialize)]
pub struct RenameTagRequest {
    pub old_name: String,
    pub new_name: String,
}

impl RenameTagRequest {
    /// Validate and normalize both tag names.
    pub fn validate(self) -> Result<(String, String), &'static str> {
        let old = normalize_tag(&self.old_name).ok_or("Invalid old tag name")?;
        let new = normalize_tag(&self.new_name).ok_or("Invalid new tag name")?;
        Ok((old, new))
    }
}

/// Request DTO for bulk tag operations.
#[derive(Debug, Deserialize)]
pub struct BulkTagRequest {
    /// Video IDs to apply the operation to.
    pub video_ids: Vec<String>,
    /// Tags to add or remove.
    pub tags: Vec<String>,
}

impl BulkTagRequest {
    /// Validate the request.
    pub fn validate(self) -> Result<ValidatedBulkTagRequest, &'static str> {
        if self.video_ids.is_empty() {
            return Err("At least one video ID is required");
        }

        let tags = normalize_tags(self.tags);
        if tags.is_empty() {
            return Err("At least one valid tag is required");
        }

        Ok(ValidatedBulkTagRequest {
            video_ids: self.video_ids,
            tags,
        })
    }
}

/// Validated bulk tag request.
#[derive(Debug)]
pub struct ValidatedBulkTagRequest {
    pub video_ids: Vec<String>,
    pub tags: Vec<String>,
}

/// Query parameters for tag listing.
#[derive(Debug, Deserialize)]
pub struct ListTagsQuery {
    /// Filter tags by prefix for autocomplete.
    pub prefix: Option<String>,

    /// Minimum usage count to include.
    #[serde(default)]
    pub min_count: u64,

    /// Maximum number of tags to return.
    #[serde(default = "default_tag_limit")]
    pub limit: u32,
}

fn default_page() -> u32 {
    MIN_PAGE
}

fn default_limit() -> u32 {
    DEFAULT_PAGE_LIMIT
}

fn default_search_limit() -> u32 {
    DEFAULT_PAGE_LIMIT
}

fn default_tag_limit() -> u32 {
    100
}

impl Default for ListVideosQuery {
    fn default() -> Self {
        Self {
            page: MIN_PAGE,
            limit: DEFAULT_PAGE_LIMIT,
            sort: SortField::default(),
            order: SortOrder::default(),
            tag: None,
            status: None,
        }
    }
}
