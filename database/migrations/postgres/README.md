# PostgreSQL migrations

Add versioned SQL files using `{version}_{name}.up.sql` and matching `{version}_{name}.down.sql`.

The MCP module currently ships baseline DDL at `ddl/baseline/postgres/0001_mcp_baseline.sql`.

- `0002_mcp_server_allowed_role_codes` adds `ai_mcp_server.allowed_role_codes`, the
  IAM role-code assignment list (`[]` = every role, the default).
- `0006_mcp_featured_shelves` added the MCP featured-curation store under its
  historical `mcp_featured_shelf` + `mcp_featured_shelf_item` names. The scope
  is fixed to `mcp`; `0018` aligns the applied tables to the `ai_mcp_` prefix.
- `0007_mcp_server_media_refs` adds `ai_mcp_server.cover_ref` (single cover
  image, empty when unset) and `ai_mcp_server.screenshot_refs` (JSONB array of
  at most eight screenshot references), the marketplace presentation media.
- `0008_mcp_catalog_read_indexes` adds the catalog listing, category-label and
  batched-child read indexes plus the `pg_trgm` GIN keyword index. `pg_trgm` is
  a prerequisite: the release DDL step must enable the extension when the
  migration role is not allowed to (the manifest keeps `autoMigrate` false).
- `0009_mcp_organization_scoped_server_and_category_keys` replaces the
  tenant-wide server/category natural unique keys with
  `(tenant_id, organization_id, server_key)` and
  `(tenant_id, organization_id, category_code)`, so organizations in one
  tenant can own the same key without upserting another organization's row.
- `0010_mcp_invocation_idempotency_organization_scope` scopes the invocation
  idempotency unique index and lookup by `organization_id`, preventing one
  organization's retry from reading another organization's recorded payload.
- `0011_mcp_visibility_policy_organization_scope` added `organization_id` to
  the historical `mcp_visibility_policy` and changed its primary key to
  `(tenant_id, organization_id)` so each organization can own its role
  restriction switch; `0018` aligns the applied table to `ai_mcp_`.
- `0012_mcp_featured_shelf_organization_scope` scoped the historical featured
  shelf natural key by organization; platform shelves stay at
  `organization_id = 0`; `0018` aligns the applied tables to `ai_mcp_`.
- `0014_mcp_public_market_publication` adds the source/public provenance columns
  and index on `ai_mcp_server` for organization-published public-market MCP
  server clones and their unpublish lifecycle.
- `0015_mcp_catalog_entry_organization_scope_key` replaces the tenant-wide
  catalog entry natural unique key with
  `(tenant_id, organization_id, entry_key)`, so an organization can own or
  shadow a tenant-global connector entry with the same `entry_key` without
  upserting the tenant-global row.
- `0018_mcp_prefix_alignment_table_renames` renames the legacy unprefixed
  visibility and featured-shelf tables to the declared `ai_mcp_` prefix while
  preserving existing rows; it is a no-op on a fresh baseline.
