use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::enums::{
    McpAuthKind, McpDataScope, McpHealthStatus, McpInvocationKind, McpLifecycleStatus,
    McpPublishStatus, McpTransportKind, McpVisibility,
};

/// One marketplace navigation category.
///
/// `parent_id = 0` is the top-level sentinel. Tags and attributes are the
/// shared taxonomy presentation fields every AI-foundation category surface
/// exposes.
///
/// Wire note (`API_SPEC.md` §13.6): the numeric identity fields (`id`,
/// `parent_id`, `version`) are decimal strings on the JSON boundary. The
/// generated TypeScript SDK has always typed them as strings; this record now
/// matches that contract instead of sending raw JSON numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerCategoryRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    pub category_code: String,
    pub name: String,
    pub description: Option<String>,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub parent_id: u64,
    pub sort_order: i32,
    pub icon_ref: Option<String>,
    /// Free-form taxonomy tags used for filtering and display.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Free-form category attributes keyed by operator-defined names.
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    pub lifecycle_status: McpLifecycleStatus,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub created_by: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
    pub deleted_at: Option<String>,
}

/// Wire note (`API_SPEC.md` §13.6): the numeric identity fields (`id`,
/// `category_id`, connector ids, `version`) are decimal strings on the JSON
/// boundary, matching [`McpServerCategoryRecord`]; seeded ids past 2^53
/// cannot survive as JSON numbers in JavaScript clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub owner_user_id: u64,
    pub server_key: String,
    pub name: String,
    pub description: Option<String>,
    #[serde(with = "sdkwork_utils_rust::serde_uint64::option")]
    pub category_id: Option<u64>,
    pub category_code: Option<String>,
    pub transport: McpTransportKind,
    pub visibility: McpVisibility,
    pub data_scope: McpDataScope,
    #[serde(with = "sdkwork_utils_rust::serde_uint64::option")]
    pub latest_connector_id: Option<u64>,
    #[serde(with = "sdkwork_utils_rust::serde_uint64::option")]
    pub published_connector_id: Option<u64>,
    pub health_status: McpHealthStatus,
    pub last_checked_at: Option<String>,
    pub last_error_masked: Option<String>,
    pub lifecycle_status: McpLifecycleStatus,
    pub tags: Vec<String>,
    /// IAM role codes allowed to see and use this server. An empty list means
    /// every role, which is the default.
    pub allowed_role_codes: Vec<String>,
    pub icon_ref: Option<String>,
    /// Catalog cover image reference: a canonical `drive://` URI or an
    /// `http(s)` URL. Empty when the server has no cover.
    #[serde(default)]
    pub cover_ref: String,
    /// Up to eight screenshot references rendered like an app store gallery.
    #[serde(default)]
    pub screenshot_refs: Vec<String>,
    pub published_at: Option<String>,
    pub deprecated_at: Option<String>,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub created_by: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpConnectorRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub server_id: u64,
    pub connector_key: String,
    pub publish_status: McpPublishStatus,
    pub transport: McpTransportKind,
    pub endpoint_url: Option<String>,
    pub command_ref: Option<String>,
    pub args_json: String,
    pub env_schema_json: String,
    pub auth_type: McpAuthKind,
    pub secret_ref: Option<String>,
    pub timeout_ms: u32,
    pub retry_policy_json: String,
    pub config_hash: Option<String>,
    pub lifecycle_status: McpLifecycleStatus,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub created_by: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpToolRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub server_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub connector_id: u64,
    pub tool_key: String,
    pub name: String,
    pub description: Option<String>,
    pub input_schema_json: String,
    pub output_schema_json: String,
    pub risk_level: String,
    pub requires_approval: bool,
    pub enabled: bool,
    pub lifecycle_status: McpLifecycleStatus,
    pub rate_limit_policy_json: String,
    pub schema_hash: Option<String>,
    pub discovered_at: Option<String>,
    pub last_invoked_at: Option<String>,
    pub sort_weight: i32,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub created_by: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpResourceRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub server_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub connector_id: u64,
    pub resource_key: String,
    pub uri: String,
    pub name: String,
    pub description: Option<String>,
    pub mime_type: Option<String>,
    pub enabled: bool,
    pub lifecycle_status: McpLifecycleStatus,
    pub discovered_at: Option<String>,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub created_by: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpPromptRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub server_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub connector_id: u64,
    pub prompt_key: String,
    pub name: String,
    pub description: Option<String>,
    pub arguments_schema_json: String,
    pub enabled: bool,
    pub lifecycle_status: McpLifecycleStatus,
    pub discovered_at: Option<String>,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub created_by: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpInvocationRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub user_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub server_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64::option")]
    pub connector_id: Option<u64>,
    pub invocation_kind: McpInvocationKind,
    pub target_key: String,
    pub request_id: Option<String>,
    pub trace_id: Option<String>,
    pub idempotency_key: Option<String>,
    pub request_json: String,
    pub response_json: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub duration_ms: Option<u32>,
    pub invoked_at: String,
    pub created_at: String,
}

/// One marketplace connector catalog entry as the market renders it.
///
/// The record carries the presentation fields a marketplace card and detail
/// page need, plus the entry's MCP server mounts (`servers`) and guided prompts
/// (`prompts`), so the market renders a whole entry from one request. The
/// free-form JSON columns are forwarded verbatim and validated by the client.
///
/// Wire note (`API_SPEC.md` §13.6): the numeric identity fields are decimal
/// strings on the JSON boundary, matching [`McpServerCategoryRecord`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpCatalogEntryRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub id: u64,
    pub uuid: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub tenant_id: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub organization_id: u64,
    /// Stable marketplace key, unique inside the tenant.
    pub entry_key: String,
    pub name: String,
    /// Connector vendor; empty when the entry is first-party.
    pub vendor: String,
    /// Shared category code from the `ai_mcp_server_category` registry.
    pub category_code: Option<String>,
    /// Display name of [`Self::category_code`] resolved from that registry.
    pub category_name: Option<String>,
    pub icon_ref: Option<String>,
    pub homepage: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    /// Auth requirements passed through verbatim from `auth_json`; the client
    /// validates the shape it knows.
    pub auth: serde_json::Value,
    /// Prompt variable definitions passed through verbatim from
    /// `prompt_variables_json`.
    pub prompt_variables: serde_json::Value,
    pub featured: bool,
    /// Whether the entry is part of the published marketplace catalog.
    pub published: bool,
    pub sort_order: i32,
    pub lifecycle_status: McpLifecycleStatus,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub created_by: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
    /// MCP server mounts of this entry, ordered by `sort_order, server_key`.
    pub servers: Vec<McpCatalogServerRecord>,
    /// Guided prompts of this entry, ordered by `sort_order, prompt_key`.
    pub prompts: Vec<McpCatalogPromptRecord>,
}

/// One MCP server mount of a marketplace catalog entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpCatalogServerRecord {
    pub server_key: String,
    pub server_name: String,
    /// Remote endpoint; absent for a `stdio` mount.
    pub url: Option<String>,
    pub transport: McpTransportKind,
    /// Launch command of a `stdio` mount, from `command_ref`; absent for a
    /// remote mount.
    pub command: Option<String>,
    /// Launch arguments of a `stdio` mount passed through verbatim from
    /// `args_json`; an empty array for a remote mount.
    pub args: serde_json::Value,
    /// Static headers passed through verbatim from `headers_json`.
    pub headers: serde_json::Value,
    /// Static environment passed through verbatim from `env_json`.
    pub env: serde_json::Value,
    pub oauth_resource: Option<String>,
    pub oauth_token_env: Option<String>,
    /// Credential bindings passed through verbatim from
    /// `credential_bindings_json`.
    pub credential_bindings: serde_json::Value,
    /// Header credential bindings passed through verbatim from
    /// `header_credential_bindings_json`.
    pub header_credential_bindings: serde_json::Value,
    pub sort_order: i32,
}

/// One guided prompt of a marketplace catalog entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpCatalogPromptRecord {
    pub prompt_key: String,
    /// Server mount the prompt targets; absent when it targets the entry itself.
    pub server_key: Option<String>,
    pub title: String,
    pub text: String,
    pub sort_order: i32,
}

impl McpServerRecord {
    pub fn is_enabled(&self) -> bool {
        self.lifecycle_status == McpLifecycleStatus::Active
    }
}

/// Tenant-wide server counts for the backend-admin header cards.
///
/// The store aggregates every matching row of the resolved tenant and
/// organization scope, never one page. The three counters cross the JSON
/// boundary as decimal strings (`API_SPEC.md` §13.6): a `BIGINT` count can
/// exceed `Number.MAX_SAFE_INTEGER`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerSummary {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub total: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub active: u64,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub disabled: u64,
}

/// One source resource linked to its tenant-global public-market clone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicMarketPublicationRecord {
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub source_id: u64,
    pub source_key: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub public_id: u64,
}

/// Canonical role-assignment list: trimmed, empty entries dropped,
/// de-duplicated and sorted.
pub fn normalize_allowed_role_codes(values: &[String]) -> Vec<String> {
    let mut codes = values
        .iter()
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    codes.sort();
    codes.dedup();
    codes
}

/// One tenant's role-restriction switch for the MCP catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisibilityPolicyRecord {
    pub role_restriction_enabled: bool,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub version: u64,
    /// RFC 3339 timestamp; empty when the tenant never configured the catalog.
    pub updated_at: String,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    pub updated_by: u64,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The marketplace entry is the one catalog record that nests its children,
    /// and its identity fields reach the JSON boundary as decimal strings
    /// (`API_SPEC.md` §13.6). Pinning both keeps the desktop market from reading
    /// a numeric id it cannot represent and from re-requesting every entry's
    /// servers and prompts.
    #[test]
    fn catalog_entry_serializes_string_ids_and_nested_children() {
        let entry = McpCatalogEntryRecord {
            id: 42,
            uuid: "4b186e55-3f5a-4b7a-8d43-3f3c9a2b1c00".to_string(),
            tenant_id: 100_001,
            organization_id: 0,
            entry_key: "tavily".to_string(),
            name: "Tavily".to_string(),
            vendor: "Tavily".to_string(),
            category_code: Some("enterprise".to_string()),
            category_name: Some("Enterprise".to_string()),
            icon_ref: Some("drive://spaces/mcp/nodes/icon-1".to_string()),
            homepage: Some("https://tavily.com".to_string()),
            summary: Some("Web search for agents.".to_string()),
            description: None,
            tags: vec!["search".to_string()],
            auth: json!({ "kind": "api-key", "fields": [{ "key": "apiKey" }] }),
            prompt_variables: json!([{ "key": "topic", "label": "Topic" }]),
            featured: true,
            published: true,
            sort_order: 10,
            lifecycle_status: McpLifecycleStatus::Active,
            version: 3,
            created_at: "2026-11-28T00:00:00Z".to_string(),
            updated_at: "2026-11-28T00:00:00Z".to_string(),
            created_by: 7,
            updated_by: 7,
            servers: vec![
                McpCatalogServerRecord {
                    server_key: "search".to_string(),
                    server_name: "Tavily Search".to_string(),
                    url: Some("https://mcp.tavily.com/mcp".to_string()),
                    transport: McpTransportKind::StreamableHttp,
                    command: None,
                    args: json!([]),
                    headers: json!({ "X-Source": "sdkwork" }),
                    env: json!({}),
                    oauth_resource: Some("https://mcp.tavily.com".to_string()),
                    oauth_token_env: Some("TAVILY_ACCESS_TOKEN".to_string()),
                    credential_bindings: json!({ "apiKey": "vault://mcp/tavily" }),
                    header_credential_bindings: json!({}),
                    sort_order: 0,
                },
                McpCatalogServerRecord {
                    server_key: "document-local".to_string(),
                    server_name: "QCC Document (local)".to_string(),
                    url: None,
                    transport: McpTransportKind::Stdio,
                    command: Some("npx".to_string()),
                    args: json!(["-y", "qcc-document-mcp"]),
                    headers: json!({}),
                    env: json!({}),
                    oauth_resource: Some("https://agent.qcc.com/mcp/document/stream".to_string()),
                    oauth_token_env: Some("QCC_DOCUMENT_AUTHORIZATION".to_string()),
                    credential_bindings: json!({}),
                    header_credential_bindings: json!({}),
                    sort_order: 1,
                },
            ],
            prompts: vec![McpCatalogPromptRecord {
                prompt_key: "research".to_string(),
                server_key: Some("search".to_string()),
                title: "Research a topic".to_string(),
                text: "Research {{topic}} in five bullet points.".to_string(),
                sort_order: 0,
            }],
        };

        let value = serde_json::to_value(&entry).expect("catalog entry serializes");
        assert_eq!(value["id"], json!("42"));
        assert_eq!(value["tenant_id"], json!("100001"));
        assert_eq!(value["organization_id"], json!("0"));
        assert_eq!(value["version"], json!("3"));
        assert_eq!(value["auth"]["kind"], json!("api-key"));
        assert_eq!(value["prompt_variables"][0]["key"], json!("topic"));
        assert_eq!(value["servers"][0]["transport"], json!("streamable-http"));
        assert_eq!(value["servers"][0]["command"], json!(null));
        assert_eq!(value["servers"][0]["args"], json!([]));
        assert_eq!(value["servers"][1]["transport"], json!("stdio"));
        assert_eq!(value["servers"][1]["command"], json!("npx"));
        assert_eq!(
            value["servers"][1]["args"],
            json!(["-y", "qcc-document-mcp"])
        );
        assert_eq!(value["prompts"][0]["prompt_key"], json!("research"));

        let decoded: McpCatalogEntryRecord =
            serde_json::from_value(value).expect("catalog entry round-trips");
        assert_eq!(decoded, entry);
    }

    /// Regression: seeded server ids (18 digits) past 2^53 were serialized
    /// as JSON numbers, so JavaScript clients silently rounded them and the
    /// enterprise-admin connectors page rejected every row. Identity fields
    /// must reach the wire as decimal strings (`API_SPEC.md` §13.6).
    #[test]
    fn server_record_serializes_string_ids_past_js_safe_integer() {
        let record = McpServerRecord {
            id: 535000000000000010,
            uuid: "659db0fc-05a9-44a8-86da-3cef00f1e19b".to_string(),
            tenant_id: 100001,
            organization_id: 0,
            owner_user_id: 1,
            server_key: "mcp.sdkwork.calculator".to_string(),
            name: "Calculator".to_string(),
            description: None,
            category_id: None,
            category_code: Some("analysis".to_string()),
            transport: McpTransportKind::StreamableHttp,
            visibility: McpVisibility::Tenant,
            data_scope: McpDataScope::Tenant,
            latest_connector_id: Some(538000000000000010),
            published_connector_id: None,
            health_status: McpHealthStatus::Unknown,
            last_checked_at: None,
            last_error_masked: None,
            lifecycle_status: McpLifecycleStatus::Draft,
            tags: vec!["calculator".to_string()],
            allowed_role_codes: Vec::new(),
            icon_ref: None,
            cover_ref: String::new(),
            screenshot_refs: Vec::new(),
            published_at: None,
            deprecated_at: None,
            version: 0,
            created_at: "2026-11-02T16:00:00Z".to_string(),
            updated_at: "2026-11-02T16:00:00Z".to_string(),
            created_by: 1,
            updated_by: 1,
            deleted_at: None,
        };

        let value = serde_json::to_value(&record).expect("server record serializes");
        assert_eq!(value["id"], json!("535000000000000010"));
        assert_eq!(value["tenant_id"], json!("100001"));
        assert_eq!(value["organization_id"], json!("0"));
        assert_eq!(value["owner_user_id"], json!("1"));
        assert_eq!(value["category_id"], json!(null));
        assert_eq!(value["latest_connector_id"], json!("538000000000000010"));
        assert_eq!(value["published_connector_id"], json!(null));
        assert_eq!(value["version"], json!("0"));

        let decoded: McpServerRecord =
            serde_json::from_value(value).expect("server record round-trips");
        assert_eq!(decoded, record);
    }

    /// The header counters are 64-bit integers: they cross the wire as decimal
    /// strings, and the object carries exactly the three contracted keys.
    #[test]
    fn server_summary_serializes_every_count_as_a_decimal_string() {
        let summary = McpServerSummary {
            total: 9_007_199_254_740_993,
            active: 2,
            disabled: 1,
        };
        let value = serde_json::to_value(summary).expect("server summary serializes");
        assert_eq!(
            value,
            json!({
                "total": "9007199254740993",
                "active": "2",
                "disabled": "1"
            })
        );

        let decoded: McpServerSummary =
            serde_json::from_value(value).expect("server summary round-trips");
        assert_eq!(decoded, summary);
    }
}
