use sdkwork_mcp_contract::{
    McpAuthKind, McpHealthStatus, McpLifecycleStatus, McpPublishStatus, McpServerCategoryRecord,
    McpServerRecord, McpTransportKind, McpVisibility,
};

use std::collections::BTreeMap;

use crate::validation::{
    descendant_category_ids, normalize_category_attributes, normalize_category_tags,
    validate_capability_key, validate_category_placement, validate_category_record,
    validate_connector_record, validate_cover_ref, validate_icon_ref, validate_screenshot_refs,
    validate_server_key, validate_server_record, MAX_CATEGORY_DEPTH,
};

#[test]
fn capability_keys_allow_dotted_segments_with_bounded_length() {
    assert!(validate_capability_key("north.search", "tool_key").is_ok());
    assert!(validate_capability_key("north.search-v2", "tool_key").is_ok());
    assert!(validate_capability_key("search", "tool_key").is_ok());
    assert!(validate_capability_key("north..search", "tool_key").is_err());
    assert!(validate_capability_key(".north", "tool_key").is_err());
    assert!(validate_capability_key("North.Search", "tool_key").is_err());
    assert!(validate_capability_key(&"a".repeat(129), "tool_key").is_err());
}

#[test]
fn accepts_drive_icon_ref() {
    assert!(validate_icon_ref("drive://spaces/mcp-space/nodes/icon-node-1").is_ok());
}

#[test]
fn accepts_catalog_media_refs() {
    assert!(validate_cover_ref("").is_ok());
    assert!(validate_cover_ref("drive://spaces/mcp-space/nodes/cover-node-1").is_ok());
    assert!(validate_cover_ref("https://cdn.example.com/mcp/cover.png").is_ok());
    assert!(validate_screenshot_refs(&[
        "drive://spaces/mcp-space/nodes/shot-node-1".to_string(),
        "http://cdn.example.com/mcp/shot-2.png".to_string(),
    ])
    .is_ok());
}

#[test]
fn rejects_invalid_catalog_media_refs() {
    assert!(validate_cover_ref("ftp://cdn.example.com/mcp/cover.png").is_err());
    assert!(validate_cover_ref(&"x".repeat(513)).is_err());
    assert!(validate_screenshot_refs(&vec![
        "drive://spaces/mcp-space/nodes/shot-node-1".to_string();
        9
    ])
    .is_err());
    assert!(validate_screenshot_refs(&["".to_string()]).is_err());
    assert!(validate_screenshot_refs(&["not-a-media-ref".to_string()]).is_err());
}

#[test]
fn rejects_invalid_server_key() {
    assert!(validate_server_key("invalid").is_err());
}

#[test]
fn accepts_valid_server_record() {
    let record = McpServerRecord {
        id: 1,
        uuid: "01940000-0000-7000-8000-000000000099".to_string(),
        tenant_id: 100_001,
        organization_id: 0,
        owner_user_id: 0,
        server_key: "mcp.demo.sample".to_string(),
        name: "Demo MCP".to_string(),
        description: None,
        category_id: None,
        category_code: None,
        transport: McpTransportKind::Stdio,
        visibility: McpVisibility::Tenant,
        data_scope: McpVisibility::Tenant.default_data_scope(),
        latest_connector_id: None,
        published_connector_id: None,
        health_status: McpHealthStatus::Unknown,
        last_checked_at: None,
        last_error_masked: None,
        lifecycle_status: McpLifecycleStatus::Active,
        tags: vec![],
        allowed_role_codes: vec![],
        icon_ref: Some("drive://spaces/mcp-space/nodes/icon-node-1".to_string()),
        cover_ref: "drive://spaces/mcp-space/nodes/cover-node-1".to_string(),
        screenshot_refs: vec!["https://cdn.example.com/mcp/shot-1.png".to_string()],
        published_at: None,
        deprecated_at: None,
        version: 1,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        created_by: 0,
        updated_by: 0,
        deleted_at: None,
    };
    assert!(validate_server_record(&record).is_ok());

    let mut assigned = record.clone();
    assigned.allowed_role_codes = vec!["mcp_workspace_user".to_string()];
    assert!(validate_server_record(&assigned).is_ok());

    assigned.allowed_role_codes = vec!["MCP Workspace User".to_string()];
    assert!(validate_server_record(&assigned).is_err());
}

#[test]
fn accepts_valid_invocation_record() {
    use sdkwork_mcp_contract::{McpInvocationKind, McpInvocationRecord};

    use crate::validation::validate_invocation_record;

    let record = McpInvocationRecord {
        id: 0,
        uuid: String::new(),
        tenant_id: 100_001,
        organization_id: 0,
        user_id: 1,
        server_id: 10,
        connector_id: Some(20),
        invocation_kind: McpInvocationKind::Tool,
        target_key: "demo_tool".to_string(),
        request_id: Some("req-1".to_string()),
        trace_id: Some("trace-1".to_string()),
        idempotency_key: Some("idem-1".to_string()),
        request_json: "{}".to_string(),
        response_json: Some("{}".to_string()),
        status: "success".to_string(),
        error_message: None,
        duration_ms: Some(12),
        invoked_at: String::new(),
        created_at: String::new(),
    };
    assert!(validate_invocation_record(&record).is_ok());
}

#[test]
fn rejects_oversized_idempotency_key() {
    use sdkwork_mcp_contract::{McpInvocationKind, McpInvocationRecord};

    use crate::validation::validate_invocation_record;

    let record = McpInvocationRecord {
        id: 0,
        uuid: String::new(),
        tenant_id: 100_001,
        organization_id: 0,
        user_id: 1,
        server_id: 10,
        connector_id: None,
        invocation_kind: McpInvocationKind::Tool,
        target_key: "demo_tool".to_string(),
        request_id: None,
        trace_id: None,
        idempotency_key: Some("x".repeat(201)),
        request_json: "{}".to_string(),
        response_json: None,
        status: "success".to_string(),
        error_message: None,
        duration_ms: None,
        invoked_at: String::new(),
        created_at: String::new(),
    };
    assert!(validate_invocation_record(&record).is_err());
}

#[test]
fn accepts_resource_invocation_uri_target_key() {
    use sdkwork_mcp_contract::{McpInvocationKind, McpInvocationRecord};

    use crate::validation::validate_invocation_record;

    let record = McpInvocationRecord {
        id: 0,
        uuid: String::new(),
        tenant_id: 100_001,
        organization_id: 0,
        user_id: 1,
        server_id: 10,
        connector_id: Some(20),
        invocation_kind: McpInvocationKind::Resource,
        target_key: "file:///workspace/docs/readme.md".to_string(),
        request_id: None,
        trace_id: None,
        idempotency_key: None,
        request_json: "{}".to_string(),
        response_json: None,
        status: "success".to_string(),
        error_message: None,
        duration_ms: None,
        invoked_at: String::new(),
        created_at: String::new(),
    };
    assert!(validate_invocation_record(&record).is_ok());
}

#[test]
fn connector_requires_command_for_stdio() {
    let record = sdkwork_mcp_contract::McpConnectorRecord {
        id: 0,
        uuid: String::new(),
        tenant_id: 100_001,
        organization_id: 0,
        server_id: 1,
        connector_key: "default".to_string(),
        publish_status: McpPublishStatus::Draft,
        transport: McpTransportKind::Stdio,
        endpoint_url: None,
        command_ref: None,
        args_json: "[]".to_string(),
        env_schema_json: "{}".to_string(),
        auth_type: McpAuthKind::None,
        secret_ref: None,
        timeout_ms: 30_000,
        retry_policy_json: "{}".to_string(),
        config_hash: None,
        lifecycle_status: McpLifecycleStatus::Draft,
        version: 0,
        created_at: String::new(),
        updated_at: String::new(),
        created_by: 0,
        updated_by: 0,
        deleted_at: None,
    };
    assert!(validate_connector_record(&record).is_err());
}

fn category(id: u64, code: &str, parent_id: u64) -> McpServerCategoryRecord {
    McpServerCategoryRecord {
        id,
        uuid: format!("01940000-0000-7000-8000-{id:012}"),
        tenant_id: 100_001,
        organization_id: 0,
        category_code: code.to_string(),
        name: code.to_string(),
        description: None,
        parent_id,
        sort_order: 0,
        icon_ref: None,
        tags: Vec::new(),
        attributes: BTreeMap::new(),
        lifecycle_status: McpLifecycleStatus::Active,
        version: 1,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        created_by: 0,
        updated_by: 0,
        deleted_at: None,
    }
}

#[test]
fn category_tags_are_trimmed_and_deduplicated_case_insensitively() {
    let tags = vec![
        " Tools ".to_string(),
        "tools".to_string(),
        "".to_string(),
        "Data".to_string(),
    ];
    assert_eq!(
        vec!["Tools".to_string(), "Data".to_string()],
        normalize_category_tags(&tags)
    );
}

#[test]
fn category_attributes_drop_empty_keys_and_trim_values() {
    let mut attributes = BTreeMap::new();
    attributes.insert("  ".to_string(), "ignored".to_string());
    attributes.insert(" Owner ".to_string(), " Platform ".to_string());
    let normalized = normalize_category_attributes(attributes);
    assert_eq!(
        Some("Platform"),
        normalized.get("Owner").map(String::as_str)
    );
    assert_eq!(1, normalized.len());
}

#[test]
fn category_record_rejects_invalid_tags_and_attributes() {
    let mut record = category(1, "developer-tools", 0);
    record.tags = (0..21).map(|index| format!("tag-{index}")).collect();
    assert!(validate_category_record(&record).is_err());

    let mut record = category(1, "developer-tools", 0);
    record.tags = vec!["x".repeat(65)];
    assert!(validate_category_record(&record).is_err());

    let mut record = category(1, "developer-tools", 0);
    let mut attributes = BTreeMap::new();
    attributes.insert("k".repeat(65), "value".to_string());
    record.attributes = attributes;
    assert!(validate_category_record(&record).is_err());
}

#[test]
fn category_placement_rejects_self_parenting_and_cycles() {
    let categories = vec![
        category(1, "root", 0),
        category(2, "child", 1),
        category(3, "grandchild", 2),
    ];
    assert!(validate_category_placement(&categories, "child", 2, 2).is_err());
    // Moving the root under its own grandchild would create a cycle.
    assert!(validate_category_placement(&categories, "root", 1, 3).is_err());
    assert!(validate_category_placement(&categories, "child", 2, 9).is_err());
    assert!(validate_category_placement(&categories, "grandchild", 3, 1).is_ok());
}

#[test]
fn category_placement_rejects_more_than_the_depth_limit() {
    let mut categories = Vec::new();
    for depth in 0..MAX_CATEGORY_DEPTH {
        categories.push(category(
            depth as u64 + 1,
            &format!("level-{depth}"),
            if depth == 0 { 0 } else { depth as u64 },
        ));
    }
    let last_id = MAX_CATEGORY_DEPTH as u64;
    // A child under the deepest allowed level would be one level too deep.
    assert!(validate_category_placement(&categories, "new-level", 0, last_id).is_err());

    let root_id = 1;
    assert!(validate_category_placement(&categories, "new-level", 0, root_id).is_ok());
}

#[test]
fn descendant_category_ids_cover_the_whole_subtree() {
    let categories = vec![
        category(1, "root", 0),
        category(2, "child", 1),
        category(3, "grandchild", 2),
        category(4, "sibling", 1),
    ];
    let mut descendants = descendant_category_ids(&categories, 1);
    descendants.sort_unstable();
    assert_eq!(vec![2, 3, 4], descendants);
}
