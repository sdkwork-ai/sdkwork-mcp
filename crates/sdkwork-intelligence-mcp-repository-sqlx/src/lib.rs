mod entity_ids;
mod json_util;
mod postgres;

use std::sync::Arc;

use async_trait::async_trait;
use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_intelligence_mcp_service::{
    FeaturedShelfAdminRecord, McpCatalogSnapshot, McpRepository, McpResult,
    UpsertFeaturedShelfCommand,
};
use sdkwork_mcp_contract::{
    McpCatalogEntryRecord, McpConnectorRecord, McpInvocationRecord, McpLifecycleStatus,
    McpPromptRecord, McpResourceRecord, McpServerCategoryRecord, McpServerRecord, McpServerSummary,
    McpToolRecord, PublicMarketPublicationRecord, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::CatalogViewFilter;
use sqlx::PgPool;

pub use postgres::{
    build_mcp_catalog_cache, load_catalog_entries, mcp_catalog_refresh_config, McpCatalogCache,
    McpCatalogLoader, McpCatalogRefresher, MCP_CATALOG_CACHE_LABEL,
    MCP_CATALOG_REFRESH_DEFAULT_SECONDS, MCP_CATALOG_REFRESH_ENV_PREFIX,
};

#[derive(Clone)]
pub struct SqlxMcpRepository {
    pool: PgPool,
    /// Proactively refreshed whole-catalog snapshot. Absent until the assembly
    /// installs one, which keeps every read on the statement path.
    catalog_cache: Option<McpCatalogCache>,
}

impl SqlxMcpRepository {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            catalog_cache: None,
        }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Install the whole-catalog snapshot this repository serves unfiltered
    /// reads from.
    pub fn with_catalog_cache(mut self, cache: McpCatalogCache) -> Self {
        self.catalog_cache = Some(cache);
        self
    }

    /// The published snapshot, when this process holds one for `tenant_id`.
    fn snapshot_for(&self, tenant_id: u64) -> Option<Arc<McpCatalogSnapshot>> {
        let snapshot = self.catalog_cache.as_ref()?.load()?;
        snapshot.covers(tenant_id).then_some(snapshot)
    }

    /// Ask the refresher to rebuild the snapshot after a catalog write.
    ///
    /// No statement in this crate writes the `ai_mcp_catalog_*` tables (they are
    /// seeded), but the snapshot fill bakes category labels and lifecycle
    /// gates into its rows, so server/category administration writes call this
    /// to make a status flip visible without waiting for the periodic refill.
    pub fn mark_catalog_dirty(&self) {
        if let Some(cache) = &self.catalog_cache {
            cache.mark_dirty();
        }
    }
}

#[async_trait]
impl McpRepository for SqlxMcpRepository {
    async fn list_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerRecord>> {
        postgres::list_servers(&self.pool, tenant_id, organization_id).await
    }

    async fn list_servers_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerRecord>, i64)> {
        postgres::list_servers_page(
            &self.pool,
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

    async fn list_public_servers_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerRecord>, i64)> {
        postgres::list_public_servers_page(
            &self.pool,
            tenant_id,
            filter,
            keyword,
            limit,
            offset,
        )
        .await
    }

    async fn summarize_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
    ) -> McpResult<McpServerSummary> {
        postgres::summarize_servers(
            &self.pool,
            tenant_id,
            organization_id,
            filter,
            keyword,
            lifecycle_status,
        )
        .await
    }

    async fn list_catalog_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        visibility: &VisibilityFilter,
    ) -> McpResult<Vec<McpServerRecord>> {
        postgres::list_catalog_servers(&self.pool, tenant_id, organization_id, user_id, visibility)
            .await
    }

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
    ) -> McpResult<(Vec<McpServerRecord>, i64)> {
        postgres::list_catalog_servers_page(
            &self.pool,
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

    async fn get_catalog_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        server_key: &str,
        visibility: &VisibilityFilter,
    ) -> McpResult<Option<McpServerRecord>> {
        postgres::get_catalog_server(
            &self.pool,
            tenant_id,
            organization_id,
            user_id,
            server_key,
            visibility,
        )
        .await
    }

    async fn get_catalog_server_by_id(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        server_id: u64,
        visibility: &VisibilityFilter,
    ) -> McpResult<Option<McpServerRecord>> {
        postgres::get_catalog_server_by_id(
            &self.pool,
            tenant_id,
            organization_id,
            user_id,
            server_id,
            visibility,
        )
        .await
    }

    async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<VisibilityPolicyRecord> {
        postgres::get_visibility_policy(&self.pool, tenant_id, organization_id).await
    }

    async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> McpResult<VisibilityPolicyRecord> {
        let record = postgres::update_visibility_policy(
            &self.pool,
            tenant_id,
            organization_id,
            role_restriction_enabled,
            expected_version,
            updated_by,
        )
        .await?;
        self.mark_catalog_dirty();
        Ok(record)
    }

    async fn list_owned_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        owner_user_id: u64,
    ) -> McpResult<Vec<McpServerRecord>> {
        postgres::list_owned_servers(&self.pool, tenant_id, organization_id, owner_user_id).await
    }

    async fn get_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord> {
        postgres::get_server(&self.pool, tenant_id, organization_id, server_key).await
    }

    async fn get_server_by_id(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
    ) -> McpResult<McpServerRecord> {
        postgres::get_server_by_id(&self.pool, tenant_id, organization_id, server_id).await
    }

    async fn import_public_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord> {
        let record = postgres::import_public_server(
            &self.pool,
            tenant_id,
            organization_id,
            operator_id,
            server_key,
        )
        .await?;
        self.mark_catalog_dirty();
        Ok(record)
    }

    async fn publish_public_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        server_key: &str,
    ) -> McpResult<PublicMarketPublicationRecord> {
        let record = postgres::publish_public_server(
            &self.pool,
            tenant_id,
            organization_id,
            operator_id,
            server_key,
        )
        .await?;
        self.mark_catalog_dirty();
        Ok(record)
    }

    async fn unpublish_public_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<()> {
        postgres::unpublish_public_server(&self.pool, tenant_id, organization_id, server_key)
            .await?;
        self.mark_catalog_dirty();
        Ok(())
    }

    async fn list_public_server_publications(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<PublicMarketPublicationRecord>> {
        postgres::list_public_server_publications(&self.pool, tenant_id, organization_id).await
    }

    async fn upsert_server(&self, record: McpServerRecord) -> McpResult<McpServerRecord> {
        let stored = postgres::upsert_server(&self.pool, record).await?;
        self.mark_catalog_dirty();
        Ok(stored)
    }

    async fn delete_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord> {
        let deleted =
            postgres::delete_server(&self.pool, tenant_id, organization_id, server_key).await?;
        self.mark_catalog_dirty();
        Ok(deleted)
    }

    async fn set_servers_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        source_status: McpLifecycleStatus,
        target_status: McpLifecycleStatus,
        category_code: Option<&str>,
    ) -> McpResult<u64> {
        let moved = postgres::set_servers_status(
            &self.pool,
            tenant_id,
            organization_id,
            source_status,
            target_status,
            category_code,
        )
        .await?;
        self.mark_catalog_dirty();
        Ok(moved)
    }

    async fn list_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerCategoryRecord>> {
        postgres::list_categories(&self.pool, tenant_id, organization_id).await
    }

    async fn list_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerCategoryRecord>, i64)> {
        postgres::list_categories_page(
            &self.pool,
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

    async fn list_catalog_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerCategoryRecord>> {
        postgres::list_catalog_categories(&self.pool, tenant_id, organization_id).await
    }

    async fn list_catalog_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerCategoryRecord>, i64)> {
        postgres::list_catalog_categories_page(
            &self.pool,
            tenant_id,
            organization_id,
            filter,
            keyword,
            limit,
            offset,
        )
        .await
    }

    async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> McpResult<McpServerCategoryRecord> {
        postgres::get_category(&self.pool, tenant_id, organization_id, category_code).await
    }

    async fn upsert_category(
        &self,
        record: McpServerCategoryRecord,
    ) -> McpResult<McpServerCategoryRecord> {
        let stored = postgres::upsert_category(&self.pool, record).await?;
        self.mark_catalog_dirty();
        Ok(stored)
    }

    async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> McpResult<McpServerCategoryRecord> {
        let deleted =
            postgres::delete_category(&self.pool, tenant_id, organization_id, category_code)
                .await?;
        self.mark_catalog_dirty();
        Ok(deleted)
    }

    async fn set_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        source_status: McpLifecycleStatus,
        target_status: McpLifecycleStatus,
    ) -> McpResult<u64> {
        let moved = postgres::set_categories_status(
            &self.pool,
            tenant_id,
            organization_id,
            source_status,
            target_status,
        )
        .await?;
        self.mark_catalog_dirty();
        Ok(moved)
    }

    async fn apply_category_order(
        &self,
        tenant_id: u64,
        organization_id: u64,
        orders: &[(u64, i32)],
    ) -> McpResult<()> {
        postgres::apply_category_order(&self.pool, tenant_id, organization_id, orders).await
    }

    async fn list_catalog_entries(
        &self,
        tenant_id: u64,
        organization_id: u64,
        keyword: Option<&str>,
        category_code: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpCatalogEntryRecord>, i64)> {
        // An unfiltered page is one slice of the published snapshot: the
        // organization lane is applied in memory with the same predicate, and
        // the sliced order is the catalog order. A keyword or category request
        // keeps the page statement, which is the only read that decides the
        // localized text and the registry category.
        if keyword.is_none() && category_code.is_none() {
            if let Some(snapshot) = self.snapshot_for(tenant_id) {
                return Ok(snapshot.page(organization_id, limit, offset));
            }
        }
        postgres::list_catalog_entries(
            &self.pool,
            tenant_id,
            organization_id,
            keyword,
            category_code,
            limit,
            offset,
        )
        .await
    }

    async fn catalog_snapshot(&self, tenant_id: u64) -> McpResult<Option<Arc<McpCatalogSnapshot>>> {
        Ok(self.snapshot_for(tenant_id))
    }

    async fn get_catalog_entry(
        &self,
        tenant_id: u64,
        organization_id: u64,
        entry_key: &str,
    ) -> McpResult<Option<McpCatalogEntryRecord>> {
        postgres::get_catalog_entry(&self.pool, tenant_id, organization_id, entry_key).await
    }

    async fn list_connectors(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
    ) -> McpResult<Vec<McpConnectorRecord>> {
        postgres::list_connectors(&self.pool, tenant_id, organization_id, server_id).await
    }

    async fn list_connectors_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpConnectorRecord>, i64)> {
        postgres::list_connectors_page(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            keyword,
            limit,
            offset,
        )
        .await
    }

    async fn get_connector(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        connector_key: &str,
    ) -> McpResult<McpConnectorRecord> {
        postgres::get_connector(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            connector_key,
        )
        .await
    }

    async fn upsert_connector(&self, record: McpConnectorRecord) -> McpResult<McpConnectorRecord> {
        let stored = postgres::upsert_connector(&self.pool, record).await?;
        self.mark_catalog_dirty();
        Ok(stored)
    }

    async fn delete_connector(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        connector_key: &str,
    ) -> McpResult<McpConnectorRecord> {
        let removed = postgres::delete_connector(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            connector_key,
        )
        .await?;
        self.mark_catalog_dirty();
        Ok(removed)
    }

    async fn list_tools(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpToolRecord>> {
        postgres::list_tools(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            include_disabled,
        )
        .await
    }

    async fn get_tool(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        tool_key: &str,
    ) -> McpResult<McpToolRecord> {
        postgres::get_tool(&self.pool, tenant_id, organization_id, server_id, tool_key).await
    }

    async fn upsert_tool(&self, record: McpToolRecord) -> McpResult<McpToolRecord> {
        postgres::upsert_tool(&self.pool, record).await
    }

    async fn delete_tool(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        tool_key: &str,
    ) -> McpResult<McpToolRecord> {
        postgres::delete_tool(&self.pool, tenant_id, organization_id, server_id, tool_key).await
    }

    async fn list_resources(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpResourceRecord>> {
        postgres::list_resources(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            include_disabled,
        )
        .await
    }

    async fn get_resource(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        resource_key: &str,
    ) -> McpResult<McpResourceRecord> {
        postgres::get_resource(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            resource_key,
        )
        .await
    }

    async fn upsert_resource(&self, record: McpResourceRecord) -> McpResult<McpResourceRecord> {
        postgres::upsert_resource(&self.pool, record).await
    }

    async fn delete_resource(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        resource_key: &str,
    ) -> McpResult<McpResourceRecord> {
        postgres::delete_resource(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            resource_key,
        )
        .await
    }

    async fn list_prompts(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpPromptRecord>> {
        postgres::list_prompts(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            include_disabled,
        )
        .await
    }

    async fn get_prompt(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        prompt_key: &str,
    ) -> McpResult<McpPromptRecord> {
        postgres::get_prompt(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            prompt_key,
        )
        .await
    }

    async fn upsert_prompt(&self, record: McpPromptRecord) -> McpResult<McpPromptRecord> {
        postgres::upsert_prompt(&self.pool, record).await
    }

    async fn delete_prompt(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        prompt_key: &str,
    ) -> McpResult<McpPromptRecord> {
        postgres::delete_prompt(
            &self.pool,
            tenant_id,
            organization_id,
            server_id,
            prompt_key,
        )
        .await
    }

    async fn list_invocations(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: Option<u64>,
        user_id: Option<u64>,
        search: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpInvocationRecord>, i64)> {
        postgres::list_invocations(
            &self.pool,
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

    async fn append_invocation(
        &self,
        record: McpInvocationRecord,
    ) -> McpResult<McpInvocationRecord> {
        postgres::append_invocation(&self.pool, record).await
    }

    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> McpResult<Vec<FeaturedShelfRecord>> {
        postgres::list_featured_shelves(&self.pool, tenant_id, organization_id, scope).await
    }

    async fn list_featured_shelves_admin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> McpResult<Vec<FeaturedShelfAdminRecord>> {
        postgres::list_featured_shelves_admin(&self.pool, tenant_id, organization_id, scope).await
    }

    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> McpResult<FeaturedShelfAdminRecord> {
        let shelf = postgres::upsert_featured_shelf(
            &self.pool,
            tenant_id,
            organization_id,
            operator_id,
            command,
        )
        .await?;
        self.mark_catalog_dirty();
        Ok(shelf)
    }

    async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> McpResult<()> {
        postgres::delete_featured_shelf(
            &self.pool,
            tenant_id,
            organization_id,
            scope,
            shelf_code,
        )
        .await?;
        self.mark_catalog_dirty();
        Ok(())
    }
}
