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
use sdkwork_intelligence_mcp_service::{McpCategoryMoveDirection, McpCategoryUpdate, McpService};
use sdkwork_mcp_contract::{
    normalize_allowed_role_codes, McpAuthKind, McpInvocationKind, McpLifecycleStatus,
    McpPublishStatus, McpTransportKind, McpVisibility,
};
use sdkwork_routes_mcp_shared::record_builders::{
    category_record, connector_record, invocation_record, prompt_record, resource_record,
    tool_record, EntityWriteContext,
};
use sdkwork_web_core::{HttpRouteManifest, WebRequestContext};
use serde::Deserialize;
use sqlx::PgPool;

pub use handlers::{
    append_invocation, default_server_record, delete_category, delete_connector, delete_prompt,
    delete_resource, delete_server, delete_tool, finish_api_json, get_category, get_connector,
    get_prompt, get_resource, get_server, get_tool, list_categories, list_connectors,
    list_invocations, list_prompts, list_resources, list_servers, list_tools, move_category,
    ok_json, resolve_tenant_id, update_category, upsert_category, upsert_connector, upsert_prompt,
    upsert_resource, upsert_server, upsert_tool, McpAdminPromptListQuery,
    McpAdminResourceListQuery, McpAdminToolListQuery, McpInvocationListQuery, SdkWorkListQuery,
    SharedMcpService,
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
    category_id: Option<u64>,
    category_code: Option<String>,
    tags: Vec<String>,
    #[serde(default)]
    allowed_role_codes: Vec<String>,
    icon_ref: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UpdateServerRequest {
    name: Option<String>,
    description: Option<String>,
    transport: Option<McpTransportKind>,
    visibility: Option<McpVisibility>,
    category_id: Option<u64>,
    category_code: Option<String>,
    tags: Option<Vec<String>>,
    /// Full replacement list; omitted leaves the assignment unchanged.
    allowed_role_codes: Option<Vec<String>>,
    icon_ref: Option<String>,
    lifecycle_status: Option<McpLifecycleStatus>,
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
/// form (`123`) for category references, so old admin clients keep working
/// while the OpenAPI/SDK contract moves to the platform int64-string shape.
mod optional_u64_string {
    use serde::{Deserialize, Deserializer};

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Option::<serde_json::Value>::deserialize(deserializer)?;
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
                .ok_or_else(|| serde::de::Error::custom("parent_id must be an unsigned integer")),
            _ => Err(serde::de::Error::custom(
                "parent_id must be a decimal string or an unsigned integer",
            )),
        }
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
    connector_id: u64,
    prompt_key: String,
    name: String,
    description: Option<String>,
    arguments_schema_json: Option<String>,
    enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct AppendInvocationRequest {
    server_id: u64,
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
        .route(paths::ADMIN_CATEGORY_UPSERT, post(upsert_category_handler))
        .route(paths::ADMIN_CATEGORY_GET, get(get_category_handler))
        .route(paths::ADMIN_CATEGORY_UPDATE, patch(update_category_handler))
        .route(
            paths::ADMIN_CATEGORY_DELETE,
            delete(delete_category_handler),
        )
        .route(paths::ADMIN_CATEGORY_MOVE, post(move_category_handler))
        .route(paths::ADMIN_SERVERS_LIST, get(list_servers_handler))
        .route(
            paths::ADMIN_VISIBILITY_POLICY,
            get(get_visibility_policy_handler).put(update_visibility_policy_handler),
        )
        .route(paths::ADMIN_SERVER_CREATE, post(create_server_handler))
        .route(paths::ADMIN_SERVER_UPDATE, put(update_server_handler))
        .route(paths::ADMIN_SERVER_DELETE, delete(delete_server_handler))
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
    if let Some(extension) = context {
        return extension.0.tenant_id;
    }
    sdkwork_routes_mcp_shared::resolve_tenant_id_from_context(ctx, default_tenant_id)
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
            ok_json(list_servers(state.service.as_ref(), tenant_id, &query).await?)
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
            sdkwork_routes_mcp_shared::get_visibility_policy(
                state.service.as_ref(),
                tenant_id,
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
            let write_ctx =
                resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            sdkwork_routes_mcp_shared::update_visibility_policy(
                state.service.as_ref(),
                write_ctx.tenant_id,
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
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            let owner_user_id = context
                .as_ref()
                .and_then(|value| value.0.operator_id)
                .unwrap_or(0);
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
            let mut record = get_server(state.service.as_ref(), tenant_id, server_key.as_str())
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
            ok_json(upsert_server(state.service.as_ref(), record).await?)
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
            ok_json(list_categories(state.service.as_ref(), tenant_id, &query).await?)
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
        operator_id: context.and_then(|value| value.0.operator_id).unwrap_or(0),
    }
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
    finish_api_json(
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
            ok_json(
                move_category(
                    state.service.as_ref(),
                    tenant_id,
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
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(delete_server(state.service.as_ref(), tenant_id, server_key.as_str()).await?)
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
            ok_json(get_category(state.service.as_ref(), tenant_id, category_code.as_str()).await?)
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
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                delete_category(state.service.as_ref(), tenant_id, category_code.as_str()).await?,
            )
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
            ok_json(list_connectors(state.service.as_ref(), tenant_id, server_id, &query).await?)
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
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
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
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                delete_connector(
                    state.service.as_ref(),
                    tenant_id,
                    server_id,
                    connector_key.as_str(),
                )
                .await?,
            )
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
            ok_json(
                get_connector(
                    state.service.as_ref(),
                    tenant_id,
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
            ok_json(
                list_tools(
                    state.service.as_ref(),
                    tenant_id,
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
            ok_json(
                get_tool(
                    state.service.as_ref(),
                    tenant_id,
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
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                delete_tool(
                    state.service.as_ref(),
                    tenant_id,
                    server_id,
                    tool_key.as_str(),
                )
                .await?,
            )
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
            ok_json(
                list_resources(
                    state.service.as_ref(),
                    tenant_id,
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
            ok_json(
                get_resource(
                    state.service.as_ref(),
                    tenant_id,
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
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                delete_resource(
                    state.service.as_ref(),
                    tenant_id,
                    server_id,
                    resource_key.as_str(),
                )
                .await?,
            )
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
            ok_json(
                list_prompts(
                    state.service.as_ref(),
                    tenant_id,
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
            ok_json(
                get_prompt(
                    state.service.as_ref(),
                    tenant_id,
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
    finish_api_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                delete_prompt(
                    state.service.as_ref(),
                    tenant_id,
                    server_id,
                    prompt_key.as_str(),
                )
                .await?,
            )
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
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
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
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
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
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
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
            ok_json(list_invocations(state.service.as_ref(), tenant_id, None, &query).await?)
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
    finish_api_json(
        &ctx,
        async {
            let write_ctx = resolve_write_context(&ctx, context.as_ref(), state.default_tenant_id);
            let user_id = context
                .as_ref()
                .and_then(|value| value.0.operator_id)
                .unwrap_or(0);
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
