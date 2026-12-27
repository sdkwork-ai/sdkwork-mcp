mod catalog_snapshot;
mod featured;
mod in_memory;
mod validation;

#[cfg(test)]
mod featured_tests;
#[cfg(test)]
mod validation_tests;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use async_trait::async_trait;
use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_mcp_contract::{
    category_template_catalog, data_template_catalog, find_category_template, find_data_template,
    CategoryTemplateApplyResult, CategoryTemplateCatalog, DataTemplateApplyResult,
    DataTemplateCatalog, McpCatalogEntryRecord, McpConnectorRecord, McpDataScope,
    McpHealthStatus, McpInvocationRecord, McpLifecycleStatus, McpPromptRecord,
    McpResourceRecord, McpServerCategoryRecord, McpServerRecord, McpServerSummary,
    McpToolRecord, McpTransportKind, McpVisibility, PublicMarketPublicationRecord,
    VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::{trim, CatalogViewFilter};
use std::collections::HashSet;
use thiserror::Error;

pub use featured::{
    is_mcp_featured_scope, validate_featured_shelf_command, FeaturedShelfAdminRecord,
    FeaturedShelfMemberCommand, UpsertFeaturedShelfCommand, FEATURED_KINDS, FEATURED_MCP_SCOPE,
    FEATURED_VISIBILITIES,
};
pub use catalog_snapshot::{EntryWithMountsAndPrompts, McpCatalogSnapshot};
pub use in_memory::InMemoryMcpRepository;

/// Empty input clears a nullable field; non-empty input is trimmed and stored.
fn clearable(value: String) -> Option<String> {
    let normalized = trim(value.as_str());
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

/// Partial update of one category (`PATCH .../categories/{categoryCode}`).
///
/// `None` keeps the stored value; `Some(None)` on the nullable fields clears it,
/// so "clear the description" and "leave the description alone" stay distinct
/// on the wire.
#[derive(Debug, Clone, Default)]
pub struct McpCategoryUpdate {
    pub name: Option<String>,
    pub description: Option<Option<String>>,
    pub parent_id: Option<u64>,
    pub sort_order: Option<i32>,
    pub icon_ref: Option<Option<String>>,
    pub tags: Option<Vec<String>>,
    pub attributes: Option<BTreeMap<String, String>>,
    pub lifecycle_status: Option<McpLifecycleStatus>,
}

/// Which sibling a registry move swaps the category with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpCategoryMoveDirection {
    Up,
    Down,
}

#[derive(Debug, Error)]
pub enum McpServiceError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("conflict: {0}")]
    Conflict(String),
    /// The operation requires a non-zero organization scope (`40304`).
    #[error("organization scope required: {0}")]
    OrganizationScopeRequired(String),
    #[error("repository error: {0}")]
    Repository(String),
}

pub type McpResult<T> = Result<T, McpServiceError>;

fn parse_category_template_locale(locale: Option<&str>) -> McpResult<bool> {
    match locale.map(str::trim).filter(|value| !value.is_empty()) {
        None | Some("zh-CN") => Ok(false),
        Some("en-US") => Ok(true),
        Some(other) => Err(McpServiceError::InvalidArgument(format!(
            "locale must be zh-CN or en-US: {other}"
        ))),
    }
}

#[async_trait]
pub trait McpRepository: Send + Sync {
    async fn list_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerRecord>>;
    /// Admin server listing, filtered and windowed by the store.
    ///
    /// The view filter, the keyword, the optional `lifecycle_status` narrowing
    /// and `limit`/`offset` all reach the database; the returned total is the
    /// filtered row count, not the page size. Soft-deleted rows never appear,
    /// whatever the status narrowing. Rows are newest first
    /// (`created_at DESC, id DESC`).
    async fn list_servers_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerRecord>, i64)>;
    /// Public-market server page: active, non-private tenant-global
    /// (`organization_id = 0`) rows of the verified tenant. Never widens to the
    /// caller's organization rows.
    async fn list_public_servers_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerRecord>, i64)>;
    /// Admin server totals for the whole filtered result set.
    ///
    /// Uses the same tenant, organization, category, role, keyword and
    /// lifecycle predicates as [`McpRepository::list_servers_page`] without its
    /// page window. `total` equals that list's `total` for the same filters;
    /// `active` and `disabled` count the corresponding lifecycle statuses.
    async fn summarize_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
    ) -> McpResult<McpServerSummary>;
    /// Catalog-visible servers only: `lifecycle_status = active`, not
    /// soft-deleted, and within the caller's visibility scope (`tenant` and
    /// `public` for the whole tenant, `organization` for the caller's
    /// organization and `private` for its owner). Draft and disabled rows stay
    /// visible to the admin surface through [`McpRepository::list_servers`] but
    /// never reach application users.
    async fn list_catalog_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        visibility: &VisibilityFilter,
    ) -> McpResult<Vec<McpServerRecord>>;
    /// Catalog-visible server listing, filtered and windowed by the store and
    /// scoped to the caller's organization and user id.
    async fn list_catalog_servers_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
        visibility: &VisibilityFilter,
    ) -> McpResult<(Vec<McpServerRecord>, i64)>;
    /// Catalog-visible server lookup by key under the same lifecycle gate and
    /// visibility scope as [`McpRepository::list_catalog_servers`].
    ///
    /// The plain [`McpRepository::get_server`] stays unscoped for admin and
    /// owned paths; this read returns `None` for rows the catalog would not
    /// list instead of leaking them through a guessed key.
    async fn get_catalog_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        server_key: &str,
        visibility: &VisibilityFilter,
    ) -> McpResult<Option<McpServerRecord>>;
    /// Catalog-visible server lookup by id: the same lifecycle gate and
    /// visibility scope as [`McpRepository::get_catalog_server`].
    ///
    /// App-facing sub-resource reads (`tools`, `resources`, `prompts`,
    /// invocations filtered by `server_id`) use this to reject a known but
    /// hidden parent server before reading its children. The returned record
    /// also supplies the parent server's owning organization for the child
    /// query, so a public or tenant-shared server remains readable without
    /// widening to another organization's rows.
    async fn get_catalog_server_by_id(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        server_id: u64,
        visibility: &VisibilityFilter,
    ) -> McpResult<Option<McpServerRecord>>;
    async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<VisibilityPolicyRecord>;
    async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> McpResult<VisibilityPolicyRecord>;
    async fn list_owned_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        owner_user_id: u64,
    ) -> McpResult<Vec<McpServerRecord>>;
    async fn get_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord>;
    async fn get_server_by_id(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
    ) -> McpResult<McpServerRecord>;
    async fn upsert_server(&self, record: McpServerRecord) -> McpResult<McpServerRecord>;
    async fn delete_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord>;

    /// Clones one active tenant-global public server plus its connectors,
    /// tools, resources, prompts and role grants into `organization_id`.
    async fn import_public_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord>;
    /// Clones one organization-owned server (with connectors, tools, resources,
    /// prompts and role grants) into the tenant-global public-market bucket.
    async fn publish_public_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        server_key: &str,
    ) -> McpResult<PublicMarketPublicationRecord>;
    /// Removes the public-market clone published from this organization's
    /// server; the source server is untouched.
    async fn unpublish_public_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<()>;
    /// Organization-owned servers currently linked to an active public clone.
    async fn list_public_server_publications(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<PublicMarketPublicationRecord>>;
    /// Tenant-wide bulk status flip in one statement: every live server whose
    /// status is `source` moves to `target`, optionally narrowed to one
    /// category code. Returns the number of rows moved; rows already at the
    /// target status are untouched, so a repeated call reports `0`.
    async fn set_servers_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        source_status: McpLifecycleStatus,
        target_status: McpLifecycleStatus,
        category_code: Option<&str>,
    ) -> McpResult<u64>;

    async fn list_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerCategoryRecord>>;
    /// Admin category listing, filtered and windowed by the store.
    ///
    /// The category selector, the keyword, the optional `lifecycle_status`
    /// narrowing and `limit`/`offset` all reach the database; the returned
    /// total is the filtered row count. Soft-deleted rows never appear. Rows
    /// keep `sort_order ASC` first and fall back to newest
    /// (`created_at DESC, id DESC`).
    async fn list_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerCategoryRecord>, i64)>;
    /// Catalog-visible categories only: `lifecycle_status = active` and not
    /// soft-deleted. Draft, disabled and archived categories stay visible to
    /// the admin surface through [`McpRepository::list_categories`] but never
    /// reach application users, so the marketplace cannot offer a chip that
    /// files nothing.
    async fn list_catalog_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerCategoryRecord>>;
    /// Catalog-visible category listing, filtered and windowed by the store.
    async fn list_catalog_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerCategoryRecord>, i64)>;
    async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> McpResult<McpServerCategoryRecord>;
    async fn upsert_category(
        &self,
        record: McpServerCategoryRecord,
    ) -> McpResult<McpServerCategoryRecord>;
    async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> McpResult<McpServerCategoryRecord>;
    /// Tenant-wide bulk category status flip in one statement, scoped to the
    /// caller's own tenant rows (platform rows at tenant `0` are never moved).
    /// Returns the number of rows moved.
    async fn set_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        source_status: McpLifecycleStatus,
        target_status: McpLifecycleStatus,
    ) -> McpResult<u64>;
    /// Rewrites `(ids, sort_order)` rows of one sibling group in a single
    /// statement. The caller has already computed the complete new order.
    async fn apply_category_order(
        &self,
        tenant_id: u64,
        organization_id: u64,
        orders: &[(u64, i32)],
    ) -> McpResult<()>;

    /// Published marketplace catalog entry page for the application surface.
    ///
    /// The store returns the page rows already nested with their server mounts
    /// and prompts, ordered by `sort_order, entry_key`. `keyword` matches
    /// `entry_key`, `name`, `vendor`, `summary`, `description` and the tag
    /// list case-insensitively; `category_code` keeps one registry category;
    /// the returned total is the filtered row count, not the page size. The
    /// resolved organization scope is primary: `organization_id = 0` reads
    /// only the tenant-global lane, while a positive id reads its own entries
    /// plus tenant-global entries no live published same-key organization row
    /// shadows (declared read-only base-data fallback).
    async fn list_catalog_entries(
        &self,
        tenant_id: u64,
        organization_id: u64,
        keyword: Option<&str>,
        category_code: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpCatalogEntryRecord>, i64)>;
    /// One published catalog entry by `entry_key`, nested with its server
    /// mounts and prompts.
    ///
    /// The read shares the list's published gate (`lifecycle_status = active`
    /// and `published`): a draft, disabled or unpublished entry is reported as
    /// `None` instead of leaking through a guessed key. A positive organization
    /// scope selects its own row first and falls back to the tenant-global row
    /// only when no organization row matches; a tenant login reads only the
    /// tenant-global row. `None` reports a key the caller's resolved scope does
    /// not hold.
    async fn get_catalog_entry(
        &self,
        tenant_id: u64,
        organization_id: u64,
        entry_key: &str,
    ) -> McpResult<Option<McpCatalogEntryRecord>>;

    /// The whole published connector catalog of one tenant, when this store
    /// keeps it in process memory.
    ///
    /// A store that keeps no snapshot reports `None`, and the catalog reads keep
    /// windowing the page statement. A store that keeps one gets its unfiltered
    /// pages and the one-shot snapshot route served from it; filtered reads
    /// always keep the statement, because only the statement can decide which
    /// localized text a keyword matches.
    async fn catalog_snapshot(&self, tenant_id: u64) -> McpResult<Option<Arc<McpCatalogSnapshot>>> {
        let _ = tenant_id;
        Ok(None)
    }

    async fn list_connectors(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
    ) -> McpResult<Vec<McpConnectorRecord>>;
    /// Admin connector listing, filtered and windowed by the store.
    ///
    /// The keyword matches `connector_key` case-insensitively; the returned
    /// total is the filtered row count, not the page size. Rows are newest first
    /// (`created_at DESC, id DESC`).
    async fn list_connectors_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpConnectorRecord>, i64)>;
    async fn get_connector(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        connector_key: &str,
    ) -> McpResult<McpConnectorRecord>;
    async fn upsert_connector(&self, record: McpConnectorRecord) -> McpResult<McpConnectorRecord>;
    async fn delete_connector(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        connector_key: &str,
    ) -> McpResult<McpConnectorRecord>;

    /// Tools of one server, ordered by `sort_weight`, then newest first
    /// (`created_at DESC, id DESC`).
    ///
    /// The app-facing listing wants what the server currently serves, so it
    /// passes `include_disabled = false` and the store keeps the `enabled` gate.
    /// The backend-admin listing passes `true`: an operator manages the disabled
    /// rows too, and `get_tool` already reads one by key regardless of `enabled`.
    async fn list_tools(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpToolRecord>>;
    async fn get_tool(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        tool_key: &str,
    ) -> McpResult<McpToolRecord>;
    async fn upsert_tool(&self, record: McpToolRecord) -> McpResult<McpToolRecord>;
    async fn delete_tool(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        tool_key: &str,
    ) -> McpResult<McpToolRecord>;

    /// Resources of one server, newest first (`created_at DESC, id DESC`).
    ///
    /// The app-facing listing wants what the server currently serves, so it
    /// passes `include_disabled = false` and the store keeps the `enabled` gate.
    /// The backend-admin listing passes `true`: an operator manages the disabled
    /// rows too, and `get_resource` already reads one by key regardless of
    /// `enabled`.
    async fn list_resources(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpResourceRecord>>;
    async fn get_resource(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        resource_key: &str,
    ) -> McpResult<McpResourceRecord>;
    async fn upsert_resource(&self, record: McpResourceRecord) -> McpResult<McpResourceRecord>;
    async fn delete_resource(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        resource_key: &str,
    ) -> McpResult<McpResourceRecord>;

    /// Prompts of one server, newest first (`created_at DESC, id DESC`).
    ///
    /// The app-facing listing wants what the server currently serves, so it
    /// passes `include_disabled = false` and the store keeps the `enabled` gate.
    /// The backend-admin listing passes `true`: an operator manages the disabled
    /// rows too, and `get_prompt` already reads one by key regardless of
    /// `enabled`.
    async fn list_prompts(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpPromptRecord>>;
    async fn get_prompt(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        prompt_key: &str,
    ) -> McpResult<McpPromptRecord>;
    async fn upsert_prompt(&self, record: McpPromptRecord) -> McpResult<McpPromptRecord>;
    async fn delete_prompt(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        prompt_key: &str,
    ) -> McpResult<McpPromptRecord>;

    /// Invocation page filtered and windowed by the store.
    ///
    /// `user_id` narrows the rows to one owner: the application surface binds
    /// the caller's user id so it cannot read another user's request/response
    /// payloads, while `None` is the tenant-wide admin view. The returned total
    /// is the filtered row count, not the page size.
    async fn list_invocations(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: Option<u64>,
        user_id: Option<u64>,
        search: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpInvocationRecord>, i64)>;
    async fn append_invocation(
        &self,
        record: McpInvocationRecord,
    ) -> McpResult<McpInvocationRecord>;

    /// Curated MCP shelves of one scope, each with its members in curation
    /// order, as consuming surfaces read them (curation only).
    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> McpResult<Vec<FeaturedShelfRecord>>;

    /// Curated MCP shelves of one scope with the visibility and role columns
    /// Admin edits. The consuming App surface keeps using
    /// [`Self::list_featured_shelves`], which projects the shared contract
    /// record only.
    async fn list_featured_shelves_admin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> McpResult<Vec<FeaturedShelfAdminRecord>>;

    /// Place or replace one shelf together with its whole member set.
    ///
    /// Replacing the set keeps curation editing idempotent: the request carries
    /// the members the shelf should end up with, and a member dropped from the
    /// list is dropped from the shelf.
    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> McpResult<FeaturedShelfAdminRecord>;

    /// Remove one shelf and its members. A missing shelf is not an error.
    async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> McpResult<()>;
}

pub struct McpService<R: McpRepository> {
    repository: R,
}

impl<R: McpRepository> McpService<R> {
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    pub async fn list_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerRecord>> {
        self.repository.list_servers(tenant_id, organization_id).await
    }

    /// Admin server page: the store applies the view filter, the keyword, the
    /// optional lifecycle narrowing and the page window, and returns the
    /// filtered total with the page rows.
    pub async fn list_servers_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerRecord>, i64)> {
        self.repository
            .list_servers_page(
                tenant_id,
                organization_id,
                filter,
                keyword,
                lifecycle_status,
                limit,
                offset,
            )
            .await
    }

    /// Admin server totals across every matching row (not one page), using the
    /// same filters and resolved tenant/organization scope as the list.
    pub async fn summarize_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
    ) -> McpResult<McpServerSummary> {
        self.repository
            .summarize_servers(
                tenant_id,
                organization_id,
                filter,
                keyword,
                lifecycle_status,
            )
            .await
    }

    /// Catalog listing for application users; drafts and disabled rows are
    /// excluded by the repository query, which also applies the caller's
    /// organization and user visibility scope.
    pub async fn list_catalog_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        visibility: &VisibilityFilter,
    ) -> McpResult<Vec<McpServerRecord>> {
        self.repository
            .list_catalog_servers(tenant_id, organization_id, user_id, visibility)
            .await
    }

    /// Catalog-visible server page, filtered and windowed by the store and
    /// scoped to the caller.
    pub async fn list_catalog_servers_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
        visibility: &VisibilityFilter,
    ) -> McpResult<(Vec<McpServerRecord>, i64)> {
        self.repository
            .list_catalog_servers_page(
                tenant_id,
                organization_id,
                user_id,
                filter,
                keyword,
                limit,
                offset,
                visibility,
            )
            .await
    }

    /// Catalog-visible server lookup by key; `None` when the catalog would not
    /// list the row for this caller.
    pub async fn get_catalog_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        server_key: &str,
        visibility: &VisibilityFilter,
    ) -> McpResult<Option<McpServerRecord>> {
        validation::validate_server_key(server_key)?;
        self.repository
            .get_catalog_server(tenant_id, organization_id, user_id, server_key, visibility)
            .await
    }

    /// Catalog-visible parent server of an app-facing sub-resource read.
    pub async fn get_catalog_server_by_id(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        server_id: u64,
        visibility: &VisibilityFilter,
    ) -> McpResult<Option<McpServerRecord>> {
        self.repository
            .get_catalog_server_by_id(tenant_id, organization_id, user_id, server_id, visibility)
            .await
    }

    pub async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<VisibilityPolicyRecord> {
        self.repository
            .get_visibility_policy(tenant_id, organization_id)
            .await
    }

    pub async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> McpResult<VisibilityPolicyRecord> {
        self.repository
            .update_visibility_policy(
                tenant_id,
                organization_id,
                role_restriction_enabled,
                expected_version,
                updated_by,
            )
            .await
    }

    pub async fn list_owned_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        owner_user_id: u64,
    ) -> McpResult<Vec<McpServerRecord>> {
        self.repository
            .list_owned_servers(tenant_id, organization_id, owner_user_id)
            .await
    }

    pub async fn get_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord> {
        validation::validate_server_key(server_key)?;
        self.repository
            .get_server(tenant_id, organization_id, server_key)
            .await
    }

    pub async fn get_server_by_id(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
    ) -> McpResult<McpServerRecord> {
        self.repository
            .get_server_by_id(tenant_id, organization_id, server_id)
            .await
    }

    /// Public-market server page: active tenant-global (`organization_id = 0`)
    /// servers of the verified tenant, readable under either login scope.
    pub async fn list_public_servers_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerRecord>, i64)> {
        self.repository
            .list_public_servers_page(tenant_id, filter, keyword, limit, offset)
            .await
    }

    /// One active non-private tenant-global public server by key.
    pub async fn get_public_server(
        &self,
        tenant_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord> {
        validation::validate_server_key(server_key)?;
        let record = self.repository.get_server(tenant_id, 0, server_key).await?;
        if record.lifecycle_status != McpLifecycleStatus::Active
            || record.visibility == sdkwork_mcp_contract::McpVisibility::Private
        {
            return Err(McpServiceError::NotFound(server_key.to_string()));
        }
        Ok(record)
    }

    /// Clones one public-market server (with connectors, tools, resources,
    /// prompts and role grants) into the caller's organization.
    pub async fn import_public_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord> {
        if organization_id == 0 {
            return Err(McpServiceError::OrganizationScopeRequired(
                "importing a public MCP server requires an ORGANIZATION login".to_string(),
            ));
        }
        validation::validate_server_key(server_key)?;
        self.repository
            .import_public_server(tenant_id, organization_id, operator_id, server_key)
            .await
    }

    /// Publishes one organization-owned server to the tenant-global public
    /// market by cloning it and its children; requires an ORGANIZATION login.
    pub async fn publish_public_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        server_key: &str,
    ) -> McpResult<PublicMarketPublicationRecord> {
        if organization_id == 0 {
            return Err(McpServiceError::OrganizationScopeRequired(
                "publishing an MCP server to the public market requires an ORGANIZATION login"
                    .to_string(),
            ));
        }
        validation::validate_server_key(server_key)?;
        self.repository
            .publish_public_server(tenant_id, organization_id, operator_id, server_key)
            .await
    }

    /// Unpublishes the public-market clone of one organization-owned server.
    pub async fn unpublish_public_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<()> {
        if organization_id == 0 {
            return Err(McpServiceError::OrganizationScopeRequired(
                "unpublishing an MCP server from the public market requires an ORGANIZATION login"
                    .to_string(),
            ));
        }
        validation::validate_server_key(server_key)?;
        self.repository
            .unpublish_public_server(tenant_id, organization_id, server_key)
            .await
    }

    /// Lists the organization-owned servers currently published to the public
    /// market.
    pub async fn list_public_server_publications(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<PublicMarketPublicationRecord>> {
        self.repository
            .list_public_server_publications(tenant_id, organization_id)
            .await
    }

    /// Backend-maintained industry category template catalog.
    pub fn list_category_templates(&self) -> CategoryTemplateCatalog {
        category_template_catalog()
    }

    /// Backend-maintained industry data template catalog for one-step MCP
    /// server initialization under already configured categories.
    pub fn list_data_templates(&self) -> DataTemplateCatalog {
        data_template_catalog()
    }

    /// Initializes one industry data template in the caller's exact login
    /// scope. The matching industry category template must already be
    /// initialized; missing prerequisite category codes fail before any server
    /// is written. Existing server keys are reused untouched, making repeated
    /// applies idempotent.
    pub async fn apply_data_template(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        template_code: &str,
        locale: Option<&str>,
    ) -> McpResult<DataTemplateApplyResult> {
        let english = parse_category_template_locale(locale)?;
        let template_code = template_code.trim();
        let template = find_data_template(template_code).ok_or_else(|| {
            McpServiceError::NotFound(format!("MCP data template {template_code}"))
        })?;
        let categories: HashMap<String, McpServerCategoryRecord> = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?
            .into_iter()
            .filter(|record| {
                record.tenant_id == tenant_id && record.organization_id == organization_id
            })
            .map(|record| (record.category_code.clone(), record))
            .collect();
        let missing: Vec<&str> = template
            .required_category_codes
            .iter()
            .map(String::as_str)
            .filter(|code| !categories.contains_key(*code))
            .collect();
        if !missing.is_empty() {
            return Err(McpServiceError::InvalidArgument(format!(
                "initialize the matching industry category template first; missing category codes: {}",
                missing.join(", ")
            )));
        }
        let mut created_count = 0_u32;
        let mut reused_count = 0_u32;
        for item in &template.items {
            match self
                .get_server(tenant_id, organization_id, &item.item_code)
                .await
            {
                Ok(_) => {
                    reused_count = reused_count.saturating_add(1);
                    continue;
                }
                Err(McpServiceError::NotFound(_)) => {}
                Err(error) => return Err(error),
            }
            let category = categories.get(&item.category_code).ok_or_else(|| {
                McpServiceError::InvalidArgument(format!(
                    "data template item {} references missing category {}",
                    item.item_code, item.category_code
                ))
            })?;
            let name = if english {
                item.name_en.trim()
            } else {
                item.name.trim()
            };
            let description = if english {
                item.description_en.trim()
            } else {
                item.description.trim()
            };
            let visibility = McpVisibility::Organization;
            let record = McpServerRecord {
                id: 0,
                uuid: String::new(),
                tenant_id,
                organization_id,
                owner_user_id: operator_id,
                server_key: item.item_code.clone(),
                name: name.to_string(),
                description: Some(description.to_string()),
                category_id: Some(category.id),
                category_code: Some(item.category_code.clone()),
                transport: McpTransportKind::StreamableHttp,
                visibility,
                data_scope: visibility.default_data_scope(),
                latest_connector_id: None,
                published_connector_id: None,
                health_status: McpHealthStatus::Unknown,
                last_checked_at: None,
                last_error_masked: None,
                lifecycle_status: McpLifecycleStatus::Active,
                tags: item.tags.clone(),
                allowed_role_codes: Vec::new(),
                icon_ref: None,
                cover_ref: String::new(),
                screenshot_refs: Vec::new(),
                published_at: None,
                deprecated_at: None,
                version: 0,
                created_at: String::new(),
                updated_at: String::new(),
                created_by: operator_id,
                updated_by: operator_id,
                deleted_at: None,
            };
            self.upsert_server(record).await?;
            created_count = created_count.saturating_add(1);
        }
        Ok(DataTemplateApplyResult {
            template_code: template.template_code,
            template_version: template.version,
            industry_code: template.industry_code,
            created_count,
            reused_count,
            total_count: u32::try_from(template.items.len()).unwrap_or(u32::MAX),
        })
    }

    /// Initializes one industry category template in the caller's exact login
    /// scope. Existing category codes are reused untouched; missing tree nodes
    /// are created parent-first, making repeated application idempotent.
    pub async fn apply_category_template(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        template_code: &str,
        locale: Option<&str>,
    ) -> McpResult<CategoryTemplateApplyResult> {
        let english = parse_category_template_locale(locale)?;
        let template_code = template_code.trim();
        let template = find_category_template(template_code).ok_or_else(|| {
            McpServiceError::NotFound(format!("MCP category template {template_code}"))
        })?;
        let mut existing: HashMap<String, McpServerCategoryRecord> = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?
            .into_iter()
            .filter(|record| {
                record.tenant_id == tenant_id && record.organization_id == organization_id
            })
            .map(|record| (record.category_code.clone(), record))
            .collect();
        let mut items = Vec::with_capacity(template.nodes.len());
        let mut created_count = 0_u32;
        let mut reused_count = 0_u32;
        for node in &template.nodes {
            if let Some(found) = existing.get(&node.code) {
                reused_count = reused_count.saturating_add(1);
                items.push(found.clone());
                continue;
            }
            let parent_id = match node.parent_code.as_deref() {
                None => 0,
                Some(parent_code) => existing
                    .get(parent_code)
                    .map(|record| record.id)
                    .ok_or_else(|| {
                        McpServiceError::InvalidArgument(format!(
                            "category template node {} references missing parent {parent_code}",
                            node.code
                        ))
                    })?,
            };
            let name = if english {
                node.name_en.trim()
            } else {
                node.name.trim()
            };
            let description = if english {
                node.description_en.as_deref().map(str::trim)
            } else {
                node.description.as_deref().map(str::trim)
            }
            .filter(|value| !value.is_empty())
            .map(str::to_string);
            let record = McpServerCategoryRecord {
                id: 0,
                uuid: String::new(),
                tenant_id,
                organization_id,
                category_code: node.code.clone(),
                name: name.to_string(),
                description,
                parent_id,
                sort_order: node.sort_order,
                icon_ref: node.icon_ref.clone(),
                tags: node.tags.clone(),
                attributes: BTreeMap::new(),
                lifecycle_status: McpLifecycleStatus::Active,
                version: 0,
                created_at: String::new(),
                updated_at: String::new(),
                created_by: operator_id,
                updated_by: operator_id,
                deleted_at: None,
            };
            let stored = self.upsert_category(record).await?;
            existing.insert(node.code.clone(), stored.clone());
            created_count = created_count.saturating_add(1);
            items.push(stored);
        }
        Ok(CategoryTemplateApplyResult {
            template_code: template.template_code,
            template_version: template.version,
            industry_code: template.industry_code,
            created_count,
            reused_count,
            total_count: u32::try_from(items.len()).unwrap_or(u32::MAX),
            items,
        })
    }

    /// Public-market category page: tenant-global (`organization_id = 0`)
    /// categories of the verified tenant.
    pub async fn list_public_categories_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerCategoryRecord>, i64)> {
        // The public market only exposes active tenant-global categories,
        // mirroring the expert/skill/plugin public taxonomy reads.
        if matches!(lifecycle_status, Some(status) if status != McpLifecycleStatus::Active) {
            return Ok((Vec::new(), 0));
        }
        self.repository
            .list_categories_page(
                tenant_id,
                0,
                filter,
                keyword,
                Some(McpLifecycleStatus::Active),
                limit,
                offset,
            )
            .await
    }

    /// Imports one public-market category and its public ancestor chain into
    /// the caller's organization.
    pub async fn import_public_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        category_code: &str,
    ) -> McpResult<McpServerCategoryRecord> {
        if organization_id == 0 {
            return Err(McpServiceError::OrganizationScopeRequired(
                "importing a public MCP category requires an ORGANIZATION login".to_string(),
            ));
        }
        validation::validate_category_code(category_code)?;
        let public_categories: Vec<McpServerCategoryRecord> = self
            .repository
            .list_categories(tenant_id, 0)
            .await?
            .into_iter()
            .filter(|category| category.lifecycle_status == McpLifecycleStatus::Active)
            .collect();
        let target = public_categories
            .iter()
            .find(|category| category.category_code == category_code)
            .cloned()
            .ok_or_else(|| McpServiceError::NotFound(category_code.to_string()))?;
        let mut chain = vec![target.clone()];
        let mut cursor = target;
        let mut guard = 0usize;
        while cursor.parent_id != 0 {
            guard += 1;
            if guard > 16 {
                return Err(McpServiceError::InvalidArgument(
                    "public category ancestor chain is cyclic or too deep".to_string(),
                ));
            }
            let parent = public_categories
                .iter()
                .find(|category| category.id == cursor.parent_id)
                .cloned()
                .ok_or_else(|| {
                    McpServiceError::InvalidArgument(
                        "public category parent is missing from the public market".to_string(),
                    )
                })?;
            chain.push(parent.clone());
            cursor = parent;
        }
        chain.reverse();
        for source in &chain {
            if self
                .repository
                .get_category(tenant_id, organization_id, &source.category_code)
                .await
                .is_ok()
            {
                return Err(McpServiceError::Conflict(format!(
                    "MCP category already exists in this organization: {}",
                    source.category_code
                )));
            }
        }
        let mut mapped_parent: u64 = 0;
        let mut created: Option<McpServerCategoryRecord> = None;
        for source in chain {
            let mut clone = source;
            clone.id = 0;
            clone.uuid = String::new();
            clone.tenant_id = tenant_id;
            clone.organization_id = organization_id;
            clone.parent_id = mapped_parent;
            clone.version = 0;
            clone.created_at = String::new();
            clone.updated_at = String::new();
            clone.created_by = operator_id;
            clone.updated_by = operator_id;
            let stored = self.upsert_category(clone).await?;
            mapped_parent = stored.id;
            created = Some(stored);
        }
        created.ok_or_else(|| McpServiceError::NotFound(category_code.to_string()))
    }

    /// Public-market featured shelves of the MCP scope (tenant-global tier).
    pub async fn list_public_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
    ) -> McpResult<Vec<FeaturedShelfRecord>> {
        self.list_featured_shelves(tenant_id, 0, scope).await
    }

    /// Imports one public-market MCP featured shelf into the caller's
    /// organization, reusing existing organization servers and auto-importing
    /// needed active public member servers.
    pub async fn import_public_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> McpResult<FeaturedShelfAdminRecord> {
        if organization_id == 0 {
            return Err(McpServiceError::OrganizationScopeRequired(
                "importing a public featured shelf requires an ORGANIZATION login".to_string(),
            ));
        }
        let shelf_code = shelf_code.trim();
        if shelf_code.is_empty() {
            return Err(McpServiceError::InvalidArgument(
                "shelfCode is required".to_string(),
            ));
        }
        let source = self
            .list_featured_shelves_admin(tenant_id, 0, scope)
            .await?
            .into_iter()
            .find(|record| record.shelf.shelf_code == shelf_code)
            .ok_or_else(|| McpServiceError::NotFound(shelf_code.to_string()))?;
        let existing = self
            .list_featured_shelves(tenant_id, organization_id, scope)
            .await?;
        if existing
            .iter()
            .any(|shelf| shelf.shelf_code == shelf_code)
        {
            return Err(McpServiceError::Conflict(format!(
                "featured shelf already exists in this organization: {shelf_code}"
            )));
        }
        let mut members: Vec<FeaturedShelfMemberCommand> = Vec::new();
        for member in &source.shelf.items {
            if self
                .repository
                .get_server(tenant_id, organization_id, &member.item_key)
                .await
                .is_err()
            {
                match self.get_public_server(tenant_id, &member.item_key).await {
                    Ok(_) => match self
                        .import_public_server(tenant_id, organization_id, operator_id, &member.item_key)
                        .await
                    {
                        Ok(_) | Err(McpServiceError::Conflict(_)) => {}
                        Err(McpServiceError::NotFound(_)) => continue,
                        Err(error) => return Err(error),
                    },
                    Err(McpServiceError::NotFound(_)) => continue,
                    Err(error) => return Err(error),
                }
            }
            members.push(FeaturedShelfMemberCommand {
                item_key: member.item_key.clone(),
                sort_order: member.sort_order,
                install_with_collection: member.install_with_collection,
                display_name: member.display_name.clone(),
                display_description: member.display_description.clone(),
            });
        }
        if members.is_empty() || (source.shelf.kind == "item" && members.len() != 1) {
            return Err(McpServiceError::InvalidArgument(
                "public featured shelf has no importable members".to_string(),
            ));
        }
        let command = UpsertFeaturedShelfCommand {
            scope: scope.to_string(),
            shelf_code: shelf_code.to_string(),
            kind: source.shelf.kind.clone(),
            title: source.shelf.title.clone(),
            description: source.shelf.description.clone(),
            title_locales: source.shelf.title_locales.clone(),
            description_locales: source.shelf.description_locales.clone(),
            artwork_url: source.shelf.artwork_url.clone(),
            sort_order: source.shelf.sort_order,
            visibility: Some(source.visibility.clone()),
            allowed_role_codes: source.allowed_role_codes.clone(),
            members,
        };
        self.upsert_featured_shelf(tenant_id, organization_id, operator_id, &command)
            .await
    }

    pub async fn upsert_server(&self, record: McpServerRecord) -> McpResult<McpServerRecord> {
        let mut record = record;
        record.cover_ref = trim(record.cover_ref.as_str());
        record.screenshot_refs = record
            .screenshot_refs
            .iter()
            .map(|value| trim(value.as_str()))
            .collect();
        validation::validate_server_record(&record)?;
        self.repository.upsert_server(record).await
    }

    pub async fn delete_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord> {
        validation::validate_server_key(server_key)?;
        self.repository
            .delete_server(tenant_id, organization_id, server_key)
            .await
    }

    /// Tenant-wide bulk enable/disable: every live server at the source
    /// status paired with `target_status` moves to the target in one store
    /// statement, optionally narrowed to one category. Only the
    /// `active`/`disabled` pair is accepted; drafts and archived rows are
    /// never moved by a bulk command.
    pub async fn set_servers_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        target_status: McpLifecycleStatus,
        category_code: Option<&str>,
    ) -> McpResult<u64> {
        let source_status = target_status.bulk_source_status().ok_or_else(|| {
            McpServiceError::InvalidArgument(
                "target lifecycle_status must be active or disabled".to_string(),
            )
        })?;
        self.repository
            .set_servers_status(
                tenant_id,
                organization_id,
                source_status,
                target_status,
                category_code,
            )
            .await
    }

    pub async fn list_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerCategoryRecord>> {
        self.repository
            .list_categories(tenant_id, organization_id)
            .await
    }

    /// Published catalog entry page for the marketplace surface: the store
    /// applies the keyword, the category filter and the page window, and
    /// returns each page row already nested with its servers and prompts.
    pub async fn list_catalog_entries(
        &self,
        tenant_id: u64,
        organization_id: u64,
        keyword: Option<&str>,
        category_code: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpCatalogEntryRecord>, i64)> {
        self.repository
            .list_catalog_entries(
                tenant_id,
                organization_id,
                keyword,
                category_code,
                limit,
                offset,
            )
            .await
    }

    /// One catalog entry by key, nested with its servers and prompts.
    pub async fn get_catalog_entry(
        &self,
        tenant_id: u64,
        organization_id: u64,
        entry_key: &str,
    ) -> McpResult<Option<McpCatalogEntryRecord>> {
        self.repository
            .get_catalog_entry(tenant_id, organization_id, entry_key)
            .await
    }

    /// The whole published connector catalog, when the store keeps one in
    /// memory; `None` keeps the caller on the paged statement read. The
    /// snapshot keeps every organization lane of the tenant; each read applies
    /// the caller's resolved scope through the declared shadowed base-data
    /// fallback.
    pub async fn catalog_snapshot(
        &self,
        tenant_id: u64,
    ) -> McpResult<Option<Arc<McpCatalogSnapshot>>> {
        self.repository.catalog_snapshot(tenant_id).await
    }

    /// Admin category page: the store applies the category selector, the
    /// keyword, the optional lifecycle narrowing and the page window, and
    /// returns the filtered total.
    pub async fn list_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerCategoryRecord>, i64)> {
        self.repository
            .list_categories_page(
                tenant_id,
                organization_id,
                filter,
                keyword,
                lifecycle_status,
                limit,
                offset,
            )
            .await
    }

    /// Catalog-visible categories for the marketplace surface.
    pub async fn list_catalog_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerCategoryRecord>> {
        self.repository
            .list_catalog_categories(tenant_id, organization_id)
            .await
    }

    /// Catalog-visible category page, filtered and windowed by the store.
    pub async fn list_catalog_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerCategoryRecord>, i64)> {
        self.repository
            .list_catalog_categories_page(
                tenant_id,
                organization_id,
                filter,
                keyword,
                limit,
                offset,
            )
            .await
    }

    pub async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> McpResult<McpServerCategoryRecord> {
        validation::validate_category_code(category_code)?;
        self.repository
            .get_category(tenant_id, organization_id, category_code)
            .await
    }

    /// Create-or-update used by the POST compatibility endpoint.
    ///
    /// Identity is the code inside the caller's own organization lane. Shared
    /// tenant-global/platform taxonomy rows are read-only fallbacks: a POST
    /// with an existing shared code creates the caller's own override instead
    /// of updating the shared row.
    pub async fn upsert_category(
        &self,
        record: McpServerCategoryRecord,
    ) -> McpResult<McpServerCategoryRecord> {
        self.save_category(record).await
    }

    /// Explicit partial update for `PATCH .../categories/{categoryCode}`.
    pub async fn update_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
        command: McpCategoryUpdate,
    ) -> McpResult<McpServerCategoryRecord> {
        validation::validate_category_code(category_code)?;
        let existing = self
            .repository
            .get_category(tenant_id, organization_id, category_code)
            .await?;
        if existing.tenant_id != tenant_id || existing.organization_id != organization_id {
            return Err(McpServiceError::NotFound(category_code.to_string()));
        }
        let mut record = existing;
        if let Some(name) = command.name.as_deref() {
            record.name = trim(name);
        }
        if let Some(description) = command.description {
            record.description = description.and_then(clearable);
        }
        if let Some(parent_id) = command.parent_id {
            record.parent_id = parent_id;
        }
        if let Some(sort_order) = command.sort_order {
            record.sort_order = sort_order;
        }
        if let Some(icon_ref) = command.icon_ref {
            record.icon_ref = icon_ref.and_then(clearable);
        }
        if let Some(tags) = command.tags {
            record.tags = tags;
        }
        if let Some(attributes) = command.attributes {
            record.attributes = attributes;
        }
        if let Some(status) = command.lifecycle_status {
            record.lifecycle_status = status;
        }
        self.save_category(record).await
    }

    /// Shared create/update path: normalizes, resolves the stored row and
    /// validates the placement before the store writes it.
    async fn save_category(
        &self,
        record: McpServerCategoryRecord,
    ) -> McpResult<McpServerCategoryRecord> {
        let mut record = record;
        if record.lifecycle_status == McpLifecycleStatus::Deleted {
            return Err(McpServiceError::InvalidArgument(
                "lifecycle_status cannot be set to deleted through the write API".to_string(),
            ));
        }
        record.tags = validation::normalize_category_tags(&record.tags);
        record.attributes = validation::normalize_category_attributes(record.attributes);
        validation::validate_category_record(&record)?;

        let categories = self
            .repository
            .list_categories(record.tenant_id, record.organization_id)
            .await?;
        let mut existing_id = 0;
        if let Some(existing) = categories
            .iter()
            .find(|category| {
                category.category_code == record.category_code
                    && category.tenant_id == record.tenant_id
                    && category.organization_id == record.organization_id
            })
        {
            existing_id = existing.id;
            // Target the caller's own row and let the unique key do the update;
            // a fresh id is generated for the ignored insert half. Shared
            // fallback rows never become the write target.
            record.id = 0;
            record.uuid = String::new();
            record.created_by = existing.created_by;
        }
        validation::validate_category_placement(
            &categories,
            record.category_code.as_str(),
            existing_id,
            record.parent_id,
        )?;
        self.repository.upsert_category(record).await
    }

    /// Tenant-wide bulk category enable/disable, scoped to the caller's own
    /// tenant rows. Only the `active`/`disabled` pair is accepted.
    pub async fn set_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        target_status: McpLifecycleStatus,
    ) -> McpResult<u64> {
        let source_status = target_status.bulk_source_status().ok_or_else(|| {
            McpServiceError::InvalidArgument(
                "target lifecycle_status must be active or disabled".to_string(),
            )
        })?;
        self.repository
            .set_categories_status(tenant_id, organization_id, source_status, target_status)
            .await
    }

    /// Soft-deletes one category after refusing to orphan a subtree or the
    /// servers filed under it.
    pub async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> McpResult<McpServerCategoryRecord> {
        validation::validate_category_code(category_code)?;
        let category = self
            .repository
            .get_category(tenant_id, organization_id, category_code)
            .await?;
        if category.tenant_id != tenant_id || category.organization_id != organization_id {
            return Err(McpServiceError::NotFound(category_code.to_string()));
        }
        let servers = self
            .repository
            .list_servers_page(
                tenant_id,
                organization_id,
                &CatalogViewFilter::all_data(),
                None,
                None,
                i64::MAX,
                0,
            )
            .await?
            .0;
        let categories = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?;
        let descendant_ids = validation::descendant_category_ids(&categories, category.id);
        let descendant_codes = categories
            .iter()
            .filter(|candidate| {
                candidate.tenant_id == tenant_id
                    && candidate.organization_id == organization_id
                    && descendant_ids.contains(&candidate.id)
            })
            .map(|candidate| candidate.category_code.as_str())
            .collect::<std::collections::HashSet<_>>();
        let server_refs = servers
            .iter()
            .filter(|server| {
                server.category_code.as_deref() == Some(category_code)
                    || server
                        .category_code
                        .as_deref()
                        .is_some_and(|code| descendant_codes.contains(code))
            })
            .count();
        if server_refs > 0 || !descendant_ids.is_empty() {
            return Err(McpServiceError::InvalidArgument(format!(
                "category {category_code} is still referenced by {server_refs} server(s) and {} descendant categor(ies)",
                descendant_ids.len()
            )));
        }
        self.repository
            .delete_category(tenant_id, organization_id, category_code)
            .await
    }

    /// Moves one category one position up or down among its siblings.
    ///
    /// Only the sibling group is renumbered, so moving a child never disturbs
    /// the order of another parent's children.
    pub async fn move_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
        direction: McpCategoryMoveDirection,
    ) -> McpResult<()> {
        validation::validate_category_code(category_code)?;
        let category = self
            .repository
            .get_category(tenant_id, organization_id, category_code)
            .await?;
        if category.tenant_id != tenant_id || category.organization_id != organization_id {
            return Err(McpServiceError::NotFound(category_code.to_string()));
        }
        let categories = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?;
        let mut siblings = categories
            .iter()
            .filter(|candidate| {
                candidate.tenant_id == category.tenant_id
                    && candidate.organization_id == organization_id
                    && candidate.parent_id == category.parent_id
            })
            .collect::<Vec<_>>();
        siblings.sort_by(|left, right| {
            left.sort_order
                .cmp(&right.sort_order)
                .then_with(|| right.created_at.cmp(&left.created_at))
                .then_with(|| right.id.cmp(&left.id))
        });
        let index = siblings
            .iter()
            .position(|candidate| candidate.id == category.id)
            .ok_or_else(|| McpServiceError::NotFound(category_code.to_string()))?;
        let target = match direction {
            McpCategoryMoveDirection::Up => index.checked_sub(1).ok_or_else(|| {
                McpServiceError::InvalidArgument(format!(
                    "category {category_code} is already first among its siblings"
                ))
            })?,
            McpCategoryMoveDirection::Down => {
                if index + 1 >= siblings.len() {
                    return Err(McpServiceError::InvalidArgument(format!(
                        "category {category_code} is already last among its siblings"
                    )));
                }
                index + 1
            }
        };
        siblings.swap(index, target);
        let orders = siblings
            .iter()
            .enumerate()
            .map(|(position, sibling)| {
                (
                    sibling.id,
                    i32::try_from(position)
                        .unwrap_or(i32::MAX)
                        .saturating_mul(10),
                )
            })
            .collect::<Vec<_>>();
        self.repository
            .apply_category_order(tenant_id, organization_id, &orders)
            .await
    }

    pub async fn list_connectors(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
    ) -> McpResult<Vec<McpConnectorRecord>> {
        self.repository
            .list_connectors(tenant_id, organization_id, server_id)
            .await
    }

    /// Admin connector page: the store applies the keyword and the page window
    /// and returns the filtered total with the page rows.
    pub async fn list_connectors_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpConnectorRecord>, i64)> {
        self.repository
            .list_connectors_page(
                tenant_id,
                organization_id,
                server_id,
                keyword,
                limit,
                offset,
            )
            .await
    }

    pub async fn get_connector(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        connector_key: &str,
    ) -> McpResult<McpConnectorRecord> {
        validation::validate_connector_key(connector_key)?;
        self.repository
            .get_connector(tenant_id, organization_id, server_id, connector_key)
            .await
    }

    pub async fn upsert_connector(
        &self,
        record: McpConnectorRecord,
    ) -> McpResult<McpConnectorRecord> {
        validation::validate_connector_record(&record)?;
        self.repository.upsert_connector(record).await
    }

    pub async fn delete_connector(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        connector_key: &str,
    ) -> McpResult<McpConnectorRecord> {
        validation::validate_connector_key(connector_key)?;
        self.repository
            .delete_connector(tenant_id, organization_id, server_id, connector_key)
            .await
    }

    /// Tool listing for one server; `include_disabled` reaches the store so the
    /// app listing stays enabled-only while the admin listing can read both.
    pub async fn list_tools(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpToolRecord>> {
        self.repository
            .list_tools(tenant_id, organization_id, server_id, include_disabled)
            .await
    }

    pub async fn get_tool(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        tool_key: &str,
    ) -> McpResult<McpToolRecord> {
        validation::validate_capability_key(tool_key, "tool_key")?;
        self.repository
            .get_tool(tenant_id, organization_id, server_id, tool_key)
            .await
    }

    pub async fn upsert_tool(&self, record: McpToolRecord) -> McpResult<McpToolRecord> {
        validation::validate_tool_record(&record)?;
        self.repository.upsert_tool(record).await
    }

    pub async fn delete_tool(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        tool_key: &str,
    ) -> McpResult<McpToolRecord> {
        validation::validate_capability_key(tool_key, "tool_key")?;
        self.repository
            .delete_tool(tenant_id, organization_id, server_id, tool_key)
            .await
    }

    /// Resource listing for one server; `include_disabled` reaches the store so
    /// the app listing stays enabled-only while the admin listing can read both.
    pub async fn list_resources(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpResourceRecord>> {
        self.repository
            .list_resources(tenant_id, organization_id, server_id, include_disabled)
            .await
    }

    pub async fn get_resource(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        resource_key: &str,
    ) -> McpResult<McpResourceRecord> {
        validation::validate_capability_key(resource_key, "resource_key")?;
        self.repository
            .get_resource(tenant_id, organization_id, server_id, resource_key)
            .await
    }

    pub async fn upsert_resource(&self, record: McpResourceRecord) -> McpResult<McpResourceRecord> {
        validation::validate_resource_record(&record)?;
        self.repository.upsert_resource(record).await
    }

    pub async fn delete_resource(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        resource_key: &str,
    ) -> McpResult<McpResourceRecord> {
        validation::validate_capability_key(resource_key, "resource_key")?;
        self.repository
            .delete_resource(tenant_id, organization_id, server_id, resource_key)
            .await
    }

    /// Prompt listing for one server; `include_disabled` reaches the store so
    /// the app listing stays enabled-only while the admin listing can read both.
    pub async fn list_prompts(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpPromptRecord>> {
        self.repository
            .list_prompts(tenant_id, organization_id, server_id, include_disabled)
            .await
    }

    pub async fn get_prompt(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        prompt_key: &str,
    ) -> McpResult<McpPromptRecord> {
        validation::validate_capability_key(prompt_key, "prompt_key")?;
        self.repository
            .get_prompt(tenant_id, organization_id, server_id, prompt_key)
            .await
    }

    pub async fn upsert_prompt(&self, record: McpPromptRecord) -> McpResult<McpPromptRecord> {
        validation::validate_prompt_record(&record)?;
        self.repository.upsert_prompt(record).await
    }

    pub async fn delete_prompt(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        prompt_key: &str,
    ) -> McpResult<McpPromptRecord> {
        validation::validate_capability_key(prompt_key, "prompt_key")?;
        self.repository
            .delete_prompt(tenant_id, organization_id, server_id, prompt_key)
            .await
    }

    /// Invocation page: the store applies the `server_id`, owner `user_id` and
    /// keyword filters plus the page window, and returns the filtered total
    /// with the page rows.
    pub async fn list_invocations(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: Option<u64>,
        user_id: Option<u64>,
        search: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpInvocationRecord>, i64)> {
        self.repository
            .list_invocations(
                tenant_id,
                organization_id,
                server_id,
                user_id,
                search,
                limit,
                offset,
            )
            .await
    }

    pub async fn append_invocation(
        &self,
        record: McpInvocationRecord,
    ) -> McpResult<McpInvocationRecord> {
        validation::validate_invocation_record(&record)?;
        self.repository.append_invocation(record).await
    }
}
