# PostgreSQL migrations

Add versioned SQL files using `{version}_{name}.up.sql` and matching `{version}_{name}.down.sql`.

The MCP module currently ships baseline DDL at `ddl/baseline/postgres/0001_mcp_baseline.sql`.

- `0002_mcp_server_allowed_role_codes` adds `ai_mcp_server.allowed_role_codes`, the
  IAM role-code assignment list (`[]` = every role, the default).
- `0006_mcp_featured_shelves` adds the MCP featured-curation store
  (`mcp_featured_shelf` + `mcp_featured_shelf_item`) used by the unified
  featured-shelf backend and app routes. The scope is fixed to `mcp`.
- `0007_mcp_server_media_refs` adds `ai_mcp_server.cover_ref` (single cover
  image, empty when unset) and `ai_mcp_server.screenshot_refs` (JSONB array of
  at most eight screenshot references), the marketplace presentation media.
- `0008_mcp_catalog_read_indexes` adds the catalog listing, category-label and
  batched-child read indexes plus the `pg_trgm` GIN keyword index. `pg_trgm` is
  a prerequisite: the release DDL step must enable the extension when the
  migration role is not allowed to (the manifest keeps `autoMigrate` false).
