-- sdkwork:migration
-- id: 0018_mcp_prefix_alignment_table_renames
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Rename the ai_mcp_-prefixed visibility and featured-shelf tables back
--   to their legacy names.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: exclusive
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE IF EXISTS ai_mcp_featured_shelf RENAME TO mcp_featured_shelf;
ALTER TABLE IF EXISTS ai_mcp_featured_shelf_item RENAME TO mcp_featured_shelf_item;
ALTER TABLE IF EXISTS ai_mcp_visibility_grant RENAME TO mcp_visibility_grant;
ALTER TABLE IF EXISTS ai_mcp_visibility_policy RENAME TO mcp_visibility_policy;

COMMIT;
