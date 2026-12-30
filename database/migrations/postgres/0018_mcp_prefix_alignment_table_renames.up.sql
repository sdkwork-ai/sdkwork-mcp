-- sdkwork:migration
-- id: 0018_mcp_prefix_alignment_table_renames
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Align the role-visibility and featured-shelf tables with the module's
--   declared ai_mcp_ prefix. Existing deployments keep their data by renaming
--   the legacy unprefixed tables; on a fresh baseline the legacy names are
--   already absent and this migration is a no-op.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: exclusive
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE IF EXISTS mcp_visibility_policy RENAME TO ai_mcp_visibility_policy;
ALTER TABLE IF EXISTS mcp_visibility_grant RENAME TO ai_mcp_visibility_grant;
ALTER TABLE IF EXISTS mcp_featured_shelf_item RENAME TO ai_mcp_featured_shelf_item;
ALTER TABLE IF EXISTS mcp_featured_shelf RENAME TO ai_mcp_featured_shelf;

COMMIT;
