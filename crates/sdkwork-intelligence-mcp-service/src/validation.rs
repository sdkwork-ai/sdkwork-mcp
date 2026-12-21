use std::collections::{BTreeMap, HashMap, HashSet};

use sdkwork_drive_contract::DriveUri;
use sdkwork_mcp_contract::{
    McpAuthKind, McpConnectorRecord, McpInvocationKind, McpInvocationRecord, McpLifecycleStatus,
    McpPromptRecord, McpResourceRecord, McpServerCategoryRecord, McpServerRecord, McpToolRecord,
    McpTransportKind,
};
use sdkwork_utils_rust::{is_blank, trim};

use crate::{McpResult, McpServiceError};

const SERVER_KEY_PATTERN: &str = r"^mcp\.[a-z0-9_-]+(\.[a-z0-9_-]+)*$";
const ENTITY_KEY_PATTERN: &str = r"^[a-z0-9][a-z0-9_-]{1,127}$";
/// Tool/resource/prompt keys are dotted capability keys (`north.search`).
const CAPABILITY_KEY_PATTERN: &str =
    r"^[a-z0-9][a-z0-9_-]{0,63}(\.[a-z0-9][a-z0-9_-]{0,63})*$";
const ROLE_CODE_PATTERN: &str = r"^[a-z][a-z0-9_.-]{0,127}$";
const MAX_CAPABILITY_KEY_LENGTH: usize = 128;

/// Deepest supported taxonomy level (a root category is level 1).
pub const MAX_CATEGORY_DEPTH: usize = 5;
const MAX_CATEGORY_TAGS: usize = 20;
const MAX_CATEGORY_TAG_LENGTH: usize = 64;
const MAX_CATEGORY_ATTRIBUTES: usize = 50;
const MAX_ATTRIBUTE_KEY_LENGTH: usize = 64;
const MAX_ATTRIBUTE_VALUE_LENGTH: usize = 512;
/// Longest catalog media reference a server may persist.
pub const MAX_MEDIA_REF_LENGTH: usize = 512;
/// Largest screenshot gallery of one MCP server.
pub const MAX_SERVER_SCREENSHOTS: usize = 8;

pub fn validate_category_code(category_code: &str) -> McpResult<()> {
    validate_entity_key(category_code, "category_code")
}

pub fn validate_category_record(record: &McpServerCategoryRecord) -> McpResult<()> {
    validate_category_code(record.category_code.as_str())?;
    if is_blank(Some(trim(record.name.as_str()).as_str())) {
        return Err(McpServiceError::InvalidArgument(
            "category name must not be empty".to_string(),
        ));
    }
    if let Some(icon_ref) = record.icon_ref.as_deref() {
        validate_icon_ref(icon_ref)?;
    }
    validate_category_tags(&record.tags)?;
    validate_category_attributes(&record.attributes)?;
    Ok(())
}

/// Trims tags, drops empty entries and removes case-insensitive duplicates
/// while keeping the operator's original spelling and order.
pub fn normalize_category_tags(tags: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut normalized = Vec::new();
    for tag in tags {
        let value = trim(tag.as_str());
        if value.is_empty() {
            continue;
        }
        if seen.insert(value.to_lowercase()) {
            normalized.push(value);
        }
    }
    normalized
}

/// Trims attribute keys and values and drops rows without a key.
pub fn normalize_category_attributes(
    attributes: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    attributes
        .into_iter()
        .map(|(key, value)| (trim(key.as_str()), trim(value.as_str())))
        .filter(|(key, _)| !key.is_empty())
        .collect()
}

fn validate_category_tags(tags: &[String]) -> McpResult<()> {
    if tags.len() > MAX_CATEGORY_TAGS {
        return Err(McpServiceError::InvalidArgument(format!(
            "category tags cannot contain more than {MAX_CATEGORY_TAGS} entries"
        )));
    }
    for tag in tags {
        let normalized = trim(tag.as_str());
        if normalized.is_empty() {
            return Err(McpServiceError::InvalidArgument(
                "category tags must not contain empty entries".to_string(),
            ));
        }
        if normalized.chars().count() > MAX_CATEGORY_TAG_LENGTH {
            return Err(McpServiceError::InvalidArgument(format!(
                "category tag must be at most {MAX_CATEGORY_TAG_LENGTH} characters: {tag}"
            )));
        }
    }
    Ok(())
}

fn validate_category_attributes(attributes: &BTreeMap<String, String>) -> McpResult<()> {
    if attributes.len() > MAX_CATEGORY_ATTRIBUTES {
        return Err(McpServiceError::InvalidArgument(format!(
            "category attributes cannot contain more than {MAX_CATEGORY_ATTRIBUTES} entries"
        )));
    }
    for (key, value) in attributes {
        let normalized_key = trim(key.as_str());
        if normalized_key.is_empty() {
            return Err(McpServiceError::InvalidArgument(
                "category attribute keys must not be empty".to_string(),
            ));
        }
        if normalized_key.chars().count() > MAX_ATTRIBUTE_KEY_LENGTH {
            return Err(McpServiceError::InvalidArgument(format!(
                "category attribute key must be at most {MAX_ATTRIBUTE_KEY_LENGTH} characters: {key}"
            )));
        }
        if value.chars().count() > MAX_ATTRIBUTE_VALUE_LENGTH {
            return Err(McpServiceError::InvalidArgument(format!(
                "category attribute {key} must be at most {MAX_ATTRIBUTE_VALUE_LENGTH} characters"
            )));
        }
    }
    Ok(())
}

/// Validates one placement decision against the loaded taxonomy.
///
/// `category_id` is `0` for a create. The walk rejects self-parenting, unknown
/// parents, cycles (including moving a node under its own descendant) and any
/// placement deeper than [`MAX_CATEGORY_DEPTH`].
pub fn validate_category_placement(
    categories: &[McpServerCategoryRecord],
    category_code: &str,
    category_id: u64,
    parent_id: u64,
) -> McpResult<()> {
    if parent_id == 0 {
        return Ok(());
    }
    if category_id != 0 && parent_id == category_id {
        return Err(McpServiceError::InvalidArgument(
            "a category cannot be its own parent".to_string(),
        ));
    }
    let by_id = categories
        .iter()
        .map(|record| (record.id, record))
        .collect::<HashMap<_, _>>();
    let Some(parent) = by_id.get(&parent_id) else {
        return Err(McpServiceError::InvalidArgument(format!(
            "parent category {parent_id} does not exist"
        )));
    };
    if parent.category_code == category_code {
        return Err(McpServiceError::InvalidArgument(
            "a category cannot be its own parent".to_string(),
        ));
    }

    let mut depth = 1usize;
    let mut cursor = Some(parent_id);
    let mut visited = HashSet::new();
    while let Some(current) = cursor {
        if !visited.insert(current) {
            return Err(McpServiceError::InvalidArgument(
                "the category hierarchy contains a cycle".to_string(),
            ));
        }
        if category_id != 0 && current == category_id {
            return Err(McpServiceError::InvalidArgument(
                "a category cannot be moved under its own descendant".to_string(),
            ));
        }
        let node = by_id.get(&current).ok_or_else(|| {
            McpServiceError::InvalidArgument(format!("parent category {current} does not exist"))
        })?;
        if node.parent_id == 0 {
            break;
        }
        depth += 1;
        if depth + 1 > MAX_CATEGORY_DEPTH {
            break;
        }
        cursor = Some(node.parent_id);
    }
    if depth + 1 > MAX_CATEGORY_DEPTH {
        return Err(McpServiceError::InvalidArgument(format!(
            "category hierarchy cannot be deeper than {MAX_CATEGORY_DEPTH} levels"
        )));
    }
    Ok(())
}

/// Returns every descendant id of `category_id`, breadth-first.
pub fn descendant_category_ids(
    categories: &[McpServerCategoryRecord],
    category_id: u64,
) -> Vec<u64> {
    let mut descendants = Vec::new();
    let mut frontier = vec![category_id];
    while let Some(parent) = frontier.pop() {
        for record in categories
            .iter()
            .filter(|record| record.parent_id == parent)
        {
            descendants.push(record.id);
            frontier.push(record.id);
        }
    }
    descendants
}

pub fn validate_server_key(server_key: &str) -> McpResult<()> {
    let normalized = trim(server_key);
    let valid = regex_lite::Regex::new(SERVER_KEY_PATTERN)
        .map_err(|error| McpServiceError::Repository(error.to_string()))?
        .is_match(&normalized);
    if !valid {
        return Err(McpServiceError::InvalidArgument(format!(
            "server_key must match {SERVER_KEY_PATTERN}: {server_key}"
        )));
    }
    Ok(())
}

pub fn validate_connector_key(connector_key: &str) -> McpResult<()> {
    validate_entity_key(connector_key, "connector_key")
}

pub fn validate_entity_key(value: &str, field: &str) -> McpResult<()> {
    let normalized = trim(value);
    let valid = regex_lite::Regex::new(ENTITY_KEY_PATTERN)
        .map_err(|error| McpServiceError::Repository(error.to_string()))?
        .is_match(&normalized);
    if !valid {
        return Err(McpServiceError::InvalidArgument(format!(
            "{field} must match {ENTITY_KEY_PATTERN}: {value}"
        )));
    }
    Ok(())
}

pub fn validate_capability_key(value: &str, field: &str) -> McpResult<()> {
    let normalized = trim(value);
    let valid = normalized.len() <= MAX_CAPABILITY_KEY_LENGTH
        && regex_lite::Regex::new(CAPABILITY_KEY_PATTERN)
            .map_err(|error| McpServiceError::Repository(error.to_string()))?
            .is_match(&normalized);
    if !valid {
        return Err(McpServiceError::InvalidArgument(format!(
            "{field} must match {CAPABILITY_KEY_PATTERN} and be at most {MAX_CAPABILITY_KEY_LENGTH} characters: {value}"
        )));
    }
    Ok(())
}

pub fn validate_icon_ref(icon_ref: &str) -> McpResult<()> {
    let normalized = trim(icon_ref);
    if is_blank(Some(&normalized)) {
        return Err(McpServiceError::InvalidArgument(
            "icon_ref must not be empty".to_string(),
        ));
    }
    DriveUri::parse(&normalized).map_err(|error| {
        McpServiceError::InvalidArgument(format!(
            "icon_ref must be a canonical sdkwork-drive URI: {error}"
        ))
    })?;
    Ok(())
}

pub fn validate_server_record(record: &McpServerRecord) -> McpResult<()> {
    if record.lifecycle_status == McpLifecycleStatus::Deleted {
        return Err(McpServiceError::InvalidArgument(
            "lifecycle_status cannot be set to deleted through the write API".to_string(),
        ));
    }
    validate_server_key(record.server_key.as_str())?;
    if is_blank(Some(trim(record.name.as_str()).as_str())) {
        return Err(McpServiceError::InvalidArgument(
            "name must not be empty".to_string(),
        ));
    }
    validate_transport_kind(record.transport)?;
    validate_visibility(record.visibility)?;
    validate_role_codes(&record.allowed_role_codes)?;
    if let Some(icon_ref) = record.icon_ref.as_deref() {
        validate_icon_ref(icon_ref)?;
    }
    validate_cover_ref(record.cover_ref.as_str())?;
    validate_screenshot_refs(&record.screenshot_refs)?;
    Ok(())
}

/// Validates the single cover image of a server.
///
/// An empty value is valid and means "no cover"; a present value must be a
/// canonical sdkwork-drive URI or an `http(s)` URL and fit the column limit.
pub fn validate_cover_ref(cover_ref: &str) -> McpResult<()> {
    let normalized = trim(cover_ref);
    if normalized.is_empty() {
        return Ok(());
    }
    validate_media_ref("cover_ref", normalized.as_str())
}

/// Validates the screenshot gallery of a server: at most
/// [`MAX_SERVER_SCREENSHOTS`] non-empty references, each a canonical
/// sdkwork-drive URI or an `http(s)` URL.
pub fn validate_screenshot_refs(screenshot_refs: &[String]) -> McpResult<()> {
    if screenshot_refs.len() > MAX_SERVER_SCREENSHOTS {
        return Err(McpServiceError::InvalidArgument(format!(
            "screenshot_refs cannot contain more than {MAX_SERVER_SCREENSHOTS} entries"
        )));
    }
    for value in screenshot_refs {
        let normalized = trim(value.as_str());
        if normalized.is_empty() {
            return Err(McpServiceError::InvalidArgument(
                "screenshot_refs must not contain empty entries".to_string(),
            ));
        }
        validate_media_ref("screenshot_refs", normalized.as_str())?;
    }
    Ok(())
}

/// One catalog media reference: a canonical sdkwork-drive URI or an `http(s)`
/// URL. Any other scheme, an empty host and embedded whitespace are rejected.
fn validate_media_ref(field: &str, value: &str) -> McpResult<()> {
    if value.chars().count() > MAX_MEDIA_REF_LENGTH {
        return Err(McpServiceError::InvalidArgument(format!(
            "{field} must be at most {MAX_MEDIA_REF_LENGTH} characters"
        )));
    }
    if value.starts_with("drive://") {
        DriveUri::parse(value).map_err(|error| {
            McpServiceError::InvalidArgument(format!(
                "{field} must be a canonical sdkwork-drive URI: {error}"
            ))
        })?;
        return Ok(());
    }
    let http_rest = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"));
    match http_rest {
        Some(rest)
            if !rest.is_empty()
                && !rest.starts_with('/')
                && !rest.chars().any(char::is_whitespace) =>
        {
            Ok(())
        }
        _ => Err(McpServiceError::InvalidArgument(format!(
            "{field} must be a canonical sdkwork-drive URI or an http(s) URL"
        ))),
    }
}

/// Validates a canonical IAM role-code assignment list.
///
/// Codes are trimmed before matching, so an operator-supplied list with
/// surrounding whitespace is accepted and normalized by the caller.
pub fn validate_role_codes(codes: &[String]) -> McpResult<()> {
    if codes.len() > 64 {
        return Err(McpServiceError::InvalidArgument(
            "allowed_role_codes cannot contain more than 64 entries".to_string(),
        ));
    }
    let role_code_pattern = regex_lite::Regex::new(ROLE_CODE_PATTERN)
        .map_err(|error| McpServiceError::Repository(error.to_string()))?;
    for code in codes {
        // The store normalizes case before it persists a grant, so validation
        // accepts the operator's spelling and checks the canonical form.
        if !role_code_pattern.is_match(&trim(code).to_ascii_lowercase()) {
            return Err(McpServiceError::InvalidArgument(format!(
                "invalid allowed role code: {code}"
            )));
        }
    }
    Ok(())
}

pub fn validate_connector_record(record: &McpConnectorRecord) -> McpResult<()> {
    validate_connector_key(record.connector_key.as_str())?;
    validate_transport_kind(record.transport)?;
    validate_auth_kind(record.auth_type)?;
    validate_json_object(record.args_json.as_str(), "args_json")?;
    validate_json_object(record.env_schema_json.as_str(), "env_schema_json")?;
    validate_json_object(record.retry_policy_json.as_str(), "retry_policy_json")?;
    match record.transport {
        McpTransportKind::Stdio => {
            if is_blank(record.command_ref.as_deref()) {
                return Err(McpServiceError::InvalidArgument(
                    "command_ref is required for stdio transport".to_string(),
                ));
            }
        }
        McpTransportKind::Sse | McpTransportKind::Http | McpTransportKind::StreamableHttp => {
            if is_blank(record.endpoint_url.as_deref()) {
                return Err(McpServiceError::InvalidArgument(
                    "endpoint_url is required for remote transports".to_string(),
                ));
            }
        }
    }
    Ok(())
}

pub fn validate_tool_record(record: &McpToolRecord) -> McpResult<()> {
    validate_capability_key(record.tool_key.as_str(), "tool_key")?;
    if is_blank(Some(trim(record.name.as_str()).as_str())) {
        return Err(McpServiceError::InvalidArgument(
            "tool name must not be empty".to_string(),
        ));
    }
    validate_json_object(record.input_schema_json.as_str(), "input_schema_json")?;
    validate_json_object(record.output_schema_json.as_str(), "output_schema_json")?;
    validate_json_object(
        record.rate_limit_policy_json.as_str(),
        "rate_limit_policy_json",
    )?;
    Ok(())
}

pub fn validate_resource_record(record: &McpResourceRecord) -> McpResult<()> {
    validate_capability_key(record.resource_key.as_str(), "resource_key")?;
    if is_blank(Some(trim(record.uri.as_str()).as_str())) {
        return Err(McpServiceError::InvalidArgument(
            "resource uri must not be empty".to_string(),
        ));
    }
    if is_blank(Some(trim(record.name.as_str()).as_str())) {
        return Err(McpServiceError::InvalidArgument(
            "resource name must not be empty".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_prompt_record(record: &McpPromptRecord) -> McpResult<()> {
    validate_capability_key(record.prompt_key.as_str(), "prompt_key")?;
    if is_blank(Some(trim(record.name.as_str()).as_str())) {
        return Err(McpServiceError::InvalidArgument(
            "prompt name must not be empty".to_string(),
        ));
    }
    validate_json_array(
        record.arguments_schema_json.as_str(),
        "arguments_schema_json",
    )?;
    Ok(())
}

pub fn validate_invocation_record(record: &McpInvocationRecord) -> McpResult<()> {
    validate_invocation_target_key(record.invocation_kind, record.target_key.as_str())?;
    validate_invocation_kind(record.invocation_kind)?;
    validate_invocation_status(record.status.as_str())?;
    validate_json_object(record.request_json.as_str(), "request_json")?;
    if let Some(response_json) = record.response_json.as_deref() {
        validate_json_object(response_json, "response_json")?;
    }
    if let Some(key) = record.idempotency_key.as_deref() {
        if key.len() > 200 {
            return Err(McpServiceError::InvalidArgument(
                "idempotency_key must be at most 200 characters".to_string(),
            ));
        }
    }
    Ok(())
}

pub fn validate_transport_kind(kind: McpTransportKind) -> McpResult<()> {
    match kind {
        McpTransportKind::Stdio
        | McpTransportKind::Sse
        | McpTransportKind::Http
        | McpTransportKind::StreamableHttp => Ok(()),
    }
}

pub fn validate_auth_kind(kind: McpAuthKind) -> McpResult<()> {
    match kind {
        McpAuthKind::None | McpAuthKind::Bearer | McpAuthKind::ApiKey | McpAuthKind::OAuth => {
            Ok(())
        }
    }
}

pub fn validate_visibility(visibility: sdkwork_mcp_contract::McpVisibility) -> McpResult<()> {
    match visibility {
        sdkwork_mcp_contract::McpVisibility::Private
        | sdkwork_mcp_contract::McpVisibility::Tenant
        | sdkwork_mcp_contract::McpVisibility::Organization
        | sdkwork_mcp_contract::McpVisibility::Public => Ok(()),
    }
}

pub fn validate_invocation_kind(kind: McpInvocationKind) -> McpResult<()> {
    match kind {
        McpInvocationKind::Tool | McpInvocationKind::Resource | McpInvocationKind::Prompt => Ok(()),
    }
}

pub fn validate_invocation_target_key(kind: McpInvocationKind, target_key: &str) -> McpResult<()> {
    match kind {
        McpInvocationKind::Tool | McpInvocationKind::Prompt => {
            validate_capability_key(target_key, "target_key")
        }
        McpInvocationKind::Resource => {
            if is_blank(Some(trim(target_key).as_str())) {
                return Err(McpServiceError::InvalidArgument(
                    "target_key must not be empty for resource invocations".to_string(),
                ));
            }
            if target_key.len() > 255 {
                return Err(McpServiceError::InvalidArgument(
                    "target_key must be at most 255 characters".to_string(),
                ));
            }
            Ok(())
        }
    }
}

pub fn validate_invocation_status(status: &str) -> McpResult<()> {
    if is_blank(Some(trim(status).as_str())) {
        return Err(McpServiceError::InvalidArgument(
            "invocation status must not be empty".to_string(),
        ));
    }
    if status.len() > 32 {
        return Err(McpServiceError::InvalidArgument(
            "invocation status must be at most 32 characters".to_string(),
        ));
    }
    Ok(())
}

fn validate_json_object(input: &str, field: &str) -> McpResult<()> {
    let value: serde_json::Value = serde_json::from_str(input).map_err(|error| {
        McpServiceError::InvalidArgument(format!("{field} must be valid json: {error}"))
    })?;
    if !value.is_object() && !value.is_array() {
        return Err(McpServiceError::InvalidArgument(format!(
            "{field} must be a json object or array"
        )));
    }
    Ok(())
}

fn validate_json_array(input: &str, field: &str) -> McpResult<()> {
    let value: serde_json::Value = serde_json::from_str(input).map_err(|error| {
        McpServiceError::InvalidArgument(format!("{field} must be valid json: {error}"))
    })?;
    if !value.is_array() {
        return Err(McpServiceError::InvalidArgument(format!(
            "{field} must be a json array"
        )));
    }
    Ok(())
}
