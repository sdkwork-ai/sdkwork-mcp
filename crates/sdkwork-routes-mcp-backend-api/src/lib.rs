use std::collections::BTreeMap;
use std::sync::Arc;

mod handlers;
mod health;
pub mod http_route_manifest;
mod paths;
mod ports;
mod web_bootstrap;

use axum::{
    extract::{Extension, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use sdkwork_intelligence_mcp_service::{
    McpCategoryMoveDirection, McpCategoryUpdate, McpService, UpsertFeaturedShelfCommand,
};
use sdkwork_mcp_contract::{
    normalize_allowed_role_codes, McpAuthKind, McpInvocationKind, McpLifecycleStatus,
    McpPublishStatus, McpTransportKind, McpVisibility,
};
use sdkwork_routes_mcp_shared::record_builders::{
    category_record, connector_record, invocation_record, prompt_record, resource_record,
    tool_record, EntityWriteContext,
};
use sdkwork_routes_mcp_shared::{
    apply_category_template, apply_data_template, delete_featured_shelf, finish_no_content,
    import_public_category,
    import_public_featured_shelf, import_public_server, list_featured_shelves_admin,
    list_public_categories, list_public_server_publications, list_public_servers,
    mcp_featured_scope, publish_public_server, retrieve_category_templates,
    retrieve_data_templates,
    unpublish_public_server, upsert_featured_shelf, FeaturedShelfListQuery,
};
use sdkwork_web_core::{HttpRouteManifest, WebRequestContext};
use serde::Deserialize;
use sqlx::PgPool;

pub use handlers::{
    append_invocation, default_server_record, delete_category, delete_connector, delete_prompt,
    delete_resource, delete_server, delete_tool, finish_api_json, finish_created_json,
    get_category, get_connector, get_prompt, get_resource, get_server, get_tool, list_categories,
    list_connectors, list_invocations, list_prompts, list_resources, list_servers, list_tools,
    move_category, ok_json, resolve_tenant_id, set_categories_status, set_servers_status, summarize_servers,
    update_category, upsert_category, upsert_connector, upsert_prompt, upsert_resource,
    upsert_server, upsert_tool, BulkSetStatusResult, McpAdminPromptListQuery,
    McpAdminResourceListQuery, McpAdminServerSummaryQuery, McpAdminToolListQuery,
    McpInvocationListQuery, SdkWorkListQuery, SharedMcpService,
};
pub use health::DbReadinessCheck;
pub use http_route_manifest::backend_route_manifest;
pub use ports::McpBackendRequestContext;
pub use web_bootstrap::{
    mcp_backend_public_path_prefixes, wrap_router_with_web_framework,
    wrap_router_with_web_framework_from_env, McpBackendContextInjector,
};

#[derive(Clone)]
pub struct BackendState<R: sdkwork_intelligence_mcp_service::McpRepository> {
    pub service: SharedMcpService<R>,
    pub default_tenant_id: u64,
    pub readiness: Option<DbReadinessCheck>,
}

#[derive(Debug, Deserialize)]
struct CreateServerRequest {
    server_key: String,
    name: String,
    description: Option<String>,
    transport: McpTransportKind,
    visibility: Option<McpVisibility>,
    #[serde(default, deserialize_with = "optional_u64_string::deserialize")]
    category_id: Option<u64>,
    category_code: Option<String>,
    tags: Vec<String>,
    #[serde(default)]
    allowed_role_codes: Vec<String>,
    icon_ref: Option<String>,
    cover_ref: Option<String>,
    #[serde(default)]
    screenshot_refs: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct UpdateServerRequest {
    name: Option<String>,
    description: Option<String>,
    transport: Option<McpTransportKind>,
    visibility: Option<McpVisibility>,
    #[serde(default, deserialize_with = "optional_u64_string::deserialize")]
    category_id: Option<u64>,
    category_code: Option<String>,
    tags: Option<Vec<String>>,
    /// Full replacement list; omitted leaves the assignment unchanged.
    allowed_role_codes: Option<Vec<String>>,
    icon_ref: Option<String>,
    /// Omitted leaves the stored cover unchanged; an empty string clears it.
    cover_ref: Option<String>,
    /// Full replacement list; omitted leaves the gallery unchanged, an empty
    /// array clears it.
    screenshot_refs: Option<Vec<String>>,
    lifecycle_status: Option<McpLifecycleStatus>,
}

/// Tenant-wide bulk server status command (`POST .../servers/bulk_status`).
///
/// `lifecycle_status` is the target (`active` enables every disabled server,
/// `disabled` disables every active one); the source status is derived from
/// the target, never sent. `category_code` narrows the flip to one category;
/// omitted flips the whole tenant. Drafts and archived rows never move.
#[derive(Debug, Deserialize)]
struct SetServersStatusRequest {
    lifecycle_status: McpLifecycleStatus,
    #[serde(default)]
    category_code: Option<String>,
}

/// Tenant-wide bulk category status command (`POST .../categories/bulk_status`).
#[derive(Debug, Deserialize)]
struct SetCategoriesStatusRequest {
    lifecycle_status: McpLifecycleStatus,
}

/// Tenant policy update for the MCP catalog. `expected_version = 0` creates the
/// tenant's first policy row; any other value must match the stored version.
#[derive(Debug, Deserialize)]
struct UpdateVisibilityPolicyRequest {
    role_restriction_enabled: bool,
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    expected_version: u64,
}

#[derive(Debug, Deserialize)]
struct UpsertCategoryRequest {
    category_code: String,
    name: String,
    description: Option<String>,
    #[serde(default, deserialize_with = "optional_u64_string::deserialize")]
    parent_id: Option<u64>,
    sort_order: Option<i32>,
    icon_ref: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    attributes: BTreeMap<String, String>,
    lifecycle_status: Option<McpLifecycleStatus>,
}

/// Partial category update. `None` keeps the stored value; an explicit `null`
/// on the nullable fields clears it.
#[derive(Debug, Deserialize)]
struct UpdateCategoryRequest {
    name: Option<String>,
    description: Option<Option<String>>,
    #[serde(default, deserialize_with = "optional_u64_string::deserialize")]
    parent_id: Option<u64>,
    sort_order: Option<i32>,
    icon_ref: Option<Option<String>>,
    tags: Option<Vec<String>>,
    attributes: Option<BTreeMap<String, String>>,
    lifecycle_status: Option<McpLifecycleStatus>,
}

/// Accepts both the int64-string wire form (`"123"`) and the legacy numeric
/// form (`123`) for int64 identity references, so old admin clients keep
/// working while the OpenAPI/SDK contract uses the platform int64-string
/// shape (`API_SPEC.md` §13.6). Seeded ids past 2^53 only survive as strings.
mod optional_u64_string {
    use serde::{Deserialize, Deserializer};

    fn parse_value<'de, D>(value: Option<serde_json::Value>) -> Result<Option<u64>, D::Error>
    where
        D: Deserializer<'de>,
    {
        match value {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(serde_json::Value::String(text)) => text
                .trim()
                .parse::<u64>()
                .map(Some)
                .map_err(serde::de::Error::custom),
            Some(serde_json::Value::Number(number)) => number
                .as_u64()
                .map(Some)
                .ok_or_else(|| serde::de::Error::custom("id must be an unsigned integer")),
            _ => Err(serde::de::Error::custom(
                "id must be a decimal string or an unsigned integer",
            )),
        }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Option::<serde_json::Value>::deserialize(deserializer)?;
        parse_value::<D>(value)
    }

    pub fn deserialize_required<'de, D>(deserializer: D) -> Result<u64, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        parse_value::<D>(Some(value))?
            .ok_or_else(|| serde::de::Error::custom("id must not be null"))
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum MoveCategoryDirection {
    Up,
    Down,
}

#[derive(Debug, Deserialize)]
struct MoveCategoryRequest {
    direction: MoveCategoryDirection,
}

impl From<MoveCategoryDirection> for McpCategoryMoveDirection {
    fn from(value: MoveCategoryDirection) -> Self {
        match value {
            MoveCategoryDirection::Up => Self::Up,
            MoveCategoryDirection::Down => Self::Down,
        }
    }
}

#[derive(Debug, Deserialize)]
struct UpsertConnectorRequest {
    connector_key: String,
    transport: McpTransportKind,
    endpoint_url: Option<String>,
    command_ref: Option<String>,
    args_json: Option<String>,
    env_schema_json: Option<String>,
    auth_type: Option<McpAuthKind>,
    secret_ref: Option<String>,
    timeout_ms: Option<u32>,
    retry_policy_json: Option<String>,
    publish_status: Option<McpPublishStatus>,
    lifecycle_status: Option<McpLifecycleStatus>,
}

#[derive(Debug, Deserialize)]
struct UpsertToolRequest {
    #[serde(deserialize_with = "optional_u64_string::deserialize_required")]
    connector_id: u64,
    tool_key: String,
    name: String,
    description: Option<String>,
    input_schema_json: Option<String>,
    output_schema_json: Option<String>,
    risk_level: Option<String>,
    requires_approval: Option<bool>,
    enabled: Option<bool>,
    sort_weight: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct UpsertResourceRequest {
    #[serde(deserialize_with = "optional_u64_string::deserialize_required")]
    connector_id: u64,
    resource_key: String,
    uri: String,
    name: String,
    description: Option<String>,
    mime_type: Option<String>,
    enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct UpsertPromptRequest {
    #[serde(deserialize_with = "optional_u64_string::deserialize_required")]
    connector_id: u64,
    prompt_key: String,
    name: String,
    description: Option<String>,
    arguments_schema_json: Option<String>,
    enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct AppendInvocationRequest {
    #[serde(deserialize_with = "optional_u64_string::deserialize_required")]
    server_id: u64,
    #[serde(default, deserialize_with = "optional_u64_string::deserialize")]
    connector_id: Option<u64>,
    invocation_kind: McpInvocationKind,
    target_key: String,
    request_id: Option<String>,
    trace_id: Option<String>,
    idempotency_key: Option<String>,
    request_json: Option<String>,
    response_json: Option<String>,
    status: Option<String>,
    error_message: Option<String>,
    duration_ms: Option<u32>,
}

fn business_routes<R>() -> Router<BackendState<R>>
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    Router::new()
        .route(paths::ADMIN_CATEGORIES_LIST, get(list_categories_handler))
        .route(
            paths::ADMIN_PUBLIC_CATEGORIES_LIST,
            get(list_public_categories_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_CATEGORY_IMPORT,
            post(import_public_category_handler),
        )
        .route(
            paths::ADMIN_CATEGORY_TEMPLATES_RETRIEVE,
            get(retrieve_category_templates_handler),
        )
        .route(
            paths::ADMIN_CATEGORY_TEMPLATE_APPLY,
            post(apply_category_template_handler),
        )
        .route(
            paths::ADMIN_DATA_TEMPLATES_RETRIEVE,
            get(retrieve_data_templates_handler),
        )
        .route(
            paths::ADMIN_DATA_TEMPLATE_APPLY,
            post(apply_data_template_handler),
        )
        .route(paths::ADMIN_CATEGORY_UPSERT, post(upsert_category_handler))
        .route(paths::ADMIN_CATEGORY_GET, get(get_category_handler))
        .route(paths::ADMIN_CATEGORY_UPDATE, patch(update_category_handler))
        .route(
            paths::ADMIN_CATEGORY_DELETE,
            delete(delete_category_handler),
        )
        .route(paths::ADMIN_CATEGORY_MOVE, post(move_category_handler))
        .route(
            paths::ADMIN_CATEGORIES_BULK_STATUS,
            post(set_categories_status_handler),
        )
        .route(paths::ADMIN_SERVERS_LIST, get(list_servers_handler))
        .route(
            paths::ADMIN_PUBLIC_SERVERS_LIST,
            get(list_public_servers_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_SERVER_IMPORT,
            post(import_public_server_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_SERVER_PUBLICATIONS,
            get(list_public_server_publications_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_SERVER_PUBLISH,
            post(publish_public_server_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_SERVER_UNPUBLISH,
            post(unpublish_public_server_handler),
        )
        .route(paths::ADMIN_SERVERS_SUMMARY, get(summarize_servers_handler))
        .route(
            paths::ADMIN_VISIBILITY_POLICY,
            get(get_visibility_policy_handler).put(update_visibility_policy_handler),
        )
        .route(paths::ADMIN_SERVER_CREATE, post(create_server_handler))
        .route(paths::ADMIN_SERVER_UPDATE, put(update_server_handler))
        .route(paths::ADMIN_SERVER_DELETE, delete(delete_server_handler))
        .route(
            paths::ADMIN_SERVERS_BULK_STATUS,
            post(set_servers_status_handler),
        )
        .route(paths::ADMIN_CONNECTORS_LIST, get(list_connectors_handler))
        .route(
            paths::ADMIN_CONNECTOR_UPSERT,
            post(upsert_connector_handler),
        )
        .route(paths::ADMIN_CONNECTOR_GET, get(get_connector_handler))
        .route(
            paths::ADMIN_CONNECTOR_DELETE,
            delete(delete_connector_handler),
        )
        .route(paths::ADMIN_TOOLS_LIST, get(list_tools_handler))
        .route(paths::ADMIN_TOOL_UPSERT, post(upsert_tool_handler))
        .route(paths::ADMIN_TOOL_GET, get(get_tool_handler))
        .route(paths::ADMIN_TOOL_DELETE, delete(delete_tool_handler))
        .route(paths::ADMIN_RESOURCES_LIST, get(list_resources_handler))
        .route(paths::ADMIN_RESOURCE_UPSERT, post(upsert_resource_handler))
        .route(paths::ADMIN_RESOURCE_GET, get(get_resource_handler))
        .route(
            paths::ADMIN_RESOURCE_DELETE,
            delete(delete_resource_handler),
        )
        .route(paths::ADMIN_PROMPTS_LIST, get(list_prompts_handler))
        .route(paths::ADMIN_PROMPT_UPSERT, post(upsert_prompt_handler))
        .route(paths::ADMIN_PROMPT_GET, get(get_prompt_handler))
        .route(paths::ADMIN_PROMPT_DELETE, delete(delete_prompt_handler))
        .route(paths::ADMIN_INVOCATIONS_LIST, get(list_invocations_handler))
        .route(
            paths::ADMIN_INVOCATIONS_APPEND,
            post(append_invocation_handler),
        )
        .route(
            paths::ADMIN_FEATURED_SHELVES_LIST,
            get(list_featured_shelves_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_FEATURED_SHELVES_LIST,
            get(list_public_featured_shelves_handler),
        )
        .route(
            paths::ADMIN_PUBLIC_FEATURED_SHELF_IMPORT,
            post(import_public_featured_shelf_handler),
        )
        .route(
            paths::ADMIN_FEATURED_SHELF,
            put(upsert_featured_shelf_handler).delete(delete_featured_shelf_handler),
        )
}

pub fn business_router<R>(state: BackendState<R>) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    business_routes::<R>().with_state(state)
}

pub fn router<R>(state: BackendState<R>) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    Router::new()
        .route(paths::LIVEZ, get(health::livez))
        .route(paths::READYZ, get(readyz_handler::<R>))
        .route(paths::HEALTHZ, get(healthz_handler::<R>))
        .merge(business_routes::<R>())
        .with_state(state)
}

async fn readyz_handler<R>(
    State(state): State<BackendState<R>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)>
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    health::readyz_with_state(state.readiness.clone()).await
}

async fn healthz_handler<R>(
    State(state): State<BackendState<R>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)>
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    health::healthz_with_state(state.readiness.clone()).await
}

fn resolve_request_tenant_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpBackendRequestContext>>,
    default_tenant_id: u64,
) -> u64 {
    if let Some(principal) = ctx.principal() {
        return principal
            .tenant_id()
            .parse()
            .unwrap_or(default_tenant_id);
    }
    if let Some(extension) = context {
        return extension.0.tenant_id;
    }
    sdkwork_routes_mcp_shared::resolve_tenant_id_from_context(ctx, default_tenant_id)
}

fn resolve_request_organization_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpBackendRequestContext>>,
) -> u64 {
    if let Some(principal) = ctx.principal() {
        return sdkwork_utils_rust::organization_scope_id(principal.organization_id())
            .unwrap_or(0);
    }
    context.map(|extension| extension.0.organization_id).unwrap_or(0)
}

fn resolve_request_operator_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpBackendRequestContext>>,
) -> u64 {
    if let Some(principal) = ctx.principal() {
        return principal.user_id().parse().unwrap_or(0);
    }
    context.and_then(|extension| extension.0.operator_id).unwrap_or(0)
}

async fn list_servers_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                list_servers(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    &query,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_public_servers_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(list_public_servers(state.service.as_ref(), tenant_id, &query).await?)
        }
        .await,
    )
}

async fn import_public_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_key): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                import_public_server(
                    state.service.as_ref(),
                    write_ctx.tenant_id,
                    write_ctx.organization_id,
                    write_ctx.operator_id,
                    server_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_public_server_publications_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            list_public_server_publications(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                &query,
            )
            .await
        }
        .await,
    )
}

async fn publish_public_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_key): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            publish_public_server(
                state.service.as_ref(),
                write_ctx.tenant_id,
                write_ctx.organization_id,
                write_ctx.operator_id,
                server_key.as_str(),
            )
            .await
        }
        .await,
    )
}

async fn unpublish_public_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_key): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                unpublish_public_server(
                    state.service.as_ref(),
                    write_ctx.tenant_id,
                    write_ctx.organization_id,
                    server_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn summarize_servers_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<McpAdminServerSummaryQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            summarize_servers(state.service.as_ref(), tenant_id, organization_id, &query).await
        }
        .await,
    )
}

async fn get_visibility_policy_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            sdkwork_routes_mcp_shared::get_visibility_policy(
                state.service.as_ref(),
                tenant_id,
                organization_id,
            )
            .await
        }
        .await,
    )
}

async fn update_visibility_policy_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<UpdateVisibilityPolicyRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            sdkwork_routes_mcp_shared::update_visibility_policy(
                state.service.as_ref(),
                write_ctx.tenant_id,
                write_ctx.organization_id,
                body.role_restriction_enabled,
                body.expected_version,
                write_ctx.operator_id,
            )
            .await
        }
        .await,
    )
}

async fn create_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<CreateServerRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_created_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            let owner_user_id = write_ctx.operator_id;
            let mut record = default_server_record(
                write_ctx,
                owner_user_id,
                body.server_key,
                body.name,
                body.transport,
                body.visibility.unwrap_or(McpVisibility::Tenant),
            );
            record.description = body.description;
            record.category_id = body.category_id;
            record.category_code = body.category_code;
            record.tags = body.tags;
            record.allowed_role_codes = normalize_allowed_role_codes(&body.allowed_role_codes);
            record.icon_ref = body.icon_ref;
            record.cover_ref = body.cover_ref.unwrap_or_default();
            record.screenshot_refs = body.screenshot_refs;
            ok_json(upsert_server(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

async fn update_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_key): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<UpdateServerRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let mut record = get_server(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                server_key.as_str(),
            )
            .await?
            .item;
            if let Some(value) = body.name {
                record.name = value;
            }
            if let Some(value) = body.description {
                record.description = Some(value);
            }
            if let Some(value) = body.transport {
                record.transport = value;
            }
            if let Some(value) = body.lifecycle_status {
                record.lifecycle_status = value;
            }
            if let Some(value) = body.visibility {
                record.visibility = value;
                record.data_scope = value.default_data_scope();
            }
            if let Some(value) = body.category_id {
                record.category_id = Some(value);
            }
            if let Some(value) = body.category_code {
                record.category_code = Some(value);
            }
            if let Some(value) = body.tags {
                record.tags = value;
            }
            if let Some(value) = body.allowed_role_codes {
                record.allowed_role_codes = normalize_allowed_role_codes(&value);
            }
            if let Some(value) = body.icon_ref {
                record.icon_ref = Some(value);
            }
            if let Some(value) = body.cover_ref {
                record.cover_ref = value;
            }
            if let Some(value) = body.screenshot_refs {
                record.screenshot_refs = value;
            }
            ok_json(upsert_server(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

async fn set_servers_status_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<SetServersStatusRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                set_servers_status(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    body.lifecycle_status,
                    body.category_code.as_deref(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn set_categories_status_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<SetCategoriesStatusRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                set_categories_status(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    body.lifecycle_status,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_categories_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                list_categories(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    &query,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_public_categories_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                list_public_categories(state.service.as_ref(), tenant_id, &query).await?,
            )
        }
        .await,
    )
}

async fn import_public_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(category_code): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                import_public_category(
                    state.service.as_ref(),
                    write_ctx.tenant_id,
                    write_ctx.organization_id,
                    write_ctx.operator_id,
                    category_code.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn retrieve_category_templates_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        retrieve_category_templates(state.service.as_ref()).await,
    )
}

async fn apply_category_template_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(template_code): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<sdkwork_mcp_contract::ApplyCategoryTemplateCommand>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            Ok::<_, sdkwork_routes_mcp_shared::ApiProblem>(
                apply_category_template(
                    state.service.as_ref(),
                    write_ctx.tenant_id,
                    write_ctx.organization_id,
                    write_ctx.operator_id,
                    template_code.as_str(),
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn retrieve_data_templates_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        retrieve_data_templates(state.service.as_ref()).await,
    )
}

async fn apply_data_template_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(template_code): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<sdkwork_mcp_contract::ApplyDataTemplateCommand>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            Ok::<_, sdkwork_routes_mcp_shared::ApiProblem>(
                apply_data_template(
                    state.service.as_ref(),
                    write_ctx.tenant_id,
                    write_ctx.organization_id,
                    write_ctx.operator_id,
                    template_code.as_str(),
                    body,
                )
                .await?,
            )
        }
        .await,
    )
}

fn resolve_write_context(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpBackendRequestContext>>,
    default_tenant_id: u64,
) -> EntityWriteContext {
    EntityWriteContext {
        tenant_id: resolve_request_tenant_id(ctx, context, default_tenant_id),
        organization_id: resolve_request_organization_id(ctx, context),
        operator_id: resolve_request_operator_id(ctx, context),
    }
}

/// Sub-resources are addressed by server id, so the parent must belong to the
/// authenticated organization before the tenant + server scoped child query
/// runs. A foreign or missing server is reported as not found.
async fn ensure_server_in_organization<R>(
    state: &BackendState<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
) -> Result<(), sdkwork_routes_mcp_shared::ApiProblem>
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    state
        .service
        .get_server_by_id(tenant_id, organization_id, server_id)
        .await
        .map(|_| ())
        .map_err(sdkwork_routes_mcp_shared::ApiProblem::from)
}

async fn upsert_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<UpsertCategoryRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_created_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            let mut record = category_record(
                write_ctx,
                body.category_code,
                body.name,
                body.description,
                body.parent_id.unwrap_or(0),
                body.sort_order.unwrap_or(0),
                body.icon_ref,
                body.tags,
                body.attributes,
            );
            if let Some(status) = body.lifecycle_status {
                record.lifecycle_status = status;
            }
            ok_json(upsert_category(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

async fn update_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(category_code): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<UpdateCategoryRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let command = McpCategoryUpdate {
                name: body.name,
                description: body.description,
                parent_id: body.parent_id,
                sort_order: body.sort_order,
                icon_ref: body.icon_ref,
                tags: body.tags,
                attributes: body.attributes,
                lifecycle_status: body.lifecycle_status,
            };
            ok_json(
                update_category(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    category_code.as_str(),
                    command,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn move_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(category_code): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<MoveCategoryRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                move_category(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    category_code.as_str(),
                    body.direction.into(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn delete_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_key): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            delete_server(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                server_key.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

async fn get_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(category_code): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                get_category(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    category_code.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn delete_category_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(category_code): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            delete_category(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                category_code.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

async fn list_connectors_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            ok_json(
                list_connectors(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    &query,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn upsert_connector_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<UpsertConnectorRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_created_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            ensure_server_in_organization(
                &state,
                write_ctx.tenant_id,
                write_ctx.organization_id,
                server_id,
            )
            .await?;
            let record = connector_record(
                write_ctx,
                server_id,
                body.connector_key,
                body.transport,
                body.endpoint_url,
                body.command_ref,
                body.args_json.unwrap_or_else(|| "[]".to_string()),
                body.env_schema_json.unwrap_or_else(|| "{}".to_string()),
                body.auth_type.unwrap_or(McpAuthKind::None),
                body.secret_ref,
                body.timeout_ms.unwrap_or(30_000),
                body.retry_policy_json.unwrap_or_else(|| "{}".to_string()),
                body.publish_status.unwrap_or(McpPublishStatus::Draft),
                body.lifecycle_status.unwrap_or(McpLifecycleStatus::Draft),
            );
            ok_json(upsert_connector(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

async fn delete_connector_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((server_id, connector_key)): Path<(u64, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            delete_connector(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                server_id,
                connector_key.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

async fn get_connector_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((server_id, connector_key)): Path<(u64, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            ok_json(
                get_connector(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    connector_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

/// Admin tool collection read for one server.
///
/// Reuses the shared listing (tenant + server scoped, store-ordered, keyword
/// filtered and paginated) with the unscoped admin view: `None` keeps drafts
/// and every visibility lane readable, exactly like `getTool` on this surface.
///
/// The optional `include_disabled` switch is admin-only: omitted or `false` it
/// reproduces the app-facing enabled-only listing, while `true` also returns the
/// disabled tools an operator manages. Pagination, ordering and the `q` keyword
/// are unchanged, so the app contract never needs the parameter.
async fn list_tools_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    Query(query): Query<McpAdminToolListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            query.validate()?;
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            ok_json(
                list_tools(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    None,
                    &query.list,
                    query.include_disabled(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn get_tool_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((server_id, tool_key)): Path<(u64, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            ok_json(
                get_tool(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    None,
                    tool_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn delete_tool_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((server_id, tool_key)): Path<(u64, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            delete_tool(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                server_id,
                tool_key.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

/// Admin resource collection read for one server; same shared listing and
/// unscoped admin view as [`list_tools_handler`].
///
/// The optional `include_disabled` switch is admin-only: omitted or `false` it
/// reproduces the app-facing enabled-only listing, while `true` also returns the
/// disabled resources an operator manages. Pagination, ordering and the `q`
/// keyword are unchanged, so the app contract never needs the parameter.
async fn list_resources_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    Query(query): Query<McpAdminResourceListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            query.validate()?;
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            ok_json(
                list_resources(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    None,
                    &query.list,
                    query.include_disabled(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn get_resource_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((server_id, resource_key)): Path<(u64, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            ok_json(
                get_resource(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    None,
                    resource_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn delete_resource_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((server_id, resource_key)): Path<(u64, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            delete_resource(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                server_id,
                resource_key.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

/// Admin prompt collection read for one server; same shared listing and
/// unscoped admin view as [`list_tools_handler`].
///
/// The optional `include_disabled` switch is admin-only: omitted or `false` it
/// reproduces the app-facing enabled-only listing, while `true` also returns the
/// disabled prompts an operator manages. Pagination, ordering and the `q`
/// keyword are unchanged, so the app contract never needs the parameter.
async fn list_prompts_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    Query(query): Query<McpAdminPromptListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            query.validate()?;
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            ok_json(
                list_prompts(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    None,
                    &query.list,
                    query.include_disabled(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn get_prompt_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((server_id, prompt_key)): Path<(u64, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            ok_json(
                get_prompt(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    None,
                    prompt_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn delete_prompt_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((server_id, prompt_key)): Path<(u64, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ensure_server_in_organization(&state, tenant_id, organization_id, server_id).await?;
            delete_prompt(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                server_id,
                prompt_key.as_str(),
            )
            .await?;
            Ok(())
        }
        .await,
    )
}

async fn upsert_tool_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<UpsertToolRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_created_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            ensure_server_in_organization(
                &state,
                write_ctx.tenant_id,
                write_ctx.organization_id,
                server_id,
            )
            .await?;
            let record = tool_record(
                write_ctx,
                server_id,
                body.connector_id,
                body.tool_key,
                body.name,
                body.description,
                body.input_schema_json.unwrap_or_else(|| "{}".to_string()),
                body.output_schema_json.unwrap_or_else(|| "{}".to_string()),
                body.risk_level.unwrap_or_else(|| "low".to_string()),
                body.requires_approval.unwrap_or(false),
                body.enabled.unwrap_or(true),
                body.sort_weight.unwrap_or(0),
            );
            ok_json(upsert_tool(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

async fn upsert_resource_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<UpsertResourceRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_created_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            ensure_server_in_organization(
                &state,
                write_ctx.tenant_id,
                write_ctx.organization_id,
                server_id,
            )
            .await?;
            let record = resource_record(
                write_ctx,
                server_id,
                body.connector_id,
                body.resource_key,
                body.uri,
                body.name,
                body.description,
                body.mime_type,
                body.enabled.unwrap_or(true),
            );
            ok_json(upsert_resource(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

async fn upsert_prompt_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<UpsertPromptRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_created_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            ensure_server_in_organization(
                &state,
                write_ctx.tenant_id,
                write_ctx.organization_id,
                server_id,
            )
            .await?;
            let record = prompt_record(
                write_ctx,
                server_id,
                body.connector_id,
                body.prompt_key,
                body.name,
                body.description,
                body.arguments_schema_json
                    .unwrap_or_else(|| "[]".to_string()),
                body.enabled.unwrap_or(true),
            );
            ok_json(upsert_prompt(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

/// Admin invocation audit: the tenant-wide view on purpose, so an operator can
/// see every user's rows. The `None` scope is what keeps the shared list
/// unscoped; only the application surface narrows invocations to their owner.
async fn list_invocations_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<McpInvocationListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                list_invocations(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    None,
                    &query,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn append_invocation_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(body): Json<AppendInvocationRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_created_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            ensure_server_in_organization(
                &state,
                write_ctx.tenant_id,
                write_ctx.organization_id,
                body.server_id,
            )
            .await?;
            let user_id = write_ctx.operator_id;
            let record = invocation_record(
                write_ctx,
                user_id,
                body.server_id,
                body.connector_id,
                body.invocation_kind,
                body.target_key,
                body.request_id,
                body.trace_id,
                body.idempotency_key,
                body.request_json.unwrap_or_else(|| "{}".to_string()),
                body.response_json,
                body.status.unwrap_or_else(|| "success".to_string()),
                body.error_message,
                body.duration_ms,
            );
            ok_json(append_invocation(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

async fn list_public_featured_shelves_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<FeaturedShelfListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let scope = mcp_featured_scope(query.scope.as_deref())?;
            list_featured_shelves_admin(
                state.service.as_ref(),
                tenant_id,
                0,
                scope,
                &query.pagination,
            )
            .await
        }
        .await,
    )
}

async fn import_public_featured_shelf_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path(shelf_code): Path<String>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                import_public_featured_shelf(
                    state.service.as_ref(),
                    write_ctx.tenant_id,
                    write_ctx.organization_id,
                    write_ctx.operator_id,
                    "mcp",
                    shelf_code.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

/// Curated MCP shelf listing.
///
/// The unified featured route names the catalog with `?scope=mcp`; a missing
/// scope defaults to the MCP catalog and any other value is rejected instead of
/// silently serving an empty page.
async fn list_featured_shelves_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Query(query): Query<FeaturedShelfListQuery>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let scope = mcp_featured_scope(query.scope.as_deref())?;
            list_featured_shelves_admin(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                scope,
                &query.pagination,
            )
            .await
        }
        .await,
    )
}

/// Place or replace one curated shelf and its whole member set.
///
/// The path names the shelf, so the body cannot redirect the write to another
/// one: when the body repeats `scope` or `shelfCode`, both must agree.
async fn upsert_featured_shelf_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((scope, shelf_code)): Path<(String, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
    Json(mut body): Json<UpsertFeaturedShelfCommand>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            let scope = mcp_featured_scope(Some(scope.as_str()))?;
            if !body.scope.trim().is_empty() && body.scope.trim() != scope {
                return Err(sdkwork_routes_mcp_shared::ApiProblem::bad_request(
                    "scope in the body must match the path".to_string(),
                ));
            }
            if body.shelf_code.trim().is_empty() {
                body.shelf_code = shelf_code.clone();
            } else if body.shelf_code.trim() != shelf_code {
                return Err(sdkwork_routes_mcp_shared::ApiProblem::bad_request(
                    "shelfCode in the body must match the path".to_string(),
                ));
            }
            body.scope = scope.to_string();
            body.shelf_code = shelf_code;
            upsert_featured_shelf(
                state.service.as_ref(),
                write_ctx.tenant_id,
                write_ctx.organization_id,
                write_ctx.operator_id,
                body,
            )
            .await
        }
        .await,
    )
}

/// Remove one curated shelf and its members. A missing shelf is a `204` no-op.
async fn delete_featured_shelf_handler<R>(
    ctx: WebRequestContext,
    State(state): State<BackendState<R>>,
    _headers: HeaderMap,
    Path((scope, shelf_code)): Path<(String, String)>,
    context: Option<Extension<McpBackendRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_no_content(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let scope = mcp_featured_scope(Some(scope.as_str()))?;
            delete_featured_shelf(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                scope,
                shelf_code.as_str(),
            )
            .await
        }
        .await,
    )
}

pub fn build_router<R>(service: Arc<McpService<R>>, default_tenant_id: u64) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    router(BackendState {
        service,
        default_tenant_id,
        readiness: None,
    })
}

pub fn build_router_with_readiness<R>(
    service: Arc<McpService<R>>,
    default_tenant_id: u64,
    pool: PgPool,
) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    router(BackendState {
        service,
        default_tenant_id,
        readiness: Some(DbReadinessCheck::new(pool)),
    })
}

pub async fn build_router_with_web_framework_from_env<R>(
    service: Arc<McpService<R>>,
    default_tenant_id: u64,
    pool: PgPool,
) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    wrap_router_with_web_framework_from_env(build_router_with_readiness(
        service,
        default_tenant_id,
        pool,
    ))
    .await
}

pub fn gateway_route_manifest() -> HttpRouteManifest {
    backend_route_manifest()
}

pub async fn gateway_mount_business<R>(
    service: Arc<McpService<R>>,
    default_tenant_id: u64,
) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    wrap_router_with_web_framework_from_env(business_router(BackendState {
        service,
        default_tenant_id,
        readiness: None,
    }))
    .await
}

pub async fn gateway_mount<R>(
    service: Arc<McpService<R>>,
    default_tenant_id: u64,
    pool: PgPool,
) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    build_router_with_web_framework_from_env(service, default_tenant_id, pool).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use sdkwork_intelligence_mcp_service::{FeaturedShelfMemberCommand, InMemoryMcpRepository};
    use sdkwork_routes_mcp_shared::SdkWorkListQuery;
    use sdkwork_web_core::{ServerRequestId, WebApiSurface, WebAuthMode, WebTransportFacts};

    const TENANT_ID: u64 = 100_001;

    fn request_context() -> WebRequestContext {
        WebRequestContext {
            request_id: ServerRequestId("mcp-featured-backend-test".to_owned()),
            api_surface: WebApiSurface::BackendApi,
            auth_mode: WebAuthMode::DualToken,
            principal: None,
            transport: WebTransportFacts {
                path: "/backend/v3/api/mcp/featured_shelves".to_owned(),
                method: "GET".to_owned(),
                auth_token_present: true,
                access_token_present: true,
                api_key_present: false,
                ingress_token_present: false,
                oauth_bearer_present: false,
                agent_token_present: false,
            },
            locale: None,
            client_kind: None,
            operation: None,
            trace_id: Some("mcp-featured-trace".to_owned()),
            idempotency_key: None,
        }
    }

    fn state() -> BackendState<InMemoryMcpRepository> {
        BackendState {
            service: Arc::new(McpService::new(InMemoryMcpRepository::new())),
            default_tenant_id: TENANT_ID,
            readiness: None,
        }
    }

    fn command(kind: &str, members: &[&str]) -> UpsertFeaturedShelfCommand {
        UpsertFeaturedShelfCommand {
            scope: "mcp".to_string(),
            shelf_code: "editor-picks".to_string(),
            kind: kind.to_string(),
            title: "Editor picks".to_string(),
            description: None,
            title_locales: serde_json::json!({}),
            description_locales: serde_json::json!({}),
            artwork_url: None,
            sort_order: 10,
            visibility: Some("public".to_string()),
            allowed_role_codes: Vec::new(),
            members: members
                .iter()
                .enumerate()
                .map(|(index, key)| FeaturedShelfMemberCommand {
                    item_key: (*key).to_string(),
                    sort_order: i32::try_from(index).unwrap_or(0) * 10,
                    install_with_collection: true,
                    display_name: None,
                    display_description: None,
                })
                .collect(),
        }
    }

    async fn json_body(response: Response) -> serde_json::Value {
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("read response body");
        serde_json::from_slice(&bytes).expect("response body is JSON")
    }

    fn admin_server(
        repository: &InMemoryMcpRepository,
        tenant_id: u64,
        organization_id: u64,
        id: u64,
        key: &str,
        lifecycle_status: McpLifecycleStatus,
    ) {
        let mut record = sdkwork_routes_mcp_shared::record_builders::server_record(
            sdkwork_routes_mcp_shared::record_builders::EntityWriteContext {
                tenant_id,
                organization_id,
                operator_id: 1,
            },
            1,
            key.to_string(),
            key.to_string(),
            McpTransportKind::Http,
            McpVisibility::Organization,
        );
        record.id = id;
        record.lifecycle_status = lifecycle_status;
        repository.seed_server(record);
    }

    /// The summary handler reads the resolved tenant/organization from the
    /// request context, aggregates every matching row for that lane, and
    /// serializes the three counters as decimal strings inside the standard
    /// envelope. A request without the resolved organization stays in the
    /// tenant-global `0` lane instead of widening to every organization.
    #[tokio::test]
    async fn summarize_servers_handler_uses_the_resolved_scope_and_list_filters() {
        let repository = InMemoryMcpRepository::new();
        for (id, key, status) in [
            (1, "org42-active-1", McpLifecycleStatus::Active),
            (2, "org42-active-2", McpLifecycleStatus::Active),
            (3, "org42-active-3", McpLifecycleStatus::Active),
            (4, "org42-disabled-1", McpLifecycleStatus::Disabled),
        ] {
            admin_server(&repository, TENANT_ID, 42, id, key, status);
        }
        admin_server(
            &repository,
            TENANT_ID,
            0,
            5,
            "tenant-global-active",
            McpLifecycleStatus::Active,
        );
        admin_server(
            &repository,
            TENANT_ID,
            42,
            6,
            "org42-deleted",
            McpLifecycleStatus::Deleted,
        );
        let state = BackendState {
            service: Arc::new(McpService::new(repository)),
            default_tenant_id: TENANT_ID,
            readiness: None,
        };

        let scoped = summarize_servers_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            Query(McpAdminServerSummaryQuery::default()),
            Some(Extension(McpBackendRequestContext {
                tenant_id: TENANT_ID,
                organization_id: 42,
                operator_id: Some(7),
            })),
        )
        .await;
        assert_eq!(scoped.status(), StatusCode::OK);
        let scoped_body = json_body(scoped).await;
        assert_eq!(scoped_body["code"], 0);
        assert_eq!(
            scoped_body["data"],
            serde_json::json!({ "total": "4", "active": "3", "disabled": "1" })
        );
        assert_eq!(
            scoped_body["data"]
                .as_object()
                .expect("summary data is an object")
                .len(),
            3,
            "the data object carries exactly total, active and disabled"
        );

        let disabled = summarize_servers_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            Query(McpAdminServerSummaryQuery {
                lifecycle_status: Some("disabled".to_string()),
                ..Default::default()
            }),
            Some(Extension(McpBackendRequestContext {
                tenant_id: TENANT_ID,
                organization_id: 42,
                operator_id: Some(7),
            })),
        )
        .await;
        assert_eq!(disabled.status(), StatusCode::OK);
        let disabled_body = json_body(disabled).await;
        assert_eq!(
            disabled_body["data"],
            serde_json::json!({ "total": "1", "active": "0", "disabled": "1" })
        );

        // No resolved organization: the tenant-global `0` lane only.
        let unscoped = summarize_servers_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state),
            HeaderMap::new(),
            Query(McpAdminServerSummaryQuery::default()),
            None,
        )
        .await;
        assert_eq!(unscoped.status(), StatusCode::OK);
        let unscoped_body = json_body(unscoped).await;
        assert_eq!(
            unscoped_body["data"],
            serde_json::json!({ "total": "1", "active": "1", "disabled": "0" })
        );
    }

    fn shelf_path() -> Path<(String, String)> {
        Path(("mcp".to_string(), "editor-picks".to_string()))
    }

    fn list_query() -> Query<FeaturedShelfListQuery> {
        Query(FeaturedShelfListQuery {
            pagination: SdkWorkListQuery::default(),
            scope: Some("mcp".to_string()),
        })
    }

    /// Mounting the business router registers the featured-shelf GET/PUT/DELETE
    /// routes next to the catalog routes; axum panics on an overlapping method
    /// route, so constructing the router is the regression guard for the
    /// featured-shelf path carrying both PUT and DELETE.
    #[test]
    fn featured_routes_mount_without_overlapping_paths() {
        let service = Arc::new(McpService::new(InMemoryMcpRepository::new()));
        let _router = business_router(BackendState {
            service,
            default_tenant_id: 1,
            readiness: None,
        });
    }

    /// The full curation contract over the HTTP layer: a single-item shelf with
    /// two members is rejected, a collection keeps its member order, a repeated
    /// PUT replaces the set without duplicating the shelf, and DELETE removes the
    /// shelf and its members with a `204`.
    #[tokio::test]
    async fn featured_shelf_put_is_validated_idempotent_and_cascades_on_delete() {
        let state = state();

        let rejected = upsert_featured_shelf_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            shelf_path(),
            None,
            Json(command("item", &["mcp.demo.alpha", "mcp.demo.beta"])),
        )
        .await;
        assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);

        let placed = upsert_featured_shelf_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            shelf_path(),
            None,
            Json(command(
                "collection",
                &["mcp.demo.beta", "mcp.demo.gamma", "mcp.demo.alpha"],
            )),
        )
        .await;
        assert_eq!(placed.status(), StatusCode::OK);
        let placed_body = json_body(placed).await;
        let shelf_id = placed_body["data"]["item"]["id"]
            .as_str()
            .expect("shelf id is a string")
            .to_string();
        assert_eq!(
            placed_body["data"]["item"]["items"]
                .as_array()
                .expect("items array")
                .iter()
                .map(|item| item["itemKey"].as_str().expect("item key"))
                .collect::<Vec<_>>(),
            ["mcp.demo.beta", "mcp.demo.gamma", "mcp.demo.alpha"],
            "the request order (its sortOrder values) is the curation order"
        );

        let replacement = upsert_featured_shelf_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            shelf_path(),
            None,
            Json(command("collection", &["mcp.demo.beta"])),
        )
        .await;
        assert_eq!(replacement.status(), StatusCode::OK);
        let replacement_body = json_body(replacement).await;
        assert_eq!(replacement_body["data"]["item"]["id"], shelf_id);
        assert_eq!(
            replacement_body["data"]["item"]["items"]
                .as_array()
                .expect("items array")
                .len(),
            1
        );

        let listed = list_featured_shelves_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            list_query(),
            None,
        )
        .await;
        assert_eq!(listed.status(), StatusCode::OK);
        let listed_body = json_body(listed).await;
        assert_eq!(
            listed_body["data"]["items"]
                .as_array()
                .expect("items array")
                .len(),
            1
        );
        assert_eq!(listed_body["data"]["items"][0]["shelfCode"], "editor-picks");

        let removed = delete_featured_shelf_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            shelf_path(),
            None,
        )
        .await;
        assert_eq!(removed.status(), StatusCode::NO_CONTENT);

        let after_delete = list_featured_shelves_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state),
            HeaderMap::new(),
            list_query(),
            None,
        )
        .await;
        let after_body = json_body(after_delete).await;
        assert_eq!(
            after_body["data"]["items"]
                .as_array()
                .expect("items array")
                .len(),
            0
        );
    }

    /// A scope this store does not own is rejected before the store is touched,
    /// instead of silently serving an empty MCP page.
    #[tokio::test]
    async fn featured_shelf_read_rejects_a_foreign_scope() {
        let response = list_featured_shelves_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state()),
            HeaderMap::new(),
            Query(FeaturedShelfListQuery {
                pagination: SdkWorkListQuery::default(),
                scope: Some("skill".to_string()),
            }),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    /// Int64 identity references cross the wire as decimal strings
    /// (`API_SPEC.md` §13.6); seeded connector ids past 2^53 cannot be sent
    /// as JSON numbers. The legacy numeric form still parses for small ids.
    #[test]
    fn upsert_requests_accept_int64_string_ids() {
        let tool: UpsertToolRequest = serde_json::from_str(
            r#"{"connector_id":"538000000000000010","tool_key":"north.search","name":"North search"}"#,
        )
        .expect("string connector_id parses");
        assert_eq!(tool.connector_id, 538000000000000010);

        let legacy: UpsertToolRequest = serde_json::from_str(
            r#"{"connector_id":21,"tool_key":"north.search","name":"North search"}"#,
        )
        .expect("legacy numeric connector_id still parses");
        assert_eq!(legacy.connector_id, 21);

        let invocation: AppendInvocationRequest = serde_json::from_str(
            r#"{"server_id":"535000000000000010","connector_id":null,"invocation_kind":"tool","target_key":"north.search"}"#,
        )
        .expect("string server_id parses");
        assert_eq!(invocation.server_id, 535000000000000010);
        assert_eq!(invocation.connector_id, None);
    }

    #[test]
    fn verified_principal_scope_wins_over_an_injected_backend_context() {
        let mut ctx = request_context();
        ctx.principal = Some(
            sdkwork_web_core::WebRequestPrincipal::builder()
                .tenant_id("100002")
                .organization_id(Some("42".to_owned()))
                .user_id("77")
                .app_id("sdkwork-mcp")
                .build(),
        );
        let stale = Extension(McpBackendRequestContext {
            tenant_id: 1,
            organization_id: 9,
            operator_id: Some(8),
        });
        assert_eq!(resolve_request_tenant_id(&ctx, Some(&stale), 7), 100_002);
        assert_eq!(resolve_request_organization_id(&ctx, Some(&stale)), 42);
        let write = resolve_write_context(&ctx, Some(&stale), 7);
        assert_eq!(write.tenant_id, 100_002);
        assert_eq!(write.organization_id, 42);
        assert_eq!(write.operator_id, 77);

        let tenant_ctx = request_context();
        let internal = Extension(McpBackendRequestContext {
            tenant_id: 5,
            organization_id: 17,
            operator_id: None,
        });
        assert_eq!(resolve_request_tenant_id(&tenant_ctx, Some(&internal), 7), 5);
        assert_eq!(resolve_request_organization_id(&tenant_ctx, Some(&internal)), 17);
        assert_eq!(resolve_request_organization_id(&tenant_ctx, None), 0);
    }

    #[tokio::test]
    async fn create_server_uses_the_verified_principal_scope_and_operator() {
        let state = state();
        let mut ctx = request_context();
        ctx.principal = Some(
            sdkwork_web_core::WebRequestPrincipal::builder()
                .tenant_id(&TENANT_ID.to_string())
                .organization_id(Some("42".to_owned()))
                .user_id("77")
                .app_id("sdkwork-mcp")
                .build(),
        );
        let stale = Extension(McpBackendRequestContext {
            tenant_id: 1,
            organization_id: 9,
            operator_id: Some(8),
        });
        let response = create_server_handler::<InMemoryMcpRepository>(
            ctx,
            State(state.clone()),
            HeaderMap::new(),
            Some(stale),
            Json(CreateServerRequest {
                server_key: "mcp.principal".to_string(),
                name: "Principal server".to_string(),
                description: None,
                transport: McpTransportKind::Http,
                visibility: Some(McpVisibility::Organization),
                category_id: None,
                category_code: None,
                tags: Vec::new(),
                allowed_role_codes: Vec::new(),
                icon_ref: None,
                cover_ref: None,
                screenshot_refs: Vec::new(),
            }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let saved = state
            .service
            .get_server(TENANT_ID, 42, "mcp.principal")
            .await
            .expect("the verified principal lane owns the created server");
        assert_eq!(saved.organization_id, 42);
        assert_eq!(saved.owner_user_id, 77);
        assert_eq!(saved.created_by, 77);
        assert_eq!(saved.updated_by, 77);
    }

    #[tokio::test]
    async fn child_admin_routes_bind_children_to_the_resolved_organization_lane() {
        let repository = InMemoryMcpRepository::new();
        admin_server(
            &repository,
            TENANT_ID,
            0,
            101,
            "mcp.org-zero",
            McpLifecycleStatus::Active,
        );
        admin_server(
            &repository,
            TENANT_ID,
            42,
            102,
            "mcp.org-forty-two",
            McpLifecycleStatus::Active,
        );
        let service = Arc::new(McpService::new(repository));
        let zero_ctx = sdkwork_routes_mcp_shared::record_builders::EntityWriteContext {
            tenant_id: TENANT_ID,
            organization_id: 0,
            operator_id: 5,
        };
        let org_ctx = sdkwork_routes_mcp_shared::record_builders::EntityWriteContext {
            tenant_id: TENANT_ID,
            organization_id: 42,
            operator_id: 7,
        };

        let zero_connector = service
            .upsert_connector(connector_record(
                zero_ctx,
                101,
                "north-zero".to_string(),
                McpTransportKind::Http,
                Some("https://org-zero.invalid/north".to_string()),
                None,
                "[]".to_string(),
                "{}".to_string(),
                McpAuthKind::None,
                None,
                30_000,
                "{}".to_string(),
                McpPublishStatus::Published,
                McpLifecycleStatus::Active,
            ))
            .await
            .expect("seed tenant-level connector");
        let org_connector = service
            .upsert_connector(connector_record(
                org_ctx,
                102,
                "north-42".to_string(),
                McpTransportKind::Http,
                Some("https://org-42.invalid/north".to_string()),
                None,
                "[]".to_string(),
                "{}".to_string(),
                McpAuthKind::None,
                None,
                30_000,
                "{}".to_string(),
                McpPublishStatus::Published,
                McpLifecycleStatus::Active,
            ))
            .await
            .expect("seed organization connector");
        service
            .upsert_tool(tool_record(
                zero_ctx,
                101,
                zero_connector.id,
                "north.search".to_string(),
                "Tenant-level tool".to_string(),
                None,
                "{}".to_string(),
                "{}".to_string(),
                "low".to_string(),
                false,
                true,
                0,
            ))
            .await
            .expect("seed tenant-level tool");
        service
            .upsert_tool(tool_record(
                org_ctx,
                102,
                org_connector.id,
                "north.search".to_string(),
                "Organization tool".to_string(),
                None,
                "{}".to_string(),
                "{}".to_string(),
                "low".to_string(),
                false,
                true,
                0,
            ))
            .await
            .expect("seed organization tool");
        service
            .upsert_resource(resource_record(
                zero_ctx,
                101,
                zero_connector.id,
                "north.docs".to_string(),
                "https://org-zero.invalid/docs".to_string(),
                "Tenant-level docs".to_string(),
                None,
                None,
                true,
            ))
            .await
            .expect("seed tenant-level resource");
        service
            .upsert_resource(resource_record(
                org_ctx,
                102,
                org_connector.id,
                "north.docs".to_string(),
                "https://org-42.invalid/docs".to_string(),
                "Organization docs".to_string(),
                None,
                None,
                true,
            ))
            .await
            .expect("seed organization resource");
        service
            .upsert_prompt(prompt_record(
                zero_ctx,
                101,
                zero_connector.id,
                "north.summarize".to_string(),
                "Tenant-level prompt".to_string(),
                None,
                "[]".to_string(),
                true,
            ))
            .await
            .expect("seed tenant-level prompt");
        service
            .upsert_prompt(prompt_record(
                org_ctx,
                102,
                org_connector.id,
                "north.summarize".to_string(),
                "Organization prompt".to_string(),
                None,
                "[]".to_string(),
                true,
            ))
            .await
            .expect("seed organization prompt");

        let state = BackendState {
            service,
            default_tenant_id: TENANT_ID,
            readiness: None,
        };
        let org_extension = Some(Extension(McpBackendRequestContext {
            tenant_id: TENANT_ID,
            organization_id: 42,
            operator_id: Some(7),
        }));
        let zero_extension = Some(Extension(McpBackendRequestContext {
            tenant_id: TENANT_ID,
            organization_id: 0,
            operator_id: Some(5),
        }));

        let connectors = list_connectors_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            Path(102),
            Query(SdkWorkListQuery::default()),
            org_extension.clone(),
        )
        .await;
        assert_eq!(connectors.status(), StatusCode::OK);
        let connectors_body = json_body(connectors).await;
        assert_eq!(
            connectors_body["data"]["items"][0]["connector_key"],
            "north-42"
        );
        assert_eq!(connectors_body["data"]["pageInfo"]["totalItems"], "1");

        let tools = list_tools_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            Path(102),
            Query(McpAdminToolListQuery {
                list: SdkWorkListQuery::default(),
                include_disabled: Some(true),
            }),
            org_extension.clone(),
        )
        .await;
        assert_eq!(tools.status(), StatusCode::OK);
        let tools_body = json_body(tools).await;
        assert_eq!(tools_body["data"]["items"][0]["name"], "Organization tool");

        let zero_tools = list_tools_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            Path(101),
            Query(McpAdminToolListQuery {
                list: SdkWorkListQuery::default(),
                include_disabled: Some(true),
            }),
            zero_extension,
        )
        .await;
        assert_eq!(zero_tools.status(), StatusCode::OK);
        let zero_tools_body = json_body(zero_tools).await;
        assert_eq!(
            zero_tools_body["data"]["items"][0]["name"],
            "Tenant-level tool"
        );

        let foreign_server = get_tool_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            Path((101, "north.search".to_string())),
            org_extension.clone(),
        )
        .await;
        assert_eq!(foreign_server.status(), StatusCode::NOT_FOUND);

        let denied_delete = delete_tool_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state.clone()),
            HeaderMap::new(),
            Path((101, "north.search".to_string())),
            org_extension,
        )
        .await;
        assert_eq!(denied_delete.status(), StatusCode::NOT_FOUND);
        let remaining = state
            .service
            .get_tool(TENANT_ID, 0, 101, "north.search")
            .await
            .expect("foreign delete leaves the tenant-level tool intact");
        assert_eq!(remaining.name, "Tenant-level tool");
    }
}
