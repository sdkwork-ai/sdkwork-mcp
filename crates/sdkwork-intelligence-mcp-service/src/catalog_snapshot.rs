//! One immutable snapshot of the whole marketplace connector catalog.
//!
//! The connector market is a seeded catalog of a handful of entries, so the
//! whole published catalog of one tenant — entries, their server mounts and
//! their guided prompts — fits in process memory. Serving from it turns the
//! framed connector panel's sequential page reads into one body and takes the
//! page statements off the request path.
//!
//! The snapshot is tenant tagged and keeps every organization lane of that
//! tenant; the caller's organization scope is applied when the snapshot is
//! read, with the same predicate the page statement applies
//! (`organization_id = 0` or the caller's organization), so a snapshot can
//! never widen what a caller sees.

use sdkwork_mcp_contract::McpCatalogEntryRecord;

/// One catalog entry exactly as the page route nests it: the entry row plus
/// its ordered server mounts and guided prompts.
pub type EntryWithMountsAndPrompts = McpCatalogEntryRecord;

/// The whole published connector catalog of one tenant.
#[derive(Debug, Clone, Default)]
pub struct McpCatalogSnapshot {
    /// Tenant the snapshot was filled for.
    pub tenant_id: u64,
    /// Every published entry of the tenant, in catalog order
    /// (`sort_order`, `entry_key`), each already nested with its mounts and
    /// prompts.
    pub entries: Vec<EntryWithMountsAndPrompts>,
    /// The revision this snapshot represents; monotonic per process.
    pub generation: u64,
}

impl McpCatalogSnapshot {
    /// Build one snapshot.
    pub fn new(
        tenant_id: u64,
        entries: Vec<EntryWithMountsAndPrompts>,
        generation: u64,
    ) -> Self {
        Self {
            tenant_id,
            entries,
            generation,
        }
    }

    /// Whether this snapshot describes the requested tenant.
    pub fn covers(&self, tenant_id: u64) -> bool {
        self.tenant_id == tenant_id
    }

    /// The entries one caller may see, in catalog order.
    ///
    /// `organization_id` is the caller's organization lane; `0` is the
    /// tenant-level sentinel, and a tenant-level entry is visible to every
    /// caller of the tenant.
    pub fn entries_for_organization(&self, organization_id: u64) -> Vec<EntryWithMountsAndPrompts> {
        self.entries
            .iter()
            .filter(|entry| entry.organization_id == 0 || entry.organization_id == organization_id)
            .cloned()
            .collect()
    }

    /// One page of the caller's entries with the page statement's
    /// `LIMIT`/`OFFSET` arithmetic.
    ///
    /// The returned total is the number of entries the caller may see, which is
    /// what `COUNT(*) OVER ()` reports for the same predicates, so a page past
    /// the end still carries the exact total.
    pub fn page(
        &self,
        organization_id: u64,
        limit: i64,
        offset: i64,
    ) -> (Vec<EntryWithMountsAndPrompts>, i64) {
        let visible = self.entries_for_organization(organization_id);
        let total = i64::try_from(visible.len()).unwrap_or(i64::MAX);
        let items = visible
            .into_iter()
            .skip(usize::try_from(offset.max(0)).unwrap_or(0))
            .take(usize::try_from(limit.max(0)).unwrap_or(0))
            .collect();
        (items, total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u64, entry_key: &str, organization_id: u64, sort_order: i32) -> EntryWithMountsAndPrompts {
        EntryWithMountsAndPrompts {
            id,
            uuid: format!("uuid-{id}"),
            tenant_id: 100_001,
            organization_id,
            entry_key: entry_key.to_string(),
            name: entry_key.to_string(),
            vendor: String::new(),
            category_code: None,
            category_name: None,
            icon_ref: None,
            homepage: None,
            summary: None,
            description: None,
            tags: Vec::new(),
            auth: serde_json::Value::Null,
            prompt_variables: serde_json::Value::Null,
            featured: false,
            published: true,
            sort_order,
            lifecycle_status: sdkwork_mcp_contract::McpLifecycleStatus::Active,
            version: 1,
            created_at: String::new(),
            updated_at: String::new(),
            created_by: 0,
            updated_by: 0,
            servers: Vec::new(),
            prompts: Vec::new(),
        }
    }

    fn snapshot() -> McpCatalogSnapshot {
        McpCatalogSnapshot::new(
            100_001,
            vec![
                entry(1, "alpha", 0, 10),
                entry(2, "beta", 42, 20),
                entry(3, "gamma", 0, 30),
            ],
            4,
        )
    }

    /// A tenant-level entry is visible to every organization lane, an
    /// organization entry only inside its own lane, and the catalog order is the
    /// snapshot order.
    #[test]
    fn organization_lane_keeps_the_page_statement_predicate() {
        let snapshot = snapshot();
        let keys = |entries: Vec<EntryWithMountsAndPrompts>| {
            entries
                .into_iter()
                .map(|entry| entry.entry_key)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            keys(snapshot.entries_for_organization(0)),
            ["alpha", "gamma"]
        );
        assert_eq!(
            keys(snapshot.entries_for_organization(42)),
            ["alpha", "beta", "gamma"]
        );
        assert_eq!(keys(snapshot.entries_for_organization(7)), ["alpha", "gamma"]);
    }

    /// The page slice reproduces the statement's `LIMIT`/`OFFSET` window and
    /// reports the exact filtered total on every page, including past the end.
    #[test]
    fn page_slices_the_visible_entries_with_the_exact_total() {
        let snapshot = snapshot();
        let (first, total) = snapshot.page(0, 2, 0);
        assert_eq!(total, 2);
        assert_eq!(first.len(), 2);

        let (second, total) = snapshot.page(0, 2, 2);
        assert_eq!(total, 2);
        assert!(second.is_empty(), "page two is past the end");
    }

    /// A snapshot describes one tenant only.
    #[test]
    fn covers_the_filled_tenant_only() {
        let snapshot = snapshot();
        assert!(snapshot.covers(100_001));
        assert!(!snapshot.covers(100_002));
        assert_eq!(4, snapshot.generation);
    }
}
