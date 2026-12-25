//! Deterministic in-memory [`McpRepository`] for tests and local curation work.
//!
//! The store implements the featured-shelf surface in full, because curation is
//! what a catalog test exercises without a database. Every other repository
//! operation reports that the double does not implement it, so a test that
//! reaches an unexpected path fails loudly instead of reading an empty record.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use sdkwork_featured_contract::FeaturedShelfRecord;
use sdkwork_mcp_contract::{
    normalize_allowed_role_codes, McpCatalogEntryRecord, McpConnectorRecord, McpInvocationRecord,
    McpLifecycleStatus, McpPromptRecord, McpResourceRecord, McpServerCategoryRecord,
    McpServerRecord, McpServerSummary, McpToolRecord, McpVisibility, PublicMarketPublicationRecord,
    VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::CatalogViewFilter;

use crate::featured::{
    command_members_in_order, FeaturedShelfAdminRecord, UpsertFeaturedShelfCommand,
    FEATURED_MCP_SCOPE,
};
use crate::{McpRepository, McpResult, McpServiceError};

/// In-memory repository double that owns curated MCP shelves.
#[derive(Clone, Default)]
pub struct InMemoryMcpRepository {
    state: Arc<Mutex<InMemoryState>>,
}

#[derive(Default)]
struct InMemoryState {
    /// Curated shelves by `(tenant, organization, scope)`, each with its members.
    featured_shelves: HashMap<(u64, u64, String), Vec<FeaturedShelfAdminRecord>>,
    /// Last policy written per tenant; absent means the default (off, v1).
    visibility_policies: HashMap<(u64, u64), VisibilityPolicyRecord>,
    /// Catalog servers keyed by `(tenant, organization, server_key)`.
    servers: HashMap<(u64, u64, String), McpServerRecord>,
    /// Server-owned children keyed by `(tenant, organization, server_id, key)`.
    connectors: HashMap<(u64, u64, u64, String), McpConnectorRecord>,
    tools: HashMap<(u64, u64, u64, String), McpToolRecord>,
    resources: HashMap<(u64, u64, u64, String), McpResourceRecord>,
    prompts: HashMap<(u64, u64, u64, String), McpPromptRecord>,
    next_id: u64,
}

impl InMemoryMcpRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seeds one scope's curated shelves as consuming surfaces see them.
    pub fn seed_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
        shelves: Vec<FeaturedShelfRecord>,
    ) {
        let mut state = self.state.lock().expect("in-memory MCP store poisoned");
        state.featured_shelves.insert(
            (tenant_id, 0, scope.to_string()),
            shelves
                .into_iter()
                .map(|shelf| FeaturedShelfAdminRecord {
                    shelf,
                    visibility: "public".to_string(),
                    allowed_role_codes: Vec::new(),
                    organization_id: 0,
                    created_by: 0,
                })
                .collect(),
        );
    }

    /// Seeds a catalog server for featured-member visibility tests.
    pub fn seed_server(&self, record: McpServerRecord) {
        let mut state = self.state.lock().expect("in-memory MCP store poisoned");
        state.servers.insert(
            (
                record.tenant_id,
                record.organization_id,
                record.server_key.clone(),
            ),
            record,
        );
    }

    fn allocate_id(state: &mut InMemoryState) -> String {
        state.next_id = state.next_id.saturating_add(1);
        state.next_id.to_string()
    }

    fn allocate_u64_id(state: &mut InMemoryState) -> u64 {
        state.next_id = state.next_id.saturating_add(1);
        state.next_id
    }
}

/// Every catalog operation outside featured curation is intentionally absent.
fn unsupported<T>(operation: &str) -> McpResult<T> {
    Err(McpServiceError::Repository(format!(
        "the in-memory MCP repository does not implement {operation}"
    )))
}

/// Maps a poisoned in-memory lock to a repository error.
fn lock_error<T>(_: T) -> McpServiceError {
    McpServiceError::Repository("in-memory MCP repository lock poisoned".to_string())
}

#[async_trait]
impl McpRepository for InMemoryMcpRepository {
    async fn list_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<Vec<McpServerRecord>> {
        let state = self.state.lock().map_err(lock_error)?;
        let mut items = state
            .servers
            .values()
            .filter(|record| {
                record.tenant_id == tenant_id
                    && record.organization_id == organization_id
                    && record.deleted_at.is_none()
                    && record.lifecycle_status != McpLifecycleStatus::Deleted
            })
            .cloned()
            .collect::<Vec<_>>();
        items.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| right.id.cmp(&left.id))
        });
        Ok(items)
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
        let state = self.state.lock().map_err(lock_error)?;
        let mut matching = state
            .servers
            .values()
            .filter(|record| {
                admin_server_matches(
                    record,
                    tenant_id,
                    organization_id,
                    filter,
                    keyword,
                    lifecycle_status,
                )
            })
            .cloned()
            .collect::<Vec<_>>();
        matching.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| right.id.cmp(&left.id))
        });
        let total = i64::try_from(matching.len()).unwrap_or(i64::MAX);
        let offset = usize::try_from(offset.max(0)).unwrap_or(usize::MAX);
        let limit = usize::try_from(limit.max(0)).unwrap_or(0);
        Ok((
            matching.into_iter().skip(offset).take(limit).collect(),
            total,
        ))
    }

    async fn list_public_servers_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> McpResult<(Vec<McpServerRecord>, i64)> {
        let state = self.state.lock().map_err(lock_error)?;
        let mut matching = state
            .servers
            .values()
            .filter(|record| {
                record.organization_id == 0
                    && record.lifecycle_status == McpLifecycleStatus::Active
                    && record.visibility != sdkwork_mcp_contract::McpVisibility::Private
                    && admin_server_matches(
                        record,
                        tenant_id,
                        0,
                        filter,
                        keyword,
                        Some(McpLifecycleStatus::Active),
                    )
            })
            .cloned()
            .collect::<Vec<_>>();
        matching.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| right.id.cmp(&left.id))
        });
        let total = i64::try_from(matching.len()).unwrap_or(i64::MAX);
        let offset = usize::try_from(offset.max(0)).unwrap_or(usize::MAX);
        let limit = usize::try_from(limit.max(0)).unwrap_or(0);
        Ok((
            matching.into_iter().skip(offset).take(limit).collect(),
            total,
        ))
    }

    async fn summarize_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<McpLifecycleStatus>,
    ) -> McpResult<McpServerSummary> {
        let state = self.state.lock().map_err(lock_error)?;
        let matching = state
            .servers
            .values()
            .filter(|record| {
                admin_server_matches(
                    record,
                    tenant_id,
                    organization_id,
                    filter,
                    keyword,
                    lifecycle_status,
                )
            })
            .collect::<Vec<_>>();
        Ok(McpServerSummary {
            total: u64::try_from(matching.len()).unwrap_or(u64::MAX),
            active: u64::try_from(
                matching
                    .iter()
                    .filter(|record| record.lifecycle_status == McpLifecycleStatus::Active)
                    .count(),
            )
            .unwrap_or(u64::MAX),
            disabled: u64::try_from(
                matching
                    .iter()
                    .filter(|record| record.lifecycle_status == McpLifecycleStatus::Disabled)
                    .count(),
            )
            .unwrap_or(u64::MAX),
        })
    }

    async fn list_catalog_servers(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _visibility: &VisibilityFilter,
    ) -> McpResult<Vec<McpServerRecord>> {
        unsupported("list_catalog_servers")
    }

    async fn list_catalog_servers_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _user_id: u64,
        _filter: &CatalogViewFilter,
        _keyword: Option<&str>,
        _limit: i64,
        _offset: i64,
        _visibility: &VisibilityFilter,
    ) -> McpResult<(Vec<McpServerRecord>, i64)> {
        unsupported("list_catalog_servers_page")
    }

    async fn get_catalog_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        server_key: &str,
        visibility: &VisibilityFilter,
    ) -> McpResult<Option<McpServerRecord>> {
        let state = self.state.lock().map_err(lock_error)?;
        let Some(server) = state
            .servers
            .values()
            .find(|server| server.tenant_id == tenant_id && server.server_key == server_key)
            .cloned()
        else {
            return Ok(None);
        };
        if !catalog_server_visible(
            &server,
            organization_id,
            user_id,
            visibility,
        ) {
            return Ok(None);
        }
        Ok(Some(server))
    }

    async fn get_catalog_server_by_id(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        server_id: u64,
        visibility: &VisibilityFilter,
    ) -> McpResult<Option<McpServerRecord>> {
        let state = self.state.lock().map_err(lock_error)?;
        Ok(state
            .servers
            .values()
            .find(|server| {
                server.tenant_id == tenant_id
                    && server.id == server_id
                    && catalog_server_visible(
                        server,
                        organization_id,
                        user_id,
                        visibility,
                    )
            })
            .cloned())
    }

    async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> McpResult<VisibilityPolicyRecord> {
        let state = self.state.lock().map_err(lock_error)?;
        Ok(state
            .visibility_policies
            .get(&(tenant_id, organization_id))
            .cloned()
            .unwrap_or(VisibilityPolicyRecord {
                role_restriction_enabled: false,
                version: 1,
                updated_at: String::new(),
                updated_by: 0,
            }))
    }
    async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> McpResult<VisibilityPolicyRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        let record = match state
            .visibility_policies
            .get_mut(&(tenant_id, organization_id))
        {
            None if expected_version > 1 => {
                return Err(McpServiceError::Conflict(
                    "visibility policy was created concurrently".to_string(),
                ));
            }
            None => {
                let record = VisibilityPolicyRecord {
                    role_restriction_enabled,
                    version: 1,
                    updated_at: String::new(),
                    updated_by,
                };
                state
                    .visibility_policies
                    .insert((tenant_id, organization_id), record.clone());
                record
            }
            Some(record) if record.version != expected_version => {
                return Err(McpServiceError::Conflict(
                    "visibility policy version changed".to_string(),
                ));
            }
            Some(record) => {
                record.role_restriction_enabled = role_restriction_enabled;
                record.version += 1;
                record.updated_by = updated_by;
                record.clone()
            }
        };
        Ok(record)
    }

    async fn list_owned_servers(
        &self,
        tenant_id: u64,
        organization_id: u64,
        owner_user_id: u64,
    ) -> McpResult<Vec<McpServerRecord>> {
        let state = self.state.lock().map_err(lock_error)?;
        let mut items = state
            .servers
            .values()
            .filter(|record| {
                record.tenant_id == tenant_id
                    && record.organization_id == organization_id
                    && record.owner_user_id == owner_user_id
                    && record.deleted_at.is_none()
                    && record.lifecycle_status != McpLifecycleStatus::Deleted
            })
            .cloned()
            .collect::<Vec<_>>();
        items.sort_by(|left, right| {
            right
                .updated_at
                .cmp(&left.updated_at)
                .then_with(|| left.server_key.cmp(&right.server_key))
        });
        Ok(items)
    }

    async fn get_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord> {
        let state = self.state.lock().map_err(lock_error)?;
        state
            .servers
            .get(&(tenant_id, organization_id, server_key.to_string()))
            .filter(|record| record.deleted_at.is_none())
            .cloned()
            .ok_or_else(|| McpServiceError::NotFound(server_key.to_string()))
    }

    async fn get_server_by_id(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
    ) -> McpResult<McpServerRecord> {
        let state = self.state.lock().map_err(lock_error)?;
        state
            .servers
            .values()
            .find(|record| {
                record.tenant_id == tenant_id
                    && record.organization_id == organization_id
                    && record.id == server_id
                    && record.deleted_at.is_none()
            })
            .cloned()
            .ok_or_else(|| McpServiceError::NotFound(format!("mcp server {server_id}")))
    }

    async fn import_public_server(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _operator_id: u64,
        _server_key: &str,
    ) -> McpResult<McpServerRecord> {
        Err(McpServiceError::Repository(
            "the in-memory MCP repository does not implement import_public_server".to_string(),
        ))
    }

    async fn publish_public_server(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _operator_id: u64,
        _server_key: &str,
    ) -> McpResult<PublicMarketPublicationRecord> {
        unsupported("publish_public_server")
    }

    async fn unpublish_public_server(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _server_key: &str,
    ) -> McpResult<()> {
        unsupported("unpublish_public_server")
    }

    async fn list_public_server_publications(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
    ) -> McpResult<Vec<PublicMarketPublicationRecord>> {
        unsupported("list_public_server_publications")
    }

    async fn upsert_server(&self, record: McpServerRecord) -> McpResult<McpServerRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        let key = (
            record.tenant_id,
            record.organization_id,
            record.server_key.clone(),
        );
        let mut stored = record;
        if let Some(existing) = state.servers.get(&key) {
            stored.id = existing.id.clone();
            stored.uuid = existing.uuid.clone();
            stored.version = existing.version.saturating_add(1);
        } else {
            if stored.id == 0 {
                stored.id = Self::allocate_u64_id(&mut state);
            }
            if stored.uuid.is_empty() {
                stored.uuid = format!("uuid-server-{}", stored.id);
            }
        }
        state.servers.insert(key, stored.clone());
        Ok(stored)
    }

    async fn delete_server(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_key: &str,
    ) -> McpResult<McpServerRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        let record = state
            .servers
            .get_mut(&(tenant_id, organization_id, server_key.to_string()))
            .filter(|record| record.deleted_at.is_none())
            .ok_or_else(|| McpServiceError::NotFound(server_key.to_string()))?;
        record.lifecycle_status = McpLifecycleStatus::Deleted;
        record.deleted_at = Some("deleted".to_string());
        record.version = record.version.saturating_add(1);
        Ok(record.clone())
    }

    async fn set_servers_status(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _source_status: McpLifecycleStatus,
        _target_status: McpLifecycleStatus,
        _category_code: Option<&str>,
    ) -> McpResult<u64> {
        unsupported("set_servers_status")
    }

    async fn list_categories(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
    ) -> McpResult<Vec<McpServerCategoryRecord>> {
        unsupported("list_categories")
    }

    async fn list_categories_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _filter: &CatalogViewFilter,
        _keyword: Option<&str>,
        _lifecycle_status: Option<McpLifecycleStatus>,
        _limit: i64,
        _offset: i64,
    ) -> McpResult<(Vec<McpServerCategoryRecord>, i64)> {
        unsupported("list_categories_page")
    }

    async fn list_catalog_categories(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
    ) -> McpResult<Vec<McpServerCategoryRecord>> {
        unsupported("list_catalog_categories")
    }

    async fn list_catalog_categories_page(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _filter: &CatalogViewFilter,
        _keyword: Option<&str>,
        _limit: i64,
        _offset: i64,
    ) -> McpResult<(Vec<McpServerCategoryRecord>, i64)> {
        unsupported("list_catalog_categories_page")
    }

    async fn get_category(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _category_code: &str,
    ) -> McpResult<McpServerCategoryRecord> {
        unsupported("get_category")
    }

    async fn upsert_category(
        &self,
        _record: McpServerCategoryRecord,
    ) -> McpResult<McpServerCategoryRecord> {
        unsupported("upsert_category")
    }

    async fn delete_category(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _category_code: &str,
    ) -> McpResult<McpServerCategoryRecord> {
        unsupported("delete_category")
    }

    async fn set_categories_status(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _source_status: McpLifecycleStatus,
        _target_status: McpLifecycleStatus,
    ) -> McpResult<u64> {
        unsupported("set_categories_status")
    }

    async fn apply_category_order(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _orders: &[(u64, i32)],
    ) -> McpResult<()> {
        unsupported("apply_category_order")
    }

    async fn list_catalog_entries(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _keyword: Option<&str>,
        _category_code: Option<&str>,
        _limit: i64,
        _offset: i64,
    ) -> McpResult<(Vec<McpCatalogEntryRecord>, i64)> {
        unsupported("list_catalog_entries")
    }

    async fn get_catalog_entry(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _entry_key: &str,
    ) -> McpResult<Option<McpCatalogEntryRecord>> {
        unsupported("get_catalog_entry")
    }

    async fn list_connectors(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
    ) -> McpResult<Vec<McpConnectorRecord>> {
        let state = self.state.lock().map_err(lock_error)?;
        let mut items = state
            .connectors
            .values()
            .filter(|record| {
                record.tenant_id == tenant_id
                    && record.organization_id == organization_id
                    && record.server_id == server_id
                    && record.deleted_at.is_none()
            })
            .cloned()
            .collect::<Vec<_>>();
        items.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| right.id.cmp(&left.id))
        });
        Ok(items)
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
        let mut items = self
            .list_connectors(tenant_id, organization_id, server_id)
            .await?;
        if let Some(keyword) = keyword.map(str::trim).filter(|value| !value.is_empty()) {
            let needle = keyword.to_lowercase();
            items.retain(|record| record.connector_key.to_lowercase().contains(&needle));
        }
        Ok(paginate_records(items, limit, offset))
    }

    async fn get_connector(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        connector_key: &str,
    ) -> McpResult<McpConnectorRecord> {
        let state = self.state.lock().map_err(lock_error)?;
        state
            .connectors
            .get(&(
                tenant_id,
                organization_id,
                server_id,
                connector_key.to_string(),
            ))
            .filter(|record| record.deleted_at.is_none())
            .cloned()
            .ok_or_else(|| McpServiceError::NotFound(connector_key.to_string()))
    }

    async fn upsert_connector(&self, record: McpConnectorRecord) -> McpResult<McpConnectorRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        ensure_in_memory_server(&state, record.tenant_id, record.organization_id, record.server_id)?;
        if state.connectors.values().any(|existing| {
            existing.tenant_id == record.tenant_id
                && existing.server_id == record.server_id
                && existing.connector_key == record.connector_key
                && existing.organization_id != record.organization_id
        }) {
            return Err(McpServiceError::NotFound(record.connector_key));
        }
        let key = (
            record.tenant_id,
            record.organization_id,
            record.server_id,
            record.connector_key.clone(),
        );
        let mut stored = record;
        if let Some(existing) = state.connectors.get(&key) {
            stored.id = existing.id.clone();
            stored.uuid = existing.uuid.clone();
            stored.version = existing.version.saturating_add(1);
        } else {
            if stored.id == 0 {
                stored.id = Self::allocate_u64_id(&mut state);
            }
            if stored.uuid.is_empty() {
                stored.uuid = format!("uuid-connector-{}", stored.id);
            }
        }
        state.connectors.insert(key, stored.clone());
        Ok(stored)
    }

    async fn delete_connector(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        connector_key: &str,
    ) -> McpResult<McpConnectorRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        let key = (
            tenant_id,
            organization_id,
            server_id,
            connector_key.to_string(),
        );
        state
            .connectors
            .remove(&key)
            .ok_or_else(|| McpServiceError::NotFound(connector_key.to_string()))
    }

    async fn list_tools(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpToolRecord>> {
        let state = self.state.lock().map_err(lock_error)?;
        let mut items = state
            .tools
            .values()
            .filter(|record| {
                record.tenant_id == tenant_id
                    && record.organization_id == organization_id
                    && record.server_id == server_id
                    && record.deleted_at.is_none()
                    && (include_disabled
                        || (record.enabled
                            && record.lifecycle_status == McpLifecycleStatus::Active))
            })
            .cloned()
            .collect::<Vec<_>>();
        items.sort_by(|left, right| {
            left.sort_weight
                .cmp(&right.sort_weight)
                .then_with(|| right.created_at.cmp(&left.created_at))
                .then_with(|| right.id.cmp(&left.id))
        });
        Ok(items)
    }

    async fn get_tool(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        tool_key: &str,
    ) -> McpResult<McpToolRecord> {
        let state = self.state.lock().map_err(lock_error)?;
        state
            .tools
            .get(&(tenant_id, organization_id, server_id, tool_key.to_string()))
            .filter(|record| record.deleted_at.is_none())
            .cloned()
            .ok_or_else(|| McpServiceError::NotFound(tool_key.to_string()))
    }

    async fn upsert_tool(&self, record: McpToolRecord) -> McpResult<McpToolRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        ensure_in_memory_server(&state, record.tenant_id, record.organization_id, record.server_id)?;
        ensure_in_memory_connector(
            &state,
            record.tenant_id,
            record.organization_id,
            record.server_id,
            record.connector_id,
        )?;
        if state.tools.values().any(|existing| {
            existing.tenant_id == record.tenant_id
                && existing.server_id == record.server_id
                && existing.tool_key == record.tool_key
                && existing.organization_id != record.organization_id
        }) {
            return Err(McpServiceError::NotFound(record.tool_key));
        }
        let key = (
            record.tenant_id,
            record.organization_id,
            record.server_id,
            record.tool_key.clone(),
        );
        let mut stored = record;
        if let Some(existing) = state.tools.get(&key) {
            stored.id = existing.id.clone();
            stored.uuid = existing.uuid.clone();
            stored.version = existing.version.saturating_add(1);
        } else {
            if stored.id == 0 {
                stored.id = Self::allocate_u64_id(&mut state);
            }
            if stored.uuid.is_empty() {
                stored.uuid = format!("uuid-tool-{}", stored.id);
            }
        }
        state.tools.insert(key, stored.clone());
        Ok(stored)
    }

    async fn delete_tool(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        tool_key: &str,
    ) -> McpResult<McpToolRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        state
            .tools
            .remove(&(tenant_id, organization_id, server_id, tool_key.to_string()))
            .ok_or_else(|| McpServiceError::NotFound(tool_key.to_string()))
    }

    async fn list_resources(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpResourceRecord>> {
        let state = self.state.lock().map_err(lock_error)?;
        let mut items = state
            .resources
            .values()
            .filter(|record| {
                record.tenant_id == tenant_id
                    && record.organization_id == organization_id
                    && record.server_id == server_id
                    && record.deleted_at.is_none()
                    && (include_disabled
                        || (record.enabled
                            && record.lifecycle_status == McpLifecycleStatus::Active))
            })
            .cloned()
            .collect::<Vec<_>>();
        items.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| right.id.cmp(&left.id))
        });
        Ok(items)
    }

    async fn get_resource(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        resource_key: &str,
    ) -> McpResult<McpResourceRecord> {
        let state = self.state.lock().map_err(lock_error)?;
        state
            .resources
            .get(&(
                tenant_id,
                organization_id,
                server_id,
                resource_key.to_string(),
            ))
            .filter(|record| record.deleted_at.is_none())
            .cloned()
            .ok_or_else(|| McpServiceError::NotFound(resource_key.to_string()))
    }

    async fn upsert_resource(&self, record: McpResourceRecord) -> McpResult<McpResourceRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        ensure_in_memory_server(&state, record.tenant_id, record.organization_id, record.server_id)?;
        ensure_in_memory_connector(
            &state,
            record.tenant_id,
            record.organization_id,
            record.server_id,
            record.connector_id,
        )?;
        if state.resources.values().any(|existing| {
            existing.tenant_id == record.tenant_id
                && existing.server_id == record.server_id
                && existing.resource_key == record.resource_key
                && existing.organization_id != record.organization_id
        }) {
            return Err(McpServiceError::NotFound(record.resource_key));
        }
        let key = (
            record.tenant_id,
            record.organization_id,
            record.server_id,
            record.resource_key.clone(),
        );
        let mut stored = record;
        if let Some(existing) = state.resources.get(&key) {
            stored.id = existing.id.clone();
            stored.uuid = existing.uuid.clone();
            stored.version = existing.version.saturating_add(1);
        } else {
            if stored.id == 0 {
                stored.id = Self::allocate_u64_id(&mut state);
            }
            if stored.uuid.is_empty() {
                stored.uuid = format!("uuid-resource-{}", stored.id);
            }
        }
        state.resources.insert(key, stored.clone());
        Ok(stored)
    }

    async fn delete_resource(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        resource_key: &str,
    ) -> McpResult<McpResourceRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        state
            .resources
            .remove(&(
                tenant_id,
                organization_id,
                server_id,
                resource_key.to_string(),
            ))
            .ok_or_else(|| McpServiceError::NotFound(resource_key.to_string()))
    }

    async fn list_prompts(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        include_disabled: bool,
    ) -> McpResult<Vec<McpPromptRecord>> {
        let state = self.state.lock().map_err(lock_error)?;
        let mut items = state
            .prompts
            .values()
            .filter(|record| {
                record.tenant_id == tenant_id
                    && record.organization_id == organization_id
                    && record.server_id == server_id
                    && record.deleted_at.is_none()
                    && (include_disabled
                        || (record.enabled
                            && record.lifecycle_status == McpLifecycleStatus::Active))
            })
            .cloned()
            .collect::<Vec<_>>();
        items.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| right.id.cmp(&left.id))
        });
        Ok(items)
    }

    async fn get_prompt(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        prompt_key: &str,
    ) -> McpResult<McpPromptRecord> {
        let state = self.state.lock().map_err(lock_error)?;
        state
            .prompts
            .get(&(
                tenant_id,
                organization_id,
                server_id,
                prompt_key.to_string(),
            ))
            .filter(|record| record.deleted_at.is_none())
            .cloned()
            .ok_or_else(|| McpServiceError::NotFound(prompt_key.to_string()))
    }

    async fn upsert_prompt(&self, record: McpPromptRecord) -> McpResult<McpPromptRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        ensure_in_memory_server(&state, record.tenant_id, record.organization_id, record.server_id)?;
        ensure_in_memory_connector(
            &state,
            record.tenant_id,
            record.organization_id,
            record.server_id,
            record.connector_id,
        )?;
        if state.prompts.values().any(|existing| {
            existing.tenant_id == record.tenant_id
                && existing.server_id == record.server_id
                && existing.prompt_key == record.prompt_key
                && existing.organization_id != record.organization_id
        }) {
            return Err(McpServiceError::NotFound(record.prompt_key));
        }
        let key = (
            record.tenant_id,
            record.organization_id,
            record.server_id,
            record.prompt_key.clone(),
        );
        let mut stored = record;
        if let Some(existing) = state.prompts.get(&key) {
            stored.id = existing.id.clone();
            stored.uuid = existing.uuid.clone();
            stored.version = existing.version.saturating_add(1);
        } else {
            if stored.id == 0 {
                stored.id = Self::allocate_u64_id(&mut state);
            }
            if stored.uuid.is_empty() {
                stored.uuid = format!("uuid-prompt-{}", stored.id);
            }
        }
        state.prompts.insert(key, stored.clone());
        Ok(stored)
    }

    async fn delete_prompt(
        &self,
        tenant_id: u64,
        organization_id: u64,
        server_id: u64,
        prompt_key: &str,
    ) -> McpResult<McpPromptRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        state
            .prompts
            .remove(&(tenant_id, organization_id, server_id, prompt_key.to_string()))
            .ok_or_else(|| McpServiceError::NotFound(prompt_key.to_string()))
    }

    async fn list_invocations(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _server_id: Option<u64>,
        _user_id: Option<u64>,
        _search: Option<&str>,
        _limit: i64,
        _offset: i64,
    ) -> McpResult<(Vec<McpInvocationRecord>, i64)> {
        unsupported("list_invocations")
    }

    async fn append_invocation(
        &self,
        _record: McpInvocationRecord,
    ) -> McpResult<McpInvocationRecord> {
        unsupported("append_invocation")
    }

    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> McpResult<Vec<FeaturedShelfRecord>> {
        Ok(self
            .list_featured_shelves_admin(tenant_id, organization_id, scope)
            .await?
            .into_iter()
            .map(|record| record.shelf)
            .collect())
    }

    async fn list_featured_shelves_admin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> McpResult<Vec<FeaturedShelfAdminRecord>> {
        let state = self.state.lock().map_err(lock_error)?;
        Ok(state
            .featured_shelves
            .get(&(tenant_id, organization_id, scope.to_string()))
            .cloned()
            .unwrap_or_default())
    }

    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> McpResult<FeaturedShelfAdminRecord> {
        let mut state = self.state.lock().map_err(lock_error)?;
        let key = (
            tenant_id,
            organization_id,
            FEATURED_MCP_SCOPE.to_string(),
        );
        // Take the shelf list out of the map so the new id counter stays
        // borrow-free while the record is assembled.
        let mut shelves = state.featured_shelves.remove(&key).unwrap_or_default();
        let existing = shelves
            .iter()
            .position(|record| record.shelf.shelf_code == command.shelf_code);
        let (id, uuid) = match existing {
            Some(index) => (
                shelves[index].shelf.id.clone(),
                shelves[index].shelf.uuid.clone(),
            ),
            None => (
                Self::allocate_id(&mut state),
                format!("featured.{FEATURED_MCP_SCOPE}.{}", command.shelf_code),
            ),
        };
        let record = FeaturedShelfAdminRecord {
            shelf: FeaturedShelfRecord {
                id,
                uuid,
                shelf_code: command.shelf_code.trim().to_string(),
                scope: FEATURED_MCP_SCOPE.to_string(),
                kind: command.kind.clone(),
                title: command.title.trim().to_string(),
                description: command.description.clone(),
                title_locales: command.title_locales.clone(),
                description_locales: command.description_locales.clone(),
                artwork_url: command.artwork_url.clone(),
                sort_order: command.sort_order,
                items: command_members_in_order(command),
            },
            visibility: command
                .visibility
                .clone()
                .unwrap_or_else(|| "public".to_string()),
            allowed_role_codes: normalize_allowed_role_codes(&command.allowed_role_codes),
            organization_id,
            created_by: operator_id,
        };
        match existing {
            Some(index) => shelves[index] = record.clone(),
            None => shelves.push(record.clone()),
        }
        shelves.sort_by(|left, right| {
            left.shelf
                .sort_order
                .cmp(&right.shelf.sort_order)
                .then_with(|| left.shelf.shelf_code.cmp(&right.shelf.shelf_code))
        });
        state.featured_shelves.insert(key, shelves);
        Ok(record)
    }

    async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> McpResult<()> {
        let mut state = self.state.lock().map_err(lock_error)?;
        if let Some(shelves) = state
            .featured_shelves
            .get_mut(&(tenant_id, organization_id, scope.to_string()))
        {
            // Members live inside the shelf record, so dropping the shelf drops
            // the whole member set with it.
            shelves.retain(|record| record.shelf.shelf_code != shelf_code);
        }
        Ok(())
    }
}

fn paginate_records<T>(items: Vec<T>, limit: i64, offset: i64) -> (Vec<T>, i64) {
    let total = i64::try_from(items.len()).unwrap_or(i64::MAX);
    let offset = usize::try_from(offset.max(0)).unwrap_or(usize::MAX);
    let limit = usize::try_from(limit.max(0)).unwrap_or(0);
    (items.into_iter().skip(offset).take(limit).collect(), total)
}

fn catalog_server_visible(
    server: &McpServerRecord,
    organization_id: u64,
    user_id: u64,
    visibility: &VisibilityFilter,
) -> bool {
    if server.lifecycle_status != McpLifecycleStatus::Active || server.deleted_at.is_some() {
        return false;
    }
    let lane_visible = match server.visibility {
        McpVisibility::Tenant | McpVisibility::Public => true,
        McpVisibility::Organization => server.organization_id == organization_id,
        McpVisibility::Private => server.owner_user_id == user_id,
    };
    let role_restricted = server
        .allowed_role_codes
        .iter()
        .any(|code| !code.trim().is_empty());
    lane_visible && visibility.allows_record(role_restricted, &server.allowed_role_codes)
}

fn ensure_in_memory_server(
    state: &InMemoryState,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
) -> McpResult<()> {
    if state.servers.values().any(|server| {
        server.tenant_id == tenant_id
            && server.organization_id == organization_id
            && server.id == server_id
            && server.deleted_at.is_none()
            && server.lifecycle_status != McpLifecycleStatus::Deleted
    }) {
        Ok(())
    } else {
        Err(McpServiceError::NotFound(format!("mcp server {server_id}")))
    }
}

fn ensure_in_memory_connector(
    state: &InMemoryState,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    connector_id: u64,
) -> McpResult<()> {
    if state.connectors.values().any(|connector| {
        connector.tenant_id == tenant_id
            && connector.organization_id == organization_id
            && connector.server_id == server_id
            && connector.id == connector_id
            && connector.deleted_at.is_none()
    }) {
        Ok(())
    } else {
        Err(McpServiceError::NotFound(format!(
            "mcp connector {connector_id}"
        )))
    }
}

/// Same row gate as the admin SQL: tenant, resolved organization, not
/// soft-deleted, the catalog view, the keyword and the optional lifecycle
/// narrowing. The in-memory double exists for tests, so it mirrors the store's
/// admin listing/summary semantics instead of silently widening them.
fn admin_server_matches(
    record: &McpServerRecord,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    lifecycle_status: Option<McpLifecycleStatus>,
) -> bool {
    if record.tenant_id != tenant_id
        || record.organization_id != organization_id
        || record.deleted_at.is_some()
        || record.lifecycle_status == McpLifecycleStatus::Deleted
    {
        return false;
    }
    if lifecycle_status.is_some_and(|status| status != record.lifecycle_status) {
        return false;
    }
    if !filter.allows(record.category_code.as_deref(), &record.allowed_role_codes) {
        return false;
    }
    let Some(keyword) = keyword.map(str::trim).filter(|value| !value.is_empty()) else {
        return true;
    };
    let needle = keyword.to_lowercase();
    let tags = serde_json::to_string(&record.tags).unwrap_or_default();
    [
        record.server_key.to_lowercase(),
        record.name.to_lowercase(),
        record
            .description
            .clone()
            .unwrap_or_default()
            .to_lowercase(),
        record
            .category_code
            .clone()
            .unwrap_or_default()
            .to_lowercase(),
        tags.to_lowercase(),
    ]
    .iter()
    .any(|value| value.contains(&needle))
}
