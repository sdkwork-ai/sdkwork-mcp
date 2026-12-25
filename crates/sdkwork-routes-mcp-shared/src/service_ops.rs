use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_intelligence_mcp_service::{
    FeaturedShelfAdminRecord, McpCategoryMoveDirection, McpCategoryUpdate, McpRepository,
    McpService, McpServiceError, UpsertFeaturedShelfCommand, FEATURED_MCP_SCOPE,
};
use sdkwork_mcp_contract::{
    ApplyCategoryTemplateCommand, ApplyDataTemplateCommand, CategoryTemplateApplyResult,
    CategoryTemplateCatalog, DataTemplateApplyResult, DataTemplateCatalog, McpCatalogEntryRecord,
    McpConnectorRecord, McpInvocationRecord, McpLifecycleStatus, McpPromptRecord,
    McpResourceRecord, McpServerCategoryRecord, McpServerRecord, McpServerSummary, McpToolRecord,
    PublicMarketPublicationRecord, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::{VisibilityFilter, VisibilityPolicy, VisibilityViewer};
use sdkwork_utils_rust::{SdkWorkCommandData, SdkWorkPageData, SdkWorkResourceData};

use crate::list_query::{McpAdminServerSummaryQuery, McpInvocationListQuery, SdkWorkListQuery};
use crate::response::{item_data, page_data_from_total, paginate_items, ApiProblem, ApiResult};

impl From<McpServiceError> for ApiProblem {
    fn from(error: McpServiceError) -> Self {
        match error {
            McpServiceError::NotFound(message) => ApiProblem::not_found(message),
            McpServiceError::InvalidArgument(message) => ApiProblem::bad_request(message),
            McpServiceError::Conflict(message) => ApiProblem::conflict(message),
            McpServiceError::OrganizationScopeRequired(message) => {
                ApiProblem::organization_access_denied(message)
            }
            McpServiceError::Repository(message) => {
                // The problem envelope masks internal detail from clients, so
                // the server log is the only place the cause survives. Without
                // this line a repository failure is an undebuggable HTTP 500.
                tracing::error!(error = %message, "mcp repository operation failed");
                ApiProblem::internal_server_error(message)
            }
        }
    }
}

/// Page window for the store-level catalog list queries.
fn page_bounds(query: &SdkWorkListQuery) -> (i64, i64) {
    let limit = i64::from(query.effective_page_size());
    let page = i64::from(query.effective_page());
    (limit, (page - 1) * limit)
}

fn filter_by_keyword<T, F>(items: Vec<T>, query: &SdkWorkListQuery, matches: F) -> Vec<T>
where
    F: Fn(&T, &str) -> bool,
{
    let Some(keyword) = query.search_keyword() else {
        return items;
    };
    let keyword = keyword.to_lowercase();
    items
        .into_iter()
        .filter(|item| matches(item, keyword.as_str()))
        .collect()
}

fn filter_servers(items: Vec<McpServerRecord>, query: &SdkWorkListQuery) -> Vec<McpServerRecord> {
    filter_by_keyword(items, query, |item, keyword| {
        item.name.to_lowercase().contains(keyword)
            || item.server_key.to_lowercase().contains(keyword)
            || item
                .description
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(keyword)
            || item
                .category_code
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(keyword)
            || item
                .tags
                .iter()
                .any(|tag| tag.to_lowercase().contains(keyword))
    })
}

fn filter_tools(items: Vec<McpToolRecord>, query: &SdkWorkListQuery) -> Vec<McpToolRecord> {
    filter_by_keyword(items, query, |item, keyword| {
        item.name.to_lowercase().contains(keyword) || item.tool_key.to_lowercase().contains(keyword)
    })
}

fn filter_resources(
    items: Vec<McpResourceRecord>,
    query: &SdkWorkListQuery,
) -> Vec<McpResourceRecord> {
    filter_by_keyword(items, query, |item, keyword| {
        item.name.to_lowercase().contains(keyword)
            || item.resource_key.to_lowercase().contains(keyword)
    })
}

fn filter_prompts(items: Vec<McpPromptRecord>, query: &SdkWorkListQuery) -> Vec<McpPromptRecord> {
    filter_by_keyword(items, query, |item, keyword| {
        item.name.to_lowercase().contains(keyword)
            || item.prompt_key.to_lowercase().contains(keyword)
    })
}

/// Backend-maintained industry category template catalog.
pub async fn retrieve_category_templates<R: McpRepository>(
    service: &McpService<R>,
) -> ApiResult<SdkWorkResourceData<CategoryTemplateCatalog>> {
    Ok(item_data(service.list_category_templates()))
}

/// Initializes one backend-maintained industry category template into the
/// caller's exact login scope.
pub async fn apply_category_template<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    template_code: &str,
    command: ApplyCategoryTemplateCommand,
) -> ApiResult<SdkWorkResourceData<CategoryTemplateApplyResult>> {
    let result = service
        .apply_category_template(
            tenant_id,
            organization_id,
            operator_id,
            template_code,
            command.locale.as_deref(),
        )
        .await?;
    Ok(item_data(result))
}

/// Backend-maintained industry data template catalog.
pub async fn retrieve_data_templates<R: McpRepository>(
    service: &McpService<R>,
) -> ApiResult<SdkWorkResourceData<DataTemplateCatalog>> {
    Ok(item_data(service.list_data_templates()))
}

/// Initializes one backend-maintained industry data template into the
/// caller's exact login scope after the required categories exist.
pub async fn apply_data_template<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    template_code: &str,
    command: ApplyDataTemplateCommand,
) -> ApiResult<SdkWorkResourceData<DataTemplateApplyResult>> {
    let result = service
        .apply_data_template(
            tenant_id,
            organization_id,
            operator_id,
            template_code,
            command.locale.as_deref(),
        )
        .await?;
    Ok(item_data(result))
}

pub async fn list_categories<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<McpServerCategoryRecord>> {
    query.validate()?;
    let lifecycle_status = query.lifecycle_status_filter()?;
    let filter = query.catalog_filter();
    let (limit, offset) = page_bounds(query);
    let (items, total) = service
        .list_categories_page(
            tenant_id,
            organization_id,
            &filter,
            query.search_keyword(),
            lifecycle_status,
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// Application catalog category listing: only catalog-visible categories
/// (`lifecycle_status = active`, not soft-deleted), so the marketplace never
/// offers a chip that files nothing.
pub async fn list_catalog_categories<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<McpServerCategoryRecord>> {
    query.validate()?;
    let filter = query.catalog_filter();
    let (limit, offset) = page_bounds(query);
    let (items, total) = service
        .list_catalog_categories_page(
            tenant_id,
            organization_id,
            &filter,
            query.search_keyword(),
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// Application marketplace entry listing: published catalog entries of the
/// resolved tenant (plus the caller's organization lane and the tenant-level
/// `organization_id = 0` entries), ordered by `sort_order, entry_key` in the
/// store and already nested with each entry's servers and prompts so the market
/// renders from one request.
pub async fn list_catalog_entries<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<McpCatalogEntryRecord>> {
    query.validate()?;
    let filter = query.catalog_filter();
    let (limit, offset) = page_bounds(query);
    let (items, total) = service
        .list_catalog_entries(
            tenant_id,
            organization_id,
            query.search_keyword(),
            filter.category_code(),
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// Application marketplace entry retrieval by `entry_key`.
///
/// The store's by-key read carries the published gate (`lifecycle_status =
/// active` and `published`), so a draft, disabled or unpublished entry is
/// reported with the same `404` vocabulary as an unknown server instead of
/// leaking through a guessed key.
pub async fn get_catalog_entry<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    entry_key: &str,
) -> ApiResult<SdkWorkResourceData<McpCatalogEntryRecord>> {
    let record = service
        .get_catalog_entry(tenant_id, organization_id, entry_key)
        .await?
        .ok_or_else(|| {
            ApiProblem::not_found(format!("MCP catalog entry {entry_key} was not found"))
        })?;
    Ok(item_data(record))
}

fn catalog_server_not_found(server_key: &str) -> ApiProblem {
    ApiProblem::not_found(format!("MCP server {server_key} is not published"))
}

/// Caller visibility scope for app-facing catalog reads: the organization and
/// user id that select the `organization` and `private` lanes of a server.
///
/// Admin/backend surfaces pass `None` where a shared operation accepts one, so
/// they keep reading every tenant row; the app surface always builds a scope
/// from the request principal.
#[derive(Debug, Clone)]
pub struct CatalogScope {
    organization_id: u64,
    user_id: u64,
    role_codes: Vec<String>,
}

impl CatalogScope {
    pub fn new(organization_id: u64, user_id: u64, role_codes: Vec<String>) -> Self {
        Self {
            organization_id,
            user_id,
            role_codes,
        }
    }

    fn role_codes(&self) -> &[String] {
        &self.role_codes
    }
}

/// Loads the tenant policy and pairs it with the authenticated viewer's roles.
pub async fn catalog_visibility<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    viewer_role_codes: &[String],
) -> ApiResult<VisibilityFilter> {
    // The database is the single authority. Reading the policy on every
    // consumer request makes an enable/disable write immediately effective
    // across instances; a process-local cache would leave a stale-open window.
    let record = service
        .get_visibility_policy(tenant_id, organization_id)
        .await?;
    let policy = VisibilityPolicy {
        role_restriction_enabled: record.role_restriction_enabled,
        version: record.version,
    };
    Ok(VisibilityFilter::new(
        &policy,
        VisibilityViewer::new(viewer_role_codes.iter().cloned()),
    ))
}

/// Fail-closed decision for an app-facing sub-resource read: unless the parent
/// server is catalog-visible to the caller, the child read is reported with the
/// same `404` vocabulary as an unknown server, so a known `server_id` of a
/// private or other-organization server does not expose its tools, resources,
/// prompts or invocations.
fn sub_resource_scope(server_visible: bool) -> Result<(), ApiProblem> {
    if server_visible {
        Ok(())
    } else {
        Err(ApiProblem::not_found("MCP server is not published"))
    }
}

/// Resolves the parent server of an app-facing sub-resource read.
///
/// `None` is the backend-admin path: the caller has already bound the exact
/// organization lane. `Some(scope)` is the fail-closed application path and
/// returns the visible parent record so the child query can bind the server's
/// owning organization without hiding tenant/public servers from other
/// organizations' callers.
async fn resolve_sub_resource_server<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    server_id: u64,
    scope: Option<CatalogScope>,
) -> ApiResult<Option<McpServerRecord>> {
    let Some(scope) = scope else {
        return Ok(None);
    };
    let visibility = catalog_visibility(service, tenant_id, scope.organization_id, scope.role_codes()).await?;
    let server = service
        .get_catalog_server_by_id(
            tenant_id,
            scope.organization_id,
            scope.user_id,
            server_id,
            &visibility,
        )
        .await?;
    sub_resource_scope(server.is_some())?;
    Ok(server)
}

/// Application catalog retrieval: a server the marketplace list would not
/// publish or expose to this caller must not be readable by key either, so a
/// draft, a disabled row or another scope's row stays hidden instead of
/// leaking through a guessed `server_key`.
pub async fn get_catalog_server<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    server_key: &str,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkResourceData<McpServerRecord>> {
    let visibility = catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
    let record = service
        .get_catalog_server(tenant_id, organization_id, user_id, server_key, &visibility)
        .await?
        .ok_or_else(|| catalog_server_not_found(server_key))?;
    // The store already applies the catalog lifecycle gate and the visibility
    // scope; this check keeps the active-only contract at the boundary too.
    if !catalog_visible_server(&record) {
        return Err(catalog_server_not_found(server_key));
    }
    Ok(item_data(record))
}

/// True when a stored server is part of the application catalog.
///
/// Mirrors the repository's `CATALOG_VISIBLE_FILTER` (`lifecycle_status = active`
/// and not soft-deleted); the repository already excludes soft-deleted rows
/// from every read, so only the lifecycle half is left to check here.
pub fn catalog_visible_server(record: &McpServerRecord) -> bool {
    record.lifecycle_status == McpLifecycleStatus::Active
}

/// Admin inventory listing: every non-deleted server, including drafts and
/// disabled rows, narrowed by the catalog view filters, the keyword and the
/// optional lifecycle narrowing.
pub async fn list_public_servers<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<McpServerRecord>> {
    query.validate()?;
    let filter = query.catalog_filter();
    let (limit, offset) = page_bounds(query);
    let (items, total) = service
        .list_public_servers_page(tenant_id, &filter, query.search_keyword(), limit, offset)
        .await?;
    Ok(page_data_from_total(items, total, query))
}

pub async fn import_public_server<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    server_key: &str,
) -> ApiResult<SdkWorkResourceData<McpServerRecord>> {
    Ok(item_data(
        service
            .import_public_server(tenant_id, organization_id, operator_id, server_key)
            .await?,
    ))
}

pub async fn publish_public_server<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    server_key: &str,
) -> ApiResult<SdkWorkResourceData<PublicMarketPublicationRecord>> {
    Ok(item_data(
        service
            .publish_public_server(tenant_id, organization_id, operator_id, server_key)
            .await?,
    ))
}

pub async fn unpublish_public_server<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_key: &str,
) -> ApiResult<SdkWorkCommandData> {
    service
        .unpublish_public_server(tenant_id, organization_id, server_key)
        .await?;
    Ok(SdkWorkCommandData::accepted())
}

pub async fn list_public_server_publications<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<PublicMarketPublicationRecord>> {
    query.validate()?;
    let items = service
        .list_public_server_publications(tenant_id, organization_id)
        .await?;
    Ok(paginate_items(items, query))
}

pub async fn list_public_categories<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<McpServerCategoryRecord>> {
    query.validate()?;
    let lifecycle_status = query.lifecycle_status_filter()?;
    let filter = query.catalog_filter();
    let (limit, offset) = page_bounds(query);
    let (items, total) = service
        .list_public_categories_page(
            tenant_id,
            &filter,
            query.search_keyword(),
            lifecycle_status,
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

pub async fn import_public_category<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    category_code: &str,
) -> ApiResult<SdkWorkResourceData<McpServerCategoryRecord>> {
    Ok(item_data(
        service
            .import_public_category(tenant_id, organization_id, operator_id, category_code)
            .await?,
    ))
}

pub async fn import_public_featured_shelf<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    scope: &str,
    shelf_code: &str,
) -> ApiResult<SdkWorkResourceData<FeaturedShelfAdminRecord>> {
    Ok(item_data(
        service
            .import_public_featured_shelf(tenant_id, organization_id, operator_id, scope, shelf_code)
            .await?,
    ))
}

pub async fn list_servers<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<McpServerRecord>> {
    query.validate()?;
    let lifecycle_status = query.lifecycle_status_filter()?;
    let filter = query.catalog_filter();
    let (limit, offset) = page_bounds(query);
    let (items, total) = service
        .list_servers_page(
            tenant_id,
            organization_id,
            &filter,
            query.search_keyword(),
            lifecycle_status,
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// Backend-admin server summary: the whole filtered result set, aggregated by
/// the store under the same tenant, organization and catalog filters as
/// [`list_servers`], without its page window. A page-local count would
/// mis-state the header cards as soon as the list spans more than one page.
pub async fn summarize_servers<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &McpAdminServerSummaryQuery,
) -> ApiResult<McpServerSummary> {
    let lifecycle_status = query.lifecycle_status_filter()?;
    let filter = query.catalog_filter();
    Ok(service
        .summarize_servers(
            tenant_id,
            organization_id,
            &filter,
            query.search_keyword(),
            lifecycle_status,
        )
        .await?)
}

/// Application catalog listing: only catalog-visible servers
/// (`lifecycle_status = active`, not soft-deleted) within the caller's
/// visibility scope, narrowed by the catalog view filters and the keyword.
pub async fn list_catalog_servers<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    query: &SdkWorkListQuery,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkPageData<McpServerRecord>> {
    query.validate()?;
    let filter = query.catalog_filter();
    let visibility = catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
    let (limit, offset) = page_bounds(query);
    let (items, total) = service
        .list_catalog_servers_page(
            tenant_id,
            organization_id,
            user_id,
            &filter,
            query.search_keyword(),
            limit,
            offset,
            &visibility,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

pub async fn list_owned_servers<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    owner_user_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<McpServerRecord>> {
    query.validate()?;
    let items = service
        .list_owned_servers(tenant_id, organization_id, owner_user_id)
        .await?;
    Ok(paginate_items(filter_servers(items, query), query))
}

/// Reads the tenant's role-restriction policy for the MCP catalog.
pub async fn get_visibility_policy<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
) -> ApiResult<SdkWorkResourceData<VisibilityPolicyRecord>> {
    Ok(item_data(
        service
            .get_visibility_policy(tenant_id, organization_id)
            .await?,
    ))
}

/// Flips the tenant's role-restriction policy with optimistic concurrency.
pub async fn update_visibility_policy<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    role_restriction_enabled: bool,
    expected_version: u64,
    updated_by: u64,
) -> ApiResult<SdkWorkResourceData<VisibilityPolicyRecord>> {
    let record = service
        .update_visibility_policy(
            tenant_id,
            organization_id,
            role_restriction_enabled,
            expected_version,
            updated_by,
        )
        .await?;
    Ok(item_data(record))
}

pub async fn get_server<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_key: &str,
) -> ApiResult<SdkWorkResourceData<McpServerRecord>> {
    let record = service
        .get_server(tenant_id, organization_id, server_key)
        .await?;
    Ok(item_data(record))
}

pub async fn list_connectors<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<McpConnectorRecord>> {
    query.validate()?;
    let (limit, offset) = page_bounds(query);
    let (items, total) = service
        .list_connectors_page(
            tenant_id,
            organization_id,
            server_id,
            query.search_keyword(),
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// Shared tool listing for one server.
///
/// The application surface passes the caller scope and gets a `404` when the
/// parent server is not catalog-visible; the backend passes `None` and keeps its
/// unscoped admin behaviour (every non-deleted tool of the server).
///
/// `include_disabled` reaches the store: the app surface always passes `false`
/// so the marketplace only offers enabled tools, while the backend-admin
/// listing reads the disabled rows too (the same rows `get_tool` already
/// returns per key). Pagination, ordering and the `q` keyword are identical in
/// both modes.
pub async fn list_tools<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    scope: Option<CatalogScope>,
    query: &SdkWorkListQuery,
    include_disabled: bool,
) -> ApiResult<SdkWorkPageData<McpToolRecord>> {
    let child_organization_id = resolve_sub_resource_server(service, tenant_id, server_id, scope)
        .await?
        .map(|server| server.organization_id)
        .unwrap_or(organization_id);
    query.validate()?;
    let items = service
        .list_tools(
            tenant_id,
            child_organization_id,
            server_id,
            include_disabled,
        )
        .await?;
    Ok(paginate_items(filter_tools(items, query), query))
}

/// Shared tool retrieval. The app surface passes the caller scope and gets a
/// `404` when the parent server is not catalog-visible; the backend passes
/// `None` and keeps its unscoped admin behaviour.
pub async fn get_tool<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    scope: Option<CatalogScope>,
    tool_key: &str,
) -> ApiResult<SdkWorkResourceData<McpToolRecord>> {
    let app_facing = scope.is_some();
    let child_organization_id = resolve_sub_resource_server(service, tenant_id, server_id, scope)
        .await?
        .map(|server| server.organization_id)
        .unwrap_or(organization_id);
    let record = service
        .get_tool(tenant_id, child_organization_id, server_id, tool_key)
        .await?;
    // The parent guard proves the server is published; the child itself must
    // be published too, or a disabled tool would leak through a guessed key.
    if app_facing
        && !(record.enabled && record.lifecycle_status == McpLifecycleStatus::Active)
    {
        return Err(ApiProblem::not_found(tool_key.to_string()));
    }
    Ok(item_data(record))
}

pub async fn get_category<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    category_code: &str,
) -> ApiResult<SdkWorkResourceData<McpServerCategoryRecord>> {
    let record = service
        .get_category(tenant_id, organization_id, category_code)
        .await?;
    Ok(item_data(record))
}

pub async fn get_connector<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    connector_key: &str,
) -> ApiResult<SdkWorkResourceData<McpConnectorRecord>> {
    let record = service
        .get_connector(tenant_id, organization_id, server_id, connector_key)
        .await?;
    Ok(item_data(record))
}

/// Shared resource retrieval, guarded by the parent server's catalog scope on
/// the application surface and unscoped (`None`) for the backend.
pub async fn get_resource<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    scope: Option<CatalogScope>,
    resource_key: &str,
) -> ApiResult<SdkWorkResourceData<McpResourceRecord>> {
    let app_facing = scope.is_some();
    let child_organization_id = resolve_sub_resource_server(service, tenant_id, server_id, scope)
        .await?
        .map(|server| server.organization_id)
        .unwrap_or(organization_id);
    let record = service
        .get_resource(tenant_id, child_organization_id, server_id, resource_key)
        .await?;
    if app_facing
        && !(record.enabled && record.lifecycle_status == McpLifecycleStatus::Active)
    {
        return Err(ApiProblem::not_found(resource_key.to_string()));
    }
    Ok(item_data(record))
}

/// Shared prompt retrieval, guarded by the parent server's catalog scope on the
/// application surface and unscoped (`None`) for the backend.
pub async fn get_prompt<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    scope: Option<CatalogScope>,
    prompt_key: &str,
) -> ApiResult<SdkWorkResourceData<McpPromptRecord>> {
    let app_facing = scope.is_some();
    let child_organization_id = resolve_sub_resource_server(service, tenant_id, server_id, scope)
        .await?
        .map(|server| server.organization_id)
        .unwrap_or(organization_id);
    let record = service
        .get_prompt(tenant_id, child_organization_id, server_id, prompt_key)
        .await?;
    if app_facing
        && !(record.enabled && record.lifecycle_status == McpLifecycleStatus::Active)
    {
        return Err(ApiProblem::not_found(prompt_key.to_string()));
    }
    Ok(item_data(record))
}

/// Shared resource listing for one server, guarded by the parent server's
/// catalog scope on the application surface and unscoped (`None`) for the
/// backend.
///
/// `include_disabled` reaches the store: the app surface always passes `false`
/// so the marketplace only offers enabled resources, while the backend-admin
/// listing reads the disabled rows too (the same rows `get_resource` already
/// returns per key). Pagination, ordering and the `q` keyword are identical in
/// both modes.
pub async fn list_resources<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    scope: Option<CatalogScope>,
    query: &SdkWorkListQuery,
    include_disabled: bool,
) -> ApiResult<SdkWorkPageData<McpResourceRecord>> {
    let child_organization_id = resolve_sub_resource_server(service, tenant_id, server_id, scope)
        .await?
        .map(|server| server.organization_id)
        .unwrap_or(organization_id);
    query.validate()?;
    let items = service
        .list_resources(
            tenant_id,
            child_organization_id,
            server_id,
            include_disabled,
        )
        .await?;
    Ok(paginate_items(filter_resources(items, query), query))
}

/// Shared prompt listing for one server, guarded by the parent server's
/// catalog scope on the application surface and unscoped (`None`) for the
/// backend.
///
/// `include_disabled` reaches the store: the app surface always passes `false`
/// so the marketplace only offers enabled prompts, while the backend-admin
/// listing reads the disabled rows too (the same rows `get_prompt` already
/// returns per key). Pagination, ordering and the `q` keyword are identical in
/// both modes.
pub async fn list_prompts<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    scope: Option<CatalogScope>,
    query: &SdkWorkListQuery,
    include_disabled: bool,
) -> ApiResult<SdkWorkPageData<McpPromptRecord>> {
    let child_organization_id = resolve_sub_resource_server(service, tenant_id, server_id, scope)
        .await?
        .map(|server| server.organization_id)
        .unwrap_or(organization_id);
    query.validate()?;
    let items = service
        .list_prompts(
            tenant_id,
            child_organization_id,
            server_id,
            include_disabled,
        )
        .await?;
    Ok(paginate_items(filter_prompts(items, query), query))
}

/// Owner scope of the shared invocation list.
///
/// `None` is the tenant-wide admin view: only the backend asks for it. The
/// application surface always passes a scope and the store filters rows by the
/// scope's user id, so a request without a resolved actor records `0` and
/// reads no other user's row instead of widening to the tenant.
fn invocation_user_scope(scope: Option<CatalogScope>) -> Option<u64> {
    scope.map(|scope| scope.user_id)
}

/// Shared invocation listing, filtered and windowed by the store.
///
/// The application surface passes the caller scope and reads only that user's
/// invocations; the backend passes `None` and keeps the tenant-wide admin view.
/// When the query narrows to a `server_id`, the app surface also runs the
/// parent-server visibility guard so a hidden parent server stays unreadable.
pub async fn list_invocations<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    scope: Option<CatalogScope>,
    query: &McpInvocationListQuery,
) -> ApiResult<SdkWorkPageData<McpInvocationRecord>> {
    if let Some(server_id) = query.server_id {
        if scope.is_some() {
            let _ = resolve_sub_resource_server(service, tenant_id, server_id, scope.clone()).await?;
        } else {
            service
                .get_server_by_id(tenant_id, organization_id, server_id)
                .await?;
        }
    }
    query.validate()?;
    let user_id = invocation_user_scope(scope);
    let (limit, offset) = page_bounds(&query.list);
    let (items, total) = service
        .list_invocations(
            tenant_id,
            organization_id,
            query.server_id,
            user_id,
            query.list.search_keyword(),
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, &query.list))
}

pub async fn append_invocation<R: McpRepository>(
    service: &McpService<R>,
    record: McpInvocationRecord,
) -> ApiResult<SdkWorkResourceData<McpInvocationRecord>> {
    let saved = service.append_invocation(record).await?;
    Ok(item_data(saved))
}

pub async fn upsert_category<R: McpRepository>(
    service: &McpService<R>,
    record: McpServerCategoryRecord,
) -> ApiResult<SdkWorkResourceData<McpServerCategoryRecord>> {
    let saved = service.upsert_category(record).await?;
    Ok(item_data(saved))
}

pub async fn update_category<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    category_code: &str,
    command: McpCategoryUpdate,
) -> ApiResult<SdkWorkResourceData<McpServerCategoryRecord>> {
    let saved = service
        .update_category(tenant_id, organization_id, category_code, command)
        .await?;
    Ok(item_data(saved))
}

/// Sibling move accepted: the command payload carries no full resource body.
pub async fn move_category<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    category_code: &str,
    direction: McpCategoryMoveDirection,
) -> ApiResult<SdkWorkCommandData> {
    service
        .move_category(tenant_id, organization_id, category_code, direction)
        .await?;
    Ok(SdkWorkCommandData::accepted())
}

pub async fn upsert_server<R: McpRepository>(
    service: &McpService<R>,
    record: McpServerRecord,
) -> ApiResult<SdkWorkResourceData<McpServerRecord>> {
    let saved = service.upsert_server(record).await?;
    Ok(item_data(saved))
}

pub async fn delete_server<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_key: &str,
) -> ApiResult<SdkWorkResourceData<McpServerRecord>> {
    let deleted = service
        .delete_server(tenant_id, organization_id, server_key)
        .await?;
    Ok(item_data(deleted))
}

/// Outcome of a tenant-wide bulk status flip: how many rows moved, from
/// which status, to which status. `updated_count = 0` means the tenant had
/// nothing at the source status (the command is idempotent by construction).
#[derive(Debug, serde::Serialize)]
pub struct BulkSetStatusResult {
    pub updated_count: u64,
    pub source_status: McpLifecycleStatus,
    pub target_status: McpLifecycleStatus,
}

fn bulk_source_or_bad_request(
    target_status: McpLifecycleStatus,
) -> ApiResult<McpLifecycleStatus> {
    target_status.bulk_source_status().ok_or_else(|| {
        ApiProblem::bad_request("target lifecycle_status must be active or disabled")
    })
}

/// Tenant-wide bulk server enable/disable in one store statement.
pub async fn set_servers_status<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    target_status: McpLifecycleStatus,
    category_code: Option<&str>,
) -> ApiResult<BulkSetStatusResult> {
    let source_status = bulk_source_or_bad_request(target_status)?;
    let updated_count = service
        .set_servers_status(tenant_id, organization_id, target_status, category_code)
        .await?;
    Ok(BulkSetStatusResult {
        updated_count,
        source_status,
        target_status,
    })
}

/// Tenant-wide bulk category enable/disable, scoped to the caller's tenant.
pub async fn set_categories_status<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    target_status: McpLifecycleStatus,
) -> ApiResult<BulkSetStatusResult> {
    let source_status = bulk_source_or_bad_request(target_status)?;
    let updated_count = service
        .set_categories_status(tenant_id, organization_id, target_status)
        .await?;
    Ok(BulkSetStatusResult {
        updated_count,
        source_status,
        target_status,
    })
}

pub async fn upsert_connector<R: McpRepository>(
    service: &McpService<R>,
    record: McpConnectorRecord,
) -> ApiResult<SdkWorkResourceData<McpConnectorRecord>> {
    let saved = service.upsert_connector(record).await?;
    Ok(item_data(saved))
}

pub async fn delete_connector<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    connector_key: &str,
) -> ApiResult<SdkWorkResourceData<McpConnectorRecord>> {
    let deleted = service
        .delete_connector(tenant_id, organization_id, server_id, connector_key)
        .await?;
    Ok(item_data(deleted))
}

pub async fn delete_category<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    category_code: &str,
) -> ApiResult<SdkWorkResourceData<McpServerCategoryRecord>> {
    let deleted = service
        .delete_category(tenant_id, organization_id, category_code)
        .await?;
    Ok(item_data(deleted))
}

pub async fn delete_tool<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    tool_key: &str,
) -> ApiResult<SdkWorkResourceData<McpToolRecord>> {
    let deleted = service
        .delete_tool(tenant_id, organization_id, server_id, tool_key)
        .await?;
    Ok(item_data(deleted))
}

pub async fn delete_resource<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    resource_key: &str,
) -> ApiResult<SdkWorkResourceData<McpResourceRecord>> {
    let deleted = service
        .delete_resource(tenant_id, organization_id, server_id, resource_key)
        .await?;
    Ok(item_data(deleted))
}

pub async fn delete_prompt<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    prompt_key: &str,
) -> ApiResult<SdkWorkResourceData<McpPromptRecord>> {
    let deleted = service
        .delete_prompt(tenant_id, organization_id, server_id, prompt_key)
        .await?;
    Ok(item_data(deleted))
}

pub async fn upsert_tool<R: McpRepository>(
    service: &McpService<R>,
    record: McpToolRecord,
) -> ApiResult<SdkWorkResourceData<McpToolRecord>> {
    let saved = service.upsert_tool(record).await?;
    Ok(item_data(saved))
}

pub async fn upsert_resource<R: McpRepository>(
    service: &McpService<R>,
    record: McpResourceRecord,
) -> ApiResult<SdkWorkResourceData<McpResourceRecord>> {
    let saved = service.upsert_resource(record).await?;
    Ok(item_data(saved))
}

pub async fn upsert_prompt<R: McpRepository>(
    service: &McpService<R>,
    record: McpPromptRecord,
) -> ApiResult<SdkWorkResourceData<McpPromptRecord>> {
    let saved = service.upsert_prompt(record).await?;
    Ok(item_data(saved))
}

/// Whether a curated shelf and its governance columns are visible to one
/// consumer.
///
/// The shelf audience lane is independent of its role grants: `public` and
/// `tenant` are tenant-wide, `organization` belongs to the caller's
/// organization, and `private` belongs to its creator. Grants only narrow the
/// shelf further when the tenant policy is on.
fn featured_shelf_visible_to_viewer(
    record: &FeaturedShelfAdminRecord,
    organization_id: u64,
    user_id: u64,
    visibility: &VisibilityFilter,
) -> bool {
    let lane_visible = match record.visibility.as_str() {
        "public" | "tenant" => true,
        "organization" => record.organization_id == organization_id,
        "private" => record.created_by == user_id,
        _ => false,
    };
    let role_restricted = record
        .allowed_role_codes
        .iter()
        .any(|code| !code.trim().is_empty());
    lane_visible && visibility.allows_record(role_restricted, &record.allowed_role_codes)
}

/// Curated MCP shelves of one scope for the authenticated consumer.
///
/// A shelf is a single placement or a collection, and its members are MCP
/// `serverKey`s this catalog resolves. Both the shelf's own audience/role
/// grants and each member server's catalogue visibility (lifecycle, audience,
/// tenant role policy and IAM viewer roles) are applied before the keyword
/// filter, totals and page window. A shelf whose members are all hidden is
/// omitted entirely rather than returned as an empty shelf carrying a title.
pub async fn list_featured_shelves<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    scope: &str,
    viewer_role_codes: &[String],
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<FeaturedShelfRecord>> {
    query.validate()?;
    let visibility = catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
    let records = service
        .list_featured_shelves_admin(tenant_id, organization_id, scope)
        .await?;
    let mut shelves = Vec::new();
    for record in records {
        if !featured_shelf_visible_to_viewer(&record, organization_id, user_id, &visibility) {
            continue;
        }
        let mut shelf = record.shelf;
        let shelf_items = std::mem::take(&mut shelf.items);
        let mut items = Vec::with_capacity(shelf_items.len());
        for item in shelf_items {
            let member_visible = service
                .get_catalog_server(
                    tenant_id,
                    organization_id,
                    user_id,
                    item.item_key.as_str(),
                    &visibility,
                )
                .await?
                .is_some();
            if member_visible {
                items.push(item);
            }
        }
        if items.is_empty() {
            continue;
        }
        shelf.items = items;
        shelves.push(shelf);
    }
    if let Some(keyword) = query.search_keyword() {
        let keyword = keyword.to_lowercase();
        shelves.retain(|shelf| {
            shelf.title.to_lowercase().contains(&keyword)
                || shelf.shelf_code.to_lowercase().contains(&keyword)
                || shelf
                    .description
                    .as_deref()
                    .is_some_and(|description| description.to_lowercase().contains(&keyword))
        });
    }
    let total = i64::try_from(shelves.len()).unwrap_or(i64::MAX);
    let page = usize::try_from(query.effective_page()).unwrap_or(1).max(1);
    let page_size = usize::try_from(query.effective_page_size())
        .unwrap_or(20)
        .max(1);
    let start = page.saturating_sub(1).saturating_mul(page_size);
    let items = shelves.into_iter().skip(start).take(page_size).collect();
    Ok(page_data_from_total(items, total, query))
}

/// Curated MCP shelves plus the governance columns the Admin surface edits.
///
/// The curated list is small, so the catalog filters and pages it in memory
/// after one store read. The page info still reports the honest total, which is
/// what the Admin table renders.
pub async fn list_featured_shelves_admin<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<FeaturedShelfAdminRecord>> {
    query.validate()?;
    let mut shelves = service
        .list_featured_shelves_admin(tenant_id, organization_id, scope)
        .await?;
    if let Some(keyword) = query.search_keyword() {
        let keyword = keyword.to_lowercase();
        shelves.retain(|record| {
            record.shelf.title.to_lowercase().contains(&keyword)
                || record.shelf.shelf_code.to_lowercase().contains(&keyword)
                || record
                    .shelf
                    .description
                    .as_deref()
                    .is_some_and(|description| description.to_lowercase().contains(&keyword))
        });
    }
    let total = i64::try_from(shelves.len()).unwrap_or(i64::MAX);
    let page = usize::try_from(query.effective_page()).unwrap_or(1).max(1);
    let page_size = usize::try_from(query.effective_page_size())
        .unwrap_or(20)
        .max(1);
    let start = page.saturating_sub(1).saturating_mul(page_size);
    let items = shelves.into_iter().skip(start).take(page_size).collect();
    Ok(page_data_from_total(items, total, query))
}

/// Place or replace one shelf and its whole member set.
pub async fn upsert_featured_shelf<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: UpsertFeaturedShelfCommand,
) -> ApiResult<SdkWorkResourceData<FeaturedShelfAdminRecord>> {
    Ok(item_data(
        service
            .upsert_featured_shelf(tenant_id, organization_id, operator_id, &command)
            .await?,
    ))
}

/// Remove one shelf and its members. A missing shelf is not an error.
pub async fn delete_featured_shelf<R: McpRepository>(
    service: &McpService<R>,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    shelf_code: &str,
) -> ApiResult<()> {
    service
        .delete_featured_shelf(tenant_id, organization_id, scope, shelf_code)
        .await?;
    Ok(())
}

/// The only curated catalog this route family serves.
pub fn mcp_featured_scope(scope: Option<&str>) -> ApiResult<&'static str> {
    match scope.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(FEATURED_MCP_SCOPE),
        Some(value) if value == FEATURED_MCP_SCOPE => Ok(FEATURED_MCP_SCOPE),
        Some(value) => Err(ApiProblem::bad_request(format!(
            "unsupported featured scope for the MCP catalog: {value}; expected {FEATURED_MCP_SCOPE}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use sdkwork_mcp_contract::{McpLifecycleStatus, McpTransportKind, McpVisibility};

    use crate::record_builders::{server_record, EntityWriteContext};

    use super::*;

    fn server(key: &str, category: Option<&str>, roles: &[&str]) -> McpServerRecord {
        let mut record = server_record(
            EntityWriteContext {
                tenant_id: 1,
                organization_id: 0,
                operator_id: 7,
            },
            7,
            key.to_string(),
            key.to_string(),
            McpTransportKind::Http,
            McpVisibility::Tenant,
        );
        record.category_code = category.map(str::to_string);
        record.allowed_role_codes = roles.iter().map(|role| role.to_string()).collect();
        record
    }

    #[test]
    fn catalog_visibility_only_publishes_active_servers() {
        let active = server("search", None, &[]);
        assert!(catalog_visible_server(&active));

        let mut draft = server("draft", None, &[]);
        draft.lifecycle_status = McpLifecycleStatus::Draft;
        assert!(!catalog_visible_server(&draft));

        let mut archived = server("archived", None, &[]);
        archived.lifecycle_status = McpLifecycleStatus::Archived;
        assert!(!catalog_visible_server(&archived));
    }

    /// The parent-server guard is the only decision an app-facing sub-resource
    /// read makes before reading the tools/resources/prompts/invocations of a
    /// `server_id`: a catalog-visible parent lets the read through, while a
    /// hidden one (draft, private of someone else, other organization) fails
    /// closed with the same `404` vocabulary as an unknown server.
    #[test]
    fn sub_resource_scope_allows_a_visible_parent_and_404s_a_hidden_one() {
        assert!(sub_resource_scope(true).is_ok());

        let hidden =
            sub_resource_scope(false).expect_err("a hidden parent server must be rejected");
        let rendered = format!("{hidden:?}");
        assert!(
            rendered.contains("404"),
            "expected the not-found status, got {rendered}"
        );
        assert!(
            rendered.contains("MCP server is not published"),
            "expected the catalog 404 vocabulary, got {rendered}"
        );
    }

    /// The invocation owner scope is the only difference between the app and
    /// backend call sites: the backend passes `None` and keeps the tenant-wide
    /// admin view, while the app scope becomes the row-owner filter. A request
    /// whose actor was never resolved carries the `0` sentinel and therefore
    /// stays scoped to nothing owned by another user.
    #[test]
    fn invocation_user_scope_is_none_for_admin_and_owner_scoped_for_the_app() {
        assert_eq!(invocation_user_scope(None), None);
        assert_eq!(
            invocation_user_scope(Some(CatalogScope::new(9, 42, Vec::new()))),
            Some(42)
        );
        assert_eq!(
            invocation_user_scope(Some(CatalogScope::new(0, 0, Vec::new()))),
            Some(0)
        );
    }
}
