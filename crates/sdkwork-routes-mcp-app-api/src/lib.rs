use std::sync::Arc;

mod handlers;
mod health;
pub mod http_route_manifest;
mod paths;
mod ports;
mod web_bootstrap;

use axum::{
    extract::{Extension, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use sdkwork_intelligence_mcp_service::McpService;
use sdkwork_mcp_contract::{
    McpAuthKind, McpCatalogEntryRecord, McpLifecycleStatus, McpPublishStatus, McpServerRecord,
    McpTransportKind, McpVisibility,
};
use sdkwork_routes_mcp_shared::record_builders::{
    connector_record, server_record, EntityWriteContext,
};
use sdkwork_routes_mcp_shared::{
    delete_connector, delete_server, list_owned_servers, upsert_connector, upsert_server,
    ApiProblem,
};
use sdkwork_routes_mcp_shared::{
    list_featured_shelves, mcp_featured_scope, FeaturedShelfListQuery,
};
use sdkwork_web_core::{HttpRouteManifest, WebRequestContext};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

pub use handlers::{
    finish_api_json, finish_created_json, finish_no_content, get_catalog_entry, get_catalog_server,
    get_prompt, get_resource, get_server, get_tool, list_catalog_categories, list_catalog_entries,
    list_catalog_servers, list_categories, list_invocations, list_prompts, list_resources,
    list_tools, ok_json, resolve_tenant_id, CatalogScope, McpInvocationListQuery, SdkWorkListQuery,
    SharedMcpService,
};
pub use health::DbReadinessCheck;
pub use http_route_manifest::app_route_manifest;
pub use ports::McpAppRequestContext;
pub use web_bootstrap::{
    mcp_public_path_prefixes, wrap_router_with_web_framework,
    wrap_router_with_web_framework_from_env, McpAppContextInjector,
};

#[derive(Clone)]
pub struct AppState<R: sdkwork_intelligence_mcp_service::McpRepository> {
    pub service: SharedMcpService<R>,
    pub default_tenant_id: u64,
    pub readiness: Option<DbReadinessCheck>,
}

/// Accepts both the int64-string wire form (`"123"`) and the legacy numeric
/// form (`123`) for int64 identity references (`API_SPEC.md` §13.6).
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
                .ok_or_else(|| serde::de::Error::custom("id must be an unsigned integer")),
            _ => Err(serde::de::Error::custom(
                "id must be a decimal string or an unsigned integer",
            )),
        }
    }
}

/// App-api self-service server creation. Visibility is forced to tenant; the
/// marketplace publication scope is admin-managed through the backend surface.
#[derive(Debug, Deserialize)]
struct CreateOwnServerRequest {
    server_key: String,
    name: String,
    description: Option<String>,
    transport: McpTransportKind,
    #[serde(default, deserialize_with = "optional_u64_string::deserialize")]
    category_id: Option<u64>,
    category_code: Option<String>,
    tags: Vec<String>,
    icon_ref: Option<String>,
    cover_ref: Option<String>,
    #[serde(default)]
    screenshot_refs: Vec<String>,
}

/// App-api self-service server update. Publication fields (visibility,
/// lifecycle_status) are admin-managed and intentionally absent.
#[derive(Debug, Deserialize)]
struct UpdateOwnServerRequest {
    name: Option<String>,
    description: Option<String>,
    transport: Option<McpTransportKind>,
    #[serde(default, deserialize_with = "optional_u64_string::deserialize")]
    category_id: Option<u64>,
    category_code: Option<String>,
    tags: Option<Vec<String>>,
    icon_ref: Option<String>,
    /// Omitted leaves the stored cover unchanged; an empty string clears it.
    cover_ref: Option<String>,
    /// Full replacement list; omitted leaves the gallery unchanged, an empty
    /// array clears it.
    screenshot_refs: Option<Vec<String>>,
}

/// App-api self-service connector upsert. Publish/lifecycle status default to
/// draft/active and are not user-controllable.
#[derive(Debug, Deserialize)]
struct UpsertOwnConnectorRequest {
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
}

fn business_routes<R>() -> Router<AppState<R>>
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    Router::new()
        .route(paths::CATEGORIES_LIST, get(list_categories_handler))
        .route(
            paths::CATALOG_ENTRIES_LIST,
            get(list_catalog_entries_handler),
        )
        .route(paths::CATALOG_ENTRY_GET, get(get_catalog_entry_handler))
        .route(paths::CATALOG_SNAPSHOT, get(get_catalog_snapshot_handler))
        .route(
            paths::SERVERS_LIST,
            get(list_servers_handler).post(create_own_server_handler),
        )
        .route(paths::SERVERS_OWNED_LIST, get(list_owned_servers_handler))
        .route(
            paths::SERVER_GET,
            get(get_server_handler)
                .patch(update_own_server_handler)
                .delete(delete_own_server_handler),
        )
        .route(paths::SERVER_TOOLS_LIST, get(list_tools_handler))
        .route(paths::SERVER_TOOL_GET, get(get_tool_handler))
        .route(paths::SERVER_RESOURCES_LIST, get(list_resources_handler))
        .route(paths::SERVER_RESOURCE_GET, get(get_resource_handler))
        .route(paths::SERVER_PROMPTS_LIST, get(list_prompts_handler))
        .route(paths::SERVER_PROMPT_GET, get(get_prompt_handler))
        .route(
            paths::SERVER_CONNECTORS_UPSERT,
            post(upsert_own_connector_handler),
        )
        .route(
            paths::SERVER_CONNECTORS_DELETE,
            delete(delete_own_connector_handler),
        )
        .route(paths::INVOCATIONS_LIST, get(list_invocations_handler))
        .route(
            paths::FEATURED_SHELVES_LIST,
            get(list_featured_shelves_handler),
        )
}

pub fn business_router<R>(state: AppState<R>) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    business_routes::<R>().with_state(state)
}

pub fn router<R>(state: AppState<R>) -> Router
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
    State(state): State<AppState<R>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)>
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    health::readyz_with_state(state.readiness.clone()).await
}

async fn healthz_handler<R>(
    State(state): State<AppState<R>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)>
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    health::healthz_with_state(state.readiness.clone()).await
}

fn resolve_request_tenant_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpAppRequestContext>>,
    default_tenant_id: u64,
) -> u64 {
    if let Some(principal) = ctx.principal() {
        return principal.tenant_id().parse().unwrap_or(0);
    }
    if let Some(extension) = context {
        return extension.0.tenant_id;
    }
    sdkwork_routes_mcp_shared::resolve_tenant_id_from_context(ctx, default_tenant_id)
}

fn resolve_request_organization_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpAppRequestContext>>,
) -> u64 {
    if let Some(principal) = ctx.principal() {
        return sdkwork_utils_rust::organization_scope_id(principal.organization_id())
            .unwrap_or(0);
    }
    context
        .and_then(|extension| extension.0.organization_id)
        .unwrap_or(0)
}

fn resolve_request_actor_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpAppRequestContext>>,
) -> Option<u64> {
    if let Some(principal) = ctx.principal() {
        return principal.user_id().parse().ok();
    }
    context.and_then(|extension| extension.0.actor_id)
}

/// Catalog read scope: the tenant from the request plus the caller's
/// organization and user id.
///
/// A missing organization or user falls back to the `0` tenant-level sentinel,
/// so `organization` and `private` rows stay hidden instead of becoming
/// visible to a caller without that scope.
fn resolve_catalog_scope(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpAppRequestContext>>,
    default_tenant_id: u64,
) -> (u64, u64, u64) {
    let tenant_id = resolve_request_tenant_id(ctx, context, default_tenant_id);
    let organization_id = resolve_request_organization_id(ctx, context);
    let user_id = resolve_request_actor_id(ctx, context).unwrap_or(0);
    (tenant_id, organization_id, user_id)
}

/// Role codes of the authenticated viewer; empty when no context was injected.
fn resolve_viewer_role_codes(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpAppRequestContext>>,
) -> Vec<String> {
    if let Some(principal) = ctx.principal() {
        return principal.role_codes().to_vec();
    }
    context
        .map(|extension| extension.0.viewer_role_codes.clone())
        .unwrap_or_default()
}

async fn list_categories_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpAppRequestContext>>,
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
            // The marketplace lists the taxonomy a visitor can file against:
            // only active categories, in registry order.
            ok_json(
                list_catalog_categories(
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

/// Marketplace connector catalog listing.
///
/// Every page row already carries its server mounts and prompts, so the market
/// renders from one request. The declared read-only base-data fallback keeps a
/// `TENANT` login on tenant-global (`organization_id = 0`) entries and an
/// `ORGANIZATION` login on its own entries plus unshadowed tenant-global entries.
async fn list_catalog_entries_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, _user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                list_catalog_entries(state.service.as_ref(), tenant_id, organization_id, &query)
                    .await?,
            )
        }
        .await,
    )
}

/// One marketplace connector catalog entry by key.
///
/// The read shares the list's published gate (`lifecycle_status = active`
/// and `published`): a draft, disabled or unpublished entry stays a `404`
/// instead of leaking through a guessed key, exactly like the paged list.
async fn get_catalog_entry_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path(entry_key): Path<String>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, _user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                get_catalog_entry(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    entry_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

/// How many entries the snapshot route serves when this deployment keeps no
/// snapshot. The seeded catalog holds a handful of entries; the ceiling exists so
/// a statement-backed deployment still answers in one body instead of paging.
const CATALOG_SNAPSHOT_MAX_ENTRIES: i64 = 1_000;

/// Wire body of the one-shot catalog snapshot route.
///
/// ```json
/// {
///   "code": "OK",
///   "message": "success",
///   "traceId": "…",
///   "data": {
///     "generation": 7,
///     "entries": [
///       {
///         "id": "…", "uuid": "…", "tenant_id": "…", "organization_id": "0",
///         "entry_key": "…", "name": "…", "vendor": "…",
///         "category_code": "…", "category_name": "…",
///         "icon_ref": null, "homepage": null, "summary": "…", "description": "…",
///         "tags": [], "auth": {}, "prompt_variables": [],
///         "featured": false, "published": true, "sort_order": 10,
///         "lifecycle_status": "active", "version": "1",
///         "created_at": "…", "updated_at": "…", "created_by": "…", "updated_by": "…",
///         "servers": [
///           {
///             "server_key": "…", "server_name": "…", "url": "…", "transport": "…",
///             "command": null, "args": [], "headers": {}, "env": {},
///             "oauth_resource": null, "oauth_token_env": null,
///             "credential_bindings": {}, "header_credential_bindings": {},
///             "sort_order": 0
///           }
///         ],
///         "prompts": [
///           {
///             "prompt_key": "…", "server_key": "…", "title": "…", "text": "…",
///             "sort_order": 0
///           }
///         ]
///       }
///     ]
///   }
/// }
/// ```
///
/// The entry fields are serialized exactly as [`McpCatalogEntryRecord`]
/// serializes them, which is the shape `GET /catalog/entries` already returns
/// per `data.items` element (the contract records keep their snake_case wire
/// names and their decimal-string identity fields).
///
/// `entries` is the same nested shape `GET /catalog/entries` returns per item —
/// entry fields plus its ordered `servers` mounts and `prompts` — in catalog
/// order (`sortOrder`, `entryKey`), filtered to the caller's resolved
/// organization scope exactly as the list route filters it. `generation` is
/// the snapshot revision; the response `ETag` binds the verified tenant,
/// resolved organization scope and generation together, so a scope switch
/// never revalidates against another scope's cache entry and a repeat call
/// carrying the tag in `If-None-Match` answers `304` with an empty body.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CatalogSnapshotBody {
    /// The snapshot revision; `0` when the deployment published none.
    /// Decimal string on the wire (`API_SPEC.md` §13.6): 64-bit revisions
    /// must not cross the JSON boundary as numbers.
    #[serde(with = "sdkwork_utils_rust::serde_uint64")]
    generation: u64,
    entries: Vec<McpCatalogEntryRecord>,
}

/// Strong entity tag of one snapshot generation in one resolved scope.
fn catalog_snapshot_etag(tenant_id: u64, organization_id: u64, generation: u64) -> String {
    format!("\"{tenant_id}:{organization_id}:{generation}\"")
}

/// Whether one `If-None-Match` header names `etag`.
///
/// The header may carry a list, and a client may replay the tag as it received
/// it (`"7"`) or bare (`7`); both name the same revision.
fn catalog_snapshot_matches(headers: &HeaderMap, etag: &str) -> bool {
    let bare = etag.trim_matches('"');
    headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value.split(',').map(str::trim).any(|candidate| {
                let candidate = candidate.strip_prefix("W/").unwrap_or(candidate);
                candidate == etag || candidate.trim_matches('"') == bare
            })
        })
}

/// Render the snapshot body, or `304` when the caller already holds it.
fn catalog_snapshot_response(
    ctx: &WebRequestContext,
    tenant_id: u64,
    organization_id: u64,
    headers: &HeaderMap,
    body: CatalogSnapshotBody,
) -> Response {
    // A deployment without a published snapshot has no revision to revalidate:
    // it answers the body and omits the tag instead of freezing an empty market
    // behind `generation = 0`.
    let etag = (body.generation > 0)
        .then(|| catalog_snapshot_etag(tenant_id, organization_id, body.generation));
    if let Some(etag) = etag.as_deref() {
        if catalog_snapshot_matches(headers, etag) {
            if let Ok(value) = HeaderValue::from_str(etag) {
                return (StatusCode::NOT_MODIFIED, [(header::ETAG, value)]).into_response();
            }
        }
    }
    let mut response = finish_api_json(ctx, ok_json(body));
    if let Some(etag) = etag {
        if let Ok(value) = HeaderValue::from_str(etag.as_str()) {
            response.headers_mut().insert(header::ETAG, value);
        }
    }
    response
}

/// One-shot view of the whole published connector catalog.
///
/// The framed connector panel used to walk the paged list twenty times; this
/// route returns every entry the panel can see in one body, nested exactly like
/// the list route nests its page rows, and revalidates it by `ETag`.
async fn get_catalog_snapshot_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    headers: HeaderMap,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    let (tenant_id, organization_id, _user_id) =
        resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
    let snapshot = match state.service.catalog_snapshot(tenant_id).await {
        Ok(snapshot) => snapshot,
        Err(error) => return ApiProblem::from(error).into_response_for(&ctx),
    };
    let body = match snapshot {
        Some(snapshot) => CatalogSnapshotBody {
            generation: snapshot.generation,
            entries: snapshot.entries_for_organization(organization_id),
        },
        None => {
            // No snapshot in this deployment: read the published catalog once
            // instead of paging it, and let the caller fall back to the list
            // route for anything the ceiling omits.
            let (entries, _total) = match state
                .service
                .list_catalog_entries(
                    tenant_id,
                    organization_id,
                    None,
                    None,
                    CATALOG_SNAPSHOT_MAX_ENTRIES,
                    0,
                )
                .await
            {
                Ok(page) => page,
                Err(error) => return ApiProblem::from(error).into_response_for(&ctx),
            };
            CatalogSnapshotBody {
                generation: 0,
                entries,
            }
        }
    };
    catalog_snapshot_response(&ctx, tenant_id, organization_id, &headers, body)
}

async fn list_servers_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            let viewer_role_codes = resolve_viewer_role_codes(&ctx, context.as_ref());
            ok_json(
                list_catalog_servers(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    user_id,
                    &query,
                    &viewer_role_codes,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn get_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path(server_key): Path<String>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            let viewer_role_codes = resolve_viewer_role_codes(&ctx, context.as_ref());
            // The marketplace retrieves only what it would list: a draft or a
            // row outside the caller's visibility scope must not be readable by
            // its key.
            ok_json(
                get_catalog_server(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    user_id,
                    server_key.as_str(),
                    &viewer_role_codes,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_tools_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            // Guarded by the parent server's catalog scope: knowing a private or
            // other-organization `serverId` must not expose its tools.
            ok_json(
                list_tools(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    Some(CatalogScope::new(
                        organization_id,
                        user_id,
                        resolve_viewer_role_codes(&ctx, context.as_ref()),
                    )),
                    &query,
                    // The marketplace only lists the tools the server serves.
                    false,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn get_tool_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path((server_id, tool_key)): Path<(u64, String)>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                get_tool(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    Some(CatalogScope::new(
                        organization_id,
                        user_id,
                        resolve_viewer_role_codes(&ctx, context.as_ref()),
                    )),
                    tool_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_resources_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                list_resources(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    Some(CatalogScope::new(
                        organization_id,
                        user_id,
                        resolve_viewer_role_codes(&ctx, context.as_ref()),
                    )),
                    &query,
                    // The marketplace only lists the resources the server serves.
                    false,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_prompts_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                list_prompts(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    Some(CatalogScope::new(
                        organization_id,
                        user_id,
                        resolve_viewer_role_codes(&ctx, context.as_ref()),
                    )),
                    &query,
                    // The marketplace only lists the prompts the server serves.
                    false,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn get_resource_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path((server_id, resource_key)): Path<(u64, String)>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                get_resource(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    Some(CatalogScope::new(
                        organization_id,
                        user_id,
                        resolve_viewer_role_codes(&ctx, context.as_ref()),
                    )),
                    resource_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn get_prompt_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path((server_id, prompt_key)): Path<(u64, String)>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            ok_json(
                get_prompt(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    server_id,
                    Some(CatalogScope::new(
                        organization_id,
                        user_id,
                        resolve_viewer_role_codes(&ctx, context.as_ref()),
                    )),
                    prompt_key.as_str(),
                )
                .await?,
            )
        }
        .await,
    )
}

async fn list_invocations_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Query(query): Query<McpInvocationListQuery>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, actor_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            // The caller's actor id is the invocation owner scope, so the app
            // list reads only this user's rows (a missing actor resolves to the
            // `0` sentinel, never to the tenant). A `server_id` filter is a
            // sub-resource read of that server, so the same parent-server guard
            // applies.
            ok_json(
                list_invocations(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    Some(CatalogScope::new(
                        organization_id,
                        actor_id,
                        resolve_viewer_role_codes(&ctx, context.as_ref()),
                    )),
                    &query,
                )
                .await?,
            )
        }
        .await,
    )
}

/// Curated MCP shelves for the consuming surfaces.
///
/// The unified featured route names the catalog with `?scope=mcp`; a missing
/// scope defaults to the MCP catalog and any other value is rejected instead of
/// silently serving an empty page. The payload carries curation only: members
/// are `serverKey`s the market resolves against the servers it already loaded.
async fn list_featured_shelves_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Query(query): Query<FeaturedShelfListQuery>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let (tenant_id, organization_id, user_id) =
                resolve_catalog_scope(&ctx, context.as_ref(), state.default_tenant_id);
            let viewer_role_codes = resolve_viewer_role_codes(&ctx, context.as_ref());
            let scope = mcp_featured_scope(query.scope.as_deref())?;
            list_featured_shelves(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                user_id,
                scope,
                &viewer_role_codes,
                &query.pagination,
            )
            .await
        }
        .await,
    )
}

fn require_actor_id(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpAppRequestContext>>,
) -> Result<u64, ApiProblem> {
    resolve_request_actor_id(ctx, context).ok_or_else(|| {
        ApiProblem::forbidden("mcp self-service requires an authenticated user principal")
    })
}

/// Self-service server ownership guard: only the authenticated creator may
/// mutate a server within the active tenant.
fn ensure_owned_server(
    ctx: &WebRequestContext,
    context: Option<&Extension<McpAppRequestContext>>,
    record: &McpServerRecord,
) -> Result<(), ApiProblem> {
    let actor_id = require_actor_id(ctx, context)?;
    let tenant_id = resolve_request_tenant_id(ctx, context, 0);
    if record.tenant_id == tenant_id && record.owner_user_id == actor_id {
        Ok(())
    } else {
        Err(ApiProblem::forbidden(
            "mcp server is outside the authenticated user's ownership scope",
        ))
    }
}

async fn list_owned_servers_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Query(query): Query<SdkWorkListQuery>,
    context: Option<Extension<McpAppRequestContext>>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_api_json(
        &ctx,
        async {
            let actor_id = require_actor_id(&ctx, context.as_ref())?;
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            ok_json(
                list_owned_servers(
                    state.service.as_ref(),
                    tenant_id,
                    organization_id,
                    actor_id,
                    &query,
                )
                .await?,
            )
        }
        .await,
    )
}

async fn create_own_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    context: Option<Extension<McpAppRequestContext>>,
    Json(body): Json<CreateOwnServerRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_created_json(
        &ctx,
        async {
            let actor_id = require_actor_id(&ctx, context.as_ref())?;
            let write_ctx = EntityWriteContext {
                tenant_id: resolve_request_tenant_id(
                    &ctx,
                    context.as_ref(),
                    state.default_tenant_id,
                ),
                organization_id: resolve_request_organization_id(&ctx, context.as_ref()),
                operator_id: actor_id,
            };
            let mut record = server_record(
                write_ctx,
                actor_id,
                body.server_key,
                body.name,
                body.transport,
                McpVisibility::Tenant,
            );
            record.description = body.description;
            record.category_id = body.category_id;
            record.category_code = body.category_code;
            record.tags = body.tags;
            record.icon_ref = body.icon_ref;
            record.cover_ref = body.cover_ref.unwrap_or_default();
            record.screenshot_refs = body.screenshot_refs;
            ok_json(upsert_server(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

async fn update_own_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path(server_key): Path<String>,
    context: Option<Extension<McpAppRequestContext>>,
    Json(body): Json<UpdateOwnServerRequest>,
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
            ensure_owned_server(&ctx, context.as_ref(), &record)?;
            if let Some(value) = body.name {
                record.name = value;
            }
            if let Some(value) = body.description {
                record.description = Some(value);
            }
            if let Some(value) = body.transport {
                record.transport = value;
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

async fn delete_own_server_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path(server_key): Path<String>,
    context: Option<Extension<McpAppRequestContext>>,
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
            let record = get_server(
                state.service.as_ref(),
                tenant_id,
                organization_id,
                server_key.as_str(),
            )
            .await?
            .item;
            ensure_owned_server(&ctx, context.as_ref(), &record)?;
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

async fn upsert_own_connector_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path(server_id): Path<u64>,
    context: Option<Extension<McpAppRequestContext>>,
    Json(body): Json<UpsertOwnConnectorRequest>,
) -> Response
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Send + Sync,
{
    finish_created_json(
        &ctx,
        async {
            let tenant_id =
                resolve_request_tenant_id(&ctx, context.as_ref(), state.default_tenant_id);
            let organization_id = resolve_request_organization_id(&ctx, context.as_ref());
            let server = state
                .service
                .get_server_by_id(
                    tenant_id,
                    organization_id,
                    server_id,
                )
                .await
                .map_err(ApiProblem::from)?;
            ensure_owned_server(&ctx, context.as_ref(), &server)?;
            let actor_id = require_actor_id(&ctx, context.as_ref())?;
            let write_ctx = EntityWriteContext {
                tenant_id,
                organization_id,
                operator_id: actor_id,
            };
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
                McpPublishStatus::Draft,
                McpLifecycleStatus::Active,
            );
            ok_json(upsert_connector(state.service.as_ref(), record).await?)
        }
        .await,
    )
}

async fn delete_own_connector_handler<R>(
    ctx: WebRequestContext,
    State(state): State<AppState<R>>,
    _headers: HeaderMap,
    Path((server_id, connector_key)): Path<(u64, String)>,
    context: Option<Extension<McpAppRequestContext>>,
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
            let server = state
                .service
                .get_server_by_id(
                    tenant_id,
                    organization_id,
                    server_id,
                )
                .await
                .map_err(ApiProblem::from)?;
            ensure_owned_server(&ctx, context.as_ref(), &server)?;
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

pub fn build_router<R>(service: Arc<McpService<R>>, default_tenant_id: u64) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    router(AppState {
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
    router(AppState {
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
    app_route_manifest()
}

pub async fn gateway_mount_business<R>(
    service: Arc<McpService<R>>,
    default_tenant_id: u64,
) -> Router
where
    R: sdkwork_intelligence_mcp_service::McpRepository + Clone + Send + Sync + 'static,
{
    wrap_router_with_web_framework_from_env(business_router(AppState {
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
    use sdkwork_intelligence_mcp_service::{
        FeaturedShelfMemberCommand, InMemoryMcpRepository, UpsertFeaturedShelfCommand,
    };
    use sdkwork_web_core::{ServerRequestId, WebApiSurface, WebAuthMode, WebTransportFacts};

    const TENANT_ID: u64 = 100_001;

    fn request_context() -> WebRequestContext {
        WebRequestContext {
            request_id: ServerRequestId("mcp-featured-app-test".to_owned()),
            api_surface: WebApiSurface::AppApi,
            auth_mode: WebAuthMode::DualToken,
            principal: None,
            transport: WebTransportFacts {
                path: "/app/v3/api/mcp/featured_shelves".to_owned(),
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
            trace_id: Some("mcp-featured-app-trace".to_owned()),
            idempotency_key: None,
        }
    }

    fn state(service: Arc<McpService<InMemoryMcpRepository>>) -> AppState<InMemoryMcpRepository> {
        AppState {
            service,
            default_tenant_id: TENANT_ID,
            readiness: None,
        }
    }

    fn command() -> UpsertFeaturedShelfCommand {
        UpsertFeaturedShelfCommand {
            scope: "mcp".to_string(),
            shelf_code: "editor-picks".to_string(),
            kind: "collection".to_string(),
            title: "Editor picks".to_string(),
            description: None,
            title_locales: serde_json::json!({}),
            description_locales: serde_json::json!({}),
            artwork_url: None,
            sort_order: 10,
            visibility: Some("public".to_string()),
            allowed_role_codes: Vec::new(),
            members: ["mcp.demo.beta", "mcp.demo.alpha"]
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

    fn server(
        repository: &InMemoryMcpRepository,
        key: &str,
        visibility: &str,
        organization_id: u64,
        owner_user_id: u64,
        role_codes: &[&str],
    ) {
        let visibility = match visibility {
            "public" => McpVisibility::Public,
            "tenant" => McpVisibility::Tenant,
            "organization" => McpVisibility::Organization,
            "private" => McpVisibility::Private,
            other => panic!("unknown visibility {other}"),
        };
        let mut record = server_record(
            EntityWriteContext {
                tenant_id: TENANT_ID,
                organization_id: 0,
                operator_id: 7,
            },
            owner_user_id,
            key.to_string(),
            key.to_string(),
            McpTransportKind::Http,
            visibility,
        );
        record.organization_id = organization_id;
        record.allowed_role_codes = role_codes.iter().map(|role| (*role).to_string()).collect();
        repository.seed_server(record);
    }

    fn shelf_command(
        code: &str,
        sort_order: i32,
        visibility: &str,
        role_codes: &[&str],
        members: &[&str],
    ) -> UpsertFeaturedShelfCommand {
        UpsertFeaturedShelfCommand {
            scope: "mcp".to_string(),
            shelf_code: code.to_string(),
            kind: "collection".to_string(),
            title: code.to_string(),
            description: None,
            title_locales: serde_json::json!({}),
            description_locales: serde_json::json!({}),
            artwork_url: None,
            sort_order,
            visibility: Some(visibility.to_string()),
            allowed_role_codes: role_codes.iter().map(|role| (*role).to_string()).collect(),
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

    async fn seeded_service() -> McpService<InMemoryMcpRepository> {
        let repository = InMemoryMcpRepository::new();
        server(&repository, "mcp.open", "public", 0, 0, &[]);
        server(
            &repository,
            "mcp.restricted",
            "public",
            0,
            0,
            &["org_finance"],
        );
        server(&repository, "mcp.org", "organization", 42, 0, &[]);
        server(&repository, "mcp.private", "private", 0, 7, &[]);
        let mut disabled = server_record(
            EntityWriteContext {
                tenant_id: TENANT_ID,
                organization_id: 0,
                operator_id: 7,
            },
            7,
            "mcp.disabled".to_string(),
            "mcp.disabled".to_string(),
            McpTransportKind::Http,
            McpVisibility::Public,
        );
        disabled.lifecycle_status = McpLifecycleStatus::Disabled;
        repository.seed_server(disabled);

        let service = McpService::new(repository);
        for command in [
            shelf_command("mixed", 10, "public", &[], &["mcp.open", "mcp.restricted"]),
            shelf_command(
                "finance-granted",
                20,
                "public",
                &["org_finance"],
                &["mcp.open"],
            ),
            shelf_command("restricted-only", 30, "public", &[], &["mcp.restricted"]),
            shelf_command("org-gated", 40, "organization", &[], &["mcp.open"]),
            shelf_command("private-gated", 50, "private", &[], &["mcp.open"]),
            shelf_command("org-member", 60, "public", &[], &["mcp.org"]),
            shelf_command("disabled-member", 70, "public", &[], &["mcp.disabled"]),
        ] {
            service
                .upsert_featured_shelf(TENANT_ID, 0, 7, &command)
                .await
                .expect("seed MCP shelf");
        }
        service
            .upsert_featured_shelf(
                TENANT_ID,
                42,
                7,
                &shelf_command("org-member", 60, "public", &[], &["mcp.org"]),
            )
            .await
            .expect("seed organization-owned MCP shelf");
        service
    }

    fn app_context(
        organization_id: u64,
        actor_id: u64,
        role_codes: &[&str],
    ) -> Option<Extension<McpAppRequestContext>> {
        Some(Extension(McpAppRequestContext {
            tenant_id: TENANT_ID,
            actor_id: Some(actor_id),
            organization_id: Some(organization_id),
            session_id: None,
            viewer_role_codes: role_codes.iter().map(|role| (*role).to_string()).collect(),
        }))
    }

    fn featured_query(page: Option<i32>, page_size: Option<i32>) -> FeaturedShelfListQuery {
        FeaturedShelfListQuery {
            pagination: SdkWorkListQuery {
                page,
                page_size,
                ..SdkWorkListQuery::default()
            },
            scope: None,
        }
    }

    async fn fetch_page(
        service: Arc<McpService<InMemoryMcpRepository>>,
        query: FeaturedShelfListQuery,
        context: Option<Extension<McpAppRequestContext>>,
    ) -> serde_json::Value {
        let response = list_featured_shelves_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state(service)),
            HeaderMap::new(),
            Query(query),
            context,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("read response body");
        let body: serde_json::Value =
            serde_json::from_slice(&bytes).expect("response body is JSON");
        body["data"].clone()
    }

    fn shelf_codes(data: &serde_json::Value) -> Vec<&str> {
        data["items"]
            .as_array()
            .expect("items array")
            .iter()
            .map(|shelf| shelf["shelfCode"].as_str().expect("shelf code"))
            .collect()
    }

    fn item_keys(shelf: &serde_json::Value) -> Vec<&str> {
        shelf["items"]
            .as_array()
            .expect("member array")
            .iter()
            .map(|item| item["itemKey"].as_str().expect("item key"))
            .collect()
    }

    async fn enable_policy(service: &McpService<InMemoryMcpRepository>) {
        let record = service
            .update_visibility_policy(TENANT_ID, 0, true, 1, 7)
            .await
            .expect("enable MCP role restriction");
        assert!(record.role_restriction_enabled);
    }

    /// Mounting the business router registers the unified featured-shelf read
    /// next to the MCP catalog reads; constructing it is the regression guard
    /// against an overlapping path or method.
    #[test]
    fn featured_shelf_read_mounts_without_overlapping_paths() {
        let service = Arc::new(McpService::new(InMemoryMcpRepository::new()));
        let _router = business_router(AppState {
            service,
            default_tenant_id: 1,
            readiness: None,
        });
    }

    /// The consuming read returns the unified page shape (`data.items` +
    /// `data.pageInfo`) and defaults a missing `scope` to the MCP catalog.
    #[tokio::test]
    async fn featured_shelf_read_returns_curation_in_page_shape() {
        let repository = InMemoryMcpRepository::new();
        server(&repository, "mcp.demo.alpha", "public", 0, 0, &[]);
        server(&repository, "mcp.demo.beta", "public", 0, 0, &[]);
        let service = Arc::new(McpService::new(repository));
        service
            .upsert_featured_shelf(TENANT_ID, 0, 1, &command())
            .await
            .expect("seed one shelf");

        let response = list_featured_shelves_handler::<InMemoryMcpRepository>(
            request_context(),
            State(state(service)),
            HeaderMap::new(),
            Query(FeaturedShelfListQuery {
                pagination: SdkWorkListQuery::default(),
                scope: None,
            }),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("read response body");
        let body: serde_json::Value =
            serde_json::from_slice(&bytes).expect("response body is JSON");
        assert_eq!(body["data"]["pageInfo"]["totalItems"], "1");
        assert_eq!(body["data"]["items"][0]["shelfCode"], "editor-picks");
        assert_eq!(
            body["data"]["items"][0]["items"]
                .as_array()
                .expect("items array")
                .iter()
                .map(|item| item["itemKey"].as_str().expect("item key"))
                .collect::<Vec<_>>(),
            ["mcp.demo.beta", "mcp.demo.alpha"]
        );
    }

    #[tokio::test]
    async fn policy_toggle_is_immediately_effective_without_a_cache() {
        let service = Arc::new(seeded_service().await);
        let query = || featured_query(None, None);
        let before = fetch_page(service.clone(), query(), None).await;
        assert_eq!(
            shelf_codes(&before),
            ["mixed", "finance-granted", "restricted-only", "org-gated"]
        );
        assert_eq!(
            item_keys(&before["items"][0]),
            ["mcp.open", "mcp.restricted"]
        );

        enable_policy(service.as_ref()).await;
        let enabled = fetch_page(service.clone(), query(), None).await;
        assert_eq!(shelf_codes(&enabled), ["mixed", "org-gated"]);
        assert_eq!(item_keys(&enabled["items"][0]), ["mcp.open"]);
        assert_eq!(enabled["pageInfo"]["totalItems"], "2");

        service
            .update_visibility_policy(TENANT_ID, 0, false, 1, 7)
            .await
            .expect("disable MCP role restriction");
        let after = fetch_page(service, query(), None).await;
        assert_eq!(shelf_codes(&after), shelf_codes(&before));
    }

    #[tokio::test]
    async fn enabled_policy_filters_shelves_and_servers_by_server_roles() {
        let service = Arc::new(seeded_service().await);
        enable_policy(service.as_ref()).await;

        let no_roles = fetch_page(service.clone(), featured_query(None, None), None).await;
        assert_eq!(shelf_codes(&no_roles), ["mixed", "org-gated"]);
        assert_eq!(item_keys(&no_roles["items"][0]), ["mcp.open"]);
        assert_eq!(no_roles["pageInfo"]["totalItems"], "2");

        let finance = fetch_page(
            service.clone(),
            featured_query(None, None),
            app_context(0, 0, &["org_finance"]),
        )
        .await;
        assert_eq!(
            shelf_codes(&finance),
            ["mixed", "finance-granted", "restricted-only", "org-gated"]
        );
        assert_eq!(
            item_keys(&finance["items"][0]),
            ["mcp.open", "mcp.restricted"]
        );
        assert_eq!(finance["pageInfo"]["totalItems"], "4");

        let other_role = fetch_page(
            service.clone(),
            featured_query(None, None),
            app_context(0, 0, &["org_auditor"]),
        )
        .await;
        assert_eq!(shelf_codes(&other_role), ["mixed", "org-gated"]);

        // Only the viewer's IAM roles change; the next read reflects them.
        let changed = fetch_page(
            service,
            featured_query(None, None),
            app_context(0, 0, &["org_finance"]),
        )
        .await;
        assert_eq!(changed["pageInfo"]["totalItems"], "4");
    }

    #[tokio::test]
    async fn shelf_and_member_audience_lanes_are_checked_independently() {
        let service = Arc::new(seeded_service().await);
        enable_policy(service.as_ref()).await;

        let tenant_scope = fetch_page(service.clone(), featured_query(None, None), None).await;
        assert!(!shelf_codes(&tenant_scope).contains(&"org-member"));
        let org_scope = fetch_page(
            service.clone(),
            featured_query(None, None),
            app_context(42, 0, &["org_finance"]),
        )
        .await;
        let org_shelf = org_scope["items"]
            .as_array()
            .expect("items")
            .iter()
            .find(|shelf| shelf["shelfCode"] == "org-member")
            .expect("organization member shelf");
        assert_eq!(item_keys(org_shelf), ["mcp.org"]);
        assert!(!shelf_codes(&org_scope).contains(&"org-gated"));

        let in_org = fetch_page(service.clone(), featured_query(None, None), None).await;
        assert!(shelf_codes(&in_org).contains(&"org-gated"));
        let owner = fetch_page(
            service.clone(),
            featured_query(None, None),
            app_context(0, 7, &[]),
        )
        .await;
        assert!(shelf_codes(&owner).contains(&"private-gated"));
        assert!(!shelf_codes(&in_org).contains(&"private-gated"));
        assert!(!shelf_codes(&in_org).contains(&"disabled-member"));
    }

    #[tokio::test]
    async fn forged_query_role_codes_never_widens_the_filter() {
        let service = Arc::new(seeded_service().await);
        enable_policy(service.as_ref()).await;
        let query = FeaturedShelfListQuery {
            pagination: SdkWorkListQuery {
                catalog: sdkwork_utils_rust::CatalogViewQuery {
                    category_code: None,
                    role_codes: Some("org_finance".to_string()),
                },
                ..SdkWorkListQuery::default()
            },
            scope: None,
        };
        let page = fetch_page(service, query, None).await;
        assert_eq!(shelf_codes(&page), ["mixed", "org-gated"]);
        assert_eq!(item_keys(&page["items"][0]), ["mcp.open"]);
    }

    #[tokio::test]
    async fn pagination_and_totals_come_from_the_filtered_shelves() {
        let service = Arc::new(seeded_service().await);
        enable_policy(service.as_ref()).await;
        let first = fetch_page(
            service.clone(),
            featured_query(Some(1), Some(2)),
            app_context(0, 0, &["org_finance"]),
        )
        .await;
        assert_eq!(shelf_codes(&first), ["mixed", "finance-granted"]);
        assert_eq!(first["pageInfo"]["totalItems"], "4");
        assert_eq!(first["pageInfo"]["totalPages"], 2);
        assert_eq!(first["pageInfo"]["hasMore"], true);

        let second = fetch_page(
            service,
            featured_query(Some(2), Some(2)),
            app_context(0, 0, &["org_finance"]),
        )
        .await;
        assert_eq!(shelf_codes(&second), ["restricted-only", "org-gated"]);
        assert_eq!(second["pageInfo"]["totalItems"], "4");
        assert_eq!(second["pageInfo"]["hasMore"], false);
    }

    #[tokio::test]
    async fn admin_projection_stays_complete_after_policy_is_enabled() {
        let service = seeded_service().await;
        enable_policy(&service).await;
        let admin = sdkwork_routes_mcp_shared::list_featured_shelves_admin(
            &service,
            TENANT_ID,
            0,
            "mcp",
            &SdkWorkListQuery::default(),
        )
        .await
        .expect("admin featured shelves");
        assert_eq!(admin.items.len(), 7);
        assert_eq!(
            admin
                .items
                .iter()
                .map(|record| record.shelf.shelf_code.as_str())
                .collect::<Vec<_>>(),
            [
                "mixed",
                "finance-granted",
                "restricted-only",
                "org-gated",
                "private-gated",
                "org-member",
                "disabled-member"
            ]
        );
        let mixed = admin
            .items
            .iter()
            .find(|record| record.shelf.shelf_code == "mixed")
            .expect("admin sees mixed shelf");
        assert_eq!(mixed.shelf.items.len(), 2);
    }

    /// The one-shot snapshot route is declared with the list route's auth class:
    /// dual token plus the marketplace read permission.
    #[test]
    fn catalog_snapshot_route_is_declared_next_to_the_catalog_reads() {
        let service = Arc::new(McpService::new(InMemoryMcpRepository::new()));
        let _router = business_router(AppState {
            service,
            default_tenant_id: TENANT_ID,
            readiness: None,
        });
        let manifest = app_route_manifest();
        let route = manifest
            .match_route("GET", "/app/v3/api/mcp/catalog/snapshot")
            .expect("the snapshot route is declared");
        assert_eq!(
            route.auth,
            sdkwork_web_bootstrap::RouteAuth::DualToken,
            "the snapshot route keeps the list route's auth boundary"
        );
        assert_eq!(
            route.required_permission,
            Some(sdkwork_mcp_contract::PERM_MARKETPLACE_READ),
            "the snapshot route keeps the list route's permission"
        );
        assert_eq!(
            manifest
                .match_route("GET", "/app/v3/api/mcp/catalog/entries")
                .expect("the list route is declared")
                .required_permission,
            route.required_permission,
        );
    }

    /// One nested entry for the snapshot body assertions.
    fn snapshot_entry(entry_key: &str) -> McpCatalogEntryRecord {
        McpCatalogEntryRecord {
            id: 1,
            uuid: "uuid-1".to_string(),
            tenant_id: TENANT_ID,
            organization_id: 0,
            entry_key: entry_key.to_string(),
            name: entry_key.to_string(),
            vendor: "sdkwork".to_string(),
            category_code: Some("data-retrieval".to_string()),
            category_name: Some("Data retrieval".to_string()),
            icon_ref: None,
            homepage: None,
            summary: None,
            description: None,
            tags: Vec::new(),
            auth: serde_json::json!({}),
            prompt_variables: serde_json::json!([]),
            featured: false,
            published: true,
            sort_order: 10,
            lifecycle_status: McpLifecycleStatus::Active,
            version: 1,
            created_at: "2026-11-25T00:00:00Z".to_string(),
            updated_at: "2026-11-25T00:00:00Z".to_string(),
            created_by: 1,
            updated_by: 1,
            servers: vec![sdkwork_mcp_contract::McpCatalogServerRecord {
                server_key: "mount-a".to_string(),
                server_name: "Mount A".to_string(),
                url: None,
                transport: McpTransportKind::StreamableHttp,
                command: None,
                args: serde_json::json!([]),
                headers: serde_json::json!({}),
                env: serde_json::json!({}),
                oauth_resource: None,
                oauth_token_env: None,
                credential_bindings: serde_json::json!({}),
                header_credential_bindings: serde_json::json!({}),
                sort_order: 0,
            }],
            prompts: vec![sdkwork_mcp_contract::McpCatalogPromptRecord {
                prompt_key: "prompt-a".to_string(),
                server_key: None,
                title: "Prompt A".to_string(),
                text: "hello".to_string(),
                sort_order: 0,
            }],
        }
    }

    async fn response_json(response: Response) -> serde_json::Value {
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("read response body");
        serde_json::from_slice(&bytes).expect("response body is JSON")
    }

    /// The snapshot route returns every entry with its mounts and prompts in one
    /// body, tagged with the generation it was rendered from.
    #[tokio::test]
    async fn catalog_snapshot_returns_the_nested_catalog_in_one_body() {
        let response = catalog_snapshot_response(
            &request_context(),
            TENANT_ID,
            0,
            &HeaderMap::new(),
            CatalogSnapshotBody {
                generation: 7,
                entries: vec![snapshot_entry("mcp.demo.alpha")],
            },
        );
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(header::ETAG)
                .and_then(|value| value.to_str().ok()),
            Some("\"100001:0:7\"")
        );
        let body = response_json(response).await;
        assert_eq!(body["data"]["generation"], "7");
        let entry = &body["data"]["entries"][0];
        assert_eq!(entry["entry_key"], "mcp.demo.alpha");
        assert_eq!(entry["category_name"], "Data retrieval");
        assert_eq!(entry["servers"][0]["server_key"], "mount-a");
        assert_eq!(entry["servers"][0]["transport"], "streamable-http");
        assert_eq!(entry["prompts"][0]["prompt_key"], "prompt-a");
    }

    /// A matching `If-None-Match` answers `304` with the same tag and no body;
    /// a stale tag still gets the body.
    #[tokio::test]
    async fn catalog_snapshot_revalidates_by_etag() {
        let body = || CatalogSnapshotBody {
            generation: 7,
            entries: vec![snapshot_entry("mcp.demo.alpha")],
        };
        for candidate in [
            "\"100001:0:7\"",
            "100001:0:7",
            "W/\"100001:0:7\"",
            "\"100001:0:6\", \"100001:0:7\"",
        ] {
            let mut headers = HeaderMap::new();
            headers.insert(
                header::IF_NONE_MATCH,
                HeaderValue::from_str(candidate).expect("header value"),
            );
            let response =
                catalog_snapshot_response(&request_context(), TENANT_ID, 0, &headers, body());
            assert_eq!(
                response.status(),
                StatusCode::NOT_MODIFIED,
                "`{candidate}` revalidates the served tenant and organization scope"
            );
            assert_eq!(
                response
                    .headers()
                    .get(header::ETAG)
                    .and_then(|value| value.to_str().ok()),
                Some("\"100001:0:7\"")
            );
        }

        let mut stale = HeaderMap::new();
        stale.insert(
            header::IF_NONE_MATCH,
            HeaderValue::from_static("\"100001:0:6\""),
        );
        let response = catalog_snapshot_response(&request_context(), TENANT_ID, 0, &stale, body());
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response_json(response).await["data"]["generation"], "7");

        // The same generation in another organization scope is a different
        // representation: its cached tag must not revalidate the sentinel.
        let mut cross_scope = HeaderMap::new();
        cross_scope.insert(
            header::IF_NONE_MATCH,
            HeaderValue::from_static("\"100001:0:7\""),
        );
        let response =
            catalog_snapshot_response(&request_context(), TENANT_ID, 42, &cross_scope, body());
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(header::ETAG)
                .and_then(|value| value.to_str().ok()),
            Some("\"100001:42:7\"")
        );
    }

    /// A deployment without a published snapshot answers the body once and
    /// carries no tag, so a client cannot cache it as revision `0`.
    #[tokio::test]
    async fn catalog_snapshot_without_a_generation_carries_no_etag() {
        let mut headers = HeaderMap::new();
        headers.insert(header::IF_NONE_MATCH, HeaderValue::from_static("\"0\""));
        let response = catalog_snapshot_response(
            &request_context(),
            TENANT_ID,
            0,
            &headers,
            CatalogSnapshotBody {
                generation: 0,
                entries: vec![snapshot_entry("mcp.demo.alpha")],
            },
        );
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.headers().get(header::ETAG).is_none());
    }

    #[test]
    fn verified_principal_scope_wins_over_a_stale_app_context() {
        let mut ctx = request_context();
        ctx.principal = Some(
            sdkwork_web_core::WebRequestPrincipal::builder()
                .tenant_id("100002")
                .organization_id(Some("42".to_owned()))
                .user_id("77")
                .app_id("sdkwork-mcp")
                .role_codes(vec!["org_admin".to_owned()])
                .build(),
        );
        let stale = Extension(McpAppRequestContext {
            tenant_id: 1,
            actor_id: Some(8),
            organization_id: Some(9),
            session_id: Some("stale".to_owned()),
            viewer_role_codes: vec!["stale_role".to_owned()],
        });
        assert_eq!(resolve_request_tenant_id(&ctx, Some(&stale), 7), 100_002);
        assert_eq!(resolve_request_organization_id(&ctx, Some(&stale)), 42);
        assert_eq!(
            resolve_request_actor_id(&ctx, Some(&stale)),
            Some(77)
        );
        assert_eq!(
            resolve_viewer_role_codes(&ctx, Some(&stale)),
            vec!["org_admin".to_owned()]
        );
        assert_eq!(
            resolve_catalog_scope(&ctx, Some(&stale), 7),
            (100_002, 42, 77)
        );

        let tenant_ctx = request_context();
        let internal = Extension(McpAppRequestContext {
            tenant_id: 5,
            actor_id: Some(8),
            organization_id: Some(17),
            session_id: None,
            viewer_role_codes: vec!["org_auditor".to_owned()],
        });
        assert_eq!(resolve_request_tenant_id(&tenant_ctx, Some(&internal), 7), 5);
        assert_eq!(resolve_request_organization_id(&tenant_ctx, Some(&internal)), 17);
        assert_eq!(resolve_request_actor_id(&tenant_ctx, Some(&internal)), Some(8));
        assert_eq!(resolve_request_organization_id(&tenant_ctx, None), 0);
    }
}
